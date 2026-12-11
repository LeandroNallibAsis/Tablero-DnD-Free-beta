use axum::{
    body::Body,
    http::{header::AUTHORIZATION, Method, Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tower::ServiceExt;
use uuid::Uuid;
use vtt_server::{
    auth::{generate_session_token, hash_token, now_unix_secs, SessionRole},
    build_router,
    db::Db,
    state::AppState,
};

struct TempDbFile {
    path: PathBuf,
}

impl TempDbFile {
    fn new(prefix: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!("{}_{}.db", prefix, Uuid::new_v4()));
        Self { path: p }
    }

    fn path_str(&self) -> &str {
        self.path.to_str().expect("ruta temporal UTF-8")
    }
}

impl Drop for TempDbFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(self.path.with_extension("db-shm"));
        let _ = std::fs::remove_file(self.path.with_extension("db-wal"));
    }
}

async fn http_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(AUTHORIZATION, format!("Bearer {}", tok));
    }
    let req = if let Some(json_body) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(json_body.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()))
    };
    (status, parsed)
}

async fn spawn_ws_server(state: AppState) -> (String, tokio::task::JoinHandle<()>) {
    let app = build_router(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("ws://127.0.0.1:{}/ws", addr.port()), handle)
}

async fn recv_json<S>(ws_rx: &mut S) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let msg = tokio::time::timeout(std::time::Duration::from_secs(5), ws_rx.next())
            .await
            .expect("timeout esperando mensaje WS")
            .expect("stream WS cerrado")
            .expect("error leyendo WS");
        if let Message::Text(txt) = msg {
            return serde_json::from_str(&txt).expect("JSON válido");
        }
    }
}

async fn recv_json_of_type<S>(ws_rx: &mut S, expected_type: &str) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    for _ in 0..30 {
        let msg = recv_json(ws_rx).await;
        if msg["type"] == expected_type {
            return msg;
        }
    }
    panic!("no se recibió mensaje '{}'", expected_type);
}

async fn drain_until_quiet<S>(ws_rx: &mut S)
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(120);
    while let Ok(Some(Ok(_))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {}
}

async fn assert_no_messages<S>(ws_rx: &mut S, label: &str)
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(220);
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {
        if let Message::Text(txt) = msg {
            panic!("{} no debía recibir mensajes, pero recibió: {}", label, txt);
        }
    }
}

async fn setup_room_with_dm_and_two_players(
    db_prefix: &str,
    room_id: &str,
) -> (
    TempDbFile,
    AppState,
    axum::Router,
    String,
    tokio::task::JoinHandle<()>,
    String,
    String,
    String,
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
) {
    let tmp = TempDbFile::new(db_prefix);
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st_c, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa S1-D",
            "room_id": room_id,
            "gm_secret": "ClaveSecretDice2026!",
            "host_name": "MaestroDM"
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    let (_, inv) = http_json(
        &app,
        Method::POST,
        &format!("/api/rooms/{}/invites", room_id),
        Some(&dm_tok),
        Some(json!({ "max_uses": 10, "ttl_secs": 3600 })),
    )
    .await;
    let code = inv["invite_code"].as_str().unwrap().to_string();

    let (_, join_a) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "invite_code": code, "user_name": "JugadorA" })),
    )
    .await;
    let a_tok = join_a["session_token"].as_str().unwrap().to_string();

    let (_, join_b) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "invite_code": code, "user_name": "JugadorB" })),
    )
    .await;
    let b_tok = join_b["session_token"].as_str().unwrap().to_string();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/{}", ws_base, room_id))
        .await
        .unwrap();
    dm_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "handouts_updated").await;

    let (mut a_ws, _) = connect_async(format!("{}/{}", ws_base, room_id))
        .await
        .unwrap();
    a_ws.send(Message::Text(
        json!({ "type": "authenticate", "session_token": a_tok })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let _ = recv_json_of_type(&mut a_ws, "handouts_updated").await;

    let (mut b_ws, _) = connect_async(format!("{}/{}", ws_base, room_id))
        .await
        .unwrap();
    b_ws.send(Message::Text(
        json!({ "type": "authenticate", "session_token": b_tok })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let _ = recv_json_of_type(&mut b_ws, "handouts_updated").await;

    // Drenar notificaciones iniciales de UserJoined/UsersUpdated para aislar mensajes de tiradas
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut a_ws).await;
    drain_until_quiet(&mut b_ws).await;

    (
        tmp,
        state,
        app,
        ws_base,
        server_handle,
        dm_tok,
        a_tok,
        b_tok,
        dm_ws,
        a_ws,
        b_ws,
    )
}

#[tokio::test]
async fn player_secret_roll_delivers_only_to_requester_and_dm() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_a", "mesa-s1d-a").await;

    a_ws.send(Message::Text(
        json!({
            "type": "roll_dice",
            "sender": "JugadorA",
            "formula": "2d20kh1+5",
            "secret": true
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let a_msg = recv_json(&mut a_ws).await;
    assert_eq!(a_msg["type"], "dice_rolled");
    assert_eq!(a_msg["sender"], "JugadorA");
    assert_eq!(a_msg["result"]["secret"], true);
    assert_eq!(a_msg["result"]["formula"], "2d20kh1+5");

    let dm_msg = recv_json(&mut dm_ws).await;
    assert_eq!(dm_msg["type"], "dice_rolled");
    assert_eq!(dm_msg["sender"], "JugadorA");
    assert_eq!(dm_msg["result"], a_msg["result"]);

    // Ni A ni DM reciben copia duplicada, y B no recibe absolutamente nada
    assert_no_messages(&mut a_ws, "JugadorA (sin duplicados)").await;
    assert_no_messages(&mut dm_ws, "MaestroDM (sin duplicados)").await;
    assert_no_messages(&mut b_ws, "JugadorB (excluido)").await;

    server_handle.abort();
}

#[tokio::test]
async fn dm_secret_roll_delivers_once_only_to_dm() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_b", "mesa-s1d-b").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "roll_dice",
                "sender": "MaestroDM",
                "formula": "1d20+4",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let dm_msg = recv_json(&mut dm_ws).await;
    assert_eq!(dm_msg["type"], "dice_rolled");
    assert_eq!(dm_msg["sender"], "MaestroDM");
    assert_eq!(dm_msg["result"]["secret"], true);

    assert_no_messages(&mut dm_ws, "MaestroDM (sin duplicado)").await;
    assert_no_messages(&mut a_ws, "JugadorA (excluido)").await;
    assert_no_messages(&mut b_ws, "JugadorB (excluido)").await;

    server_handle.abort();
}

#[tokio::test]
async fn public_roll_delivers_identical_result_to_all_authenticated_users() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_c", "mesa-s1d-c").await;

    a_ws.send(Message::Text(
        json!({
            "type": "roll_dice",
            "sender": "JugadorA",
            "formula": "3d6+2",
            "secret": false
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let dm_msg = recv_json(&mut dm_ws).await;
    let a_msg = recv_json(&mut a_ws).await;
    let b_msg = recv_json(&mut b_ws).await;

    for msg in [&dm_msg, &a_msg, &b_msg] {
        assert_eq!(msg["type"], "dice_rolled");
        assert_eq!(msg["sender"], "JugadorA");
        assert_eq!(msg["result"]["secret"], false);
        assert_eq!(msg["result"], dm_msg["result"]);
    }

    assert_no_messages(&mut dm_ws, "MaestroDM").await;
    assert_no_messages(&mut a_ws, "JugadorA").await;
    assert_no_messages(&mut b_ws, "JugadorB").await;

    server_handle.abort();
}

#[tokio::test]
async fn chat_roll_commands_route_privately_or_publicly_as_configured() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_d", "mesa-s1d-d").await;

    for cmd in ["/gmroll 1d20+3", "/gr 2d6"] {
        a_ws.send(Message::Text(
            json!({ "type": "chat", "sender": "JugadorA", "text": cmd })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

        let a_msg = recv_json(&mut a_ws).await;
        let dm_msg = recv_json(&mut dm_ws).await;
        assert_eq!(a_msg["type"], "dice_rolled");
        assert_eq!(a_msg["sender"], "JugadorA");
        assert_eq!(a_msg["result"]["secret"], true);
        assert_eq!(dm_msg, a_msg);

        assert_no_messages(&mut a_ws, "JugadorA").await;
        assert_no_messages(&mut dm_ws, "MaestroDM").await;
        assert_no_messages(&mut b_ws, "JugadorB").await;
    }

    for cmd in ["/roll 1d8", "/r 1d4"] {
        a_ws.send(Message::Text(
            json!({ "type": "chat", "sender": "JugadorA", "text": cmd })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

        let dm_msg = recv_json(&mut dm_ws).await;
        let a_msg = recv_json(&mut a_ws).await;
        let b_msg = recv_json(&mut b_ws).await;
        assert_eq!(dm_msg["type"], "dice_rolled");
        assert_eq!(dm_msg["result"]["secret"], false);
        assert_eq!(a_msg, dm_msg);
        assert_eq!(b_msg, dm_msg);
    }

    server_handle.abort();
}

#[tokio::test]
async fn spoofed_sender_cannot_impersonate_dm_or_alter_recipients() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_e", "mesa-s1d-e").await;

    for payload in [
        json!({ "type": "roll_dice", "sender": "MaestroDM", "formula": "1d12", "secret": true }),
        json!({ "type": "chat", "sender": "MaestroDM", "text": "/gmroll 1d10" }),
    ] {
        a_ws.send(Message::Text(payload.to_string().into()))
            .await
            .unwrap();

        let a_msg = recv_json(&mut a_ws).await;
        let dm_msg = recv_json(&mut dm_ws).await;
        assert_eq!(a_msg["type"], "dice_rolled");
        assert_eq!(a_msg["sender"], "JugadorA");
        assert_ne!(a_msg["sender"], "MaestroDM");
        assert_eq!(dm_msg, a_msg);

        assert_no_messages(&mut b_ws, "JugadorB").await;
    }

    server_handle.abort();
}

#[tokio::test]
async fn invalid_dice_formula_returns_dice_error_only_to_requester() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_f", "mesa-s1d-f").await;

    for payload in [
        json!({ "type": "roll_dice", "sender": "JugadorA", "formula": "999z9", "secret": true }),
        json!({ "type": "chat", "sender": "JugadorA", "text": "/gmroll formula_mala" }),
        json!({ "type": "roll_dice", "sender": "JugadorA", "formula": "mala_publica", "secret": false }),
    ] {
        a_ws.send(Message::Text(payload.to_string().into()))
            .await
            .unwrap();

        let a_err = recv_json(&mut a_ws).await;
        assert_eq!(a_err["type"], "dice_error");
        assert_no_messages(&mut a_ws, "JugadorA (sin resultado parcial)").await;
        assert_no_messages(&mut dm_ws, "MaestroDM (sin error ni resultado)").await;
        assert_no_messages(&mut b_ws, "JugadorB (sin error ni resultado)").await;
    }

    server_handle.abort();
}

#[tokio::test]
async fn secret_dice_rolls_are_isolated_across_rooms() {
    let tmp = TempDbFile::new("s1d_g");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, c1) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala Uno",
            "room_id": "sala-dice-1",
            "gm_secret": "ClaveDiceUno2026!",
            "host_name": "DM1"
        })),
    )
    .await;
    let dm1_tok = c1["session_token"].as_str().unwrap().to_string();

    let (_, inv1) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-dice-1/invites",
        Some(&dm1_tok),
        Some(json!({ "max_uses": 3, "ttl_secs": 3600 })),
    )
    .await;
    let (_, p1_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "sala-dice-1", "invite_code": inv1["invite_code"], "user_name": "Jugador1" })),
    )
    .await;
    let p1_tok = p1_join["session_token"].as_str().unwrap().to_string();

    let (_, c2) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala Dos",
            "room_id": "sala-dice-2",
            "gm_secret": "ClaveDiceDos2026!",
            "host_name": "DM2"
        })),
    )
    .await;
    let dm2_tok = c2["session_token"].as_str().unwrap().to_string();

    let (_, inv2) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-dice-2/invites",
        Some(&dm2_tok),
        Some(json!({ "max_uses": 3, "ttl_secs": 3600 })),
    )
    .await;
    let (_, p2_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "sala-dice-2", "invite_code": inv2["invite_code"], "user_name": "Jugador2" })),
    )
    .await;
    let p2_tok = p2_join["session_token"].as_str().unwrap().to_string();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm1_ws, _) = connect_async(format!("{}/sala-dice-1", ws_base)).await.unwrap();
    dm1_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": dm1_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm1_ws, "handouts_updated").await;

    let (mut p1_ws, _) = connect_async(format!("{}/sala-dice-1", ws_base)).await.unwrap();
    p1_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": p1_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "handouts_updated").await;

    let (mut dm2_ws, _) = connect_async(format!("{}/sala-dice-2", ws_base)).await.unwrap();
    dm2_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": dm2_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm2_ws, "handouts_updated").await;

    let (mut p2_ws, _) = connect_async(format!("{}/sala-dice-2", ws_base)).await.unwrap();
    p2_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": p2_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p2_ws, "handouts_updated").await;

    drain_until_quiet(&mut dm1_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut dm2_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // Tirada secreta en Sala 1 -> solo p1_ws y dm1_ws
    p1_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "Jugador1", "formula": "1d20", "secret": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let r1_p = recv_json(&mut p1_ws).await;
    let r1_dm = recv_json(&mut dm1_ws).await;
    assert_eq!(r1_p["type"], "dice_rolled");
    assert_eq!(r1_dm, r1_p);
    assert_no_messages(&mut dm2_ws, "DM2").await;
    assert_no_messages(&mut p2_ws, "Jugador2").await;

    // Tirada secreta en Sala 2 -> solo p2_ws y dm2_ws
    p2_ws
        .send(Message::Text(
            json!({ "type": "chat", "sender": "Jugador2", "text": "/gmroll 2d10" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let r2_p = recv_json(&mut p2_ws).await;
    let r2_dm = recv_json(&mut dm2_ws).await;
    assert_eq!(r2_p["type"], "dice_rolled");
    assert_eq!(r2_dm, r2_p);
    assert_no_messages(&mut dm1_ws, "DM1").await;
    assert_no_messages(&mut p1_ws, "Jugador1").await;

    server_handle.abort();
}

#[tokio::test]
async fn reconnection_replaced_revoked_and_expired_sessions_do_not_receive_secret_rolls() {
    let (
        tmp,
        state,
        app,
        ws_base,
        server_handle,
        dm_tok,
        a_tok,
        _b_tok,
        mut dm_ws,
        mut a_old_ws,
        mut b_ws,
    ) = setup_room_with_dm_and_two_players("s1d_h", "mesa-s1d-h").await;

    // 1. Reconexión de A con su mismo token -> reemplaza a_old_ws
    let (mut a_new_ws, _) = connect_async(format!("{}/mesa-s1d-h", ws_base))
        .await
        .unwrap();
    a_new_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": a_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut a_new_ws, "handouts_updated").await;
    drain_until_quiet(&mut a_new_ws).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;

    let old_err = recv_json_of_type(&mut a_old_ws, "auth_error").await;
    assert_eq!(old_err["code"], "session_replaced");

    // A envía tirada secreta desde a_new_ws -> llega a a_new_ws y dm_ws; a_old_ws permanece cerrado
    a_new_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "JugadorA", "formula": "1d20", "secret": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let new_msg = recv_json(&mut a_new_ws).await;
    let dm_msg = recv_json(&mut dm_ws).await;
    assert_eq!(new_msg["type"], "dice_rolled");
    assert_eq!(dm_msg, new_msg);
    assert_no_messages(&mut b_ws, "JugadorB").await;
    if let Ok(Some(Ok(Message::Text(txt)))) =
        tokio::time::timeout(std::time::Duration::from_millis(120), a_old_ws.next()).await
    {
        panic!("a_old_ws reemplazada no debía recibir mensajes: {}", txt);
    }

    // 2. Segunda sesión DM revocable + sesión DM de corta duración (expirable)
    let dm_rev_tok = generate_session_token().unwrap();
    let dm_rev_id = state
        .db
        .create_player_and_session(
            "mesa-s1d-h",
            "DMRevocado",
            SessionRole::Dm,
            &hash_token(&dm_rev_tok),
            3600,
        )
        .unwrap();
    let dm_exp_tok = generate_session_token().unwrap();
    let dm_exp_id = state
        .db
        .create_player_and_session(
            "mesa-s1d-h",
            "DMExpirado",
            SessionRole::Dm,
            &hash_token(&dm_exp_tok),
            60,
        )
        .unwrap();
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2",
            params![now_unix_secs() + 2, &dm_exp_id.session_id],
        )
        .unwrap();
    }

    let (mut dm_rev_ws, _) = connect_async(format!("{}/mesa-s1d-h", ws_base))
        .await
        .unwrap();
    dm_rev_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": dm_rev_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_rev_ws, "handouts_updated").await;
    drain_until_quiet(&mut dm_rev_ws).await;

    let (mut dm_exp_ws, _) = connect_async(format!("{}/mesa-s1d-h", ws_base))
        .await
        .unwrap();
    dm_exp_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": dm_exp_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_exp_ws, "handouts_updated").await;
    drain_until_quiet(&mut dm_exp_ws).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut a_new_ws).await;
    drain_until_quiet(&mut b_ws).await;

    // Revocar dm_rev_id y esperar vencimiento de dm_exp_id
    let (rev_st, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/rooms/mesa-s1d-h/sessions/{}", dm_rev_id.session_id),
        Some(&dm_tok),
        None,
    )
    .await;
    assert_eq!(rev_st, StatusCode::NO_CONTENT);
    let rev_err = recv_json_of_type(&mut dm_rev_ws, "auth_error").await;
    assert_eq!(rev_err["code"], "session_revoked");

    let exp_err = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        recv_json_of_type(&mut dm_exp_ws, "auth_error"),
    )
    .await
    .expect("dm_exp_ws debe expirar");
    assert_eq!(exp_err["code"], "session_expired");

    // Drenar notificaciones de desconexión (users_updated / user_left) de dm_rev_ws y dm_exp_ws
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut a_new_ws).await;
    drain_until_quiet(&mut b_ws).await;

    // Nueva tirada secreta de JugadorA: solo a_new_ws y dm_ws activos la reciben
    a_new_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "JugadorA", "formula": "1d100", "secret": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let final_a = recv_json(&mut a_new_ws).await;
    let final_dm = recv_json(&mut dm_ws).await;
    assert_eq!(final_a["type"], "dice_rolled");
    assert_eq!(final_dm, final_a);
    assert_no_messages(&mut b_ws, "JugadorB").await;

    for (mut closed_ws, label) in [(dm_rev_ws, "DMRevocado"), (dm_exp_ws, "DMExpirado")] {
        if let Ok(Some(Ok(Message::Text(txt)))) =
            tokio::time::timeout(std::time::Duration::from_millis(120), closed_ws.next()).await
        {
            panic!("{} no debía recibir tirada secreta: {}", label, txt);
        }
    }

    server_handle.abort();
}
