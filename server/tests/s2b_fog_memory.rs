use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::AUTHORIZATION},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tower::ServiceExt;
use uuid::Uuid;
use vtt_server::{
    build_router,
    db::Db,
    fog_memory::{is_point_in_fog_memory, is_point_in_polygon, polygon_has_self_intersection},
    protocol::{CharacterSheet, DrawPoint, FogMemoryShape, Token, Wall},
    state::AppState,
    validation::{MAX_FOG_MEMORY_POLYGON_VERTICES, validate_fog_memory_shape},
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
    for _ in 0..50 {
        let msg = recv_json(ws_rx).await;
        if msg["type"] == expected_type {
            return msg;
        }
    }
    panic!("no se recibió mensaje '{}'", expected_type);
}

async fn collect_messages_briefly<S>(ws_rx: &mut S, millis: u64) -> Vec<Value>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let mut out = Vec::new();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(millis);
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {
        if let Message::Text(txt) = msg {
            out.push(serde_json::from_str(&txt).unwrap());
        }
    }
    out
}

async fn drain_until_quiet<S>(ws_rx: &mut S)
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let _ = collect_messages_briefly(ws_rx, 150).await;
}

fn make_token(
    id: &str,
    label: &str,
    layer: &str,
    team: &str,
    owner: Option<&str>,
    x: f64,
    y: f64,
    vision_range: f64,
) -> Token {
    Token {
        id: id.to_string(),
        label: label.to_string(),
        x,
        y,
        color: "#3b82f6".to_string(),
        size: 1,
        layer: layer.to_string(),
        hp: 25,
        max_hp: 25,
        ac: 14,
        initiative: Some(12),
        avatar: None,
        aura_radius: 0,
        aura_color: "#38bdf8".to_string(),
        vision_range,
        conditions: Vec::new(),
        patrol_id: None,
        owner: owner.map(str::to_string),
        temp_hp: 0,
        rotation: 0.0,
        vision_angle: 360.0,
        timed_effects: Vec::new(),
        team: team.to_string(),
        hide_name: false,
        light_radius: 0.0,
        light_color: "#f59e0b".to_string(),
        display_2d: "circle".to_string(),
        display_3d: "standee".to_string(),
        model_id: None,
        last_trail: Vec::new(),
        sheet: CharacterSheet::default(),
    }
}

async fn connect_and_auth(
    ws_base: &str,
    room_id: &str,
    session_token: &str,
) -> (
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    Value,
) {
    let url = format!("{}/{}", ws_base, room_id);
    let (mut ws, _) = connect_async(&url).await.expect("conectar WS");
    ws.send(Message::Text(
        json!({
            "type": "authenticate",
            "session_token": session_token
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();
    let _auth_ok = recv_json_of_type(&mut ws, "auth_result").await;
    let welcome = recv_json_of_type(&mut ws, "welcome").await;
    let _ = recv_json_of_type(&mut ws, "handouts_updated").await;
    drain_until_quiet(&mut ws).await;
    (ws, welcome)
}

async fn setup_room_with_two_players(
    db_prefix: &str,
    room_id: &str,
) -> (
    TempDbFile,
    AppState,
    String,
    tokio::task::JoinHandle<()>,
    String,
    String,
    String,
    String,
    String,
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
            "name": format!("Camp {}", room_id),
            "room_id": room_id,
            "gm_secret": "ClaveFogMemoria2026!",
            "host_name": "DMFog"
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
        Some(json!({ "max_uses": 5, "ttl_secs": 3600 })),
    )
    .await;
    let code = inv["invite_code"].as_str().unwrap().to_string();

    let (_, p1_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "invite_code": code, "user_name": "Jugador1" })),
    )
    .await;
    let p1_tok = p1_join["session_token"].as_str().unwrap().to_string();
    let p1_id = p1_join["player_id"].as_str().unwrap().to_string();

    let (_, p2_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "invite_code": code, "user_name": "Jugador2" })),
    )
    .await;
    let p2_tok = p2_join["session_token"].as_str().unwrap().to_string();
    let p2_id = p2_join["player_id"].as_str().unwrap().to_string();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;
    (
        tmp,
        state,
        ws_base,
        server_handle,
        dm_tok,
        p1_tok,
        p2_tok,
        p1_id,
        p2_id,
    )
}

fn parse_shapes(val: &Value) -> Vec<FogMemoryShape> {
    serde_json::from_value(val.clone()).unwrap_or_default()
}

#[tokio::test]
async fn fog_memory_persists_across_disconnect_reconnect_and_server_restart() {
    let (tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2b_restart", "mesa-s2b-restart").await;

    let room = state.get_existing_room("mesa-s2b-restart").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    let old_ids: Vec<String> = room.tokens.read().await.keys().cloned().collect();
    for oid in old_ids {
        state.db.delete_token("mesa-s2b-restart", &oid);
    }
    room.tokens.write().await.clear();
    let pc1 = make_token(
        "pc-1",
        "Explorador",
        "tokens",
        "players",
        Some(&p1_id),
        200.0,
        200.0,
        150.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    state.db.save_token("mesa-s2b-restart", &scene_id, &pc1);
    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state
        .db
        .save_fog("mesa-s2b-restart", &scene_id, true, true, &[]);

    // 1. Conexión inicial: el servidor registra y envía memoria inicial alrededor de (200, 200)
    let (mut p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2b-restart", &p1_tok).await;
    assert_eq!(p1_welcome["fog_memory"]["scene_id"], scene_id);
    assert_eq!(p1_welcome["fog_memory"]["revision"], 1);
    let initial_shapes = parse_shapes(&p1_welcome["fog_memory"]["shapes"]);
    assert_eq!(initial_shapes.len(), 1);
    assert!(is_point_in_fog_memory(200.0, 200.0, &initial_shapes));

    // Mover hacia (700, 200) y recibir actualización incremental
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-1", "x": 700.0, "y": 200.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let delta = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    assert_eq!(delta["scene_id"], scene_id);
    assert_eq!(delta["revision"], 2);
    assert_eq!(delta["reset"], false);
    assert_eq!(delta["added_shapes"].as_array().unwrap().len(), 1);

    // Desconectar y reconectar en el mismo servidor (casos 1 y 2)
    let _ = p1_ws.close(None).await;
    drop(p1_ws);

    let (p1_reconn, w_reconn) = connect_and_auth(&ws_base, "mesa-s2b-restart", &p1_tok).await;
    assert_eq!(w_reconn["fog_memory"]["revision"], 2);
    let reconn_shapes = parse_shapes(&w_reconn["fog_memory"]["shapes"]);
    assert_eq!(reconn_shapes.len(), 2);
    assert!(is_point_in_fog_memory(200.0, 200.0, &reconn_shapes));
    assert!(is_point_in_fog_memory(700.0, 200.0, &reconn_shapes));
    drop(p1_reconn);

    // 3. Reiniciar completamente el servidor desde el archivo SQLite WAL en disco
    server_handle.abort();
    drop(room);
    drop(state);

    let restarted_db = Db::open(tmp.path_str()).unwrap();
    let restarted_state = AppState::new(restarted_db);
    let (restarted_ws, restarted_handle) = spawn_ws_server(restarted_state.clone()).await;

    let (_p1_after_restart, w_after_restart) =
        connect_and_auth(&restarted_ws, "mesa-s2b-restart", &p1_tok).await;
    assert_eq!(w_after_restart["fog_memory"]["scene_id"], scene_id);
    assert_eq!(w_after_restart["fog_memory"]["revision"], 2);
    let persisted_shapes = parse_shapes(&w_after_restart["fog_memory"]["shapes"]);
    assert_eq!(persisted_shapes.len(), 2);
    assert!(is_point_in_fog_memory(200.0, 200.0, &persisted_shapes));
    assert!(is_point_in_fog_memory(700.0, 200.0, &persisted_shapes));

    // DM también sigue teniendo visibilidad completa tras el reinicio
    let (_dm_ws, dm_welcome) = connect_and_auth(&restarted_ws, "mesa-s2b-restart", &dm_tok).await;
    assert_eq!(dm_welcome["tokens"].as_array().unwrap().len(), 1);

    restarted_handle.abort();
}

#[tokio::test]
async fn two_players_keep_isolated_fog_memories_and_no_cross_broadcasts() {
    let (_tmp, state, ws_base, server_handle, _dm_tok, p1_tok, p2_tok, p1_id, p2_id) =
        setup_room_with_two_players("s2b_2p", "mesa-s2b-2p").await;

    let room = state.get_existing_room("mesa-s2b-2p").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();
    let old_ids: Vec<String> = room.tokens.read().await.keys().cloned().collect();
    for oid in old_ids {
        state.db.delete_token("mesa-s2b-restart", &oid);
    }
    room.tokens.write().await.clear();

    let pc1 = make_token(
        "pc-1",
        "Guerrero",
        "tokens",
        "players",
        Some(&p1_id),
        150.0,
        150.0,
        120.0,
    );
    let pc2 = make_token(
        "pc-2",
        "Maga",
        "tokens",
        "players",
        Some(&p2_id),
        1200.0,
        1200.0,
        120.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    room.tokens
        .write()
        .await
        .insert(pc2.id.clone(), pc2.clone());
    state
        .db
        .save_tokens_in_scene("mesa-s2b-2p", &scene_id, &[pc1, pc2]);

    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state.db.save_fog("mesa-s2b-2p", &scene_id, true, true, &[]);

    let (mut p1_ws, w1) = connect_and_auth(&ws_base, "mesa-s2b-2p", &p1_tok).await;
    let (mut p2_ws, w2) = connect_and_auth(&ws_base, "mesa-s2b-2p", &p2_tok).await;

    let s1 = parse_shapes(&w1["fog_memory"]["shapes"]);
    let s2 = parse_shapes(&w2["fog_memory"]["shapes"]);
    assert!(is_point_in_fog_memory(150.0, 150.0, &s1));
    assert!(!is_point_in_fog_memory(1200.0, 1200.0, &s1));
    assert!(is_point_in_fog_memory(1200.0, 1200.0, &s2));
    assert!(!is_point_in_fog_memory(150.0, 150.0, &s2));

    // Jugador 1 explora (450, 150): solo Jugador 1 recibe fog_memory_updated; Jugador 2 no recibe nada de P1
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-1", "x": 450.0, "y": 150.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let p1_delta = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    assert_eq!(p1_delta["revision"], 2);

    let p2_msgs = collect_messages_briefly(&mut p2_ws, 250).await;
    assert!(
        !p2_msgs.iter().any(|m| m["type"] == "fog_memory_updated"),
        "Jugador 2 no debe recibir delta de memoria de Jugador 1: {:?}",
        p2_msgs
    );

    let p2_snap = state
        .db
        .load_player_fog_memory("mesa-s2b-2p", &scene_id, &p2_id);
    assert!(!is_point_in_fog_memory(450.0, 150.0, &p2_snap.shapes));

    server_handle.abort();
}

#[tokio::test]
async fn scene_switches_clones_and_deletes_do_not_leak_or_mix_fog_memory() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2b_scenes", "mesa-s2b-scenes").await;

    let room = state.get_existing_room("mesa-s2b-scenes").await.unwrap();
    let scene_1 = room.active_scene_id.read().await.clone();
    let old_ids: Vec<String> = room.tokens.read().await.keys().cloned().collect();
    for oid in old_ids {
        state.db.delete_token("mesa-s2b-restart", &oid);
    }
    room.tokens.write().await.clear();

    let pc1 = make_token(
        "pc-s1",
        "Pícaro",
        "tokens",
        "players",
        Some(&p1_id),
        220.0,
        220.0,
        140.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    state.db.save_token("mesa-s2b-scenes", &scene_1, &pc1);
    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state
        .db
        .save_fog("mesa-s2b-scenes", &scene_1, true, true, &[]);

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2b-scenes", &dm_tok).await;
    let (mut p1_ws, w1) = connect_and_auth(&ws_base, "mesa-s2b-scenes", &p1_tok).await;
    assert_eq!(w1["fog_memory"]["scene_id"], scene_1);
    assert_eq!(w1["fog_memory"]["shapes"].as_array().unwrap().len(), 1);

    // 5. Crear escena 2: no hereda memoria de escena 1
    dm_ws
        .send(Message::Text(
            json!({ "type": "create_scene", "name": "Cripta" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_sw2 = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    let scene_2 = dm_sw2["active_scene_id"].as_str().unwrap().to_string();
    assert_ne!(scene_1, scene_2);

    let p1_sw2 = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    assert_eq!(p1_sw2["active_scene_id"], scene_2);
    assert_eq!(p1_sw2["fog_memory"]["scene_id"], scene_2);
    assert_eq!(p1_sw2["fog_memory"]["shapes"].as_array().unwrap().len(), 0);

    // Activar niebla en escena 2 y explorar (800, 800)
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Pícaro S2",
                "color": "#22c55e",
                "size": 1,
                "layer": "tokens",
                "x": 800.0,
                "y": 800.0,
                "owner": p1_id,
                "vision_range": 140.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let p1_s2_mem = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    assert_eq!(p1_s2_mem["scene_id"], scene_2);
    let s2_shapes = parse_shapes(&p1_s2_mem["added_shapes"]);
    assert!(is_point_in_fog_memory(800.0, 800.0, &s2_shapes));

    // 12. Volver a escena 1: recupera memoria exacta de escena 1 sin mezclar (800, 800)
    dm_ws
        .send(Message::Text(
            json!({ "type": "switch_scene", "scene_id": scene_1 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_back_s1 = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    let _dm_back_s1 = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    assert_eq!(p1_back_s1["active_scene_id"], scene_1);
    assert_eq!(p1_back_s1["fog_memory"]["scene_id"], scene_1);
    let back_s1_shapes = parse_shapes(&p1_back_s1["fog_memory"]["shapes"]);
    assert!(is_point_in_fog_memory(220.0, 220.0, &back_s1_shapes));
    assert!(!is_point_in_fog_memory(800.0, 800.0, &back_s1_shapes));

    // Mover pc-s1 a (550, 220) en escena 1 antes de clonar para verificar que clone_scene no copia memoria histórica (220, 220)
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-s1", "x": 550.0, "y": 220.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;

    // Clonar escena 1 tampoco hereda memoria explorada histórica de escena 1
    dm_ws
        .send(Message::Text(
            json!({ "type": "clone_scene", "name": "Copia Limpia" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_clone_sw = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    let scene_clone = dm_clone_sw["active_scene_id"].as_str().unwrap().to_string();
    assert_ne!(scene_clone, scene_1);
    let p1_clone_sw = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    let clone_shapes = parse_shapes(&p1_clone_sw["fog_memory"]["shapes"]);
    assert!(!is_point_in_fog_memory(220.0, 220.0, &clone_shapes));
    assert!(!is_point_in_fog_memory(800.0, 800.0, &clone_shapes));

    // Borrar escena 2 limpia su memoria de SQLite
    dm_ws
        .send(Message::Text(
            json!({ "type": "delete_scene", "scene_id": scene_2 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_del_scenes = recv_json_of_type(&mut dm_ws, "scenes_updated").await;
    assert!(
        dm_del_scenes["scenes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["id"] != scene_2)
    );
    assert!(
        state
            .db
            .list_scene_fog_memory("mesa-s2b-scenes", &scene_2)
            .is_empty()
    );

    // Borrar campaña elimina todas las filas de player_fog_memory
    state.db.delete_campaign("mesa-s2b-scenes");
    assert!(
        state
            .db
            .list_scene_fog_memory("mesa-s2b-scenes", &scene_1)
            .is_empty()
    );
    assert!(
        state
            .db
            .list_scene_fog_memory("mesa-s2b-scenes", &scene_clone)
            .is_empty()
    );

    server_handle.abort();
}

#[tokio::test]
async fn idor_cross_campaign_and_dm_reset_permissions_are_enforced() {
    let (_tmp, state_a, ws_base_a, handle_a, dm_a_tok, p1_a_tok, p2_a_tok, p1_a_id, p2_a_id) =
        setup_room_with_two_players("s2b_idor_a", "mesa-s2b-a").await;
    let app_a = build_router(state_a.clone());

    let room_a = state_a.get_existing_room("mesa-s2b-a").await.unwrap();
    let scene_a = room_a.active_scene_id.read().await.clone();
    room_a.tokens.write().await.clear();

    let pc1 = make_token(
        "pc-a1",
        "Hero1",
        "tokens",
        "players",
        Some(&p1_a_id),
        150.0,
        150.0,
        120.0,
    );
    let pc2 = make_token(
        "pc-a2",
        "Hero2",
        "tokens",
        "players",
        Some(&p2_a_id),
        600.0,
        600.0,
        120.0,
    );
    room_a
        .tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    room_a
        .tokens
        .write()
        .await
        .insert(pc2.id.clone(), pc2.clone());
    state_a
        .db
        .save_tokens_in_scene("mesa-s2b-a", &scene_a, &[pc1, pc2]);

    room_a.fog.write().await.enabled = true;
    room_a.fog.write().await.explorer_mode = true;
    let reveals_dm = vec![vtt_server::protocol::FogReveal {
        x: 900.0,
        y: 900.0,
        r: 80.0,
    }];
    room_a.fog.write().await.reveals = reveals_dm.clone();
    state_a
        .db
        .save_fog("mesa-s2b-a", &scene_a, true, true, &reveals_dm);

    // Crear Campaña B separada dentro de la misma instancia DB (simulando servidor multi-campaña)
    let (_, camp_b) = http_json(
        &app_a,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Camp B",
            "room_id": "mesa-s2b-b",
            "gm_secret": "ClaveCampanaB2026!",
            "host_name": "DMB"
        })),
    )
    .await;
    let dm_b_tok = camp_b["session_token"].as_str().unwrap().to_string();
    let (_, inv_b) = http_json(
        &app_a,
        Method::POST,
        "/api/rooms/mesa-s2b-b/invites",
        Some(&dm_b_tok),
        Some(json!({ "max_uses": 3, "ttl_secs": 3600 })),
    )
    .await;
    let (_, p1_b_join) = http_json(
        &app_a,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-s2b-b",
            "invite_code": inv_b["invite_code"],
            "user_name": "JugadorB"
        })),
    )
    .await;
    let p1_b_tok = p1_b_join["session_token"].as_str().unwrap().to_string();

    let (mut p1_ws, _) = connect_and_auth(&ws_base_a, "mesa-s2b-a", &p1_a_tok).await;
    let (mut p2_ws, _) = connect_and_auth(&ws_base_a, "mesa-s2b-a", &p2_a_tok).await;
    let (mut dm_ws, _) = connect_and_auth(&ws_base_a, "mesa-s2b-a", &dm_a_tok).await;

    // 6. IDOR: Jugador 1 no puede consultar ni reiniciar la memoria de Jugador 2 por WS ni REST
    p1_ws
        .send(Message::Text(
            json!({ "type": "request_fog_memory", "scene_id": scene_a, "player_id": p2_a_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_req = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_req["code"], "forbidden");

    p1_ws
        .send(Message::Text(
            json!({ "type": "reset_fog_memory", "scene_id": scene_a, "player_id": p2_a_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_rst = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_rst["code"], "forbidden");

    p1_ws
        .send(Message::Text(
            json!({ "type": "reset_fog" }).to_string().into(),
        ))
        .await
        .unwrap();
    let err_rfog = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err_rfog["code"], "forbidden");

    let (st_get_other, _) = http_json(
        &app_a,
        Method::GET,
        &format!(
            "/api/rooms/mesa-s2b-a/scenes/{}/fog-memory?player_id={}",
            scene_a, p2_a_id
        ),
        Some(&p1_a_tok),
        None,
    )
    .await;
    assert_eq!(st_get_other, StatusCode::FORBIDDEN);

    let (st_del_player, _) = http_json(
        &app_a,
        Method::DELETE,
        &format!("/api/rooms/mesa-s2b-a/scenes/{}/fog-memory", scene_a),
        Some(&p1_a_tok),
        None,
    )
    .await;
    assert_eq!(st_del_player, StatusCode::FORBIDDEN);

    // 7. Cross-campaign: Jugador B y DM B bloqueados al consultar o borrar memoria de Campaña A
    let (st_cross_p, _) = http_json(
        &app_a,
        Method::GET,
        &format!("/api/rooms/mesa-s2b-a/scenes/{}/fog-memory", scene_a),
        Some(&p1_b_tok),
        None,
    )
    .await;
    assert_eq!(st_cross_p, StatusCode::FORBIDDEN);

    let (st_cross_dm, _) = http_json(
        &app_a,
        Method::DELETE,
        &format!("/api/rooms/mesa-s2b-a/scenes/{}/fog-memory", scene_a),
        Some(&dm_b_tok),
        None,
    )
    .await;
    assert_eq!(st_cross_dm, StatusCode::FORBIDDEN);

    let (mut p1_b_ws, _) = connect_and_auth(&ws_base_a, "mesa-s2b-b", &p1_b_tok).await;
    p1_b_ws
        .send(Message::Text(
            json!({ "type": "request_fog_memory", "scene_id": scene_a })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_cross_ws = recv_json_of_type(&mut p1_b_ws, "auth_error").await;
    assert_eq!(err_cross_ws["code"], "forbidden");

    // 8. DM reinicia memoria SOLO de Jugador 1: preserva fog_reveals y memoria de Jugador 2
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_fog_memory", "scene_id": scene_a, "player_id": p1_a_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_reset = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    assert_eq!(p1_reset["reset"], true);
    assert_eq!(p1_reset["added_shapes"], json!([]));
    assert!(
        state_a
            .db
            .load_player_fog_memory("mesa-s2b-a", &scene_a, &p1_a_id)
            .shapes
            .is_empty()
    );
    assert!(
        !state_a
            .db
            .load_player_fog_memory("mesa-s2b-a", &scene_a, &p2_a_id)
            .shapes
            .is_empty()
    );
    assert_eq!(room_a.fog.read().await.reveals.len(), 1);

    let p2_check = collect_messages_briefly(&mut p2_ws, 200).await;
    assert!(!p2_check.iter().any(|m| m["type"] == "fog_memory_updated"));

    // DM usa reset_fog: limpia tanto fog_reveals como memoria de todos los jugadores
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_fog" }).to_string().into(),
        ))
        .await
        .unwrap();
    let fog_rst = recv_json_of_type(&mut p2_ws, "fog_updated").await;
    assert_eq!(fog_rst["reset_memory"], true);
    assert_eq!(fog_rst["reveals"], json!([]));
    let p2_mem_rst = recv_json_of_type(&mut p2_ws, "fog_memory_updated").await;
    assert_eq!(p2_mem_rst["reset"], true);
    assert_eq!(p2_mem_rst["added_shapes"], json!([]));

    handle_a.abort();
}

#[tokio::test]
async fn disabled_fog_hidden_entities_incremental_doors_and_reconnect_privacy() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2b_priv", "mesa-s2b-priv").await;

    let room = state.get_existing_room("mesa-s2b-priv").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();
    let old_ids: Vec<String> = room.tokens.read().await.keys().cloned().collect();
    for oid in old_ids {
        state.db.delete_token("mesa-s2b-restart", &oid);
    }
    room.tokens.write().await.clear();

    // 9. Con fog_enabled = false: comportamiento público intacto y cero deltas de memoria
    let pc1 = make_token(
        "pc-1",
        "Explorador",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        200.0,
        250.0,
    );
    let hidden_gm = make_token(
        "gm-secret",
        "Liche Secreto",
        "gm",
        "rivals",
        None,
        110.0,
        200.0,
        250.0,
    );
    let rival = make_token(
        "rival-1",
        "Emboscador",
        "rivals",
        "rivals",
        None,
        400.0,
        200.0,
        250.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    room.tokens
        .write()
        .await
        .insert(hidden_gm.id.clone(), hidden_gm.clone());
    room.tokens
        .write()
        .await
        .insert(rival.id.clone(), rival.clone());
    state
        .db
        .save_tokens_in_scene("mesa-s2b-priv", &scene_id, &[pc1, hidden_gm, rival]);

    let door = vtt_server::protocol::Wall {
        id: "door-1".to_string(),
        x1: 250.0,
        y1: 50.0,
        x2: 250.0,
        y2: 350.0,
        kind: "door".to_string(),
        open: false,
        ..Default::default()
    };
    room.walls.write().await.push(door.clone());
    state.db.save_walls("mesa-s2b-priv", &scene_id, &[door]);

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2b-priv", &dm_tok).await;
    let (mut p1_ws, w_no_fog) = connect_and_auth(&ws_base, "mesa-s2b-priv", &p1_tok).await;
    assert_eq!(w_no_fog["fog_enabled"], false);
    assert_eq!(w_no_fog["fog_memory"]["shapes"], json!([]));
    let no_fog_ids: Vec<&str> = w_no_fog["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(no_fog_ids.contains(&"pc-1"));
    assert!(no_fog_ids.contains(&"rival-1"));
    assert!(!no_fog_ids.contains(&"gm-secret"));

    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-1", "x": 140.0, "y": 200.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let msgs_no_fog = collect_messages_briefly(&mut p1_ws, 200).await;
    assert!(
        !msgs_no_fog
            .iter()
            .any(|m| m["type"] == "fog_memory_updated")
    );

    // Activar niebla + memoria explorada: puerta cerrada bloquea x=400 y oculta rival-1
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let mem_init = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    let init_shapes = parse_shapes(&mem_init["added_shapes"]);
    assert!(is_point_in_fog_memory(140.0, 200.0, &init_shapes));
    assert!(!is_point_in_fog_memory(350.0, 200.0, &init_shapes));

    // 11. Abrir la puerta incrementa memoria revelando el otro lado y hace visible rival-1; mover sin cambios es no-op
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": "door-1" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let mem_door = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    assert_eq!(mem_door["reset"], false);
    assert_eq!(mem_door["revision"], 2);
    let door_shapes = parse_shapes(&mem_door["added_shapes"]);
    assert!(is_point_in_fog_memory(350.0, 200.0, &door_shapes));

    // Cerrar puerta y alejarse: rival-1 vuelve a quedar oculto aunque (350,200) esté en memoria explorada (caso 10)
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": "door-1" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "token_removed").await;
    drain_until_quiet(&mut p1_ws).await;

    // No-op: mover al mismo punto exacto no emite fog_memory_updated
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-1", "x": 140.0, "y": 200.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let noop_msgs = collect_messages_briefly(&mut p1_ws, 200).await;
    assert!(!noop_msgs.iter().any(|m| m["type"] == "fog_memory_updated"));

    // 13. Reconexión: la memoria explorada incluye (350,200), pero rival-1 y gm-secret NO se filtran en Welcome
    let _ = p1_ws.close(None).await;
    let (_p1_re, w_re) = connect_and_auth(&ws_base, "mesa-s2b-priv", &p1_tok).await;
    let w_str = w_re.to_string();
    assert!(!w_str.contains("rival-1"));
    assert!(!w_str.contains("gm-secret"));
    assert!(!w_str.contains("Liche Secreto"));
    let re_shapes = parse_shapes(&w_re["fog_memory"]["shapes"]);
    assert!(is_point_in_fog_memory(350.0, 200.0, &re_shapes));
    assert_eq!(w_re["fog_memory"]["revision"], 2);

    // 14. Validación geométrica / payload malformado en WS
    dm_ws
        .send(Message::Text(
            r#"{"type":"reset_fog_memory","player_id":123}"#.to_string().into(),
        ))
        .await
        .unwrap();
    let bad_payload = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(bad_payload["code"], "invalid_payload");

    assert!(
        validate_fog_memory_shape(&FogMemoryShape::Polygon {
            points: vec![
                DrawPoint { x: 0.0, y: 0.0 },
                DrawPoint {
                    x: f64::NAN,
                    y: 1.0
                },
                DrawPoint { x: 1.0, y: 1.0 }
            ]
        })
        .is_err()
    );

    server_handle.abort();
}

#[tokio::test]
async fn reconnect_without_owned_tokens_or_after_memory_reset_never_reveals_accidentally() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2b_reconn_priv", "mesa-s2b-reconn-priv").await;
    let room = state
        .get_existing_room("mesa-s2b-reconn-priv")
        .await
        .unwrap();
    let scene_id = room.active_scene_id.read().await.clone();
    room.tokens.write().await.clear();

    // Solo Jugador 1 tiene token; Jugador 2 no posee ningún token en la escena
    let pc1 = make_token(
        "pc-1",
        "Explorador",
        "tokens",
        "players",
        Some(&p1_id),
        200.0,
        200.0,
        130.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    state.db.save_token("mesa-s2b-reconn-priv", &scene_id, &pc1);
    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state
        .db
        .save_fog("mesa-s2b-reconn-priv", &scene_id, true, true, &[]);

    // Jugador 2 sin tokens propios recibe fog_memory vacío y 0 tokens al conectar y reconectar
    let (p2_ws, p2_w1) = connect_and_auth(&ws_base, "mesa-s2b-reconn-priv", &p2_tok).await;
    assert_eq!(p2_w1["tokens"], json!([]));
    assert_eq!(p2_w1["fog_memory"]["shapes"], json!([]));
    drop(p2_ws);
    let (_p2_ws2, p2_w2) = connect_and_auth(&ws_base, "mesa-s2b-reconn-priv", &p2_tok).await;
    assert_eq!(p2_w2["tokens"], json!([]));
    assert_eq!(p2_w2["fog_memory"]["shapes"], json!([]));

    // Jugador 1 explora (200, 200), se mueve a (800, 800), DM borra su memoria y Jugador 1 reconecta
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-s2b-reconn-priv", &p1_tok).await;
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc-1", "x": 800.0, "y": 800.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2b-reconn-priv", &dm_tok).await;
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_fog_memory", "scene_id": scene_id, "player_id": p1_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    drop(p1_ws);

    // Al reconectar tras el reset, solo ve su posición actual (800, 800) y nunca recupera la zona borrada (200, 200)
    let (_p1_re, w_re) = connect_and_auth(&ws_base, "mesa-s2b-reconn-priv", &p1_tok).await;
    let re_shapes = parse_shapes(&w_re["fog_memory"]["shapes"]);
    assert!(!is_point_in_fog_memory(200.0, 200.0, &re_shapes));
    assert!(is_point_in_fog_memory(800.0, 800.0, &re_shapes));

    server_handle.abort();
}

#[tokio::test]
async fn long_wall_blocks_memory_in_360_cone_and_reconnect_while_window_allows_s2a_vision() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, p2_tok, p1_id, p2_id) =
        setup_room_with_two_players("s2b_long_wall", "mesa-s2b-long-wall").await;

    let room = state.get_existing_room("mesa-s2b-long-wall").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();
    room.tokens.write().await.clear();

    let pc1 = make_token(
        "pc-1",
        "Vigia",
        "tokens",
        "players",
        Some(&p1_id),
        200.0,
        200.0,
        180.0,
    );
    let pc2 = make_token(
        "pc-2",
        "Aliado Lejano",
        "tokens",
        "players",
        Some(&p2_id),
        950.0,
        950.0,
        120.0,
    );
    let rival_behind = make_token(
        "rival-behind",
        "Acechador",
        "rivals",
        "rivals",
        None,
        290.0,
        200.0,
        180.0,
    );
    room.tokens
        .write()
        .await
        .insert(pc1.id.clone(), pc1.clone());
    room.tokens
        .write()
        .await
        .insert(pc2.id.clone(), pc2.clone());
    room.tokens
        .write()
        .await
        .insert(rival_behind.id.clone(), rival_behind.clone());
    state
        .db
        .save_tokens_in_scene("mesa-s2b-long-wall", &scene_id, &[pc1, pc2, rival_behind]);

    let long_wall = Wall {
        id: "w-long".to_string(),
        x1: 250.0,
        y1: -1000.0,
        x2: 250.0,
        y2: 1000.0,
        kind: "wall".to_string(),
        open: false,
        ..Default::default()
    };
    room.walls.write().await.push(long_wall.clone());
    state
        .db
        .save_walls("mesa-s2b-long-wall", &scene_id, &[long_wall]);
    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state
        .db
        .save_fog("mesa-s2b-long-wall", &scene_id, true, true, &[]);

    // 1. Visión 360° con muro largo: bloquea detrás y oculta rival-behind; DM ve todo
    let (mut dm_ws, dm_w) = connect_and_auth(&ws_base, "mesa-s2b-long-wall", &dm_tok).await;
    assert!(
        dm_w["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "rival-behind")
    );

    let (mut p1_ws, p1_w) = connect_and_auth(&ws_base, "mesa-s2b-long-wall", &p1_tok).await;
    let (_p2_ws, p2_w) = connect_and_auth(&ws_base, "mesa-s2b-long-wall", &p2_tok).await;
    assert!(!p1_w.to_string().contains("rival-behind"));
    let shapes_360 = parse_shapes(&p1_w["fog_memory"]["shapes"]);
    assert!(is_point_in_fog_memory(220.0, 200.0, &shapes_360));
    assert!(!is_point_in_fog_memory(260.0, 200.0, &shapes_360));
    assert!(!is_point_in_fog_memory(300.0, 200.0, &shapes_360));
    let p2_shapes = parse_shapes(&p2_w["fog_memory"]["shapes"]);
    assert!(!is_point_in_fog_memory(220.0, 200.0, &p2_shapes));

    // 2. Reiniciar memoria de P1 y cambiar a cono de 90° mirando al muro (rotation = 90°)
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_fog_memory", "scene_id": scene_id, "player_id": p1_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": "pc-1",
                "rotation": 90.0,
                "vision_angle": 90.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let p1_cone_mem = recv_json_of_type(&mut p1_ws, "fog_memory_updated").await;
    let cone_shapes = parse_shapes(&p1_cone_mem["added_shapes"]);
    assert!(is_point_in_fog_memory(235.0, 200.0, &cone_shapes));
    assert!(!is_point_in_fog_memory(260.0, 200.0, &cone_shapes));
    assert!(!is_point_in_fog_memory(300.0, 200.0, &cone_shapes));
    assert!(!is_point_in_fog_memory(120.0, 200.0, &cone_shapes));

    // 3. Reconectar: conserva memoria en cono y sigue sin filtrar al rival
    let _ = p1_ws.close(None).await;
    let (mut p1_re, p1_re_w) = connect_and_auth(&ws_base, "mesa-s2b-long-wall", &p1_tok).await;
    assert!(!p1_re_w.to_string().contains("rival-behind"));
    let re_shapes = parse_shapes(&p1_re_w["fog_memory"]["shapes"]);
    assert!(is_point_in_fog_memory(235.0, 200.0, &re_shapes));
    assert!(!is_point_in_fog_memory(260.0, 200.0, &re_shapes));

    // 4. Sustituir muro sólido por ventana larga: según S2-A, la ventana permite visión y revela rival
    dm_ws
        .send(Message::Text(
            json!({ "type": "remove_wall", "id": "w-long" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_re, "walls_updated").await;
    let _ = recv_json_of_type(&mut p1_re, "fog_memory_updated").await;
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 250.0,
                "y1": -1000.0,
                "x2": 250.0,
                "y2": 1000.0,
                "kind": "window"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_re, "walls_updated").await;
    let db_after_window = state
        .db
        .load_player_fog_memory("mesa-s2b-long-wall", &scene_id, &p1_id);
    assert!(is_point_in_fog_memory(
        290.0,
        200.0,
        &db_after_window.shapes
    ));

    server_handle.abort();
}

#[tokio::test]
async fn dense_obstacles_persist_safe_polygon_within_256_vertices_and_hide_rivals() {
    let (_tmp, state, ws_base, server_handle, _dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2b_dense", "mesa-s2b-dense").await;

    let room = state.get_existing_room("mesa-s2b-dense").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();
    room.tokens.write().await.clear();

    let pc1 = make_token(
        "pc-1",
        "Centro",
        "tokens",
        "players",
        Some(&p1_id),
        500.0,
        500.0,
        220.0,
    );
    let mut walls = Vec::new();
    let mut hidden_pts = Vec::new();
    for i in 0..64 {
        let a = (i as f64 / 64.0) * 2.0 * std::f64::consts::PI;
        let dist = 120.0;
        let cx = 500.0 + dist * a.cos();
        let cy = 500.0 + dist * a.sin();
        let tx = -a.sin();
        let ty = a.cos();
        walls.push(Wall {
            id: format!("pillar-{}", i),
            x1: cx - tx * 4.0,
            y1: cy - ty * 4.0,
            x2: cx + tx * 4.0,
            y2: cy + ty * 4.0,
            kind: "wall".to_string(),
            open: false,
            ..Default::default()
        });
        let bx = 500.0 + (dist + 12.0) * a.cos();
        let by = 500.0 + (dist + 12.0) * a.sin();
        hidden_pts.push((bx, by));
    }
    // Muro ancho adicional (140 px) tras el cual un token completo (huella ±20 px) queda 100% oculto
    walls.push(Wall {
        id: "wide-cover".to_string(),
        x1: 660.0,
        y1: 430.0,
        x2: 660.0,
        y2: 570.0,
        kind: "wall".to_string(),
        open: false,
        ..Default::default()
    });
    hidden_pts.push((685.0, 500.0));
    let all_tokens = vec![
        pc1.clone(),
        make_token(
            "rival-behind-wide",
            "OcultoTrasPilar",
            "rivals",
            "rivals",
            None,
            685.0,
            500.0,
            100.0,
        ),
    ];

    for t in &all_tokens {
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }
    state
        .db
        .save_tokens_in_scene("mesa-s2b-dense", &scene_id, &all_tokens);
    *room.walls.write().await = walls.clone();
    state.db.save_walls("mesa-s2b-dense", &scene_id, &walls);
    room.fog.write().await.enabled = true;
    room.fog.write().await.explorer_mode = true;
    state
        .db
        .save_fog("mesa-s2b-dense", &scene_id, true, true, &[]);

    let (_p1_ws, p1_w) = connect_and_auth(&ws_base, "mesa-s2b-dense", &p1_tok).await;
    assert!(!p1_w.to_string().contains("OcultoTrasPilar"));

    let persisted = state
        .db
        .load_player_fog_memory("mesa-s2b-dense", &scene_id, &p1_id);
    assert_eq!(persisted.shapes.len(), 1);
    match &persisted.shapes[0] {
        FogMemoryShape::Polygon { points } => {
            assert!(points.len() >= 3 && points.len() <= MAX_FOG_MEMORY_POLYGON_VERTICES);
            assert!(!polygon_has_self_intersection(points));
            assert!(is_point_in_polygon(500.0, 500.0, points));
            for (bx, by) in hidden_pts {
                assert!(
                    !is_point_in_polygon(bx, by, points),
                    "punto detrás de pilar ({}, {}) quedó persistido en SQLite",
                    bx,
                    by
                );
            }
        }
        other => panic!("forma inesperada: {:?}", other),
    }

    server_handle.abort();
}
