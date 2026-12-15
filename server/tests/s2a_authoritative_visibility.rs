use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::AUTHORIZATION},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tower::ServiceExt;
use uuid::Uuid;
use vtt_server::{
    auth::{SessionIdentity, SessionRole},
    build_router,
    db::Db,
    protocol::{
        AmbientSettings, AudioState, CampaignInfo, CharacterSheet, FogMemorySnapshot, GridConfig,
        ServerMessage, Token, Wall,
    },
    state::{AppState, RoomBroadcast},
    visibility::{
        PlayerCombatView, can_observer_see_token, filter_broadcast_for_player, filter_for_player,
        is_point_in_vision_cone, is_point_in_vision_range, line_of_sight_clear,
        segment_blocked_by_walls,
    },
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
    for _ in 0..40 {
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

fn assert_no_forbidden_reference(msgs: &[Value], forbidden_substrings: &[&str], context: &str) {
    for msg in msgs {
        let s = msg.to_string();
        for pat in forbidden_substrings {
            assert!(
                !s.contains(pat),
                "{}: se filtró dato prohibido '{}' en mensaje {}",
                context,
                pat,
                msg
            );
        }
    }
}

fn make_token(
    id: &str,
    label: &str,
    layer: &str,
    team: &str,
    owner: Option<&str>,
    x: f64,
    y: f64,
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
        vision_range: 250.0,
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
            "gm_secret": "ClaveVisibilidad2026!",
            "host_name": "DMVis"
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

async fn connect_and_auth(
    ws_base: &str,
    room_id: &str,
    session_token: &str,
) -> (
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    Value,
) {
    let (mut ws, _) = connect_async(format!("{}/{}", ws_base, room_id))
        .await
        .unwrap();
    ws.send(Message::Text(
        json!({ "type": "authenticate", "session_token": session_token })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let welcome = recv_json_of_type(&mut ws, "welcome").await;
    let _ = recv_json_of_type(&mut ws, "handouts_updated").await;
    drain_until_quiet(&mut ws).await;
    (ws, welcome)
}

#[test]
fn geometry_vision_angles_0_90_360_and_wraparound() {
    // 0 grados: cono nulo (fail-closed)
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 100.0, 100.0, 0.0, 0.0
    ));
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 100.0, 50.0, 0.0, 0.0
    ));
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 150.0, 100.0, 90.0, 0.0
    ));

    // 90 grados con rotación 0° (apunta hacia arriba: -Y)
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 100.0, 40.0, 0.0, 90.0
    ));
    // Borde exacto a 45° hacia derecha-arriba
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 150.0, 50.0, 0.0, 90.0
    ));
    // Fuera de cono (derecha pura o detrás)
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 150.0, 100.0, 0.0, 90.0
    ));
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 100.0, 160.0, 0.0, 90.0
    ));

    // 90 grados con rotación 90° (apunta hacia derecha: +X)
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 180.0, 100.0, 90.0, 90.0
    ));
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 100.0, 40.0, 90.0, 90.0
    ));

    // 90 grados con rotación 270° (apunta hacia izquierda: -X, cruza la costura +/-PI)
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 20.0, 100.0, 270.0, 90.0
    ));
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 50.0, 99.0, 270.0, 90.0
    ));
    assert!(is_point_in_vision_cone(
        100.0, 100.0, 50.0, 101.0, 270.0, 90.0
    ));
    assert!(!is_point_in_vision_cone(
        100.0, 100.0, 180.0, 100.0, 270.0, 90.0
    ));

    // 360 grados ve en todas direcciones
    for (px, py) in [(200.0, 100.0), (0.0, 100.0), (100.0, 200.0), (100.0, 0.0)] {
        assert!(is_point_in_vision_cone(100.0, 100.0, px, py, 45.0, 360.0));
    }
}

#[test]
fn geometry_boundary_distances_and_footprint() {
    // Distancias límite exactas y fuera de rango
    assert!(is_point_in_vision_range(0.0, 0.0, 250.0, 0.0, 250.0));
    assert!(is_point_in_vision_range(0.0, 0.0, 150.0, 200.0, 250.0)); // 3-4-5 exacto
    assert!(!is_point_in_vision_range(0.0, 0.0, 251.0, 0.0, 250.0));
    assert!(!is_point_in_vision_range(0.0, 0.0, 0.0, 0.0, 0.0));
    assert!(!is_point_in_vision_range(0.0, 0.0, 0.0, 0.0, -50.0));

    let grid = GridConfig::default();
    let observer = make_token(
        "obs",
        "Héroe",
        "tokens",
        "players",
        Some("p1"),
        100.0,
        200.0,
    );

    // Token grande (size = 2 -> radio de muestreo 40 px) asoma parte de su huella más allá del muro parcial
    let mut big_target = make_token("big", "Ogro", "rivals", "rivals", None, 260.0, 200.0);
    big_target.size = 2;
    let partial_pillar = Wall {
        id: "w-part".into(),
        x1: 180.0,
        y1: 170.0,
        x2: 180.0,
        y2: 215.0, // bloquea el centro (y=200), deja libre y=235..240
        kind: "wall".into(),
        open: false,
        ..Default::default()
    };
    assert!(can_observer_see_token(
        &observer,
        &big_target,
        &[partial_pillar],
        &grid
    ));

    // Guardia anti-bleed: un muro sólido completo impide ver al token aunque la huella se acerque al muro
    let full_wall = Wall {
        id: "w-full".into(),
        x1: 230.0,
        y1: 0.0,
        x2: 230.0,
        y2: 400.0,
        kind: "wall".into(),
        open: false,
        ..Default::default()
    };
    assert!(!can_observer_see_token(
        &observer,
        &big_target,
        &[full_wall],
        &grid
    ));
}

#[test]
fn geometry_invalid_coordinates_and_coincident_segments() {
    // Coordenadas, rangos y ángulos inválidos fallan cerrado
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!is_point_in_vision_range(bad, 0.0, 10.0, 10.0, 100.0));
        assert!(!is_point_in_vision_range(0.0, 0.0, 10.0, 10.0, bad));
        assert!(!is_point_in_vision_cone(0.0, 0.0, 10.0, 10.0, bad, 90.0));
        assert!(!is_point_in_vision_cone(0.0, 0.0, 10.0, 10.0, 0.0, bad));
        assert!(segment_blocked_by_walls(bad, 0.0, 10.0, 10.0, &[]));
        assert!(!line_of_sight_clear(0.0, 0.0, bad, 10.0, &[]));
    }

    let bad_wall = Wall {
        id: "w-nan".into(),
        x1: f64::NAN,
        y1: 0.0,
        x2: 100.0,
        y2: 0.0,
        kind: "wall".into(),
        open: false,
        ..Default::default()
    };
    assert!(segment_blocked_by_walls(0.0, 0.0, 50.0, 50.0, &[bad_wall]));

    // Segmentos colineales / coincidentes
    let wall_collinear = Wall {
        id: "w-col".into(),
        x1: 50.0,
        y1: 100.0,
        x2: 150.0,
        y2: 100.0,
        kind: "wall".into(),
        open: false,
        ..Default::default()
    };
    assert!(!line_of_sight_clear(
        0.0,
        100.0,
        200.0,
        100.0,
        std::slice::from_ref(&wall_collinear)
    ));
    assert!(!line_of_sight_clear(
        50.0,
        100.0,
        150.0,
        100.0,
        std::slice::from_ref(&wall_collinear)
    ));
    // Colineal pero disjunto: no bloquea
    assert!(line_of_sight_clear(
        200.0,
        100.0,
        300.0,
        100.0,
        &[wall_collinear]
    ));

    // Ventana y puerta abierta dejan pasar visión; puerta cerrada bloquea
    let window = Wall {
        id: "win".into(),
        x1: 100.0,
        y1: 0.0,
        x2: 100.0,
        y2: 200.0,
        kind: "window".into(),
        open: false,
        ..Default::default()
    };
    let open_door = Wall {
        id: "door-open".into(),
        x1: 100.0,
        y1: 0.0,
        x2: 100.0,
        y2: 200.0,
        kind: "door".into(),
        open: true,
        ..Default::default()
    };
    let closed_door = Wall {
        id: "door-closed".into(),
        x1: 100.0,
        y1: 0.0,
        x2: 100.0,
        y2: 200.0,
        kind: "door".into(),
        open: false,
        ..Default::default()
    };
    assert!(line_of_sight_clear(50.0, 100.0, 150.0, 100.0, &[window]));
    assert!(line_of_sight_clear(50.0, 100.0, 150.0, 100.0, &[open_door]));
    assert!(!line_of_sight_clear(
        50.0,
        100.0,
        150.0,
        100.0,
        &[closed_door]
    ));
}

#[tokio::test]
async fn dm_sees_all_and_player_never_receives_gm_or_hidden_layers_and_hide_name_preserved() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_layers", "mesa-s2a-layers").await;
    let room = state.get_existing_room("mesa-s2a-layers").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    // Limpiar tokens por defecto y sembrar escena controlada con niebla activa
    {
        room.tokens.write().await.clear();
        let mut fog = room.fog.write().await;
        fog.enabled = true;
        fog.explorer_mode = true;
    }
    state
        .db
        .save_fog("mesa-s2a-layers", &scene_id, true, true, &[]);

    let tok_own = make_token(
        "tok-own",
        "Exploradora",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    let mut tok_gm = make_token(
        "tok-gm",
        "Trampa Viva",
        "gm",
        "rivals",
        Some("__GM__"),
        110.0,
        100.0,
    );
    tok_gm.hide_name = true;
    let tok_hidden_layer = make_token(
        "tok-roof",
        "Francotirador Tejado",
        "roofs",
        "rivals",
        None,
        120.0,
        100.0,
    );
    let mut tok_masked = make_token(
        "tok-masked",
        "Lich Encapuchado",
        "rivals",
        "rivals",
        None,
        140.0,
        100.0,
    );
    tok_masked.hide_name = true;

    for t in [&tok_own, &tok_gm, &tok_hidden_layer, &tok_masked] {
        assert!(state.db.save_token("mesa-s2a-layers", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }
    room.layers_state.write().await.insert(
        "roofs".to_string(),
        vtt_server::protocol::LayerConfig {
            hidden: true,
            locked: false,
        },
    );
    let layers_snap = room.layers_state.read().await.clone();
    state
        .db
        .save_layers_state("mesa-s2a-layers", &scene_id, &layers_snap);

    let (dm_ws, dm_welcome) = connect_and_auth(&ws_base, "mesa-s2a-layers", &dm_tok).await;
    let (p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-layers", &p1_tok).await;

    // 1. DM recibe los 4 tokens completos
    let dm_tokens = dm_welcome["tokens"].as_array().unwrap();
    assert_eq!(dm_tokens.len(), 4);
    assert!(dm_tokens.iter().any(|t| t["id"] == "tok-gm"));
    assert!(dm_tokens.iter().any(|t| t["id"] == "tok-roof"));
    let dm_masked = dm_tokens.iter().find(|t| t["id"] == "tok-masked").unwrap();
    assert_eq!(dm_masked["label"], "Lich Encapuchado");

    // 2-5. Jugador recibe su propio token y tok-masked (en rango, con nombre anonimizado), NUNCA gm ni capa oculta
    let p1_tokens = p1_welcome["tokens"].as_array().unwrap();
    assert!(p1_tokens.iter().any(|t| t["id"] == "tok-own"));
    assert!(!p1_tokens.iter().any(|t| t["id"] == "tok-gm"));
    assert!(!p1_tokens.iter().any(|t| t["id"] == "tok-roof"));
    let p1_masked = p1_tokens.iter().find(|t| t["id"] == "tok-masked").unwrap();
    assert_eq!(p1_masked["label"], "Criatura desconocida");
    assert!(p1_masked["initiative"].is_null());

    let serialized_p1 = p1_welcome.to_string();
    assert!(!serialized_p1.contains("Trampa Viva"));
    assert!(!serialized_p1.contains("Francotirador Tejado"));
    assert!(!serialized_p1.contains("Lich Encapuchado"));

    drop(dm_ws);
    drop(p1_ws);
    server_handle.abort();
}

#[tokio::test]
async fn fog_spatial_range_angle_and_wall_semantics() {
    let (_tmp, state, ws_base, server_handle, _dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_spatial", "mesa-s2a-spatial").await;
    let room = state.get_existing_room("mesa-s2a-spatial").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    {
        let mut fog = room.fog.write().await;
        fog.enabled = true;
        fog.explorer_mode = false;
    }
    state
        .db
        .save_fog("mesa-s2a-spatial", &scene_id, true, false, &[]);

    // Observador con cono de 90° apuntando hacia arriba (-Y, rotation=0) y alcance 200 px
    let mut observer = make_token(
        "obs",
        "Vigía",
        "tokens",
        "players",
        Some(&p1_id),
        300.0,
        300.0,
    );
    observer.vision_range = 200.0;
    observer.vision_angle = 90.0;
    observer.rotation = 0.0;

    // Rival visible dentro de rango y dentro del cono superior
    let vis_in_cone = make_token(
        "r-vis",
        "Explorador Norte",
        "rivals",
        "rivals",
        None,
        300.0,
        180.0,
    );
    // Rival en rango pero fuera del cono (a la derecha +X)
    let out_of_cone = make_token(
        "r-angle",
        "Acechador Este",
        "rivals",
        "rivals",
        None,
        400.0,
        300.0,
    );
    // Rival en el cono pero fuera de alcance (y=50 -> distancia 250 > 200)
    let out_of_range = make_token(
        "r-far",
        "Arquero Lejano",
        "rivals",
        "rivals",
        None,
        300.0,
        50.0,
    );
    // Rival detrás de muro sólido
    let behind_wall = make_token(
        "r-wall",
        "Bandido Muro",
        "rivals",
        "rivals",
        None,
        230.0,
        180.0,
    );
    // Rival detrás de puerta cerrada
    let behind_closed_door = make_token(
        "r-door-c",
        "Guardia Puerta",
        "rivals",
        "rivals",
        None,
        370.0,
        180.0,
    );

    for t in [
        &observer,
        &vis_in_cone,
        &out_of_cone,
        &out_of_range,
        &behind_wall,
        &behind_closed_door,
    ] {
        assert!(state.db.save_token("mesa-s2a-spatial", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let walls = vec![
        Wall {
            id: "w-solid".into(),
            x1: 200.0,
            y1: 240.0,
            x2: 290.0,
            y2: 240.0,
            kind: "wall".into(),
            open: false,
            ..Default::default()
        },
        Wall {
            id: "w-door".into(),
            x1: 310.0,
            y1: 240.0,
            x2: 410.0,
            y2: 240.0,
            kind: "door".into(),
            open: false,
            ..Default::default()
        },
    ];
    *room.walls.write().await = walls.clone();
    state.db.save_walls("mesa-s2a-spatial", &scene_id, &walls);

    let (_p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-spatial", &p1_tok).await;
    let p1_ids: Vec<&str> = p1_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();

    assert!(p1_ids.contains(&"obs"));
    assert!(p1_ids.contains(&"r-vis"));
    assert!(!p1_ids.contains(&"r-angle"));
    assert!(!p1_ids.contains(&"r-far"));
    assert!(!p1_ids.contains(&"r-wall"));
    assert!(!p1_ids.contains(&"r-door-c"));

    // Ahora probar ventana y puerta abierta
    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-spatial", &_dm_tok).await;
    let (mut p1_ws2, _) = connect_and_auth(&ws_base, "mesa-s2a-spatial", &p1_tok).await;
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": "w-door" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws2, "walls_updated").await;
    let revealed = recv_json_of_type(&mut p1_ws2, "tokens_added").await;
    assert_eq!(revealed["tokens"][0]["id"], "r-door-c");

    // Ventana agregada en medio de LoS hacia r-vis NO oculta a r-vis
    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 290.0, "y1": 220.0, "x2": 310.0, "y2": 220.0, "kind": "window" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws2, "walls_updated").await;
    let extra = collect_messages_briefly(&mut p1_ws2, 200).await;
    assert_no_forbidden_reference(
        &extra,
        &["token_removed", "r-vis"],
        "ventana no debe bloquear visión",
    );

    server_handle.abort();
}

#[tokio::test]
async fn incremental_updates_and_movements_never_leak_hidden_tokens() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_incr", "mesa-s2a-incr").await;
    let room = state.get_existing_room("mesa-s2a-incr").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-incr", &scene_id, true, true, &[]);

    let mut pc = make_token(
        "pc-1",
        "Paladín",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    pc.initiative = Some(10);
    let mut rival = make_token(
        "riv-1",
        "Sombra Oculta",
        "rivals",
        "rivals",
        None,
        900.0,
        900.0,
    );
    rival.initiative = Some(22);

    for t in [&pc, &rival] {
        assert!(state.db.save_token("mesa-s2a-incr", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-incr", &dm_tok).await;
    let (mut p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-incr", &p1_tok).await;
    assert_eq!(p1_welcome["tokens"].as_array().unwrap().len(), 1);
    assert_eq!(p1_welcome["tokens"][0]["id"], "pc-1");

    // 10 & 16: UpdateToken, GroupHpAdjust, MoveToken fuera de rango, NextTurn sobre rival oculto -> CERO filtración a P1
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": "riv-1", "hp": 12 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "group_hp_adjust", "token_ids": ["riv-1"], "delta": -4 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "tokens_updated").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "riv-1", "x": 850.0, "y": 850.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_moved").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_turn = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_turn["active_turn_id"], "riv-1");
    let p1_silent_turn = collect_messages_briefly(&mut p1_ws, 200).await;
    assert_no_forbidden_reference(
        &p1_silent_turn,
        &["turn_updated", "riv-1"],
        "turno inicial de rival oculto no debe emitir turn_updated al jugador",
    );

    // TokensMoved en lote con pc-1 (visible) y riv-1 (oculto) -> P1 recibe solo pc-1
    dm_ws
        .send(Message::Text(
            json!({
                "type": "move_tokens",
                "moves": [
                    { "id": "pc-1", "x": 110.0, "y": 100.0 },
                    { "id": "riv-1", "x": 820.0, "y": 820.0 }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let p1_batch_mv = recv_json_of_type(&mut p1_ws, "tokens_moved").await;
    let moves = p1_batch_mv["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0]["id"], "pc-1");

    let p1_msgs = collect_messages_briefly(&mut p1_ws, 200).await;
    assert_no_forbidden_reference(
        &p1_msgs,
        &["riv-1", "Sombra Oculta", "850", "820"],
        "actualizaciones incrementales sobre rival oculto",
    );

    // 11: Movimiento que HACE VISIBLE al rival -> P1 recibe token_added (sin fugar iniciativa rival) + turn_updated
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "riv-1", "x": 160.0, "y": 100.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_enter = recv_json_of_type(&mut p1_ws, "token_added").await;
    assert_eq!(p1_enter["token"]["id"], "riv-1");
    assert_eq!(p1_enter["token"]["x"], 160.0);
    assert!(p1_enter["token"]["initiative"].is_null());
    let p1_turn_enter = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(p1_turn_enter["active_turn_id"], "riv-1");

    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    // 12: Movimiento que OCULTA al rival -> P1 recibe token_removed + turn_updated null, NUNCA token_moved con nueva posición (777, 888)
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "riv-1", "x": 777.0, "y": 888.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_exit_mv = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(dm_exit_mv["x"], 777.0);

    let p1_exit = collect_messages_briefly(&mut p1_ws, 260).await;
    assert!(
        p1_exit
            .iter()
            .any(|m| m["type"] == "token_removed" && m["id"] == "riv-1"),
        "P1 debe recibir token_removed al salir de visión: {:?}",
        p1_exit
    );
    assert!(
        p1_exit
            .iter()
            .any(|m| m["type"] == "turn_updated" && m["active_turn_id"].is_null()),
        "P1 debe dejar de ver turno activo del rival oculto: {:?}",
        p1_exit
    );
    assert_no_forbidden_reference(
        &p1_exit,
        &["token_moved", "777", "888"],
        "salida de visión no debe filtrar nuevas coordenadas",
    );

    // RemoveToken sobre rival ya oculto tampoco filtra a P1
    dm_ws
        .send(Message::Text(
            json!({ "type": "remove_token", "id": "riv-1" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_removed").await;
    let p1_after_del = collect_messages_briefly(&mut p1_ws, 220).await;
    assert_no_forbidden_reference(
        &p1_after_del,
        &["riv-1"],
        "remove_token sobre rival oculto no debe notificarse a P1",
    );

    server_handle.abort();
}

#[tokio::test]
async fn fog_and_wall_mutations_update_visibility_in_realtime() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_mut", "mesa-s2a-mut").await;
    let room = state.get_existing_room("mesa-s2a-mut").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-mut", &scene_id, true, true, &[]);

    let pc = make_token(
        "pc",
        "Mago",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    let far_rival = make_token("riv-far", "Gárgola", "rivals", "rivals", None, 700.0, 100.0);
    let mid_rival = make_token("riv-mid", "Orco", "rivals", "rivals", None, 220.0, 100.0);
    for t in [&pc, &far_rival, &mid_rival] {
        assert!(state.db.save_token("mesa-s2a-mut", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-mut", &dm_tok).await;
    let (mut p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-mut", &p1_tok).await;
    let init_ids: Vec<&str> = p1_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(init_ids.contains(&"pc"));
    assert!(init_ids.contains(&"riv-mid"));
    assert!(!init_ids.contains(&"riv-far"));

    // 13a: RevealFog sobre riv-far -> fog_updated + tokens_added
    dm_ws
        .send(Message::Text(
            json!({ "type": "reveal_fog", "x": 700.0, "y": 100.0, "r": 80.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    let added = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    assert_eq!(added["tokens"][0]["id"], "riv-far");

    // 13b: ResetFog -> fog_updated + token_removed(riv-far)
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_fog" }).to_string().into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    let removed = recv_json_of_type(&mut p1_ws, "token_removed").await;
    assert_eq!(removed["id"], "riv-far");

    // 14a: AddWall bloqueando riv-mid -> walls_updated + token_removed(riv-mid)
    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 160.0, "y1": 0.0, "x2": 160.0, "y2": 200.0, "kind": "wall" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    let rem_mid = recv_json_of_type(&mut p1_ws, "token_removed").await;
    assert_eq!(rem_mid["id"], "riv-mid");

    // 14b: ClearWalls -> walls_updated + tokens_added(riv-mid)
    dm_ws
        .send(Message::Text(
            json!({ "type": "clear_walls" }).to_string().into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    let add_mid = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    assert_eq!(add_mid["tokens"][0]["id"], "riv-mid");

    // 13c: Desactivar niebla revela riv-far; reactivarla lo vuelve a ocultar
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": false, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    let add_far = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    assert_eq!(add_far["tokens"][0]["id"], "riv-far");

    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    let rem_far = recv_json_of_type(&mut p1_ws, "token_removed").await;
    assert_eq!(rem_far["id"], "riv-far");

    server_handle.abort();
}

#[tokio::test]
async fn scene_switch_resets_visibility_and_fog_disabled_preserves_public_behavior() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_scene", "mesa-s2a-scene").await;
    let room = state.get_existing_room("mesa-s2a-scene").await.unwrap();
    let scene1_id = room.active_scene_id.read().await.clone();

    // Escena 1: niebla desactivada (17), mensajes públicos funcionan normalmente
    room.tokens.write().await.clear();
    let pc1 = make_token(
        "pc-s1",
        "Pícaro",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    let mut far_npc = make_token(
        "npc-s1",
        "Bardo Lejano",
        "rivals",
        "rivals",
        None,
        950.0,
        950.0,
    );
    far_npc.initiative = Some(20);
    for t in [&pc1, &far_npc] {
        state.db.save_token("mesa-s2a-scene", &scene1_id, t);
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    // Escena 2: niebla activada, PC y rival fuera de rango
    let scene2 = state.db.create_scene("mesa-s2a-scene", "Mazmorra Oscura");
    state
        .db
        .save_fog("mesa-s2a-scene", &scene2.id, true, false, &[]);
    let pc2 = make_token(
        "pc-s2",
        "Pícaro",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    let hidden_boss = make_token(
        "boss-s2",
        "Dragón Blanco",
        "rivals",
        "rivals",
        None,
        800.0,
        800.0,
    );
    state.db.save_token("mesa-s2a-scene", &scene2.id, &pc2);
    state
        .db
        .save_token("mesa-s2a-scene", &scene2.id, &hidden_boss);
    *room.scenes.write().await = state.db.list_scenes("mesa-s2a-scene");

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-scene", &dm_tok).await;
    let (mut p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-scene", &p1_tok).await;

    // 17: Con niebla desactivada, npc-s1 lejano sí es visible en Welcome y mueve normalmente
    let w_ids: Vec<&str> = p1_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(w_ids.contains(&"npc-s1"));

    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "npc-s1", "x": 960.0, "y": 950.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let mv_s1 = recv_json_of_type(&mut p1_ws, "token_moved").await;
    assert_eq!(mv_s1["id"], "npc-s1");

    // 15: Cambiar a Escena 2 -> P1 NO conserva visibilidad de Escena 1 ni recibe boss-s2 fuera de rango
    dm_ws
        .send(Message::Text(
            json!({ "type": "switch_scene", "scene_id": scene2.id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_sw = recv_json_of_type(&mut dm_ws, "scene_switched").await;
    assert!(
        dm_sw["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "boss-s2")
    );

    let p1_sw = recv_json_of_type(&mut p1_ws, "scene_switched").await;
    let sw_ids: Vec<&str> = p1_sw["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(sw_ids.contains(&"pc-s2"));
    assert!(!sw_ids.contains(&"npc-s1"));
    assert!(!sw_ids.contains(&"boss-s2"));
    assert!(!p1_sw.to_string().contains("Dragón Blanco"));

    // Movimiento de boss-s2 en Escena 2 no se filtra a P1
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "boss-s2", "x": 790.0, "y": 790.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_moved").await;
    let p1_extra = collect_messages_briefly(&mut p1_ws, 200).await;
    assert_no_forbidden_reference(
        &p1_extra,
        &["boss-s2", "npc-s1", "790"],
        "escena 2 no debe heredar ni filtrar visibilidad",
    );

    server_handle.abort();
}

#[tokio::test]
async fn two_players_receive_independent_spatial_projections() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, p2_tok, p1_id, p2_id) =
        setup_room_with_two_players("s2a_2p", "mesa-s2a-2p").await;
    let room = state.get_existing_room("mesa-s2a-2p").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-2p", &scene_id, true, false, &[]);

    // Sala dividida por muro/puerta en x=300
    let mut tok_a = make_token(
        "tok-a",
        "Héroe Izquierda",
        "tokens",
        "players",
        Some(&p1_id),
        150.0,
        200.0,
    );
    tok_a.vision_range = 400.0;
    let mut tok_b = make_token(
        "tok-b",
        "Héroe Derecha",
        "tokens",
        "players",
        Some(&p2_id),
        450.0,
        200.0,
    );
    tok_b.vision_range = 400.0;
    let riv_left = make_token(
        "riv-l",
        "Goblin Izquierdo",
        "rivals",
        "rivals",
        None,
        150.0,
        120.0,
    );
    let riv_right = make_token(
        "riv-r",
        "Esqueleto Derecho",
        "rivals",
        "rivals",
        None,
        450.0,
        120.0,
    );

    for t in [&tok_a, &tok_b, &riv_left, &riv_right] {
        state.db.save_token("mesa-s2a-2p", &scene_id, t);
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }
    let door = Wall {
        id: "door-mid".into(),
        x1: 300.0,
        y1: 0.0,
        x2: 300.0,
        y2: 500.0,
        kind: "door".into(),
        open: false,
        ..Default::default()
    };
    *room.walls.write().await = vec![door.clone()];
    state.db.save_walls("mesa-s2a-2p", &scene_id, &[door]);

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-2p", &dm_tok).await;
    let (mut p1_ws, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-2p", &p1_tok).await;
    let (mut p2_ws, p2_welcome) = connect_and_auth(&ws_base, "mesa-s2a-2p", &p2_tok).await;

    let p1_ids: Vec<&str> = p1_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(p1_ids.contains(&"tok-a"));
    assert!(p1_ids.contains(&"riv-l"));
    assert!(!p1_ids.contains(&"tok-b"));
    assert!(!p1_ids.contains(&"riv-r"));

    let p2_ids: Vec<&str> = p2_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(p2_ids.contains(&"tok-b"));
    assert!(p2_ids.contains(&"riv-r"));
    assert!(!p2_ids.contains(&"tok-a"));
    assert!(!p2_ids.contains(&"riv-l"));

    // DM mueve riv-r: solo P2 recibe token_moved; P1 no recibe nada
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "riv-r", "x": 470.0, "y": 120.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p2_mv = recv_json_of_type(&mut p2_ws, "token_moved").await;
    assert_eq!(p2_mv["id"], "riv-r");
    let p1_silent = collect_messages_briefly(&mut p1_ws, 200).await;
    assert_no_forbidden_reference(
        &p1_silent,
        &["riv-r", "470"],
        "P1 no debe ver movimiento del lado derecho",
    );

    // DM abre puerta divisoria -> ambos jugadores reciben los tokens del otro lado en tiempo real
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": "door-mid" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    let p1_new = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    let p1_new_ids: Vec<&str> = p1_new["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(p1_new_ids.contains(&"tok-b"));
    assert!(p1_new_ids.contains(&"riv-r"));

    let _ = recv_json_of_type(&mut p2_ws, "walls_updated").await;
    let p2_new = recv_json_of_type(&mut p2_ws, "tokens_added").await;
    let p2_new_ids: Vec<&str> = p2_new["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert!(p2_new_ids.contains(&"tok-a"));
    assert!(p2_new_ids.contains(&"riv-l"));

    server_handle.abort();
}

#[test]
fn filter_for_player_suppresses_hidden_turn_and_redacts_welcome_round() {
    let player = SessionIdentity {
        session_id: "s-1".into(),
        room_id: "r-1".into(),
        player_id: "p-1".into(),
        player_name: "Jugador".into(),
        role: SessionRole::Player,
        authenticated: true,
        created_at: 1,
        expires_at: i64::MAX,
    };
    let layers = HashMap::new();
    let visible = HashSet::from(["tok-pc".to_string()]);

    // TurnUpdated de entidad oculta no debe proyectarse al jugador (fail-closed)
    let hidden_turn = ServerMessage::TurnUpdated {
        round: 4,
        active_turn_id: Some("tok-hidden".to_string()),
    };
    assert!(filter_for_player(&hidden_turn, &player, &layers, Some(&visible)).is_none());

    // TurnUpdated de entidad visible o limpieza explícita sí se proyecta
    let vis_turn = ServerMessage::TurnUpdated {
        round: 2,
        active_turn_id: Some("tok-pc".to_string()),
    };
    assert!(filter_for_player(&vis_turn, &player, &layers, Some(&visible)).is_some());

    // Welcome mientras el turno activo es de un token oculto en ronda 5 debe redactar round -> 1 y turn -> None
    let pc = make_token(
        "tok-pc",
        "Héroe",
        "tokens",
        "players",
        Some("p-1"),
        100.0,
        100.0,
    );
    let hidden = make_token(
        "tok-hidden",
        "Sombra",
        "rivals",
        "rivals",
        None,
        900.0,
        900.0,
    );
    let welcome = ServerMessage::Welcome {
        user_id: "p-1".into(),
        room_id: "r-1".into(),
        tokens: vec![pc, hidden],
        map_url: None,
        grid: GridConfig::default(),
        round: 5,
        active_turn_id: Some("tok-hidden".into()),
        fog_enabled: true,
        fog_explorer: false,
        fog_reveals: vec![],
        fog_memory: FogMemorySnapshot::default(),
        walls: vec![],
        templates: vec![],
        drawings: vec![],
        weather: "none".into(),
        ambient_light: "day".into(),
        props: vec![],
        pins: vec![],
        layers_state: HashMap::new(),
        camera_locked: false,
        spawn_zone: None,
        ambience: AmbientSettings::default(),
        audio: AudioState::default(),
        scenes: vec![],
        active_scene_id: "sc-1".into(),
        bestiary: vec![],
        campaign: CampaignInfo {
            id: "r-1".into(),
            name: "Mesa".into(),
            description: String::new(),
            has_gm_pin: false,
            scene_count: 1,
            private_notes: String::new(),
            allow_guest: false,
            disabled_manuals: vec![],
        },
        users: vec![],
        handouts: vec![],
    };
    match filter_for_player(&welcome, &player, &layers, None) {
        Some(ServerMessage::Welcome {
            round,
            active_turn_id,
            ..
        }) => {
            assert_eq!(round, 1);
            assert_eq!(active_turn_id, None);
        }
        other => panic!("Welcome inesperado: {:?}", other),
    }
}

#[tokio::test]
async fn hidden_turns_and_round_progression_never_leak_to_players() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, p2_tok, p1_id, p2_id) =
        setup_room_with_two_players("s2a_turns_mix", "mesa-s2a-turns-mix").await;
    let room = state.get_existing_room("mesa-s2a-turns-mix").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-turns-mix", &scene_id, true, false, &[]);

    // Orden por iniciativa: HiddenTop (25) -> PC1 (15) -> HiddenMid (10) -> HiddenLow (5)
    let mut h_top = make_token(
        "h-top",
        "Acechador 1",
        "rivals",
        "rivals",
        None,
        900.0,
        900.0,
    );
    h_top.initiative = Some(25);
    let mut pc1 = make_token(
        "pc-1",
        "Paladín",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    pc1.initiative = Some(15);
    let mut h_mid = make_token(
        "h-mid",
        "Acechador 2",
        "rivals",
        "rivals",
        None,
        920.0,
        920.0,
    );
    h_mid.initiative = Some(10);
    let mut h_low = make_token(
        "h-low",
        "Acechador 3",
        "rivals",
        "rivals",
        None,
        940.0,
        940.0,
    );
    h_low.initiative = Some(5);

    let mut pc2_obs = make_token(
        "pc-2",
        "Explorador 2",
        "tokens",
        "players",
        Some(&p2_id),
        120.0,
        100.0,
    );
    pc2_obs.initiative = None;

    for t in [&h_top, &pc1, &pc2_obs, &h_mid, &h_low] {
        assert!(state.db.save_token("mesa-s2a-turns-mix", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-turns-mix", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-turns-mix", &p1_tok).await;

    // 1. Inicio en turno oculto (h-top): DM recibe turn_updated real; P1 NO recibe evento
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t1 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t1["round"], 1);
    assert_eq!(dm_t1["active_turn_id"], "h-top");
    let p1_after_t1 = collect_messages_briefly(&mut p1_ws, 200).await;
    assert_no_forbidden_reference(
        &p1_after_t1,
        &["turn_updated", "h-top"],
        "turno oculto inicial no debe emitir turn_updated al jugador",
    );

    // 2. Transición oculto -> visible (pc-1): ambos reciben pc-1 en ronda 1
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t2 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t2["round"], 1);
    assert_eq!(dm_t2["active_turn_id"], "pc-1");
    let p1_t2 = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(p1_t2["round"], 1);
    assert_eq!(p1_t2["active_turn_id"], "pc-1");

    // 3. Transición visible -> oculto (h-mid): P1 recibe UNA sola limpieza (null) para no dejar resaltado pc-1
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t3 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t3["round"], 1);
    assert_eq!(dm_t3["active_turn_id"], "h-mid");
    let p1_t3 = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(p1_t3["round"], 1);
    assert_eq!(p1_t3["active_turn_id"], Value::Null);
    let p1_t3_extra = collect_messages_briefly(&mut p1_ws, 160).await;
    assert_no_forbidden_reference(
        &p1_t3_extra,
        &["turn_updated", "h-mid"],
        "no debe haber eventos extra ni fuga de h-mid",
    );

    // 4. Turnos ocultos sucesivos (h-low en r1, luego wrap a h-top en r2): P1 recibe CERO eventos
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t4 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t4["round"], 1);
    assert_eq!(dm_t4["active_turn_id"], "h-low");

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t5 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t5["round"], 2);
    assert_eq!(dm_t5["active_turn_id"], "h-top");

    let p1_hidden_chain = collect_messages_briefly(&mut p1_ws, 240).await;
    assert_no_forbidden_reference(
        &p1_hidden_chain,
        &["turn_updated", "h-low", "h-top"],
        "turnos ocultos sucesivos y cambio oculto de ronda no deben notificar al jugador",
    );

    // Un segundo jugador que conecta durante la ronda 2 oculta tampoco recibe round: 2 ni turno oculto
    let (mut p2_late_ws, p2_late_welcome) =
        connect_and_auth(&ws_base, "mesa-s2a-turns-mix", &p2_tok).await;
    assert_eq!(p2_late_welcome["round"], 1);
    assert_eq!(p2_late_welcome["active_turn_id"], Value::Null);

    // 5. Reanudación de turno visible (pc-1 en ronda 2): DM y p1_ws reciben ronda 2, pc-1; p2_late empieza en ronda pública 1
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_t6 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_t6["round"], 2);
    assert_eq!(dm_t6["active_turn_id"], "pc-1");

    let p1_t6 = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(p1_t6["round"], 2);
    assert_eq!(p1_t6["active_turn_id"], "pc-1");

    let p2_late_t6 = recv_json_of_type(&mut p2_late_ws, "turn_updated").await;
    assert_eq!(p2_late_t6["round"], 1);
    assert_eq!(p2_late_t6["active_turn_id"], "pc-1");

    server_handle.abort();
}

#[tokio::test]
async fn hidden_only_rounds_do_not_inflate_round_and_fog_off_combat_works() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_rounds", "mesa-s2a-rounds").await;
    let room = state.get_existing_room("mesa-s2a-rounds").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-rounds", &scene_id, true, false, &[]);

    let mut h1 = make_token("h-1", "Espectro A", "rivals", "rivals", None, 900.0, 900.0);
    h1.initiative = Some(20);
    let mut h2 = make_token("h-2", "Espectro B", "rivals", "rivals", None, 950.0, 950.0);
    h2.initiative = Some(10);
    // PC inicialmente sin iniciativa para simular rondas puramente ocultas 1 -> 2 -> 3
    let mut pc = make_token(
        "pc-late",
        "Clériga",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    pc.initiative = None;

    for t in [&h1, &h2, &pc] {
        assert!(state.db.save_token("mesa-s2a-rounds", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-rounds", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-rounds", &p1_tok).await;

    // Avanzar 5 turnos entre h1 y h2 -> DM llega a Ronda 3; P1 no recibe ningún turn_updated
    let expected_dm = [(1, "h-1"), (1, "h-2"), (2, "h-1"), (2, "h-2"), (3, "h-1")];
    for (exp_r, exp_id) in expected_dm {
        dm_ws
            .send(Message::Text(
                json!({ "type": "next_turn" }).to_string().into(),
            ))
            .await
            .unwrap();
        let dm_ev = recv_json_of_type(&mut dm_ws, "turn_updated").await;
        assert_eq!(dm_ev["round"], exp_r);
        assert_eq!(dm_ev["active_turn_id"], exp_id);
    }
    let p1_silent = collect_messages_briefly(&mut p1_ws, 240).await;
    assert_no_forbidden_reference(
        &p1_silent,
        &["turn_updated", "h-1", "h-2"],
        "rondas exclusivamente ocultas no deben emitir turn_updated al jugador",
    );

    // Ahora PC entra a iniciativa (init 5) y toma su primer turno en ronda interna 3 -> P1 ve ronda pública 1 (sin salto a 3)
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": "pc-late", "initiative": 5 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_h2 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_h2["round"], 3);
    assert_eq!(dm_h2["active_turn_id"], "h-2");

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_pc = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_pc["round"], 3);
    assert_eq!(dm_pc["active_turn_id"], "pc-late");

    let p1_pc = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(p1_pc["round"], 1);
    assert_eq!(p1_pc["active_turn_id"], "pc-late");

    // 7. Regresión con niebla desactivada: reinicio y avance normal de combate funciona para todos los tokens públicos
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_combat" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_rst = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    let p1_rst = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(dm_rst["round"], 1);
    assert_eq!(dm_rst["active_turn_id"], Value::Null);
    assert_eq!(p1_rst["round"], 1);
    assert_eq!(p1_rst["active_turn_id"], Value::Null);

    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": false, "explorer_mode": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    for (exp_r, exp_id) in [(1, "h-1"), (1, "h-2"), (1, "pc-late"), (2, "h-1")] {
        dm_ws
            .send(Message::Text(
                json!({ "type": "next_turn" }).to_string().into(),
            ))
            .await
            .unwrap();
        let dm_ev = recv_json_of_type(&mut dm_ws, "turn_updated").await;
        let p1_ev = recv_json_of_type(&mut p1_ws, "turn_updated").await;
        assert_eq!(dm_ev["round"], exp_r);
        assert_eq!(dm_ev["active_turn_id"], exp_id);
        assert_eq!(p1_ev["round"], exp_r);
        assert_eq!(p1_ev["active_turn_id"], exp_id);
    }

    server_handle.abort();
}

#[test]
fn turn_updated_without_snapshot_never_leaks_internal_round_or_hidden_turns() {
    fn expect_turn_updates(msgs: Vec<ServerMessage>) -> Vec<(u32, Option<String>)> {
        msgs.into_iter()
            .map(|m| match m {
                ServerMessage::TurnUpdated {
                    round,
                    active_turn_id,
                } => (round, active_turn_id),
                other => panic!("mensaje inesperado distinto de TurnUpdated: {:?}", other),
            })
            .collect()
    }

    let player = SessionIdentity {
        session_id: "s-p1".into(),
        room_id: "r-1".into(),
        player_id: "p-1".into(),
        player_name: "Jugador".into(),
        role: SessionRole::Player,
        authenticated: true,
        created_at: 1,
        expires_at: i64::MAX,
    };
    let dm = SessionIdentity {
        session_id: "s-dm".into(),
        room_id: "r-1".into(),
        player_id: "dm-1".into(),
        player_name: "DM".into(),
        role: SessionRole::Dm,
        authenticated: true,
        created_at: 1,
        expires_at: i64::MAX,
    };
    let layers = HashMap::new();
    let visible = HashSet::from(["tok-pc".to_string()]);

    // 1. filter_for_player sin estado no debe filtrar round > 1 con active_turn_id = None
    let leak_probe = ServerMessage::TurnUpdated {
        round: 5,
        active_turn_id: None,
    };
    assert!(filter_for_player(&leak_probe, &player, &layers, Some(&visible)).is_none());
    assert_eq!(
        expect_turn_updates(
            filter_for_player(&leak_probe, &dm, &layers, Some(&visible))
                .into_iter()
                .collect()
        ),
        vec![(5, None)]
    );
    let explicit_reset = ServerMessage::TurnUpdated {
        round: 1,
        active_turn_id: None,
    };
    assert_eq!(
        expect_turn_updates(
            filter_for_player(&explicit_reset, &player, &layers, Some(&visible))
                .into_iter()
                .collect()
        ),
        vec![(1, None)]
    );

    // 2. filter_broadcast_for_player sin snapshot (event.visibility_snapshot == None):
    //    jugador inactivo no debe recibir TurnUpdated { round: 5, active_turn_id: None }
    let mut known_idle = visible.clone();
    let mut view_idle = PlayerCombatView::default();
    let probe_broadcast = RoomBroadcast::public(ServerMessage::TurnUpdated {
        round: 5,
        active_turn_id: None,
    });
    assert!(probe_broadcast.visibility_snapshot.is_none());
    assert!(
        filter_broadcast_for_player(&probe_broadcast, &player, &mut known_idle, &mut view_idle)
            .is_empty()
    );
    let mut dm_known = HashSet::new();
    let mut dm_view = PlayerCombatView::default();
    assert_eq!(
        expect_turn_updates(filter_broadcast_for_player(
            &probe_broadcast,
            &dm,
            &mut dm_known,
            &mut dm_view
        )),
        vec![(5, None)]
    );

    // 3. Con turno visible activo (public_round: 2), TurnUpdated { round: 5, active_turn_id: None } sin snapshot
    //    limpia usando la ronda pública (2), nunca la ronda interna (5), y no repite señales luego
    let mut known = HashSet::from(["tok-pc".to_string()]);
    let mut view = PlayerCombatView {
        public_round: 2,
        active_turn_id: Some("tok-pc".to_string()),
        last_seen_internal_round: Some(2),
        last_emitted_round: Some(2),
    };
    let cleared = filter_broadcast_for_player(&probe_broadcast, &player, &mut known, &mut view);
    assert_eq!(expect_turn_updates(cleared), vec![(2, None)]);
    assert_eq!(view.active_turn_id, None);
    assert_eq!(view.public_round, 2);

    let probe_round_6 = RoomBroadcast::public(ServerMessage::TurnUpdated {
        round: 6,
        active_turn_id: None,
    });
    assert!(filter_broadcast_for_player(&probe_round_6, &player, &mut known, &mut view).is_empty());

    // 4. Turno oculto sin snapshot después de un turno visible: limpia una vez sin filtrar ID ni ronda interna,
    //    incluso si event.visible_token_ids traía visibilidad de capa más amplia que known_visible_tokens
    let mut view_active = PlayerCombatView {
        public_round: 2,
        active_turn_id: Some("tok-pc".to_string()),
        last_seen_internal_round: Some(2),
        last_emitted_round: Some(2),
    };
    let wider_layer_vis = HashSet::from(["tok-pc".to_string(), "tok-hidden".to_string()]);
    let hidden_no_snap = RoomBroadcast::with_visible_tokens(
        ServerMessage::TurnUpdated {
            round: 3,
            active_turn_id: Some("tok-hidden".to_string()),
        },
        HashMap::new(),
        wider_layer_vis,
    );
    let out_h1 =
        filter_broadcast_for_player(&hidden_no_snap, &player, &mut known, &mut view_active);
    assert_eq!(expect_turn_updates(out_h1), vec![(2, None)]);
    assert_eq!(
        expect_turn_updates(filter_broadcast_for_player(
            &hidden_no_snap,
            &dm,
            &mut dm_known,
            &mut dm_view
        )),
        vec![(3, Some("tok-hidden".to_string()))]
    );

    // Segundo turno oculto consecutivo sin snapshot: 0 mensajes (sin señales repetidas)
    let hidden_no_snap_2 = RoomBroadcast::public(ServerMessage::TurnUpdated {
        round: 4,
        active_turn_id: Some("tok-hidden-2".to_string()),
    });
    assert!(
        filter_broadcast_for_player(&hidden_no_snap_2, &player, &mut known, &mut view_active)
            .is_empty()
    );

    // Al volver a un turno visible sin snapshot en internal_round = 5, public_round avanza +1 (de 2 a 3)
    let visible_again = RoomBroadcast::public(ServerMessage::TurnUpdated {
        round: 5,
        active_turn_id: Some("tok-pc".to_string()),
    });
    assert_eq!(
        expect_turn_updates(filter_broadcast_for_player(
            &visible_again,
            &player,
            &mut known,
            &mut view_active
        )),
        vec![(3, Some("tok-pc".to_string()))]
    );
}

#[tokio::test]
async fn reconnect_during_visible_turn_and_fog_off_preserve_combat_rounds() {
    let (_tmp, state, ws_base, server_handle, dm_tok, p1_tok, _p2_tok, p1_id, _p2_id) =
        setup_room_with_two_players("s2a_reconn", "mesa-s2a-reconn").await;
    let room = state.get_existing_room("mesa-s2a-reconn").await.unwrap();
    let scene_id = room.active_scene_id.read().await.clone();

    room.tokens.write().await.clear();
    room.fog.write().await.enabled = true;
    state
        .db
        .save_fog("mesa-s2a-reconn", &scene_id, true, false, &[]);

    let mut pc1 = make_token(
        "pc-1",
        "Guerrero",
        "tokens",
        "players",
        Some(&p1_id),
        100.0,
        100.0,
    );
    pc1.initiative = Some(20);
    let mut r_hidden = make_token(
        "r-hidden",
        "Asesino Oculto",
        "rivals",
        "rivals",
        None,
        900.0,
        900.0,
    );
    r_hidden.initiative = Some(15);
    let mut pc2 = make_token(
        "pc-2",
        "Clérigo",
        "tokens",
        "players",
        Some(&p1_id),
        140.0,
        100.0,
    );
    pc2.initiative = Some(10);

    for t in [&pc1, &r_hidden, &pc2] {
        assert!(state.db.save_token("mesa-s2a-reconn", &scene_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (mut dm_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-reconn", &dm_tok).await;
    let (mut p1_ws, _) = connect_and_auth(&ws_base, "mesa-s2a-reconn", &p1_tok).await;

    // Avanzar combate hasta Ronda 2 en pc-1 (orden: pc-1 -> r-hidden -> pc-2 -> [R2] pc-1)
    for (exp_round, exp_id) in [(1, "pc-1"), (1, "r-hidden"), (1, "pc-2"), (2, "pc-1")] {
        dm_ws
            .send(Message::Text(
                json!({ "type": "next_turn" }).to_string().into(),
            ))
            .await
            .unwrap();
        let dm_ev = recv_json_of_type(&mut dm_ws, "turn_updated").await;
        assert_eq!(dm_ev["round"], exp_round);
        assert_eq!(dm_ev["active_turn_id"], exp_id);
        let p1_ev = recv_json_of_type(&mut p1_ws, "turn_updated").await;
        if exp_id == "r-hidden" {
            assert_eq!(p1_ev["round"], 1);
            assert_eq!(p1_ev["active_turn_id"], Value::Null);
        } else {
            assert_eq!(p1_ev["round"], exp_round);
            assert_eq!(p1_ev["active_turn_id"], exp_id);
        }
    }

    // Desconectar y reconectar durante el turno visible pc-1 en ronda 2
    drop(p1_ws);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let (mut p1_reconn, p1_welcome) = connect_and_auth(&ws_base, "mesa-s2a-reconn", &p1_tok).await;
    assert_eq!(p1_welcome["round"], 2);
    assert_eq!(p1_welcome["active_turn_id"], "pc-1");

    // Continuar combate tras reconectar: r-hidden limpia sin revelar ID, pc-2 sigue en ronda 2, pc-1 pasa a ronda 3
    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_r2_h = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(dm_r2_h["round"], 2);
    assert_eq!(dm_r2_h["active_turn_id"], "r-hidden");
    let p1_r2_clear = recv_json_of_type(&mut p1_reconn, "turn_updated").await;
    assert_eq!(p1_r2_clear["round"], 2);
    assert_eq!(p1_r2_clear["active_turn_id"], Value::Null);

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_r2_pc2 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    let p1_r2_pc2 = recv_json_of_type(&mut p1_reconn, "turn_updated").await;
    assert_eq!(dm_r2_pc2["round"], 2);
    assert_eq!(dm_r2_pc2["active_turn_id"], "pc-2");
    assert_eq!(p1_r2_pc2["round"], 2);
    assert_eq!(p1_r2_pc2["active_turn_id"], "pc-2");

    dm_ws
        .send(Message::Text(
            json!({ "type": "next_turn" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_r3_pc1 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    let p1_r3_pc1 = recv_json_of_type(&mut p1_reconn, "turn_updated").await;
    assert_eq!(dm_r3_pc1["round"], 3);
    assert_eq!(dm_r3_pc1["active_turn_id"], "pc-1");
    assert_eq!(p1_r3_pc1["round"], 3);
    assert_eq!(p1_r3_pc1["active_turn_id"], "pc-1");

    // Combate normal con niebla desactivada conserva rondas reales (1 -> 2 -> 3)
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": false, "explorer_mode": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    let _ = recv_json_of_type(&mut p1_reconn, "fog_updated").await;
    dm_ws
        .send(Message::Text(
            json!({ "type": "reset_combat" }).to_string().into(),
        ))
        .await
        .unwrap();
    let dm_rst = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    let p1_rst = recv_json_of_type(&mut p1_reconn, "turn_updated").await;
    assert_eq!(dm_rst["round"], 1);
    assert_eq!(p1_rst["round"], 1);
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_reconn).await;

    for (exp_round, exp_id) in [
        (1, "pc-1"),
        (1, "r-hidden"),
        (1, "pc-2"),
        (2, "pc-1"),
        (2, "r-hidden"),
        (2, "pc-2"),
        (3, "pc-1"),
    ] {
        dm_ws
            .send(Message::Text(
                json!({ "type": "next_turn" }).to_string().into(),
            ))
            .await
            .unwrap();
        let dm_ev = recv_json_of_type(&mut dm_ws, "turn_updated").await;
        let p1_ev = recv_json_of_type(&mut p1_reconn, "turn_updated").await;
        assert_eq!(dm_ev["round"], exp_round);
        assert_eq!(dm_ev["active_turn_id"], exp_id);
        assert_eq!(p1_ev["round"], exp_round);
        assert_eq!(p1_ev["active_turn_id"], exp_id);
    }

    server_handle.abort();
}
