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
    protocol::{CharacterSheet, Token, Wall},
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

async fn setup_campaign_and_users(
    state: &AppState,
    room_id: &str,
    dm_secret: &str,
) -> (String, String, String, String, String, String) {
    let app = build_router(state.clone());
    let (st, dm_res) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "room_id": room_id,
            "name": format!("Campaña {}", room_id),
            "description": "PAR-002 test",
            "gm_secret": dm_secret,
            "host_name": "Master"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "crear campaña falló: {:?}", dm_res);
    let dm_token = dm_res["session_token"].as_str().unwrap().to_string();
    let dm_id = dm_res["player_id"].as_str().unwrap().to_string();

    let (st, inv_res) = http_json(
        &app,
        Method::POST,
        &format!("/api/rooms/{}/invites", room_id),
        Some(&dm_token),
        Some(json!({ "max_uses": 4, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "crear invite falló: {:?}", inv_res);
    let invite_code = inv_res["invite_code"].as_str().unwrap().to_string();

    let (st, p1_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "user_name": "Jugador1", "invite_code": invite_code })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "join p1 falló: {:?}", p1_res);
    let p1_token = p1_res["session_token"].as_str().unwrap().to_string();
    let p1_id = p1_res["player_id"].as_str().unwrap().to_string();

    let (st, p2_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": room_id, "user_name": "Jugador2", "invite_code": invite_code })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "join p2 falló: {:?}", p2_res);
    let p2_token = p2_res["session_token"].as_str().unwrap().to_string();
    let p2_id = p2_res["player_id"].as_str().unwrap().to_string();

    (dm_token, dm_id, p1_token, p1_id, p2_token, p2_id)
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
        json!({ "type": "authenticate", "session_token": session_token })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let welcome = recv_json_of_type(&mut ws, "welcome").await;
    (ws, welcome)
}

fn make_token(id: &str, label: &str, team: &str, owner: Option<&str>, x: f64, y: f64) -> Token {
    Token {
        id: id.to_string(),
        label: label.to_string(),
        x,
        y,
        color: "#38bdf8".to_string(),
        size: 1,
        layer: "tokens".to_string(),
        hp: 20,
        max_hp: 20,
        ac: 14,
        initiative: Some(10),
        avatar: None,
        aura_radius: 0,
        aura_color: "#38bdf8".to_string(),
        vision_range: 400.0,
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

#[tokio::test]
async fn group_a_initial_privacy_hides_secret_doors_from_all_players() {
    let db_file = TempDbFile::new("par002_group_a");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, _, p2_tok, _) =
        setup_campaign_and_users(&state, "mesa-par002-a", "DmSecret#2026").await;
    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par002-a", &dm_tok).await;
    drain_until_quiet(&mut dm_ws).await;

    // DM crea una puerta normal y una puerta secreta
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 100.0, "y1": 100.0, "x2": 100.0, "y2": 200.0,
                "kind": "door",
                "secret": false
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 300.0, "y1": 100.0, "x2": 300.0, "y2": 200.0,
                "kind": "door",
                "secret": true,
                "locked": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_walls_msg = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let dm_walls = dm_walls_msg["walls"].as_array().unwrap();
    assert_eq!(dm_walls.len(), 2);
    let secret_door = dm_walls.iter().find(|w| w["secret"] == true).unwrap();
    let secret_id = secret_door["id"].as_str().unwrap().to_string();

    // Jugador 1 y Jugador 2 reciben welcome: no deben ver la puerta secreta ni ningún metadato de ella
    let (_p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-par002-a", &p1_tok).await;
    let (_p2_ws, p2_welcome) = connect_and_auth(&ws_base, "mesa-par002-a", &p2_tok).await;

    for (label, welcome) in [("p1", &p1_welcome), ("p2", &p2_welcome)] {
        let walls = welcome["walls"].as_array().unwrap();
        assert_eq!(
            walls.len(),
            1,
            "{} solo debe recibir la puerta normal",
            label
        );
        assert_ne!(walls[0]["id"].as_str().unwrap(), secret_id);
        let serialized = welcome.to_string();
        assert!(
            !serialized.contains(&secret_id),
            "{} recibió el ID de la puerta secreta en welcome",
            label
        );
        assert!(
            !serialized.contains("\"x1\":300"),
            "{} recibió coordenadas de la puerta secreta",
            label
        );
    }
}

#[tokio::test]
async fn group_b_incremental_secret_door_operations_leak_zero_messages_to_players() {
    let db_file = TempDbFile::new("par002_group_b");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, p1_id, p2_tok, p2_id) =
        setup_campaign_and_users(&state, "mesa-par002-b", "DmSecret#2026").await;
    let room = state.get_or_create_room("mesa-par002-b").await;
    let scene_id = room.active_scene_id.read().await.clone();
    let pc1 = make_token("pc1", "Héroe1", "players", Some(&p1_id), 150.0, 100.0);
    let pc2 = make_token("pc2", "Héroe2", "players", Some(&p2_id), 150.0, 120.0);
    let rival = make_token("r1", "Goblin", "rivals", None, 320.0, 100.0);
    {
        let mut toks = room.tokens.write().await;
        toks.insert(pc1.id.clone(), pc1.clone());
        toks.insert(pc2.id.clone(), pc2.clone());
        toks.insert(rival.id.clone(), rival.clone());
    }
    state
        .db
        .save_tokens_in_scene("mesa-par002-b", &scene_id, &[pc1, pc2, rival]);

    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par002-b", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-par002-b", &p1_tok).await;
    let (mut p2_ws, _) = connect_and_auth(&ws_base, "mesa-par002-b", &p2_tok).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // Activar niebla + memoria explorada para vigilar el canal lateral de fog_memory_updated
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // 1. Crear puerta secreta con jugadores ya conectados
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 250.0, "y1": 50.0, "x2": 250.0, "y2": 150.0,
                "kind": "door",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_add = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let secret_id = dm_add["walls"][0]["id"].as_str().unwrap().to_string();

    // 2. Bloquear y alternar a abierta mientras sigue oculta
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_wall", "id": secret_id, "locked": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": secret_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_toggled = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert_eq!(dm_toggled["walls"][0]["open"], true);

    // Aunque el DM la haya marcado open=true en su vista, sigue oculta y bloqueando movimiento del jugador
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc1", "x": 320.0, "y": 100.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let move_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(move_err["code"], "move_blocked");

    // 3. Modificar posición mientras sigue oculta
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_wall", "id": secret_id, "x1": 260.0, "x2": 260.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;

    // 4. Eliminarla mientras sigue oculta
    dm_ws
        .send(Message::Text(
            json!({ "type": "remove_wall", "id": secret_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_rem = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert_eq!(dm_rem["walls"].as_array().unwrap().len(), 0);

    // 4b. Crear otra puerta secreta oculta y ejecutar clear_walls (solo hay barreras ocultas -> 0 broadcast a jugadores)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 280.0, "y1": 50.0, "x2": 280.0, "y2": 150.0,
                "kind": "door",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    dm_ws
        .send(Message::Text(
            json!({ "type": "clear_walls" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_clr = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert_eq!(dm_clr["walls"].as_array().unwrap().len(), 0);

    // 5. Ningún jugador recibió walls_updated, wall_removed, fog_memory_updated ni token_added
    let p1_msgs = collect_messages_briefly(&mut p1_ws, 250).await;
    let p2_msgs = collect_messages_briefly(&mut p2_ws, 250).await;
    assert!(
        p1_msgs.is_empty(),
        "Jugador 1 recibió mensajes inesperados: {:?}",
        p1_msgs
    );
    assert!(
        p2_msgs.is_empty(),
        "Jugador 2 recibió mensajes inesperados: {:?}",
        p2_msgs
    );
}

#[tokio::test]
async fn group_c_and_d_reveal_allows_player_interaction_and_rehide_removes_without_leaks() {
    let db_file = TempDbFile::new("par002_group_cd");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, p1_id, _, _) =
        setup_campaign_and_users(&state, "mesa-par002-cd", "DmSecret#2026").await;
    let room = state.get_or_create_room("mesa-par002-cd").await;
    let scene_id = room.active_scene_id.read().await.clone();
    let pc1 = make_token("pc1", "Héroe", "players", Some(&p1_id), 150.0, 150.0);
    {
        let mut toks = room.tokens.write().await;
        toks.insert(pc1.id.clone(), pc1.clone());
    }
    state
        .db
        .save_tokens_in_scene("mesa-par002-cd", &scene_id, &[pc1]);
    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par002-cd", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-par002-cd", &p1_tok).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    drain_until_quiet(&mut p1_ws).await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 200.0, "y1": 0.0, "x2": 200.0, "y2": 400.0,
                "kind": "door",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_add = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let secret_id = dm_add["walls"][0]["id"].as_str().unwrap().to_string();

    // Colocar rival detrás de la puerta secreta: el jugador no debe recibir token_added
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Goblin",
                "color": "#ef4444",
                "size": 1,
                "x": 260.0,
                "y": 150.0,
                "team": "rivals"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_tok_added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let rival_id = dm_tok_added["token"]["id"].as_str().unwrap().to_string();
    let p1_pre = collect_messages_briefly(&mut p1_ws, 150).await;
    assert!(
        !p1_pre
            .iter()
            .any(|m| m["type"] == "token_added" || m["type"] == "walls_updated"),
        "Jugador no debe recibir token_added ni walls_updated antes de revelar: {:?}",
        p1_pre
    );

    // Grupo C: DM revela la puerta
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_wall", "id": secret_id, "revealed": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p1_rev = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    let p1_walls = p1_rev["walls"].as_array().unwrap();
    assert_eq!(p1_walls.len(), 1);
    assert_eq!(p1_walls[0]["id"].as_str().unwrap(), secret_id);
    assert_eq!(p1_walls[0]["kind"], "door");
    assert_eq!(p1_walls[0]["open"], false);
    assert_eq!(p1_walls[0]["secret"], false);

    // Jugador puede abrir la puerta revelada (no está locked) y ve al goblin detrás
    p1_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": secret_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_open = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    assert_eq!(p1_open["walls"][0]["open"], true);
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p1_tok_added = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    assert!(
        p1_tok_added["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"].as_str() == Some(rival_id.as_str())),
        "tokens_added debe incluir {}: {:?}",
        rival_id,
        p1_tok_added
    );

    // Grupo D: DM vuelve a ocultar la puerta (la puerta debe cerrarse y el rival desaparecer)
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_wall", "id": secret_id, "revealed": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_rehide = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert_eq!(dm_rehide["walls"][0]["open"], false);
    assert_eq!(dm_rehide["walls"][0]["revealed"], false);

    let p1_removed = recv_json_of_type(&mut p1_ws, "wall_removed").await;
    assert_eq!(p1_removed["id"].as_str().unwrap(), secret_id);
    // Verificar que el mensaje de retirada solo contiene type e id (sin coordenadas ni propiedades)
    let obj = p1_removed.as_object().unwrap();
    assert_eq!(
        obj.len(),
        2,
        "wall_removed solo debe incluir type e id: {:?}",
        obj
    );
    assert!(obj.contains_key("type"));
    assert!(obj.contains_key("id"));

    let mut saw_rival_removed = false;
    for _ in 0..10 {
        let msg = recv_json_of_type(&mut p1_ws, "token_removed").await;
        if msg["id"].as_str() == Some(rival_id.as_str()) {
            saw_rival_removed = true;
            break;
        }
    }
    assert!(saw_rival_removed, "debió retirarse el rival {}", rival_id);

    // Tras re-ocultar, cualquier intento del jugador de operar la puerta falla cerrado
    p1_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": secret_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(err["code"], "forbidden");
}

#[tokio::test]
async fn group_e_player_manipulation_attempts_fail_closed_without_mutation_or_broadcast() {
    let db_file = TempDbFile::new("par002_group_e");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, _, _, _) =
        setup_campaign_and_users(&state, "mesa-par002-e", "DmSecret#2026").await;
    // Segunda campaña para probar cross-campaign
    let (dm2_tok, _, _, _, _, _) =
        setup_campaign_and_users(&state, "mesa-par002-e2", "DmSecret2#2026").await;

    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par002-e", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-par002-e", &p1_tok).await;
    let (mut dm2_ws, _) = connect_and_auth(&ws_base, "mesa-par002-e2", &dm2_tok).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut dm2_ws).await;

    // Puerta normal bloqueada + puerta secreta oculta en campaña 1
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 100.0, "y1": 100.0, "x2": 100.0, "y2": 200.0,
                "kind": "door",
                "locked": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let m1 = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let locked_id = m1["walls"][0]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 300.0, "y1": 100.0, "x2": 300.0, "y2": 200.0,
                "kind": "door",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let m2 = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let secret_id = m2["walls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["secret"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Puerta en otra campaña
    dm2_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 50.0, "y1": 50.0, "x2": 50.0, "y2": 150.0,
                "kind": "door"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let m_other = recv_json_of_type(&mut dm2_ws, "walls_updated").await;
    let other_camp_id = m_other["walls"][0]["id"].as_str().unwrap().to_string();

    let unauthorized_attempts = vec![
        json!({ "type": "update_wall", "id": secret_id, "revealed": true }),
        json!({ "type": "update_wall", "id": locked_id, "secret": true }),
        json!({ "type": "toggle_door", "id": locked_id }),
        json!({ "type": "update_wall", "id": locked_id, "locked": false }),
        json!({ "type": "remove_wall", "id": locked_id }),
        json!({ "type": "remove_wall", "id": secret_id }),
        json!({ "type": "update_wall", "id": locked_id, "x1": 999.0 }),
        json!({ "type": "toggle_door", "id": secret_id }),
        json!({ "type": "toggle_door", "id": other_camp_id }),
    ];

    for payload in unauthorized_attempts {
        p1_ws
            .send(Message::Text(payload.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        let code = err["code"].as_str().unwrap();
        assert_eq!(
            code, "forbidden",
            "código inesperado {:?} para {:?}",
            err, payload
        );
    }

    // Ningún broadcast al DM ni mutación en memoria
    assert!(collect_messages_briefly(&mut dm_ws, 200).await.is_empty());
    let room = state.get_or_create_room("mesa-par002-e").await;
    let stored_walls = room.walls.read().await;
    assert_eq!(stored_walls.len(), 2);
    let stored_locked = stored_walls.iter().find(|w| w.id == locked_id).unwrap();
    assert!(stored_locked.locked);
    assert!(!stored_locked.open);
    assert!(!stored_locked.secret);
    let stored_secret = stored_walls.iter().find(|w| w.id == secret_id).unwrap();
    assert!(stored_secret.secret);
    assert!(!stored_secret.revealed);
}

#[tokio::test]
async fn group_f_and_g_persistence_restart_legacy_compat_and_visibility_regression() {
    let db_file = TempDbFile::new("par002_group_fg");
    let (dm_tok, p1_tok, secret_id, scene_id);

    {
        let state = AppState::new(Db::open(db_file.path_str()).unwrap());
        let (dm_t, _, p1_t, p1_id, _, _) =
            setup_campaign_and_users(&state, "mesa-par002-fg", "DmSecret#2026").await;
        dm_tok = dm_t;
        p1_tok = p1_t;

        let room = state.get_or_create_room("mesa-par002-fg").await;
        scene_id = room.active_scene_id.read().await.clone();

        // Guardar tokens para verificar regresión de proyección espacial y movimiento S1-E
        let pc1 = make_token("pc1", "Héroe", "players", Some(&p1_id), 100.0, 150.0);
        let rival = make_token("r1", "Goblin", "rivals", None, 400.0, 150.0);
        {
            let mut toks = room.tokens.write().await;
            toks.insert(pc1.id.clone(), pc1.clone());
            toks.insert(rival.id.clone(), rival.clone());
        }
        state
            .db
            .save_tokens_in_scene("mesa-par002-fg", &scene_id, &[pc1, rival]);

        // Compatibilidad con puerta antigua sin campos locked/secret/revealed en JSON
        let legacy_wall: Wall = serde_json::from_value(json!({
            "id": "legacy-door",
            "x1": 150.0, "y1": 50.0, "x2": 150.0, "y2": 250.0,
            "kind": "door",
            "open": false
        }))
        .unwrap();
        assert!(!legacy_wall.locked);
        assert!(!legacy_wall.secret);
        assert!(!legacy_wall.revealed);

        {
            let mut wl = room.walls.write().await;
            wl.push(legacy_wall.clone());
        }
        state
            .db
            .save_walls("mesa-par002-fg", &scene_id, &[legacy_wall]);

        let (ws_base, _srv) = spawn_ws_server(state.clone()).await;
        let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par002-fg", &dm_tok).await;
        drain_until_quiet(&mut dm_ws).await;

        dm_ws
            .send(Message::Text(
                json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        let _ = recv_json_of_type(&mut dm_ws, "fog_updated").await;

        dm_ws
            .send(Message::Text(
                json!({
                    "type": "add_wall",
                    "x1": 300.0, "y1": 50.0, "x2": 300.0, "y2": 250.0,
                    "kind": "door",
                    "secret": true
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
        let dm_add = recv_json_of_type(&mut dm_ws, "walls_updated").await;
        secret_id = dm_add["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["secret"] == true)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
    }

    // Reinicio completo del servidor sobre el mismo SQLite
    let state2 = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (ws_base2, _srv2) = spawn_ws_server(state2.clone()).await;
    let (mut dm_ws2, dm_welcome) = connect_and_auth(&ws_base2, "mesa-par002-fg", &dm_tok).await;
    let (mut p1_ws2, p1_welcome) = connect_and_auth(&ws_base2, "mesa-par002-fg", &p1_tok).await;

    // DM conserva ambas puertas; jugador solo ve legacy-door y NO ve al goblin tras la puerta cerrada
    assert_eq!(dm_welcome["walls"].as_array().unwrap().len(), 2);
    let p1_walls = p1_welcome["walls"].as_array().unwrap();
    assert_eq!(p1_walls.len(), 1);
    assert_eq!(p1_walls[0]["id"], "legacy-door");
    let p1_tokens = p1_welcome["tokens"].as_array().unwrap();
    assert!(p1_tokens.iter().any(|t| t["id"] == "pc1"));
    assert!(!p1_tokens.iter().any(|t| t["id"] == "r1"));

    // Jugador intenta cruzar la puerta secreta cerrada: debe ser bloqueado por S1-E sin revelar secreto
    p1_ws2
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc1", "x": 350.0, "y": 150.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let move_err = recv_json_of_type(&mut p1_ws2, "auth_error").await;
    assert_eq!(move_err["code"], "move_blocked");

    // DM revela la puerta secreta y reinicia otra vez para confirmar persistencia de revelación
    dm_ws2
        .send(Message::Text(
            json!({ "type": "update_wall", "id": secret_id, "revealed": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws2, "walls_updated").await;
    let p1_rev = recv_json_of_type(&mut p1_ws2, "walls_updated").await;
    assert_eq!(p1_rev["walls"].as_array().unwrap().len(), 2);
    drop(dm_ws2);
    drop(p1_ws2);

    let state3 = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (ws_base3, _srv3) = spawn_ws_server(state3).await;
    let (_p1_ws3, p1_welcome3) = connect_and_auth(&ws_base3, "mesa-par002-fg", &p1_tok).await;
    assert_eq!(p1_welcome3["walls"].as_array().unwrap().len(), 2);
    let _ = scene_id;
}

#[tokio::test]
async fn group_h_scene_switch_clone_and_import_uvtt_never_leak_secret_doors() {
    let db_file = TempDbFile::new("par002_group_h");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, _, _, _) =
        setup_campaign_and_users(&state, "mesa-par002-h", "DmSecret#2026").await;
    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, dm_w) = connect_and_auth(&ws_base, "mesa-par002-h", &dm_tok).await;
    let scene_1 = dm_w["active_scene_id"].as_str().unwrap().to_string();
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-par002-h", &p1_tok).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    // ImportUvtt con 1 puerta normal y 1 puerta secreta oculta
    dm_ws
        .send(Message::Text(
            json!({
                "type": "import_uvtt",
                "map_url": "https://example.com/map.png",
                "grid": { "size": 50, "offset_x": 0, "offset_y": 0, "alpha": 0.45 },
                "walls": [
                    { "id": "uvtt-pub", "x1": 100.0, "y1": 100.0, "x2": 100.0, "y2": 200.0, "kind": "door", "open": false },
                    { "id": "uvtt-sec", "x1": 333.0, "y1": 100.0, "x2": 333.0, "y2": 200.0, "kind": "door", "open": true, "secret": true, "revealed": false }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_uvtt = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert_eq!(dm_uvtt["walls"].as_array().unwrap().len(), 2);
    let p1_uvtt = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    let p1_uvtt_walls = p1_uvtt["walls"].as_array().unwrap();
    assert_eq!(p1_uvtt_walls.len(), 1);
    assert_eq!(p1_uvtt_walls[0]["id"], "uvtt-pub");
    assert!(!p1_uvtt.to_string().contains("uvtt-sec"));

    // Clonar escena (conserva puertas con nuevos IDs) -> scene_switched al jugador no filtra la secreta
    dm_ws
        .send(Message::Text(
            json!({ "type": "clone_scene", "scene_id": scene_1, "name": "Copia Secreta" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_clone = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    assert_eq!(dm_clone["walls"].as_array().unwrap().len(), 2);
    let p1_clone = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    assert_eq!(p1_clone["walls"].as_array().unwrap().len(), 1);
    assert!(!p1_clone.to_string().contains("\"x1\":333"));

    // Crear escena vacía y volver a scene_1 con switch_scene -> sigue filtrando la puerta secreta
    dm_ws
        .send(Message::Text(
            json!({ "type": "create_scene", "name": "Escena 2" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    let _ = recv_json_of_type(&mut p1_ws, "scene_switched").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "switch_scene", "scene_id": scene_1 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_back = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    assert_eq!(dm_back["walls"].as_array().unwrap().len(), 2);
    let p1_back = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    assert_eq!(p1_back["walls"].as_array().unwrap().len(), 1);
    assert_eq!(p1_back["walls"][0]["id"], "uvtt-pub");
    assert!(!p1_back.to_string().contains("uvtt-sec"));
}

#[tokio::test]
async fn group_i_move_blocked_error_is_identical_for_solid_wall_and_unrevealed_secret_door() {
    let db_file = TempDbFile::new("par002_group_i");
    let state = AppState::new(Db::open(db_file.path_str()).unwrap());
    let (dm_tok, _, p1_tok, p1_id, _, _) =
        setup_campaign_and_users(&state, "mesa-par02-i", "DmSecret#2026").await;
    let room = state.get_or_create_room("mesa-par02-i").await;
    let scene_id = room.active_scene_id.read().await.clone();

    let pc1 = make_token("pc1", "Héroe", "players", Some(&p1_id), 100.0, 100.0);
    {
        let mut toks = room.tokens.write().await;
        toks.insert(pc1.id.clone(), pc1.clone());
    }
    state
        .db
        .save_tokens_in_scene("mesa-par02-i", &scene_id, &[pc1]);

    let (ws_base, _srv) = spawn_ws_server(state.clone()).await;
    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-par02-i", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-par02-i", &p1_tok).await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    // Muro sólido normal al Este (x=200) y puerta secreta no revelada al Sur (y=200)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 200.0, "y1": 0.0, "x2": 200.0, "y2": 180.0,
                "kind": "wall"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_wall",
                "x1": 0.0, "y1": 200.0, "x2": 180.0, "y2": 200.0,
                "kind": "door",
                "secret": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    assert!(collect_messages_briefly(&mut p1_ws, 150).await.is_empty());

    // 1. MoveToken individual contra muro sólido vs puerta secreta no revelada
    let t_wall_start = std::time::Instant::now();
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc1", "x": 250.0, "y": 100.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_wall = recv_json_of_type(&mut p1_ws, "auth_error").await;
    let wall_elapsed = t_wall_start.elapsed();

    let t_sec_start = std::time::Instant::now();
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "pc1", "x": 100.0, "y": 250.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_secret = recv_json_of_type(&mut p1_ws, "auth_error").await;
    let secret_elapsed = t_sec_start.elapsed();

    // Comparar respuesta JSON completa (type, code, message y estructura idénticas)
    assert_eq!(err_wall, err_secret);
    let serialized = err_secret.to_string().to_lowercase();
    assert!(!serialized.contains("secret"));
    assert!(!serialized.contains("200"));
    assert!(
        wall_elapsed.abs_diff(secret_elapsed) < std::time::Duration::from_millis(250),
        "diferencia temporal anómala: wall={:?} vs secret={:?}",
        wall_elapsed,
        secret_elapsed
    );

    // 2. MoveTokens en lote contra muro sólido vs puerta secreta no revelada
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_tokens", "moves": [{ "id": "pc1", "x": 250.0, "y": 100.0 }] })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let batch_err_wall = recv_json_of_type(&mut p1_ws, "auth_error").await;

    p1_ws
        .send(Message::Text(
            json!({ "type": "move_tokens", "moves": [{ "id": "pc1", "x": 100.0, "y": 250.0 }] })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let batch_err_secret = recv_json_of_type(&mut p1_ws, "auth_error").await;

    assert_eq!(batch_err_wall, batch_err_secret);
}
