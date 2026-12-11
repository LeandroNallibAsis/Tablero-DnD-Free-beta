use axum::{
    body::Body,
    http::{header::AUTHORIZATION, Method, Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tower::ServiceExt;
use uuid::Uuid;
use vtt_server::{build_router, db::Db, protocol::Token, state::AppState};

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

async fn assert_no_broadcast_of_type<S>(ws_rx: &mut S, forbidden_types: &[&str])
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    while let Ok(Some(Ok(msg))) =
        tokio::time::timeout(std::time::Duration::from_millis(80), ws_rx.next()).await
    {
        if let Message::Text(txt) = msg {
            if let Ok(parsed) = serde_json::from_str::<Value>(&txt) {
                let kind = parsed["type"].as_str().unwrap_or("");
                assert!(
                    !forbidden_types.contains(&kind),
                    "se emitió broadcast prohibido '{}': {}",
                    kind,
                    txt
                );
            }
        }
    }
}

async fn setup_room_with_dm_and_two_players(
    prefix: &str,
) -> (
    TempDbFile,
    AppState,
    axum::Router,
    String,
    tokio::task::JoinHandle<()>,
    String,
    String,
    String,
) {
    let tmp = TempDbFile::new(prefix);
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala Validacion",
            "room_id": "mesa-val",
            "gm_secret": "ClaveDMValida2026!",
            "host_name": "DM"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    let (st_inv, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-val/invites",
        Some(&dm_tok),
        Some(json!({ "max_uses": 5 })),
    )
    .await;
    assert_eq!(st_inv, StatusCode::CREATED);
    let invite_code = inv["invite_code"].as_str().unwrap().to_string();

    let (st_p1, join1) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-val",
            "invite_code": invite_code,
            "user_name": "Aragorn"
        })),
    )
    .await;
    assert_eq!(st_p1, StatusCode::OK);
    let p1_tok = join1["session_token"].as_str().unwrap().to_string();
    let p1_id = join1["player_id"].as_str().unwrap().to_string();

    let (ws_base, handle) = spawn_ws_server(state.clone()).await;
    (tmp, state, app, ws_base, handle, dm_tok, p1_tok, p1_id)
}

async fn connect_and_auth(
    ws_base: &str,
    room_id: &str,
    session_token: &str,
) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>> {
    let url = format!("{}/{}", ws_base, room_id);
    let (mut ws, _) = connect_async(&url).await.unwrap();
    ws.send(Message::Text(
        json!({ "type": "authenticate", "session_token": session_token })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let _ = recv_json_of_type(&mut ws, "auth_result").await;
    let _ = recv_json_of_type(&mut ws, "welcome").await;
    let _ = recv_json_of_type(&mut ws, "join_result").await;
    ws
}

fn find_persisted_token(db: &Db, room_id: &str, token_id: &str) -> Token {
    let mut room = db.load_existing_room(room_id).expect("sala persistida en SQLite");
    room.active_scene
        .tokens
        .remove(token_id)
        .expect("token persistido en SQLite")
}

#[tokio::test]
async fn update_token_double_option_preserves_updates_and_clears_optional_fields() {
    let (_tmp, state, _app, ws_base, handle, dm_tok, p1_tok, p1_id) =
        setup_room_with_dm_and_two_players("s1e_double_opt").await;

    let mut dm_ws = connect_and_auth(&ws_base, "mesa-val", &dm_tok).await;
    let mut p1_ws = connect_and_auth(&ws_base, "mesa-val", &p1_tok).await;

    // Crear token como DM con campos iniciales completos
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Aragorn",
                "color": "#38bdf8",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 25,
                "max_hp": 25,
                "ac": 16,
                "avatar": "https://cdn.test/aragorn.png",
                "owner": p1_id,
                "model_id": "ranger_v1"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let tok_id = added["token"]["id"].as_str().unwrap().to_string();

    // Establecer initiative inicial
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "initiative": 17
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let up_init = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(up_init["token"]["initiative"], 17);

    // 1. Campos omitidos: NO deben borrar initiative, avatar, owner ni model_id
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "hp": 20
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let up_omitted = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(up_omitted["token"]["hp"], 20);
    assert_eq!(up_omitted["token"]["initiative"], 17);
    assert_eq!(
        up_omitted["token"]["avatar"],
        "https://cdn.test/aragorn.png"
    );
    assert_eq!(up_omitted["token"]["owner"], p1_id);
    assert_eq!(up_omitted["token"]["model_id"], "ranger_v1");

    let persisted_mid = find_persisted_token(&state.db, "mesa-val", &tok_id);
    assert_eq!(persisted_mid.initiative, Some(17));
    assert_eq!(
        persisted_mid.avatar.as_deref(),
        Some("https://cdn.test/aragorn.png")
    );
    assert_eq!(persisted_mid.owner.as_deref(), Some(p1_id.as_str()));
    assert_eq!(persisted_mid.model_id.as_deref(), Some("ranger_v1"));

    // 2. Jugador intenta limpiar `owner` enviando null -> debe ser rechazado con forbidden
    p1_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "owner": null
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_owner = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_owner["code"], "forbidden");
    assert_no_broadcast_of_type(&mut dm_ws, &["token_updated"]).await;

    // 3. Valores explícitos nuevos -> actualizan todos los campos
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "initiative": 21,
                "avatar": "https://cdn.test/aragorn-king.png",
                "model_id": "king_v2"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let up_values = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(up_values["token"]["initiative"], 21);
    assert_eq!(
        up_values["token"]["avatar"],
        "https://cdn.test/aragorn-king.png"
    );
    assert_eq!(up_values["token"]["model_id"], "king_v2");
    assert_eq!(up_values["token"]["owner"], p1_id);

    // 4. Null explícito en los cuatro campos -> limpia en memoria y en SQLite
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "initiative": null,
                "avatar": null,
                "owner": null,
                "model_id": null
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let up_cleared = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(up_cleared["token"]["initiative"], Value::Null);
    assert_eq!(up_cleared["token"]["avatar"], Value::Null);
    assert_eq!(up_cleared["token"]["owner"], Value::Null);
    assert_eq!(up_cleared["token"]["model_id"], Value::Null);

    let persisted_cleared = find_persisted_token(&state.db, "mesa-val", &tok_id);
    assert_eq!(persisted_cleared.initiative, None);
    assert_eq!(persisted_cleared.avatar, None);
    assert_eq!(persisted_cleared.owner, None);
    assert_eq!(persisted_cleared.model_id, None);

    handle.abort();
}

#[tokio::test]
async fn numeric_validation_rejects_invalid_inputs_and_preserves_batch_atomicity() {
    let (_tmp, state, _app, ws_base, handle, dm_tok, p1_tok, p1_id) =
        setup_room_with_dm_and_two_players("s1e_numeric").await;

    let mut dm_ws = connect_and_auth(&ws_base, "mesa-val", &dm_tok).await;
    let mut p1_ws = connect_and_auth(&ws_base, "mesa-val", &p1_tok).await;

    // Crear dos tokens controlables por p1
    let mut tok_ids = Vec::new();
    for (label, x) in [("TokA", 100.0), ("TokB", 200.0)] {
        dm_ws
            .send(Message::Text(
                json!({
                    "type": "add_token",
                    "label": label,
                    "color": "#22c55e",
                    "size": 1,
                    "layer": "tokens",
                    "x": x,
                    "y": 150.0,
                    "hp": 20,
                    "max_hp": 20,
                    "ac": 14,
                    "owner": p1_id
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
        let added = recv_json_of_type(&mut dm_ws, "token_added").await;
        let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
        tok_ids.push(added["token"]["id"].as_str().unwrap().to_string());
    }
    let tok_a = &tok_ids[0];
    let tok_b = &tok_ids[1];

    // 1. AddToken con parámetros inválidos (size 0, max_hp 0, coord fuera de rango) -> rechazado
    for bad_add in [
        json!({ "type": "add_token", "label": "Mal1", "color": "#fff", "size": 0, "layer": "tokens", "x": 10.0, "y": 10.0, "hp": 10, "max_hp": 10, "ac": 10 }),
        json!({ "type": "add_token", "label": "Mal2", "color": "#fff", "size": 1, "layer": "tokens", "x": 10.0, "y": 10.0, "hp": 10, "max_hp": 0, "ac": 10 }),
        json!({ "type": "add_token", "label": "Mal3", "color": "#fff", "size": 1, "layer": "tokens", "x": 9999999.0, "y": 10.0, "hp": 10, "max_hp": 10, "ac": 10 }),
        json!({ "type": "add_token", "label": "Mal4", "color": "#fff", "size": 1, "layer": "tokens", "x": 10.0, "y": 10.0, "hp": 10, "max_hp": 10, "ac": 10, "vision_range": -5.0 }),
    ] {
        dm_ws.send(Message::Text(bad_add.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_input");
    }
    assert_no_broadcast_of_type(&mut p1_ws, &["token_added"]).await;

    // 2. MoveToken con coordenada extrema -> rechazado sin cambiar estado
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": tok_a, "x": 1000000.0, "y": 150.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_mv = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_mv["code"], "invalid_input");
    assert_no_broadcast_of_type(&mut dm_ws, &["token_moved"]).await;
    assert_eq!(find_persisted_token(&state.db, "mesa-val", tok_a).x, 100.0);

    // 3. MoveTokens con un elemento válido y otro inválido -> rechazo ATÓMICO (TokA NO se mueve)
    p1_ws
        .send(Message::Text(
            json!({
                "type": "move_tokens",
                "moves": [
                    { "id": tok_a, "x": 350.0, "y": 350.0 },
                    { "id": tok_b, "x": -999999.0, "y": 150.0 }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_batch = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_batch["code"], "invalid_input");
    assert_no_broadcast_of_type(&mut dm_ws, &["tokens_moved"]).await;
    assert_eq!(find_persisted_token(&state.db, "mesa-val", tok_a).x, 100.0);
    assert_eq!(find_persisted_token(&state.db, "mesa-val", tok_b).x, 200.0);

    // 4. Varias operaciones con rangos inválidos (SetGrid, RevealFog, FocusCamera, UpdateToken, GroupHpAdjust)
    for bad_dm in [
        json!({ "type": "set_grid", "grid": { "size": 2.0, "offset_x": 0.0, "offset_y": 0.0, "alpha": 0.5 } }),
        json!({ "type": "set_grid", "grid": { "size": 50.0, "offset_x": 0.0, "offset_y": 0.0, "alpha": 2.0 } }),
        json!({ "type": "reveal_fog", "x": 100.0, "y": 100.0, "r": -10.0 }),
        json!({ "type": "focus_camera", "x": 100.0, "y": 100.0, "zoom": 0.0 }),
        json!({ "type": "update_token", "id": tok_a, "vision_angle": 2.0 }),
        json!({ "type": "update_token", "id": tok_a, "light_radius": -5.0 }),
        json!({ "type": "group_hp_adjust", "token_ids": [tok_a], "delta": i32::MIN }),
    ] {
        dm_ws.send(Message::Text(bad_dm.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_input");
    }
    assert_no_broadcast_of_type(
        &mut p1_ws,
        &["grid_updated", "fog_updated", "camera_focused", "token_updated", "tokens_updated"],
    )
    .await;

    handle.abort();
}

#[tokio::test]
async fn economy_rules_reject_exploits_and_enforce_atomic_loot_delivery() {
    let (_tmp, state, app, ws_base, handle, dm_tok, p1_tok, p1_id) =
        setup_room_with_dm_and_two_players("s1e_economy").await;

    // Crear segunda sala para comprobar aislamiento en GrantLoot
    let (st_b, camp_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala Externa",
            "room_id": "mesa-ext",
            "gm_secret": "ClaveDMExterna2026!",
            "host_name": "DMExt"
        })),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let dm_ext_tok = camp_b["session_token"].as_str().unwrap().to_string();

    let mut dm_ws = connect_and_auth(&ws_base, "mesa-val", &dm_tok).await;
    let mut p1_ws = connect_and_auth(&ws_base, "mesa-val", &p1_tok).await;
    let mut dm_ext_ws = connect_and_auth(&ws_base, "mesa-ext", &dm_ext_tok).await;

    // Token externo en mesa-ext
    dm_ext_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Externo",
                "color": "#ef4444",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
                "hp": 10,
                "max_hp": 10,
                "ac": 12
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let ext_added = recv_json_of_type(&mut dm_ext_ws, "token_added").await;
    let ext_tok_id = ext_added["token"]["id"].as_str().unwrap().to_string();

    // Dos tokens en mesa-val: Aragorn (p1) y Legolas (DM/aliado)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Aragorn",
                "color": "#38bdf8",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 20,
                "max_hp": 20,
                "ac": 15,
                "owner": p1_id
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let a_added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let aragorn_id = a_added["token"]["id"].as_str().unwrap().to_string();

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Legolas",
                "color": "#22c55e",
                "size": 1,
                "layer": "tokens",
                "x": 150.0,
                "y": 100.0,
                "hp": 18,
                "max_hp": 18,
                "ac": 16
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let l_added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let legolas_id = l_added["token"]["id"].as_str().unwrap().to_string();

    // 1. GrantLoot con monedas negativas o cantidad 0 o destinatario duplicado o inexistente o de otra sala -> RECHAZADO
    for (bad_msg, expected_code) in [
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id], "gp": -10, "sp": 0, "cp": 0 }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id], "gp": 0, "sp": -5, "cp": 0 }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id], "gp": 0, "sp": 0, "cp": -1 }),
            "invalid_input",
        ),
        (
            json!({
                "type": "grant_loot",
                "token_ids": [aragorn_id],
                "gp": 0,
                "sp": 0,
                "cp": 0,
                "items": [{ "name": "Poción", "quantity": 0, "weight": 0.5 }]
            }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id, aragorn_id], "gp": 20, "sp": 0, "cp": 0 }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id, "no-existe"], "gp": 100, "sp": 0, "cp": 0 }),
            "not_found",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [aragorn_id, ext_tok_id], "gp": 100, "sp": 0, "cp": 0 }),
            "not_found",
        ),
    ] {
        dm_ws.send(Message::Text(bad_msg.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], expected_code);
    }
    assert_no_broadcast_of_type(&mut p1_ws, &["token_updated", "chat"]).await;
    assert_eq!(
        find_persisted_token(&state.db, "mesa-val", &aragorn_id)
            .sheet
            .currency
            .gp,
        0
    );
    assert_eq!(
        find_persisted_token(&state.db, "mesa-ext", &ext_tok_id)
            .sheet
            .currency
            .gp,
        0
    );

    // 2. GrantLoot válido a varios destinatarios: monedas divididas + ítem asignado al destinatario principal sin duplicar
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [aragorn_id, legolas_id],
                "gp": 100,
                "sp": 10,
                "cp": 0,
                "split_coins": true,
                "items": [{ "name": "Llave Antigua", "quantity": 1, "weight": 0.2 }],
                "source_name": "Cofre del Rey"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;

    let aragorn_after_loot = find_persisted_token(&state.db, "mesa-val", &aragorn_id);
    let legolas_after_loot = find_persisted_token(&state.db, "mesa-val", &legolas_id);
    assert_eq!(aragorn_after_loot.sheet.currency.gp, 50);
    assert_eq!(aragorn_after_loot.sheet.currency.sp, 5);
    assert_eq!(legolas_after_loot.sheet.currency.gp, 50);
    assert_eq!(legolas_after_loot.sheet.currency.sp, 5);
    assert_eq!(aragorn_after_loot.sheet.inventory.len(), 1);
    assert_eq!(aragorn_after_loot.sheet.inventory[0].name, "Llave Antigua");
    assert!(legolas_after_loot.sheet.inventory.is_empty());

    // 3. BuyShopItem con precio negativo -> RECHAZADO (no suma oro)
    p1_ws
        .send(Message::Text(
            json!({
                "type": "buy_shop_item",
                "token_id": aragorn_id,
                "name": "Objeto Hack",
                "price_gp": -500,
                "weight": 1.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_neg_price = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_neg_price["code"], "invalid_input");

    // 4. BuyShopItem con precio manipulado de catálogo -> RECHAZADO
    p1_ws
        .send(Message::Text(
            json!({
                "type": "buy_shop_item",
                "token_id": aragorn_id,
                "name": "Cota de Mallas",
                "price_gp": 1,
                "weight": 55.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_tamper = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_tamper["code"], "invalid_input");

    // 5. BuyShopItem sin saldo suficiente ("Cota de Mallas" cuesta 75 PO, Aragorn tiene 50 PO) -> RECHAZADO
    p1_ws
        .send(Message::Text(
            json!({
                "type": "buy_shop_item",
                "token_id": aragorn_id,
                "name": "Cota de Mallas",
                "price_gp": 75,
                "weight": 55.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let chat_no_gold = recv_json_of_type(&mut p1_ws, "chat").await;
    assert!(chat_no_gold["text"].as_str().unwrap().contains("no tiene suficiente oro"));
    assert_no_broadcast_of_type(&mut dm_ws, &["token_updated"]).await;
    assert_eq!(
        find_persisted_token(&state.db, "mesa-val", &aragorn_id)
            .sheet
            .currency
            .gp,
        50
    );

    // 6. BuyShopItem válido ("Espada Larga", 15 PO) -> descuento exacto y suma al inventario
    p1_ws
        .send(Message::Text(
            json!({
                "type": "buy_shop_item",
                "token_id": aragorn_id,
                "name": "Espada Larga",
                "price_gp": 15,
                "weight": 0.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let buy_ok = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(buy_ok["token"]["sheet"]["currency"]["gp"], 35);
    let bought_tok = find_persisted_token(&state.db, "mesa-val", &aragorn_id);
    assert_eq!(bought_tok.sheet.currency.gp, 35);
    assert!(bought_tok
        .sheet
        .inventory
        .iter()
        .any(|i| i.name == "Espada Larga" && i.quantity == 1 && (i.weight - 3.0).abs() < 1e-6));

    handle.abort();
}
