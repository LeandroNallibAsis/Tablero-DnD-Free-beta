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
use vtt_server::{
    build_router,
    db::Db,
    protocol::{
        AssetFolder, AssetItem, CharacterSheet, CompanionEntry, Handout, MonsterTemplate, Token,
    },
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

async fn assert_no_broadcast_of_type<S>(ws_rx: &mut S, forbidden_types: &[&str])
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(220);
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {
        if let Message::Text(txt) = msg {
            let v: Value = serde_json::from_str(&txt).unwrap();
            let ty = v["type"].as_str().unwrap_or("");
            assert!(
                !forbidden_types.contains(&ty),
                "se filtró mensaje prohibido '{}' para el destinatario: {}",
                ty,
                v
            );
        }
    }
}

fn make_token(id: &str, label: &str, layer: &str, team: &str, owner: Option<&str>) -> Token {
    Token {
        id: id.to_string(),
        label: label.to_string(),
        x: 150.0,
        y: 180.0,
        color: "#ef4444".to_string(),
        size: 1,
        layer: layer.to_string(),
        hp: 30,
        max_hp: 30,
        ac: 15,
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

#[tokio::test]
async fn room_isolation_db_and_ws_block_cross_room_scenes_tokens_and_handouts() {
    let tmp = TempDbFile::new("s1c_room_iso");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st_a, camp_a) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Alfa",
            "room_id": "sala-a",
            "gm_secret": "ClaveAlfa2026!",
            "host_name": "DMAlfa"
        })),
    )
    .await;
    assert_eq!(st_a, StatusCode::CREATED);
    let dm_a_tok = camp_a["session_token"].as_str().unwrap().to_string();

    let (st_b, camp_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Beta",
            "room_id": "sala-b",
            "gm_secret": "ClaveBeta2026!",
            "host_name": "DMBeta"
        })),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let dm_b_tok = camp_b["session_token"].as_str().unwrap().to_string();

    // Crear escena adicional y recursos protegidos en sala-b
    let room_a_loaded = state.db.load_existing_room("sala-a").unwrap();
    let scene_a1_id = room_a_loaded.active_scene_id.clone();

    let scene_b2 = state.db.create_scene("sala-b", "Cámara Secreta Beta");
    let scene_b2_id = scene_b2.id.clone();
    assert!(state.db.save_map("sala-b", &scene_b2_id, Some("/maps/beta-secret.png")));

    let tok_b = make_token("tok-b-secret", "Guardia Beta", "tokens", "rivals", None);
    assert!(state.db.save_token("sala-b", &scene_b2_id, &tok_b));

    let handout_b = Handout {
        id: "handout-b-1".to_string(),
        folder: "Secretos".to_string(),
        title: "Pacto Beta".to_string(),
        content: "Contenido confidencial de Sala B".to_string(),
        image_url: None,
        visible_to_players: false,
        updated_at: 100,
    };
    assert!(state.db.upsert_handout("sala-b", &handout_b));

    // 1. Aislamiento directo en capa DB (sin efectos secundarios ni sobrescritura cross-room)
    assert!(state.db.load_scene_for_room("sala-a", &scene_b2_id).is_none());
    assert!(!state.db.set_active_scene("sala-a", &scene_b2_id));
    assert!(state
        .db
        .clone_scene("sala-a", &scene_b2_id, "Clon Ilegal")
        .is_none());
    assert!(!state
        .db
        .save_map("sala-a", &scene_b2_id, Some("/evil.png")));
    assert!(!state.db.save_token("sala-a", &scene_b2_id, &tok_b));

    let hijack_tok = make_token("tok-b-secret", "Secuestro", "tokens", "players", None);
    assert!(!state.db.save_token("sala-a", &scene_a1_id, &hijack_tok));
    assert!(!state.db.delete_token("sala-a", "tok-b-secret"));
    assert!(state.db.delete_scene("sala-a", &scene_b2_id).is_none());

    let hijack_handout = Handout {
        id: "handout-b-1".to_string(),
        folder: "Robo".to_string(),
        title: "Robado".to_string(),
        content: "Sobrescrito".to_string(),
        image_url: None,
        visible_to_players: true,
        updated_at: 200,
    };
    assert!(!state.db.upsert_handout("sala-a", &hijack_handout));

    // Verificar estado intacto de sala-b en SQLite
    let loaded_b2 = state.db.load_scene_for_room("sala-b", &scene_b2_id).unwrap();
    assert_eq!(loaded_b2.map_url.as_deref(), Some("/maps/beta-secret.png"));
    assert!(loaded_b2.tokens.contains_key("tok-b-secret"));
    let handouts_b = state.db.list_handouts("sala-b");
    assert_eq!(handouts_b.len(), 1);
    assert_eq!(handouts_b[0].title, "Pacto Beta");

    // 2. Aislamiento en WebSocket: DM de sala-a intenta operar sobre IDs de sala-b
    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_a_ws, _) = connect_async(format!("{}/sala-a", ws_base)).await.unwrap();
    dm_a_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_a_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_a_ws, "welcome").await;

    let (mut dm_b_ws, _) = connect_async(format!("{}/sala-b", ws_base)).await.unwrap();
    dm_b_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_b_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_b_ws, "welcome").await;

    // Intento de SwitchScene hacia scene_b2 desde sala-a
    dm_a_ws
        .send(Message::Text(
            json!({ "type": "switch_scene", "scene_id": scene_b2_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_sw = recv_json_of_type(&mut dm_a_ws, "auth_error").await;
    assert_eq!(err_sw["code"], "not_found");
    assert_no_broadcast_of_type(&mut dm_a_ws, &["scene_switched", "scenes_updated"]).await;
    assert_no_broadcast_of_type(&mut dm_b_ws, &["scene_switched", "scenes_updated"]).await;

    // Intento de DeleteScene hacia scene_b2 desde sala-a
    dm_a_ws
        .send(Message::Text(
            json!({ "type": "delete_scene", "scene_id": scene_b2_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let err_del = recv_json_of_type(&mut dm_a_ws, "auth_error").await;
    assert_eq!(err_del["code"], "not_found");
    assert_no_broadcast_of_type(&mut dm_b_ws, &["scene_switched", "scenes_updated"]).await;

    // Escena y tokens de sala-b siguen íntegros en SQLite
    let still_b2 = state.db.load_scene_for_room("sala-b", &scene_b2_id).unwrap();
    assert!(still_b2.tokens.contains_key("tok-b-secret"));

    // Intento de UpsertHandout con ID de sala-b desde sala-a
    dm_a_ws
        .send(Message::Text(
            json!({
                "type": "upsert_handout",
                "handout": {
                    "id": "handout-b-1",
                    "folder": "General",
                    "title": "Hijack",
                    "content": "No autorizado",
                    "image_url": null,
                    "visible_to_players": true,
                    "updated_at": 0
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_ho = recv_json_of_type(&mut dm_a_ws, "auth_error").await;
    assert_eq!(err_ho["code"], "forbidden");
    assert_no_broadcast_of_type(&mut dm_a_ws, &["handouts_updated"]).await;
    assert_no_broadcast_of_type(&mut dm_b_ws, &["handouts_updated"]).await;
    assert_eq!(state.db.list_handouts("sala-b")[0].title, "Pacto Beta");

    // Verificar que DM de sala-b sí puede operar legítimamente su propia escena
    dm_b_ws
        .send(Message::Text(
            json!({ "type": "switch_scene", "scene_id": scene_b2_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let sw_ok = recv_json_of_type(&mut dm_b_ws, "scene_switched").await;
    assert_eq!(sw_ok["active_scene_id"], scene_b2_id);

    server_handle.abort();
}

#[tokio::test]
async fn dm_private_data_never_reaches_players_over_ws_or_rest() {
    let tmp = TempDbFile::new("s1c_priv_data");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st_c, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Privada",
            "room_id": "mesa-priv",
            "gm_secret": "ClavePriv2026!",
            "host_name": "DMPriv"
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    // Invitar dos jugadores (P1 y P2)
    let (_, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-priv/invites",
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
        Some(json!({ "room_id": "mesa-priv", "invite_code": code, "user_name": "Jugador1" })),
    )
    .await;
    let p1_tok = p1_join["session_token"].as_str().unwrap().to_string();
    let p1_id = p1_join["player_id"].as_str().unwrap().to_string();

    let (_, p2_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "mesa-priv", "invite_code": code, "user_name": "Jugador2" })),
    )
    .await;
    let p2_id = p2_join["player_id"].as_str().unwrap().to_string();

    // Preparar datos privados DM en DB y Room antes de conectar
    state.db.update_campaign(
        "mesa-priv",
        "Mesa Privada",
        "Descripción pública",
        None,
        Some("El traidor es el alcalde"),
        Some(false),
        None,
    );
    state.db.upsert_handout(
        "mesa-priv",
        &Handout {
            id: "ho-priv".into(),
            folder: "Trama".into(),
            title: "Plan del Villano".into(),
            content: "Secreto exclusivo DM".into(),
            image_url: None,
            visible_to_players: false,
            updated_at: 10,
        },
    );
    state.db.upsert_handout(
        "mesa-priv",
        &Handout {
            id: "ho-pub".into(),
            folder: "Pistas".into(),
            title: "Carta Pública".into(),
            content: "Visible a la mesa".into(),
            image_url: None,
            visible_to_players: true,
            updated_at: 11,
        },
    );
    state.db.save_monster(&MonsterTemplate {
        id: "mon-custom".into(),
        name: "Sombra Secreta".into(),
        creature_type: "No-muerto".into(),
        cr: "7".into(),
        xp: 2900,
        size: 1,
        color: "#000000".into(),
        avatar: None,
        ac: 17,
        hp_avg: 95,
        hp_formula: "10d8+50".into(),
        speed: 40,
        darkvision_ft: 120,
        str: 10,
        dex: 18,
        con: 16,
        int: 14,
        wis: 14,
        cha: 16,
        traits: "Incorpóreo".into(),
        actions: Vec::new(),
        is_builtin: false,
    });

    // Carpeta y assets privados/públicos en REST
    state.db.save_asset_folder(&AssetFolder {
        id: "fld-priv".into(),
        name: "Bóveda DM".into(),
        category: "all".into(),
        visibility: "private".into(),
    });
    state.db.save_asset_folder(&AssetFolder {
        id: "fld-pub".into(),
        name: "Pública".into(),
        category: "all".into(),
        visibility: "public".into(),
    });
    state.db.save_asset(&AssetItem {
        id: "ast-priv".into(),
        name: "Jefe Final".into(),
        category: "token".into(),
        url: "/secret-boss.png".into(),
        folder: "Pública".into(),
        visibility: "private".into(),
        tags: Vec::new(),
        created_at: 1,
    });
    state.db.save_asset(&AssetItem {
        id: "ast-pub-in-priv-folder".into(),
        name: "Mapa en Bóveda".into(),
        category: "map".into(),
        url: "/vault-map.png".into(),
        folder: "Bóveda DM".into(),
        visibility: "public".into(),
        tags: Vec::new(),
        created_at: 2,
    });
    state.db.save_asset(&AssetItem {
        id: "ast-pub".into(),
        name: "Antorcha".into(),
        category: "prop".into(),
        url: "/torch.png".into(),
        folder: "Pública".into(),
        visibility: "public".into(),
        tags: Vec::new(),
        created_at: 3,
    });

    // Verificar filtrado REST de assets y carpetas
    let (st_dm_a, dm_assets) = http_json(&app, Method::GET, "/api/assets", Some(&dm_tok), None).await;
    assert_eq!(st_dm_a, StatusCode::OK);
    let dm_asset_ids: Vec<&str> = dm_assets
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert!(dm_asset_ids.contains(&"ast-priv"));
    assert!(dm_asset_ids.contains(&"ast-pub-in-priv-folder"));
    assert!(dm_asset_ids.contains(&"ast-pub"));

    for bearer_opt in [Some(p1_tok.as_str()), None] {
        let (st_pa, p_assets) = http_json(&app, Method::GET, "/api/assets", bearer_opt, None).await;
        assert_eq!(st_pa, StatusCode::OK);
        let p_ids: Vec<&str> = p_assets
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap())
            .collect();
        assert!(!p_ids.contains(&"ast-priv"));
        assert!(!p_ids.contains(&"ast-pub-in-priv-folder"));
        assert!(p_ids.contains(&"ast-pub"));

        let (st_pf, p_folders) =
            http_json(&app, Method::GET, "/api/asset-folders", bearer_opt, None).await;
        assert_eq!(st_pf, StatusCode::OK);
        let f_ids: Vec<&str> = p_folders
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        assert!(!f_ids.contains(&"fld-priv"));
        assert!(f_ids.contains(&"fld-pub"));
    }

    // Crear segunda escena secreta y tokens/elementos en Room
    let _scene_2 = state.db.create_scene("mesa-priv", "Guarida Final Secreta");
    let room = state.get_existing_room("mesa-priv").await.unwrap();
    {
        let mut sc = room.scenes.write().await;
        *sc = state.db.list_scenes("mesa-priv");
    }
    let scene_1_id = room.active_scene_id.read().await.clone();

    let mut tok_p1 = make_token("tok-p1", "Héroe 1", "tokens", "players", Some(&p1_id));
    tok_p1.sheet.notes = "Secreto personal de P1".to_string();
    tok_p1.initiative = Some(10);

    let mut tok_p2 = make_token("tok-p2", "Héroe 2", "tokens", "players", Some(&p2_id));
    tok_p2.sheet.notes = "Secreto privado de P2".to_string();
    tok_p2.sheet.companions = vec![CompanionEntry {
        id: "comp-1".into(),
        name: "Búho".into(),
        creature_type: "Bestia".into(),
        hp: 5,
        max_hp: 5,
        ac: 11,
        size: 1,
        color: "#8b5cf6".into(),
        avatar: None,
        notes: "Nota privada compañero P2".into(),
    }];
    tok_p2.initiative = Some(8);

    let mut tok_gm = make_token("tok-gm", "Asesino Oculto", "gm", "rivals", Some("__GM__"));
    tok_gm.initiative = Some(30);
    tok_gm.sheet.notes = "Ataque sorpresa letal".into();

    let mut tok_mystery = make_token("tok-mystery", "Lich Rey", "rivals", "rivals", None);
    tok_mystery.hide_name = true;
    tok_mystery.patrol_id = Some("patrol-boss".into());
    tok_mystery.sheet.notes = "Debilidad: luz solar".into();
    tok_mystery.initiative = Some(5);

    for t in [&tok_p1, &tok_p2, &tok_gm, &tok_mystery] {
        assert!(state.db.save_token("mesa-priv", &scene_1_id, t));
        room.tokens.write().await.insert(t.id.clone(), t.clone());
    }

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;
    let (mut dm_ws, _) = connect_async(format!("{}/mesa-priv", ws_base)).await.unwrap();
    dm_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _dm_auth = recv_json_of_type(&mut dm_ws, "auth_result").await;
    let dm_welcome = recv_json_of_type(&mut dm_ws, "welcome").await;
    assert_eq!(dm_welcome["campaign"]["private_notes"], "El traidor es el alcalde");
    assert_eq!(dm_welcome["handouts"].as_array().unwrap().len(), 2);
    assert!(dm_welcome["handouts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|h| h["id"] == "ho-priv"
            && h["title"] == "Plan del Villano"
            && h["content"] == "Secreto exclusivo DM"));
    assert_eq!(dm_welcome["scenes"].as_array().unwrap().len(), 2);
    assert!(!dm_welcome["bestiary"].as_array().unwrap().is_empty());
    let _dm_join = recv_json_of_type(&mut dm_ws, "join_result").await;
    let dm_init_handouts = recv_json_of_type(&mut dm_ws, "handouts_updated").await;
    assert_eq!(dm_init_handouts["handouts"].as_array().unwrap().len(), 2);
    assert!(dm_init_handouts["handouts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|h| h["id"] == "ho-priv"
            && h["title"] == "Plan del Villano"
            && h["content"] == "Secreto exclusivo DM"));

    let (mut p1_ws, _) = connect_async(format!("{}/mesa-priv", ws_base)).await.unwrap();
    p1_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": p1_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_auth = recv_json(&mut p1_ws).await;
    assert_eq!(p1_auth["type"], "auth_result");
    let p1_welcome = recv_json(&mut p1_ws).await;
    assert_eq!(p1_welcome["type"], "welcome");
    let p1_join = recv_json(&mut p1_ws).await;
    assert_eq!(p1_join["type"], "join_result");
    let p1_init_handouts = recv_json(&mut p1_ws).await;
    assert_eq!(p1_init_handouts["type"], "handouts_updated");

    // Ningún mensaje de inicialización recibido por el jugador puede filtrar el handout privado
    for init_msg in [&p1_auth, &p1_welcome, &p1_join, &p1_init_handouts] {
        let serialized = init_msg.to_string();
        assert!(!serialized.contains("ho-priv"));
        assert!(!serialized.contains("Plan del Villano"));
        assert!(!serialized.contains("Secreto exclusivo DM"));
    }

    // Verificar snapshot Welcome y HandoutsUpdated inicial recibidos por P1
    assert_eq!(p1_welcome["campaign"]["private_notes"], "");
    assert_eq!(p1_welcome["bestiary"], json!([]));
    assert_eq!(p1_welcome["spawn_zone"], Value::Null);
    let p1_scenes = p1_welcome["scenes"].as_array().unwrap();
    assert_eq!(p1_scenes.len(), 1);
    assert_eq!(p1_scenes[0]["id"], scene_1_id);
    let p1_handouts = p1_welcome["handouts"].as_array().unwrap();
    assert_eq!(p1_handouts.len(), 1);
    assert_eq!(p1_handouts[0]["id"], "ho-pub");
    let p1_upd_handouts = p1_init_handouts["handouts"].as_array().unwrap();
    assert_eq!(p1_upd_handouts.len(), 1);
    assert_eq!(p1_upd_handouts[0]["id"], "ho-pub");

    let p1_tokens = p1_welcome["tokens"].as_array().unwrap();
    assert!(!p1_tokens.iter().any(|t| t["id"] == "tok-gm"));
    let p1_view_mystery = p1_tokens.iter().find(|t| t["id"] == "tok-mystery").unwrap();
    assert_eq!(p1_view_mystery["label"], "Criatura desconocida");
    assert_eq!(p1_view_mystery["patrol_id"], Value::Null);
    assert_eq!(p1_view_mystery["sheet"]["notes"], "");
    let p1_view_own = p1_tokens.iter().find(|t| t["id"] == "tok-p1").unwrap();
    assert_eq!(p1_view_own["sheet"]["notes"], "Secreto personal de P1");
    let p1_view_p2 = p1_tokens.iter().find(|t| t["id"] == "tok-p2").unwrap();
    assert_eq!(p1_view_p2["sheet"]["notes"], "");
    assert_eq!(p1_view_p2["sheet"]["companions"][0]["notes"], "");

    // Broadcast CampaignUpdated: DM recibe private_notes, P1 recibe ""
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_campaign",
                "name": "Mesa Privada",
                "description": "Desc",
                "private_notes": "Nuevo secreto DM"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_cu = recv_json_of_type(&mut dm_ws, "campaign_updated").await;
    let p1_cu = recv_json_of_type(&mut p1_ws, "campaign_updated").await;
    assert_eq!(dm_cu["campaign"]["private_notes"], "Nuevo secreto DM");
    assert_eq!(p1_cu["campaign"]["private_notes"], "");

    // Broadcast MoveToken sobre tok-gm (capa gm): DM lo recibe, P1 NO recibe nada
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": "tok-gm", "x": 300.0, "y": 320.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_gm_mv = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(dm_gm_mv["id"], "tok-gm");
    assert_no_broadcast_of_type(&mut p1_ws, &["token_moved", "tokens_moved"]).await;

    // NextTurn: el mayor de iniciativa es tok-gm (30) -> DM ve active_turn_id="tok-gm", P1 ve null
    dm_ws
        .send(Message::Text(json!({ "type": "next_turn" }).to_string().into()))
        .await
        .unwrap();
    let dm_turn = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    let p1_turn = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(dm_turn["active_turn_id"], "tok-gm");
    assert_eq!(p1_turn["active_turn_id"], Value::Null);

    // Ocultar capa rivals (tok-mystery visible -> oculto): P1 recibe token_removed; al revelar, tokens_added redactado
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_layer_state", "layer": "rivals", "hidden": true, "locked": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_rem_1 = recv_json_of_type(&mut p1_ws, "token_removed").await;
    let p1_rem_2 = recv_json_of_type(&mut p1_ws, "token_removed").await;
    let removed_ids = [
        p1_rem_1["id"].as_str().unwrap(),
        p1_rem_2["id"].as_str().unwrap(),
    ];
    assert!(removed_ids.contains(&"tok-mystery"));

    dm_ws
        .send(Message::Text(
            json!({ "type": "set_layer_state", "layer": "rivals", "hidden": false, "locked": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_rev = recv_json_of_type(&mut p1_ws, "tokens_added").await;
    let rev_mystery = p1_rev["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "tok-mystery")
        .expect("tok-mystery debe reaparecer al revelar rivals");
    assert_eq!(rev_mystery["label"], "Criatura desconocida");

    // AddPin privado y AddPin público -> P1 solo recibe público
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_pin",
                "pin": {
                    "id": "pin-priv",
                    "x": 100.0,
                    "y": 100.0,
                    "title": "Trampa Mortal",
                    "notes": "CD 18 Percepción",
                    "color": "#ef4444",
                    "visible_to_players": false
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_pins = recv_json_of_type(&mut dm_ws, "pins_updated").await;
    let p1_pins = recv_json_of_type(&mut p1_ws, "pins_updated").await;
    assert_eq!(dm_pins["pins"].as_array().unwrap().len(), 1);
    assert_eq!(p1_pins["pins"].as_array().unwrap().len(), 0);

    // AddProp en capa gm vs capa tokens -> P1 solo recibe capa visible
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_prop",
                "prop": {
                    "id": "prop-gm",
                    "label": "Puerta Secreta",
                    "icon": "🚪",
                    "x": 50.0,
                    "y": 50.0,
                    "width": 50.0,
                    "height": 50.0,
                    "layer": "gm"
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_props = recv_json_of_type(&mut dm_ws, "props_updated").await;
    let p1_props = recv_json_of_type(&mut p1_ws, "props_updated").await;
    assert_eq!(dm_props["props"].as_array().unwrap().len(), 1);
    assert_eq!(p1_props["props"].as_array().unwrap().len(), 0);

    // SetSpawnZone y SaveMonster no deben llegar a P1
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_spawn_zone", "spawn_zone": { "x": 120.0, "y": 140.0 } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_sz = recv_json_of_type(&mut dm_ws, "spawn_zone_updated").await;
    assert_eq!(dm_sz["spawn_zone"]["x"], 120.0);
    assert_no_broadcast_of_type(&mut p1_ws, &["spawn_zone_updated", "bestiary_updated"]).await;

    // LayerStateUpdated sobre capa "gm" no debe exponer la clave "gm" al jugador
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_layer_state", "layer": "gm", "hidden": false, "locked": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_ls = recv_json_of_type(&mut dm_ws, "layer_state_updated").await;
    let p1_ls = recv_json_of_type(&mut p1_ws, "layer_state_updated").await;
    assert!(dm_ls["layers_state"].get("gm").is_some());
    assert!(p1_ls["layers_state"].get("gm").is_none());

    // Mensajes públicos legítimos (RollDice público, MapPinged, WallsUpdated, FogUpdated) siguen llegando al jugador
    dm_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "DMPriv", "formula": "1d20", "secret": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_roll = recv_json_of_type(&mut p1_ws, "dice_rolled").await;
    assert_eq!(p1_roll["result"]["secret"], false);

    dm_ws
        .send(Message::Text(
            json!({ "type": "ping_map", "sender": "DMPriv", "x": 220.0, "y": 240.0, "color": "#38bdf8" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_ping = recv_json_of_type(&mut p1_ws, "map_pinged").await;
    assert_eq!(p1_ping["x"], 220.0);

    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 0.0, "y1": 0.0, "x2": 100.0, "y2": 0.0, "kind": "wall" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_walls = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    assert_eq!(p1_walls["walls"].as_array().unwrap().len(), 1);

    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p1_fog = recv_json_of_type(&mut p1_ws, "fog_updated").await;
    assert_eq!(p1_fog["enabled"], true);

    server_handle.abort();
}

#[tokio::test]
async fn ws_walls_and_fog_public_design_and_privacy_boundaries() {
    let tmp = TempDbFile::new("s1c_walls_fog");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st_c, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Muros y Niebla",
            "room_id": "mesa-wf",
            "gm_secret": "ClaveWallsFog2026!",
            "host_name": "DMWF"
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    let (_, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-wf/invites",
        Some(&dm_tok),
        Some(json!({ "max_uses": 3, "ttl_secs": 3600 })),
    )
    .await;
    let inv_code = inv["invite_code"].as_str().unwrap().to_string();

    let (_, p_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "mesa-wf", "invite_code": inv_code, "user_name": "Explorador" })),
    )
    .await;
    let p_tok = p_join["session_token"].as_str().unwrap().to_string();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/mesa-wf", ws_base)).await.unwrap();
    dm_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "welcome").await;

    let (mut p_ws, _) = connect_async(format!("{}/mesa-wf", ws_base)).await.unwrap();
    p_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": p_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p_ws, "welcome").await;

    // 1. Jugador NO puede crear/modificar muros ni manipular niebla ni reset_memory
    for illegal_msg in [
        json!({ "type": "add_wall", "x1": 0.0, "y1": 0.0, "x2": 50.0, "y2": 0.0, "kind": "wall" }),
        json!({ "type": "toggle_door", "id": "any" }),
        json!({ "type": "set_fog", "enabled": false, "explorer_mode": false }),
        json!({ "type": "reveal_fog", "x": 100.0, "y": 100.0, "r": 200.0 }),
        json!({ "type": "reset_fog" }),
    ] {
        p_ws.send(Message::Text(illegal_msg.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut p_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden");
    }
    assert_no_broadcast_of_type(&mut dm_ws, &["walls_updated", "fog_updated"]).await;

    // 2. DM crea muro, puerta y ventana -> ambos roles reciben exactamente la geometría pública esperada
    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 0.0, "y1": 0.0, "x2": 100.0, "y2": 0.0, "kind": "wall" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_w1 = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p_w1 = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(dm_w1["walls"], p_w1["walls"]);

    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 100.0, "y1": 0.0, "x2": 150.0, "y2": 0.0, "kind": "door" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_w2 = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p_w2 = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(dm_w2["walls"], p_w2["walls"]);
    let door_id = p_w2["walls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["kind"] == "door")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 150.0, "y1": 0.0, "x2": 200.0, "y2": 0.0, "kind": "window" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_w3 = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p_w3 = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(dm_w3["walls"].as_array().unwrap().len(), 3);
    assert_eq!(dm_w3["walls"], p_w3["walls"]);

    // Toggle puerta y remove/clear muros mantienen paridad pública para LoS
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": door_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_td = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let p_td = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(dm_td["walls"], p_td["walls"]);
    assert!(p_td["walls"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["id"] == door_id && w["open"] == true));

    dm_ws
        .send(Message::Text(
            json!({ "type": "remove_wall", "id": door_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p_rw = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(p_rw["walls"].as_array().unwrap().len(), 2);

    dm_ws
        .send(Message::Text(json!({ "type": "clear_walls" }).to_string().into()))
        .await
        .unwrap();
    let p_cw = recv_json_of_type(&mut p_ws, "walls_updated").await;
    assert_eq!(p_cw["walls"].as_array().unwrap().len(), 0);

    // 3. DM activa niebla, agrega revelación y ejecuta reset_fog -> FogUpdated llega limpio con reset_memory correcto
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_fog", "enabled": true, "explorer_mode": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_f1 = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    let p_f1 = recv_json_of_type(&mut p_ws, "fog_updated").await;
    assert_eq!(dm_f1, p_f1);
    assert_eq!(p_f1["enabled"], true);
    assert_eq!(p_f1["explorer_mode"], true);
    assert_eq!(p_f1["reset_memory"], false);

    dm_ws
        .send(Message::Text(
            json!({ "type": "reveal_fog", "x": 120.0, "y": 140.0, "r": 80.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_f2 = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    let p_f2 = recv_json_of_type(&mut p_ws, "fog_updated").await;
    assert_eq!(dm_f2, p_f2);
    assert_eq!(p_f2["reveals"].as_array().unwrap().len(), 1);
    assert_eq!(p_f2["reveals"][0]["x"], 120.0);
    assert_eq!(p_f2["reset_memory"], false);

    dm_ws
        .send(Message::Text(json!({ "type": "reset_fog" }).to_string().into()))
        .await
        .unwrap();
    let dm_f3 = recv_json_of_type(&mut dm_ws, "fog_updated").await;
    let p_f3 = recv_json_of_type(&mut p_ws, "fog_updated").await;
    assert_eq!(dm_f3, p_f3);
    assert_eq!(p_f3["reveals"], json!([]));
    assert_eq!(p_f3["reset_memory"], true);

    // 4. Token en capa "gm" añadido en la misma escena sigue oculto al jugador y tras reconectar
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Emboscada GM",
                "color": "#ef4444",
                "size": 1,
                "layer": "gm",
                "x": 120.0,
                "y": 140.0,
                "hp": 40,
                "max_hp": 40,
                "ac": 16
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let dm_gm_tok = recv_json_of_type(&mut dm_ws, "token_added").await;
    assert_eq!(dm_gm_tok["token"]["label"], "Emboscada GM");
    assert_no_broadcast_of_type(&mut p_ws, &["token_added"]).await;

    let (mut p_reconn, _) = connect_async(format!("{}/mesa-wf", ws_base)).await.unwrap();
    p_reconn
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": p_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let p_welcome = recv_json_of_type(&mut p_reconn, "welcome").await;
    assert_eq!(p_welcome["fog_enabled"], true);
    assert_eq!(p_welcome["fog_reveals"], json!([]));
    assert!(!p_welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["label"] == "Emboscada GM"));

    server_handle.abort();
}
