use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::AUTHORIZATION},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tower::ServiceExt;
use uuid::Uuid;
use vtt_server::{
    build_router,
    db::Db,
    dice::DiceRng,
    protocol::{CharacterSheet, SheetAction, Token},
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

struct SequenceRng {
    values: Vec<i32>,
    idx: AtomicUsize,
}

impl SequenceRng {
    fn new(values: Vec<i32>) -> Self {
        Self {
            values,
            idx: AtomicUsize::new(0),
        }
    }

    fn calls(&self) -> usize {
        self.idx.load(Ordering::SeqCst)
    }
}

impl DiceRng for SequenceRng {
    fn roll_inclusive(&self, low: i32, high: i32) -> i32 {
        let pos = self.idx.fetch_add(1, Ordering::SeqCst);
        let val = self.values[pos % self.values.len()];
        assert!(
            (low..=high).contains(&val),
            "SequenceRng value {} outside {}..={}",
            val,
            low,
            high
        );
        val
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
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(180);
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {
        if let Message::Text(txt) = msg {
            panic!("{} no debía recibir mensajes, pero recibió: {}", label, txt);
        }
    }
}

fn load_token_from_sqlite(db_path: &str, token_id: &str) -> Option<(String, Value)> {
    let conn = Connection::open(db_path).unwrap();
    conn.query_row(
        "SELECT scene_id, data_json FROM tokens WHERE id = ?1",
        [token_id],
        |r| {
            let scene_id: String = r.get(0)?;
            let raw: String = r.get(1)?;
            let parsed: Value = serde_json::from_str(&raw).unwrap();
            Ok((scene_id, parsed))
        },
    )
    .ok()
}

type WsConn =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn setup_room_with_users(
    db_prefix: &str,
    room_id: &str,
    rng_opt: Option<Arc<dyn DiceRng>>,
) -> (
    TempDbFile,
    AppState,
    axum::Router,
    String,
    tokio::task::JoinHandle<()>,
    String,
    String,
    String,
    String,
    String,
    WsConn,
    WsConn,
    WsConn,
) {
    let tmp = TempDbFile::new(db_prefix);
    let db = Db::open(tmp.path_str()).unwrap();
    let state = match rng_opt {
        Some(rng) => AppState::with_rng(db, rng),
        None => AppState::new(db),
    };
    let app = build_router(state.clone());

    let (st_c, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa S1-F",
            "room_id": room_id,
            "gm_secret": "ClaveAuthoritativeRng2026!",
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
    let a_player_id = join_a["player_id"].as_str().unwrap().to_string();

    let (_, join_b) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "invite_code": code, "user_name": "JugadorB" })),
    )
    .await;
    let b_tok = join_b["session_token"].as_str().unwrap().to_string();
    let b_player_id = join_b["player_id"].as_str().unwrap().to_string();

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
        a_player_id,
        b_player_id,
        dm_ws,
        a_ws,
        b_ws,
    )
}

async fn add_token_and_collect(
    dm_ws: &mut WsConn,
    a_ws: &mut WsConn,
    b_ws: &mut WsConn,
    label: &str,
    owner: Option<&str>,
    dex: i32,
    actions: Vec<SheetAction>,
) -> String {
    let mut sheet = CharacterSheet::default();
    sheet.dex = dex;
    sheet.actions = actions;
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": label,
                "color": "#38bdf8",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 20,
                "max_hp": 20,
                "ac": 14,
                "owner": owner,
                "sheet": sheet,
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let added = recv_json_of_type(dm_ws, "token_added").await;
    let _ = recv_json_of_type(a_ws, "token_added").await;
    let _ = recv_json_of_type(b_ws, "token_added").await;
    added["token"]["id"].as_str().unwrap().to_string()
}

fn make_recharge_action(
    id: &str,
    name: &str,
    recharge: Option<&str>,
    recharged: bool,
) -> SheetAction {
    SheetAction {
        id: id.to_string(),
        name: name.to_string(),
        attack_bonus: 5,
        damage_formula: "2d6".to_string(),
        multiattack_reps: 0,
        recharge: recharge.map(|s| s.to_string()),
        recharged,
        folder: String::new(),
    }
}

#[tokio::test]
async fn initiative_uses_server_dex_persists_broadcasts_without_duplicates_and_respects_bounds() {
    let rng = Arc::new(SequenceRng::new(vec![1, 20]));
    let (
        tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_init_auth", "mesa-s1f-init", Some(rng.clone())).await;

    let tok_high_dex = add_token_and_collect(
        &mut dm_ws,
        &mut a_ws,
        &mut b_ws,
        "Lira",
        Some(&a_player_id),
        18, // +4 mod
        vec![],
    )
    .await;
    let tok_low_dex = add_token_and_collect(
        &mut dm_ws,
        &mut a_ws,
        &mut b_ws,
        "Grog",
        Some(&a_player_id),
        7, // -2 mod
        vec![],
    )
    .await;

    // 1. Jugador A tira iniciativa con su token DEX 18 (+4), RNG devuelve 1 -> total 5
    a_ws.send(Message::Text(
        json!({ "type": "roll_initiative", "token_id": tok_high_dex })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    for (who, ws) in [("dm", &mut dm_ws), ("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "token_updated").await;
        assert_eq!(upd["token"]["id"], tok_high_dex, "{}", who);
        assert_eq!(upd["token"]["initiative"], 5, "{}", who);

        let chat = recv_json_of_type(ws, "chat").await;
        assert_eq!(chat["sender"], "Lira");
        assert_eq!(chat["text"], "Iniciativa: 5 (1d20+4)");
    }
    assert_no_messages(&mut dm_ws, "dm sin duplicados").await;
    assert_no_messages(&mut a_ws, "a sin duplicados").await;
    assert_no_messages(&mut b_ws, "b sin duplicados").await;

    let (_, db_tok) = load_token_from_sqlite(tmp.path_str(), &tok_high_dex).unwrap();
    assert_eq!(db_tok["initiative"], 5);

    // 2. Jugador A tira con su token DEX 7 (-2), RNG devuelve 20 -> total 18
    a_ws.send(Message::Text(
        json!({ "type": "roll_initiative", "token_id": tok_low_dex })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let upd_a = recv_json_of_type(&mut a_ws, "token_updated").await;
    assert_eq!(upd_a["token"]["initiative"], 18);
    let chat_a = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(chat_a["text"], "Iniciativa: 18 (1d20-2)");
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;
    assert_eq!(rng.calls(), 2);

    let (_, db_low) = load_token_from_sqlite(tmp.path_str(), &tok_low_dex).unwrap();
    assert_eq!(db_low["initiative"], 18);

    server_handle.abort();

    // 3. Prueba con SystemDiceRng real: resultado dentro de [1+mod, 20+mod] y persistido
    let (
        tmp_sys,
        _state_sys,
        _app_sys,
        _ws_sys,
        handle_sys,
        _dm2,
        _a2,
        _b2,
        a2_id,
        _b2_id,
        mut dm2_ws,
        mut a2_ws,
        mut b2_ws,
    ) = setup_room_with_users("s1f_init_sys", "mesa-s1f-sys", None).await;

    let tok_sys = add_token_and_collect(
        &mut dm2_ws,
        &mut a2_ws,
        &mut b2_ws,
        "Vex",
        Some(&a2_id),
        16, // +3 mod -> [4, 23]
        vec![],
    )
    .await;

    a2_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": tok_sys })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let upd_sys = recv_json_of_type(&mut a2_ws, "token_updated").await;
    let init_val = upd_sys["token"]["initiative"].as_i64().unwrap();
    assert!(
        (4..=23).contains(&init_val),
        "iniciativa fuera de rango [4..=23]: {}",
        init_val
    );
    let (_, db_sys) = load_token_from_sqlite(tmp_sys.path_str(), &tok_sys).unwrap();
    assert_eq!(db_sys["initiative"].as_i64().unwrap(), init_val);

    handle_sys.abort();
}

#[tokio::test]
async fn initiative_rejects_unauthorized_cross_room_and_client_forged_fields() {
    let rng = Arc::new(SequenceRng::new(vec![19]));
    let (
        tmp,
        state,
        app,
        ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_init_sec", "mesa-s1f-sec-a", Some(rng.clone())).await;

    let tok_a = add_token_and_collect(
        &mut dm_ws,
        &mut a_ws,
        &mut b_ws,
        "Lyra",
        Some(&a_player_id),
        14,
        vec![],
    )
    .await;

    // 1. Jugador B no puede tirar iniciativa sobre el token de Jugador A
    b_ws.send(Message::Text(
        json!({ "type": "roll_initiative", "token_id": tok_a })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let err_b = recv_json_of_type(&mut b_ws, "auth_error").await;
    assert_eq!(err_b["code"], "forbidden");
    assert_eq!(rng.calls(), 0);
    assert_no_messages(&mut dm_ws, "dm tras forbidden").await;
    assert_no_messages(&mut a_ws, "a tras forbidden").await;

    // 2. Payload manipulado con resultado/modificador/seed arbitrarios es rechazado
    for forged in [
        json!({ "type": "roll_initiative", "token_id": tok_a, "dex_mod": 99 }),
        json!({ "type": "roll_initiative", "token_id": tok_a, "roll": 20, "initiative": 50 }),
        json!({ "type": "roll_initiative", "token_id": tok_a, "formula": "1d20+99", "seed": 1 }),
    ] {
        a_ws.send(Message::Text(forged.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut a_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_payload");
    }
    assert_eq!(rng.calls(), 0);
    let (_, db_a) = load_token_from_sqlite(tmp.path_str(), &tok_a).unwrap();
    assert!(db_a["initiative"].is_null());

    // 3. Aislamiento entre salas: crear Sala B y token en Sala B
    let (st_b, camp_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala B",
            "room_id": "mesa-s1f-sec-b",
            "gm_secret": "ClaveSalaBSecret2026!",
            "host_name": "DM_B"
        })),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let dm_b_tok = camp_b["session_token"].as_str().unwrap().to_string();
    let (mut dm_b_ws, _) = connect_async(format!("{}/mesa-s1f-sec-b", ws_base))
        .await
        .unwrap();
    dm_b_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_b_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_b_ws, "handouts_updated").await;
    drain_until_quiet(&mut dm_b_ws).await;

    dm_b_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "GuardiaB",
                "color": "#ef4444",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let tok_b_msg = recv_json_of_type(&mut dm_b_ws, "token_added").await;
    let tok_b_id = tok_b_msg["token"]["id"].as_str().unwrap().to_string();

    // DM de Sala A intenta tirar iniciativa sobre token de Sala B -> not_found, Sala B intacta
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": tok_b_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_cross = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(err_cross["code"], "not_found");
    assert_eq!(rng.calls(), 0);
    assert_no_messages(&mut dm_b_ws, "dm_b tras cross-room").await;

    let (_, db_b) = load_token_from_sqlite(tmp.path_str(), &tok_b_id).unwrap();
    assert!(db_b["initiative"].is_null());

    // Verificar en memoria que Sala B no fue alterada
    let room_b = state.get_existing_room("mesa-s1f-sec-b").await.unwrap();
    assert!(
        room_b
            .tokens
            .read()
            .await
            .get(&tok_b_id)
            .unwrap()
            .initiative
            .is_none()
    );

    server_handle.abort();
}

#[tokio::test]
async fn patrol_initiative_uses_single_roll_isolates_scenes_and_is_atomic_on_error() {
    let rng = Arc::new(SequenceRng::new(vec![14, 2]));
    let (
        tmp,
        state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_patrol", "mesa-s1f-patrol", Some(rng.clone())).await;

    // Desplegar patrulla de 2 goblins en escena 1 (srd-goblin tiene dex=14 -> +2)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "spawn_encounter",
                "entries": [{ "monster_id": "srd-goblin", "count": 2 }],
                "roll_hp": false,
                "patrol_initiative": true,
                "layer": "rivals",
                "origin_x": 100.0,
                "origin_y": 100.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let spawned = recv_json_of_type(&mut dm_ws, "tokens_added").await;
    let _ = recv_json_of_type(&mut a_ws, "tokens_added").await;
    let _ = recv_json_of_type(&mut b_ws, "tokens_added").await;
    let g1_id = spawned["tokens"][0]["id"].as_str().unwrap().to_string();
    let g2_id = spawned["tokens"][1]["id"].as_str().unwrap().to_string();
    let g1_init_scene1 = spawned["tokens"][0]["initiative"].as_i64().unwrap();
    let g2_init_scene1 = spawned["tokens"][1]["initiative"].as_i64().unwrap();
    assert_eq!(g1_init_scene1, g2_init_scene1);
    let calls_before_patrol = rng.calls();

    // Clonar escena a Escena 2 (copia ambos goblins con el mismo patrol_id a otra escena)
    dm_ws
        .send(Message::Text(
            json!({ "type": "clone_scene", "name": "Escena 2" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let switched = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    let _ = recv_json_of_type(&mut a_ws, "scene_switched").await;
    let _ = recv_json_of_type(&mut b_ws, "scene_switched").await;
    let cloned_g1 = switched["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["label"] == spawned["tokens"][0]["label"])
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cloned_g2 = switched["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["label"] == spawned["tokens"][1]["label"])
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut a_ws).await;
    drain_until_quiet(&mut b_ws).await;

    // Solicitar iniciativa para cloned_g1 en Escena 2 -> RNG devuelve 14 (+2 dex = 16) con UNA sola tirada
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": cloned_g1 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let upd_dm = recv_json_of_type(&mut dm_ws, "tokens_updated").await;
    let upd_tokens = upd_dm["tokens"].as_array().unwrap();
    assert_eq!(upd_tokens.len(), 2);
    for t in upd_tokens {
        assert_eq!(t["initiative"], 16);
    }
    assert_eq!(
        rng.calls() - calls_before_patrol,
        1,
        "patrulla debe consumir exactamente 1 tirada"
    );

    // Verificar persistencia en SQLite de Escena 2 y no afectación de Escena 1
    let (_, db_c1) = load_token_from_sqlite(tmp.path_str(), &cloned_g1).unwrap();
    let (_, db_c2) = load_token_from_sqlite(tmp.path_str(), &cloned_g2).unwrap();
    assert_eq!(db_c1["initiative"], 16);
    assert_eq!(db_c2["initiative"], 16);

    let (_, db_orig1) = load_token_from_sqlite(tmp.path_str(), &g1_id).unwrap();
    let (_, db_orig2) = load_token_from_sqlite(tmp.path_str(), &g2_id).unwrap();
    assert_eq!(db_orig1["initiative"].as_i64().unwrap(), g1_init_scene1);
    assert_eq!(db_orig2["initiative"].as_i64().unwrap(), g2_init_scene1);

    // Atomicidad ante error: patrulla mixta donde miembro 1 pertenece a JugadorA y miembro 2 al DM
    let room = state.get_existing_room("mesa-s1f-patrol").await.unwrap();
    let scene2_id = room.active_scene_id.read().await.clone();
    let mix_a_id = Uuid::new_v4().to_string();
    let mix_dm_id = Uuid::new_v4().to_string();
    let make_member = |id: &str, owner: Option<&str>| Token {
        id: id.to_string(),
        label: format!("Mixto-{}", id),
        x: 200.0,
        y: 200.0,
        color: "#22c55e".to_string(),
        size: 1,
        layer: "tokens".to_string(),
        hp: 10,
        max_hp: 10,
        ac: 12,
        initiative: Some(7),
        avatar: None,
        aura_radius: 0,
        aura_color: "#38bdf8".to_string(),
        vision_range: 250.0,
        conditions: vec![],
        patrol_id: Some("patrol-mixta".to_string()),
        owner: owner.map(|s| s.to_string()),
        temp_hp: 0,
        rotation: 0.0,
        vision_angle: 360.0,
        timed_effects: vec![],
        team: "players".to_string(),
        hide_name: false,
        light_radius: 0.0,
        light_color: "#f59e0b".to_string(),
        display_2d: "circle".to_string(),
        display_3d: "standee".to_string(),
        model_id: None,
        last_trail: vec![],
        sheet: CharacterSheet::default(),
    };
    let m1 = make_member(&mix_a_id, Some(&a_player_id));
    let m2 = make_member(&mix_dm_id, None);
    assert!(state.db.save_tokens_in_scene(
        "mesa-s1f-patrol",
        &scene2_id,
        &[m1.clone(), m2.clone()]
    ));
    {
        let mut tokens = room.tokens.write().await;
        tokens.insert(mix_a_id.clone(), m1);
        tokens.insert(mix_dm_id.clone(), m2);
    }

    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut a_ws).await;
    let calls_before_err = rng.calls();

    // Jugador A intenta tirar iniciativa en mix_a_id, pero no controla mix_dm_id -> fallo atómico
    a_ws.send(Message::Text(
        json!({ "type": "roll_initiative", "token_id": mix_a_id })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let err = recv_json_of_type(&mut a_ws, "auth_error").await;
    assert_eq!(err["code"], "forbidden");
    assert_eq!(
        rng.calls(),
        calls_before_err,
        "no debe consumir RNG si falla autorización"
    );
    assert_no_messages(&mut dm_ws, "dm tras fallo atómico de patrulla").await;

    {
        let tokens = room.tokens.read().await;
        assert_eq!(tokens.get(&mix_a_id).unwrap().initiative, Some(7));
        assert_eq!(tokens.get(&mix_dm_id).unwrap().initiative, Some(7));
    }
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &mix_a_id).unwrap().1["initiative"],
        7
    );
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &mix_dm_id)
            .unwrap()
            .1["initiative"],
        7
    );

    server_handle.abort();
}

#[tokio::test]
async fn recharge_rules_thresholds_persistence_and_error_cases() {
    // Secuencia para límites:
    // 4-6: 3 (falla), 4 (éxito)
    // 5-6: 4 (falla), 5 (éxito)
    // 6:   5 (falla), 6 (éxito)
    let rng = Arc::new(SequenceRng::new(vec![3, 4, 4, 5, 5, 6]));
    let (
        tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_rech", "mesa-s1f-rech", Some(rng.clone())).await;

    let tok_id = add_token_and_collect(
        &mut dm_ws,
        &mut a_ws,
        &mut b_ws,
        "Drako",
        Some(&a_player_id),
        12,
        vec![
            make_recharge_action("act-46", "Aliento 4-6", Some("4-6"), false),
            make_recharge_action("act-56", "Aliento 5-6", Some("5-6"), false),
            make_recharge_action("act-6", "Aliento 6", Some("6"), false),
            make_recharge_action("act-ready", "Ya Lista", Some("5-6"), true),
            make_recharge_action("act-none", "Espada", None, true),
            make_recharge_action("act-short", "Tomar Aliento", Some("Descanso Corto"), false),
        ],
    )
    .await;

    // 1. Regla 4-6: 3 falla, 4 recarga
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let chat_miss_46 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_miss_46["text"],
        "🎲 Recarga Aliento 4-6: sacó 3 en 1d6 — sigue agotada."
    );
    assert_no_messages(&mut a_ws, "no token_updated cuando falla recarga").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;
    let (_, db_miss) = load_token_from_sqlite(tmp.path_str(), &tok_id).unwrap();
    assert_eq!(db_miss["sheet"]["actions"][0]["recharged"], false);

    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let upd_46 = recv_json_of_type(&mut a_ws, "token_updated").await;
    assert_eq!(upd_46["token"]["sheet"]["actions"][0]["recharged"], true);
    let chat_hit_46 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_hit_46["text"],
        "🎲 Recarga Aliento 4-6: sacó 4 en 1d6 — ¡Habilidad recargada!"
    );
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;
    let (_, db_hit_46) = load_token_from_sqlite(tmp.path_str(), &tok_id).unwrap();
    assert_eq!(db_hit_46["sheet"]["actions"][0]["recharged"], true);

    // 2. Regla 5-6: 4 falla, 5 recarga
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-56" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let chat_miss_56 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_miss_56["text"],
        "🎲 Recarga Aliento 5-6: sacó 4 en 1d6 — sigue agotada."
    );
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;

    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-56" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let upd_56 = recv_json_of_type(&mut a_ws, "token_updated").await;
    assert_eq!(upd_56["token"]["sheet"]["actions"][1]["recharged"], true);
    let chat_hit_56 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_hit_56["text"],
        "🎲 Recarga Aliento 5-6: sacó 5 en 1d6 — ¡Habilidad recargada!"
    );
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;

    // 3. Regla 6: 5 falla, 6 recarga
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-6" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let chat_miss_6 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_miss_6["text"],
        "🎲 Recarga Aliento 6: sacó 5 en 1d6 — sigue agotada."
    );
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;

    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-6" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let upd_6 = recv_json_of_type(&mut a_ws, "token_updated").await;
    assert_eq!(upd_6["token"]["sheet"]["actions"][2]["recharged"], true);
    let chat_hit_6 = recv_json_of_type(&mut a_ws, "chat").await;
    assert_eq!(
        chat_hit_6["text"],
        "🎲 Recarga Aliento 6: sacó 6 en 1d6 — ¡Habilidad recargada!"
    );
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut b_ws).await;
    assert_eq!(rng.calls(), 6);

    // 4. Casos de error que NO deben consumir RNG ni mutar estado
    // Ya recargada
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-ready" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv_json_of_type(&mut a_ws, "auth_error").await["code"],
        "already_recharged"
    );

    // Sin regla de recarga
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-none" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv_json_of_type(&mut a_ws, "auth_error").await["code"],
        "invalid_input"
    );

    // Regla no-1d6 ("Descanso Corto")
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-short" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv_json_of_type(&mut a_ws, "auth_error").await["code"],
        "invalid_input"
    );

    // action_id inexistente
    a_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "no-existe" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv_json_of_type(&mut a_ws, "auth_error").await["code"],
        "not_found"
    );

    // Jugador B no autorizado
    b_ws.send(Message::Text(
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv_json_of_type(&mut b_ws, "auth_error").await["code"],
        "forbidden"
    );

    // Payload manipulado por cliente
    for forged in [
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46", "d6": 6 }),
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46", "recharged": true }),
        json!({ "type": "roll_recharge", "token_id": tok_id, "action_id": "act-46", "threshold": 1 }),
    ] {
        a_ws.send(Message::Text(forged.to_string().into()))
            .await
            .unwrap();
        assert_eq!(
            recv_json_of_type(&mut a_ws, "auth_error").await["code"],
            "invalid_payload"
        );
    }

    assert_eq!(rng.calls(), 6, "ningún error debe consumir RNG");
    server_handle.abort();

    // 5. Prueba con SystemDiceRng real: el valor d6 comunicado está siempre en 1..=6
    let (
        _tmp_sys,
        _st_sys,
        _ap_sys,
        _wb_sys,
        handle_sys,
        _dm_t,
        _a_t,
        _b_t,
        a_pid,
        _b_pid,
        mut dm2_ws,
        mut a2_ws,
        mut b2_ws,
    ) = setup_room_with_users("s1f_rech_sys", "mesa-s1f-rech-sys", None).await;

    let tok_sys = add_token_and_collect(
        &mut dm2_ws,
        &mut a2_ws,
        &mut b2_ws,
        "DrakoSys",
        Some(&a_pid),
        10,
        vec![make_recharge_action("act-s", "Aliento", Some("5-6"), false)],
    )
    .await;

    a2_ws
        .send(Message::Text(
            json!({ "type": "roll_recharge", "token_id": tok_sys, "action_id": "act-s" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let chat_sys = recv_json_of_type(&mut a2_ws, "chat").await;
    let txt = chat_sys["text"].as_str().unwrap();
    let marker = "sacó ";
    let start = txt.find(marker).unwrap() + marker.len();
    let end = txt[start..].find(" en 1d6").unwrap() + start;
    let d6_val: i32 = txt[start..end].parse().unwrap();
    assert!((1..=6).contains(&d6_val), "d6 fuera de 1..=6: {}", d6_val);

    handle_sys.abort();
}

#[tokio::test]
async fn concurrent_recharge_requests_allow_only_single_roll_and_single_update() {
    let rng = Arc::new(SequenceRng::new(vec![6, 6]));
    let (
        tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_conc", "mesa-s1f-conc", Some(rng.clone())).await;

    let tok_id = add_token_and_collect(
        &mut dm_ws,
        &mut a_ws,
        &mut b_ws,
        "Hidra",
        Some(&a_player_id),
        10,
        vec![make_recharge_action(
            "act-conc",
            "Aliento",
            Some("5-6"),
            false,
        )],
    )
    .await;

    let payload = json!({
        "type": "roll_recharge",
        "token_id": tok_id,
        "action_id": "act-conc"
    })
    .to_string();

    // Dos clientes autorizados (DM y Jugador A) envían simultáneamente la recarga
    let (res_dm, res_a) = tokio::join!(
        dm_ws.send(Message::Text(payload.clone().into())),
        a_ws.send(Message::Text(payload.into())),
    );
    res_dm.unwrap();
    res_a.unwrap();

    // Exactamente un auth_error("already_recharged"), exactamente un token_updated y exactamente un chat en cada cliente
    let mut dm_msgs = Vec::new();
    let mut a_msgs = Vec::new();
    let mut b_msgs = Vec::new();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(350);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            m = dm_ws.next() => if let Some(Ok(Message::Text(t))) = m {
                dm_msgs.push(serde_json::from_str::<Value>(&t).unwrap());
            },
            m = a_ws.next() => if let Some(Ok(Message::Text(t))) = m {
                a_msgs.push(serde_json::from_str::<Value>(&t).unwrap());
            },
            m = b_ws.next() => if let Some(Ok(Message::Text(t))) = m {
                b_msgs.push(serde_json::from_str::<Value>(&t).unwrap());
            },
        }
    }

    let dm_errors = dm_msgs.iter().filter(|m| m["type"] == "auth_error").count();
    let a_errors = a_msgs.iter().filter(|m| m["type"] == "auth_error").count();
    assert_eq!(
        dm_errors + a_errors,
        1,
        "exactamente una solicitud concurrente debe fallar"
    );
    let err_code = dm_msgs
        .iter()
        .chain(a_msgs.iter())
        .find(|m| m["type"] == "auth_error")
        .unwrap()["code"]
        .as_str()
        .unwrap();
    assert_eq!(err_code, "already_recharged");

    assert_eq!(
        b_msgs
            .iter()
            .filter(|m| m["type"] == "token_updated")
            .count(),
        1,
        "debe emitirse exactamente un token_updated"
    );
    assert_eq!(
        b_msgs.iter().filter(|m| m["type"] == "chat").count(),
        1,
        "debe emitirse exactamente un chat de recarga"
    );
    assert_eq!(rng.calls(), 1, "solo debe ejecutarse una tirada RNG");

    let (_, db_tok) = load_token_from_sqlite(tmp.path_str(), &tok_id).unwrap();
    assert_eq!(db_tok["sheet"]["actions"][0]["recharged"], true);

    server_handle.abort();
}

#[tokio::test]
async fn security_regressions_preserve_gmroll_whisper_and_normal_dice() {
    let (
        _tmp,
        _state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        _a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_reg", "mesa-s1f-reg", None).await;

    // 1. Tirada secreta S1-D (/gmroll): llega a emisor (A) y DM, nunca a B
    a_ws.send(Message::Text(
        json!({ "type": "roll_dice", "sender": "FalsoDM", "formula": "1d20+2", "secret": true })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let sec_a = recv_json_of_type(&mut a_ws, "dice_rolled").await;
    let sec_dm = recv_json_of_type(&mut dm_ws, "dice_rolled").await;
    assert_eq!(sec_a["sender"], "JugadorA");
    assert_eq!(sec_dm["sender"], "JugadorA");
    assert_eq!(sec_a["result"]["secret"], true);
    assert_no_messages(&mut b_ws, "B no debe recibir tirada secreta").await;

    // 2. Susurro S1-E (/w): llega solo a emisor (A) y destinatario (B), no a DM
    a_ws.send(Message::Text(
        json!({ "type": "chat", "sender": "Impostor", "text": "/w JugadorB secreto" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let w_a = recv_json_of_type(&mut a_ws, "chat").await;
    let w_b = recv_json_of_type(&mut b_ws, "chat").await;
    assert_eq!(w_a["sender"], "JugadorA (susurro a JugadorB)");
    assert_eq!(w_b["sender"], "JugadorA (susurro a JugadorB)");
    assert_eq!(w_a["text"], "secreto");
    assert_eq!(w_b["text"], "secreto");
    assert_no_messages(&mut dm_ws, "DM no debe recibir susurro privado").await;

    // 3. Tirada normal roll_dice: llega a todos con sender derivado de sesión
    a_ws.send(Message::Text(
        json!({ "type": "roll_dice", "sender": "OtroNombre", "formula": "2d6+3", "secret": false })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    for ws in [&mut dm_ws, &mut a_ws, &mut b_ws] {
        let r = recv_json_of_type(ws, "dice_rolled").await;
        assert_eq!(r["sender"], "JugadorA");
        assert_eq!(r["result"]["secret"], false);
        let total = r["result"]["total"].as_i64().unwrap();
        assert!((5..=15).contains(&total));
    }

    server_handle.abort();
}

fn build_test_token(
    id: &str,
    label: &str,
    team: &str,
    layer: &str,
    hide_name: bool,
    patrol_id: Option<&str>,
    owner: Option<&str>,
    dex: i32,
) -> Token {
    let mut sheet = CharacterSheet::default();
    sheet.dex = dex;
    Token {
        id: id.to_string(),
        label: label.to_string(),
        x: 160.0,
        y: 160.0,
        color: "#ef4444".to_string(),
        size: 1,
        layer: layer.to_string(),
        hp: 15,
        max_hp: 15,
        ac: 13,
        initiative: None,
        avatar: None,
        aura_radius: 0,
        aura_color: "#38bdf8".to_string(),
        vision_range: 250.0,
        conditions: vec![],
        patrol_id: patrol_id.map(|s| s.to_string()),
        owner: owner.map(|s| s.to_string()),
        temp_hp: 0,
        rotation: 0.0,
        vision_angle: 360.0,
        timed_effects: vec![],
        team: team.to_string(),
        hide_name,
        light_radius: 0.0,
        light_color: "#f59e0b".to_string(),
        display_2d: "circle".to_string(),
        display_3d: "standee".to_string(),
        model_id: None,
        last_trail: vec![],
        sheet,
    }
}

#[tokio::test]
async fn individual_initiative_protects_rivals_and_hide_name_privacy() {
    let rng = Arc::new(SequenceRng::new(vec![15, 11]));
    let (
        tmp,
        state,
        _app,
        ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        b_tok,
        a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_priv_ind", "mesa-s1f-priv-ind", Some(rng.clone())).await;

    let room = state.get_existing_room("mesa-s1f-priv-ind").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    let rival_id = Uuid::new_v4().to_string();
    let hidden_name_id = Uuid::new_v4().to_string();
    let rival_tok = build_test_token(
        &rival_id,
        "Asesino Secreto",
        "rivals",
        "tokens",
        false,
        None,
        None,
        14, // +2
    );
    let hidden_name_tok = build_test_token(
        &hidden_name_id,
        "Espía Encubierto",
        "players",
        "tokens",
        true,
        None,
        Some(&a_player_id),
        12, // +1
    );
    assert!(state.db.save_tokens_in_scene(
        "mesa-s1f-priv-ind",
        &scene_id,
        &[rival_tok.clone(), hidden_name_tok.clone()],
    ));
    {
        let mut tokens = room.tokens.write().await;
        tokens.insert(rival_id.clone(), rival_tok);
        tokens.insert(hidden_name_id.clone(), hidden_name_tok);
    }

    // 1. Token rival en capa visible: DM recibe iniciativa real y chat; jugadores reciben token_updated SIN iniciativa y sin chat
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": rival_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let dm_upd = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(dm_upd["token"]["id"], rival_id);
    assert_eq!(dm_upd["token"]["initiative"], 17);
    let dm_chat = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(dm_chat["sender"], "Asesino Secreto");
    assert_eq!(dm_chat["text"], "Iniciativa: 17 (1d20+2)");

    for (who, ws) in [("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "token_updated").await;
        assert_eq!(upd["token"]["id"], rival_id, "{}", who);
        assert!(
            upd["token"]["initiative"].is_null(),
            "{}: token_updated de rival no debe exponer iniciativa: {}",
            who,
            upd
        );
        assert!(upd["token"]["patrol_id"].is_null(), "{}", who);
        assert_no_messages(ws, "jugadores no deben recibir chat de iniciativa rival").await;
    }

    // SQLite conserva el valor real persistido en el servidor
    let (_, db_rival) = load_token_from_sqlite(tmp.path_str(), &rival_id).unwrap();
    assert_eq!(db_rival["initiative"], 17);

    // 2. Token no rival con hide_name: DM ve nombre real; jugadores reciben únicamente remitente genérico y conservan iniciativa pública
    a_ws.send(Message::Text(
        json!({ "type": "roll_initiative", "token_id": hidden_name_id })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let dm_hide_upd = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(dm_hide_upd["token"]["initiative"], 12);
    let dm_hide_chat = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(dm_hide_chat["sender"], "Espía Encubierto");
    assert_eq!(dm_hide_chat["text"], "Iniciativa: 12 (1d20+1)");

    for (who, ws) in [("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "token_updated").await;
        assert_eq!(upd["token"]["id"], hidden_name_id, "{}", who);
        assert_eq!(upd["token"]["initiative"], 12, "{}", who);
        if who == "b" {
            assert_eq!(upd["token"]["label"], "Criatura desconocida");
        }
        let chat = recv_json_of_type(ws, "chat").await;
        assert_eq!(chat["sender"], "Criatura desconocida", "{}", who);
        assert_eq!(chat["text"], "Iniciativa: 12 (1d20+1)", "{}", who);
        assert_no_messages(ws, "sin chat duplicado para hide_name").await;
    }

    // 3. Reconexión (Welcome): el jugador B sigue viendo null la iniciativa rival y conserva la iniciativa pública
    drop(b_ws);
    let (mut b_reconn, _) = connect_async(format!("{}/mesa-s1f-priv-ind", ws_base))
        .await
        .unwrap();
    b_reconn
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": b_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let welcome = recv_json_of_type(&mut b_reconn, "welcome").await;
    let w_tokens = welcome["tokens"].as_array().unwrap();
    let w_rival = w_tokens.iter().find(|t| t["id"] == rival_id).unwrap();
    assert!(w_rival["initiative"].is_null());
    let w_hidden = w_tokens.iter().find(|t| t["id"] == hidden_name_id).unwrap();
    assert_eq!(w_hidden["initiative"], 12);

    server_handle.abort();
}

#[tokio::test]
async fn patrol_initiative_respects_privacy_across_mixed_rival_and_public_patrols() {
    let rng = Arc::new(SequenceRng::new(vec![10, 13, 8, 16]));
    let (
        tmp,
        state,
        _app,
        _ws_base,
        server_handle,
        _dm_tok,
        _a_tok,
        _b_tok,
        _a_player_id,
        _b_player_id,
        mut dm_ws,
        mut a_ws,
        mut b_ws,
    ) = setup_room_with_users("s1f_priv_patrol", "mesa-s1f-priv-patrol", Some(rng.clone())).await;

    let room = state
        .get_existing_room("mesa-s1f-priv-patrol")
        .await
        .unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    // A) Patrulla mixta: iniciador visible no rival + miembro rival
    let mix_ally_id = Uuid::new_v4().to_string();
    let mix_rival_id = Uuid::new_v4().to_string();
    let mix_ally = build_test_token(
        &mix_ally_id,
        "Explorador Aliado",
        "players",
        "tokens",
        false,
        Some("patrol-mix-1"),
        None,
        14, // +2
    );
    let mix_rival = build_test_token(
        &mix_rival_id,
        "Infiltrado Oculto",
        "rivals",
        "tokens",
        false,
        Some("patrol-mix-1"),
        None,
        10,
    );

    // B) Patrulla 100% rivals
    let r1_id = Uuid::new_v4().to_string();
    let r2_id = Uuid::new_v4().to_string();
    let r1 = build_test_token(
        &r1_id,
        "Jefe Goblin",
        "rivals",
        "rivals",
        false,
        Some("patrol-rivals-only"),
        None,
        14, // +2
    );
    let r2 = build_test_token(
        &r2_id,
        "Arquero Goblin",
        "rivals",
        "rivals",
        false,
        Some("patrol-rivals-only"),
        None,
        14,
    );

    // C) Patrulla mixta iniciada por un rival + miembro visible no rival
    let mr_init_id = Uuid::new_v4().to_string();
    let mr_ally_id = Uuid::new_v4().to_string();
    let mr_init = build_test_token(
        &mr_init_id,
        "Comandante Drow",
        "rivals",
        "tokens",
        false,
        Some("patrol-mix-rival-init"),
        None,
        16, // +3
    );
    let mr_ally = build_test_token(
        &mr_ally_id,
        "Rehén Escolta",
        "players",
        "tokens",
        false,
        Some("patrol-mix-rival-init"),
        None,
        10,
    );

    // D) Patrulla completamente visible y no rival (sin hide_name)
    let pub1_id = Uuid::new_v4().to_string();
    let pub2_id = Uuid::new_v4().to_string();
    let pub1 = build_test_token(
        &pub1_id,
        "Guardia Uno",
        "players",
        "tokens",
        false,
        Some("patrol-public"),
        None,
        12, // +1
    );
    let pub2 = build_test_token(
        &pub2_id,
        "Guardia Dos",
        "players",
        "tokens",
        false,
        Some("patrol-public"),
        None,
        12,
    );

    let all_toks = vec![
        mix_ally.clone(),
        mix_rival.clone(),
        r1.clone(),
        r2.clone(),
        mr_init.clone(),
        mr_ally.clone(),
        pub1.clone(),
        pub2.clone(),
    ];
    assert!(
        state
            .db
            .save_tokens_in_scene("mesa-s1f-priv-patrol", &scene_id, &all_toks)
    );
    {
        let mut tokens = room.tokens.write().await;
        for t in all_toks {
            tokens.insert(t.id.clone(), t);
        }
    }

    // 1. Patrulla mixta iniciada por token visible no rival:
    //    DM recibe ambos valores reales; jugadores reciben null para el miembro rival y sin nombre/conteo en chat
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": mix_ally_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let dm_upd1 = recv_json_of_type(&mut dm_ws, "tokens_updated").await;
    let dm_toks1 = dm_upd1["tokens"].as_array().unwrap();
    assert_eq!(dm_toks1.len(), 2);
    for t in dm_toks1 {
        assert_eq!(t["initiative"], 12);
    }
    let dm_chat1 = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(dm_chat1["sender"], "Explorador Aliado");
    assert_eq!(
        dm_chat1["text"],
        "Iniciativa de patrulla (2 tokens): 12 (1d20+2)"
    );
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &mix_ally_id)
            .unwrap()
            .1["initiative"],
        12
    );
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &mix_rival_id)
            .unwrap()
            .1["initiative"],
        12
    );

    for (who, ws) in [("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "tokens_updated").await;
        let toks = upd["tokens"].as_array().unwrap();
        let p_ally = toks.iter().find(|t| t["id"] == mix_ally_id).unwrap();
        let p_rival = toks.iter().find(|t| t["id"] == mix_rival_id).unwrap();
        assert_eq!(p_ally["initiative"], 12, "{}", who);
        assert!(
            p_rival["initiative"].is_null(),
            "{}: miembro rival en tokens_updated no debe exponer iniciativa: {}",
            who,
            p_rival
        );
        assert!(p_rival["patrol_id"].is_null(), "{}", who);
        let chat = recv_json_of_type(ws, "chat").await;
        assert_eq!(chat["sender"], "Criatura desconocida", "{}", who);
        assert_eq!(chat["text"], "Iniciativa: 12 (1d20+2)", "{}", who);
        let text_str = chat["text"].as_str().unwrap();
        assert!(!text_str.contains("patrulla"), "{}", who);
        assert!(!text_str.contains("tokens"), "{}", who);
        assert!(!text_str.contains("Infiltrado"), "{}", who);
        assert_no_messages(ws, "sin chat adicional en patrulla mixta").await;
    }

    // 2. Patrulla iniciada por token rivals (todos rivals):
    //    DM recibe valores reales y detalle; jugadores reciben null en todos los rivales y sin chat
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": r1_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let dm_upd2 = recv_json_of_type(&mut dm_ws, "tokens_updated").await;
    let dm_toks2 = dm_upd2["tokens"].as_array().unwrap();
    assert_eq!(dm_toks2.len(), 2);
    for t in dm_toks2 {
        assert_eq!(t["initiative"], 15);
    }
    let dm_chat2 = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(dm_chat2["sender"], "Jefe Goblin");
    assert_eq!(
        dm_chat2["text"],
        "Iniciativa de patrulla (2 tokens): 15 (1d20+2)"
    );
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &r1_id).unwrap().1["initiative"],
        15
    );
    assert_eq!(
        load_token_from_sqlite(tmp.path_str(), &r2_id).unwrap().1["initiative"],
        15
    );

    for (who, ws) in [("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "tokens_updated").await;
        let toks = upd["tokens"].as_array().unwrap();
        assert_eq!(toks.len(), 2, "{}", who);
        for t in toks {
            assert!(
                t["initiative"].is_null(),
                "{}: patrulla 100% rival no debe filtrar iniciativa en tokens_updated: {}",
                who,
                t
            );
            assert!(t["patrol_id"].is_null(), "{}", who);
        }
        assert_no_messages(
            ws,
            "jugadores no deben recibir chat en patrulla 100% rivals",
        )
        .await;
    }

    // 3. Patrulla mixta iniciada por un token rivals + miembro visible no rival:
    //    DM recibe ambos valores; jugadores reciben null en el iniciador rival, valor real en el no rival y chat genérico
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": mr_init_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let dm_upd3 = recv_json_of_type(&mut dm_ws, "tokens_updated").await;
    for t in dm_upd3["tokens"].as_array().unwrap() {
        assert_eq!(t["initiative"], 11);
    }
    let dm_chat3 = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(dm_chat3["sender"], "Comandante Drow");
    assert_eq!(
        dm_chat3["text"],
        "Iniciativa de patrulla (2 tokens): 11 (1d20+3)"
    );

    for (who, ws) in [("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "tokens_updated").await;
        let toks = upd["tokens"].as_array().unwrap();
        let p_rival = toks.iter().find(|t| t["id"] == mr_init_id).unwrap();
        let p_ally = toks.iter().find(|t| t["id"] == mr_ally_id).unwrap();
        assert!(p_rival["initiative"].is_null(), "{}", who);
        assert_eq!(p_ally["initiative"], 11, "{}", who);
        let chat = recv_json_of_type(ws, "chat").await;
        assert_eq!(chat["sender"], "Criatura desconocida", "{}", who);
        assert_eq!(chat["text"], "Iniciativa: 11 (1d20+3)", "{}", who);
        let text_str = chat["text"].as_str().unwrap();
        assert!(!text_str.contains("Comandante"), "{}", who);
        assert!(!text_str.contains("patrulla"), "{}", who);
        assert_no_messages(
            ws,
            "sin chat adicional en patrulla mixta iniciada por rival",
        )
        .await;
    }

    // 4. Patrulla completamente visible y no rival: conserva el comportamiento público completo
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_initiative", "token_id": pub1_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    for (who, ws) in [("dm", &mut dm_ws), ("a", &mut a_ws), ("b", &mut b_ws)] {
        let upd = recv_json_of_type(ws, "tokens_updated").await;
        let toks = upd["tokens"].as_array().unwrap();
        assert_eq!(toks.len(), 2, "{}", who);
        for t in toks {
            assert_eq!(t["initiative"], 17, "{}", who);
        }
        let chat = recv_json_of_type(ws, "chat").await;
        assert_eq!(chat["sender"], "Guardia Uno", "{}", who);
        assert_eq!(
            chat["text"], "Iniciativa de patrulla (2 tokens): 17 (1d20+1)",
            "{}",
            who
        );
        assert_no_messages(ws, "sin duplicados en patrulla pública").await;
    }

    assert_eq!(rng.calls(), 4);
    server_handle.abort();
}
