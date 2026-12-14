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
    state::AppState,
    validation::{MAX_INVENTORY_ITEMS, MAX_ITEM_QTY},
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
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(180);
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws_rx.next()).await {
        if let Message::Text(txt) = msg {
            panic!("{} no debía recibir mensajes, pero recibió: {}", label, txt);
        }
    }
}

async fn connect_and_auth(
    ws_base: &str,
    room_id: &str,
    token: &str,
) -> (
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    Value,
) {
    let (mut ws, _) = connect_async(format!("{}/{}", ws_base, room_id))
        .await
        .unwrap();
    ws.send(Message::Text(
        json!({ "type": "authenticate", "session_token": token })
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

async fn setup_room_with_dm_and_players(
    db_prefix: &str,
    room_id: &str,
    player_names: &[&str],
) -> (
    TempDbFile,
    AppState,
    axum::Router,
    String,
    tokio::task::JoinHandle<()>,
    String,
    Vec<(
        String,
        String,
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    )>,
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
            "name": "Mesa S1-E",
            "room_id": room_id,
            "gm_secret": "ClaveValidacion2026!",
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

    let mut player_creds = Vec::new();
    for pname in player_names {
        let (_, join_res) = http_json(
            &app,
            Method::POST,
            "/api/auth/join-invite",
            None,
            Some(json!({ "room_id": room_id, "invite_code": code, "user_name": pname })),
        )
        .await;
        player_creds.push((
            join_res["player_id"].as_str().unwrap().to_string(),
            join_res["session_token"].as_str().unwrap().to_string(),
        ));
    }

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;
    let (mut dm_ws, _) = connect_and_auth(&ws_base, room_id, &dm_tok).await;

    let mut players = Vec::new();
    for (pid, ptok) in player_creds {
        let (ws, _) = connect_and_auth(&ws_base, room_id, &ptok).await;
        players.push((pid, ptok, ws));
    }

    drain_until_quiet(&mut dm_ws).await;
    for (_, _, pws) in &mut players {
        drain_until_quiet(pws).await;
    }

    (
        tmp,
        state,
        app,
        ws_base,
        server_handle,
        dm_tok,
        players,
        dm_ws,
    )
}

#[tokio::test]
async fn update_token_double_option_preserves_omitted_clears_null_and_updates_values() {
    let (_tmp, _state, _app, ws_base, server_handle, dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_double_opt", "mesa-s1e-opt", &["JugadorA"]).await;
    let (p1_id, _, mut p1_ws) = players.remove(0);

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Heroe",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 30,
                "max_hp": 30,
                "ac": 16,
                "avatar": "/hero.png",
                "owner": p1_id,
                "model_id": "paladin"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let tok_id = added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;

    // Establecer iniciativa explícita
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": tok_id, "initiative": 18 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let upd_init = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(upd_init["token"]["initiative"], 18);
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;

    // Campo omitido conserva los 4 Option<Option<T>>
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": tok_id, "label": "HeroeRenombrado" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let upd_omit = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(upd_omit["token"]["label"], "HeroeRenombrado");
    assert_eq!(upd_omit["token"]["initiative"], 18);
    assert_eq!(upd_omit["token"]["avatar"], "/hero.png");
    assert_eq!(upd_omit["token"]["owner"], p1_id);
    assert_eq!(upd_omit["token"]["model_id"], "paladin");
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;

    // Jugador intentando limpiar su propio owner con null -> forbidden (detectado gracias a double_option)
    p1_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": tok_id, "owner": null })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let own_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(own_err["code"], "forbidden");

    // DM envía null explícito en los 4 campos -> todos se limpian a null y persisten tras reconectar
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
    let upd_null = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert!(upd_null["token"]["initiative"].is_null());
    assert!(upd_null["token"]["avatar"].is_null());
    assert!(upd_null["token"]["owner"].is_null());
    assert!(upd_null["token"]["model_id"].is_null());

    drop(dm_ws);
    let (_dm_reconn, welcome) = connect_and_auth(&ws_base, "mesa-s1e-opt", &dm_tok).await;
    let tok_persisted = welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tok_id)
        .unwrap();
    assert!(tok_persisted["initiative"].is_null());
    assert!(tok_persisted["avatar"].is_null());
    assert!(tok_persisted["owner"].is_null());
    assert!(tok_persisted["model_id"].is_null());

    server_handle.abort();
}

#[tokio::test]
async fn economy_hp_and_batch_validations_reject_negatives_overflows_and_missing_ids() {
    let (_tmp, _state, _app, ws_base, server_handle, dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_econ", "mesa-s1e-econ", &["Mercader", "Observador"])
            .await;
    let (p1_id, _, mut p1_ws) = players.remove(0);
    let (_, _, mut p2_ws) = players.remove(0);

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Bolsa",
                "color": "#f59e0b",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
                "hp": 25,
                "max_hp": 30,
                "ac": 14,
                "owner": p1_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let tok_id = added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    // Botín y compra válidos en límites (gp=100, luego compra gratuita price_gp=0)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_id],
                "gp": 100,
                "sp": 10,
                "cp": 5,
                "items": [{ "name": "Antorcha", "quantity": 2, "weight": 1.0 }]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    p1_ws
        .send(Message::Text(
            json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "Agua", "price_gp": 0, "weight": 0.5 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // Compras inválidas (precio negativo, peso negativo, nombre vacío, exceso) -> rejected, sin difusión
    for bad_buy in [
        json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "Truco", "price_gp": -500, "weight": 1.0 }),
        json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "PesoMalo", "price_gp": 5, "weight": -2.0 }),
        json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "   ", "price_gp": 5, "weight": 1.0 }),
        json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "Caro", "price_gp": 20_000_000, "weight": 1.0 }),
    ] {
        p1_ws
            .send(Message::Text(bad_buy.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_input");
    }
    assert_no_messages(&mut dm_ws, "DM tras compras inválidas").await;
    assert_no_messages(&mut p2_ws, "P2 tras compras inválidas").await;

    // Botín inválido: monedas negativas, overflow i32::MAX, peso negativo, token_id inexistente parcial
    for (bad_loot, expected_code) in [
        (
            json!({ "type": "grant_loot", "token_ids": [tok_id], "gp": -50 }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [tok_id], "sp": -1 }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [tok_id], "gp": i32::MAX }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [tok_id], "gp": 10, "items": [{ "name": "Piedra", "quantity": 1, "weight": -1.0 }] }),
            "invalid_input",
        ),
        (
            json!({ "type": "grant_loot", "token_ids": [tok_id, "no-existe"], "gp": 50 }),
            "not_found",
        ),
    ] {
        dm_ws
            .send(Message::Text(bad_loot.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], expected_code);
    }
    assert_no_messages(&mut p1_ws, "P1 tras loot inválido").await;

    // GroupHpAdjust con i32::MIN, i32::MAX, 0 y token inexistente -> no entra en pánico y no muta
    for (bad_hp, expected_code) in [
        (
            json!({ "type": "group_hp_adjust", "token_ids": [tok_id], "delta": i32::MIN }),
            "invalid_input",
        ),
        (
            json!({ "type": "group_hp_adjust", "token_ids": [tok_id], "delta": i32::MAX }),
            "invalid_input",
        ),
        (
            json!({ "type": "group_hp_adjust", "token_ids": [tok_id], "delta": 0 }),
            "invalid_input",
        ),
        (
            json!({ "type": "group_hp_adjust", "token_ids": [tok_id, "faltante"], "delta": -5 }),
            "not_found",
        ),
        (
            json!({ "type": "award_xp", "token_ids": [tok_id], "xp_each": 0 }),
            "invalid_input",
        ),
        (
            json!({ "type": "award_xp", "token_ids": [tok_id], "xp_each": u32::MAX }),
            "invalid_input",
        ),
        (
            json!({ "type": "award_xp", "token_ids": [tok_id, "faltante"], "xp_each": 50 }),
            "not_found",
        ),
        (
            json!({ "type": "group_rest", "kind": "siesta", "token_ids": [tok_id] }),
            "invalid_input",
        ),
    ] {
        dm_ws
            .send(Message::Text(bad_hp.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], expected_code);
    }
    assert_no_messages(&mut p1_ws, "P1 tras hp/xp/rest inválidos").await;

    // Verificar persistencia intacta tras reconectar
    drop(dm_ws);
    let (_reconn_dm, welcome) = connect_and_auth(&ws_base, "mesa-s1e-econ", &dm_tok).await;
    let tok = welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tok_id)
        .unwrap();
    assert_eq!(tok["hp"], 25);
    assert_eq!(tok["sheet"]["currency"]["gp"], 100);
    assert_eq!(tok["sheet"]["xp"], 0);

    server_handle.abort();
}

#[tokio::test]
async fn malformed_payloads_out_of_range_numbers_and_rest_validation_fail_closed() {
    let (_tmp, _state, app, ws_base, server_handle, dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_nums", "mesa-s1e-nums", &["Jugador"]).await;
    let (p1_id, _, mut p1_ws) = players.remove(0);

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Centinela",
                "color": "#22c55e",
                "size": 1,
                "layer": "tokens",
                "x": 200.0,
                "y": 200.0,
                "hp": 20,
                "max_hp": 20,
                "ac": 15,
                "owner": p1_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let tok_id = added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    // 1. JSON malformado y JSON con literal NaN no estándar -> invalid_payload únicamente al emisor
    for raw in [
        "{esto no es json",
        r#"{"type":"move_token","id":"t1","x":NaN,"y":10}"#,
    ] {
        p1_ws.send(Message::Text(raw.into())).await.unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_payload");
    }
    assert_no_messages(&mut dm_ws, "DM tras payloads malformados").await;

    // 2. Valores numéricos fuera de rango, negativos inválidos y enums inválidos en WS
    let bad_dm_msgs = [
        json!({ "type": "add_token", "label": "Roto", "color": "#fff", "size": 999, "layer": "tokens", "x": 0.0, "y": 0.0 }),
        json!({ "type": "add_token", "label": "Roto", "color": "#fff", "size": 1, "layer": "capa_inexistente", "x": 0.0, "y": 0.0 }),
        json!({ "type": "update_token", "id": tok_id, "hp": -5 }),
        json!({ "type": "update_token", "id": tok_id, "max_hp": 0 }),
        json!({ "type": "update_token", "id": tok_id, "light_radius": -10.0 }),
        json!({ "type": "update_token", "id": tok_id, "display_2d": "cubo_raro" }),
        json!({ "type": "move_token", "id": tok_id, "x": 1e12, "y": 50.0 }),
        json!({ "type": "set_grid", "grid": { "size": 2.0, "offset_x": 0.0, "offset_y": 0.0, "alpha": 0.5 } }),
        json!({ "type": "reveal_fog", "x": 0.0, "y": 0.0, "r": -5.0 }),
        json!({ "type": "focus_camera", "x": 0.0, "y": 0.0, "zoom": 999.0 }),
        json!({ "type": "add_wall", "x1": 10.0, "y1": 10.0, "x2": 10.0, "y2": 10.0, "kind": "wall" }),
        json!({ "type": "add_template", "kind": "estrella", "x1": 0.0, "y1": 0.0, "x2": 10.0, "y2": 10.0, "color": "#fff", "label": "X" }),
        json!({ "type": "add_prop", "prop": { "id": "pr-bad", "label": "Mesa", "x": 0.0, "y": 0.0, "width": -10.0, "height": 50.0 } }),
        json!({ "type": "add_pin", "pin": { "id": "pn-bad", "x": 1e12, "y": 0.0, "title": "Pin", "color": "#fff" } }),
        json!({ "type": "set_ambience", "ambience": { "sun_angle": 999.0 } }),
        json!({ "type": "spawn_encounter", "entries": [], "origin_x": 0.0, "origin_y": 0.0 }),
    ];
    for msg in bad_dm_msgs {
        dm_ws
            .send(Message::Text(msg.to_string().into()))
            .await
            .unwrap();
        let err = recv_json_of_type(&mut dm_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_input", "debió fallar {}", msg["type"]);
    }
    assert_no_messages(&mut p1_ws, "P1 tras inputs inválidos de DM").await;

    // UpdateProp inexistente -> not_found
    dm_ws
        .send(Message::Text(
            json!({ "type": "update_prop", "prop": { "id": "prop-missing", "label": "Silla", "x": 10.0, "y": 10.0 } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let prop_err = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(prop_err["code"], "not_found");

    // 3. Validaciones REST (import_manual con monstruo inválido, compendium vacío, asset sin url)
    let (st_m, _) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_tok),
        Some(json!({
            "title": "Manual Inválido",
            "monsters": [{
                "id": "m-bad",
                "name": "Monstruo Roto",
                "creature_type": "Bestia",
                "cr": "1",
                "xp": 200,
                "size": 1,
                "color": "#ff0000",
                "ac": 999,
                "hp_avg": 0,
                "hp_formula": "1d8"
            }]
        })),
    )
    .await;
    assert_eq!(st_m, StatusCode::BAD_REQUEST);

    let (st_c, _) = http_json(
        &app,
        Method::POST,
        "/api/compendium",
        Some(&dm_tok),
        Some(json!({ "id": "c-bad", "manual_id": "custom", "category": "spell", "name": "   " })),
    )
    .await;
    assert_eq!(st_c, StatusCode::BAD_REQUEST);

    let (st_a, _) = http_json(
        &app,
        Method::POST,
        "/api/assets",
        Some(&dm_tok),
        Some(json!({ "id": "a-bad", "name": "Asset", "category": "prop", "url": "   " })),
    )
    .await;
    assert_eq!(st_a, StatusCode::BAD_REQUEST);

    // Confirmar estado limpio tras reconexión
    drop(dm_ws);
    let (_reconn, welcome) = connect_and_auth(&ws_base, "mesa-s1e-nums", &dm_tok).await;
    let tok = welcome["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tok_id)
        .unwrap();
    assert_eq!(tok["hp"], 20);
    assert_eq!(tok["x"], 200.0);
    assert_eq!(welcome["grid"]["size"], 50.0);

    server_handle.abort();
}

#[tokio::test]
async fn wall_collisions_block_player_movement_and_allow_open_doors_and_dm() {
    let (_tmp, state, app, ws_base, server_handle, _dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_walls", "mesa-s1e-walls", &["Explorador"]).await;
    let (p1_id, _, mut p1_ws) = players.remove(0);

    // Crear segunda campaña para comprobar aislamiento cross-room
    let (st_b, camp_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Otra Campaña",
            "room_id": "mesa-s1e-other",
            "gm_secret": "ClaveOther2026!",
            "host_name": "DMOther"
        })),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let dm_b_tok = camp_b["session_token"].as_str().unwrap().to_string();
    let (mut dm_b_ws, _) = connect_and_auth(&ws_base, "mesa-s1e-other", &dm_b_tok).await;

    dm_b_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "TokenBeta",
                "color": "#a855f7",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let beta_added = recv_json_of_type(&mut dm_b_ws, "token_added").await;
    let beta_tok_id = beta_added["token"]["id"].as_str().unwrap().to_string();

    // Jugador en Sala A intenta mover token de Sala B -> not_found sin tocar Sala B
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": beta_tok_id, "x": 300.0, "y": 300.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let cross_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(cross_err["code"], "not_found");
    assert_no_messages(&mut dm_b_ws, "DM Sala Beta sin impacto cross-room").await;

    // En Sala A: crear 2 tokens de Explorador y añadir un muro + puerta cerrada en x = 150
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Exp1",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "owner": p1_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let t1_id = recv_json_of_type(&mut dm_ws, "token_added").await["token"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "Exp2",
                "color": "#10b981",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 300.0,
                "owner": p1_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let t2_id = recv_json_of_type(&mut dm_ws, "token_added").await["token"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 150.0, "y1": 0.0, "x2": 150.0, "y2": 200.0, "kind": "wall" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;

    dm_ws
        .send(Message::Text(
            json!({ "type": "add_wall", "x1": 150.0, "y1": 220.0, "x2": 150.0, "y2": 400.0, "kind": "door" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let door_walls = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let door_id = door_walls["walls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["kind"] == "door")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;

    // 1. Jugador intenta cruzar muro sólido -> move_blocked, ni persiste ni difunde
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": t1_id, "x": 200.0, "y": 100.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let blocked_wall = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(blocked_wall["code"], "move_blocked");
    assert_no_messages(&mut dm_ws, "DM tras movimiento bloqueado por muro").await;

    // 2. Movimiento en lote donde t2 cruza puerta cerrada -> lote completo rechazado, t1 tampoco muta
    p1_ws
        .send(Message::Text(
            json!({
                "type": "move_tokens",
                "moves": [
                    { "id": t1_id, "x": 120.0, "y": 100.0 },
                    { "id": t2_id, "x": 200.0, "y": 300.0 }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let blocked_door = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(blocked_door["code"], "move_blocked");
    assert_no_messages(&mut dm_ws, "DM tras move_tokens bloqueado").await;

    let loaded_before = state.db.load_existing_room("mesa-s1e-walls").unwrap();
    assert_eq!(loaded_before.active_scene.tokens[&t1_id].x, 100.0);
    assert_eq!(loaded_before.active_scene.tokens[&t2_id].x, 100.0);

    // 3. DM abre la puerta -> ahora Jugador sí puede cruzar con t2
    dm_ws
        .send(Message::Text(
            json!({ "type": "toggle_door", "id": door_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "walls_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "walls_updated").await;

    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": t2_id, "x": 200.0, "y": 300.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let mv_ok = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(mv_ok["id"], t2_id);
    assert_eq!(mv_ok["x"], 200.0);
    let _ = recv_json_of_type(&mut p1_ws, "token_moved").await;

    // 4. DM puede mover t1 atravesando el muro sólido sin bloqueo
    dm_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": t1_id, "x": 200.0, "y": 100.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_mv = recv_json_of_type(&mut p1_ws, "token_moved").await;
    assert_eq!(dm_mv["id"], t1_id);
    assert_eq!(dm_mv["x"], 200.0);

    server_handle.abort();
}

#[tokio::test]
async fn whisper_routes_privately_without_leaks_and_preserves_s1d_gmroll() {
    let (_tmp, state, app, ws_base, server_handle, _dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players(
            "s1e_whisper",
            "mesa-s1e-w1",
            &["JugadorA", "JugadorB", "El Bardo"],
        )
        .await;
    let (_, _, mut a_ws) = players.remove(0);
    let (_, _, mut b_ws) = players.remove(0);
    let (_, _, mut bard_ws) = players.remove(0);

    // Segunda sala con otro jugador ("JugadorC") para comprobar aislamiento entre campañas
    let (_, camp2) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa W2",
            "room_id": "mesa-s1e-w2",
            "gm_secret": "ClaveW2Secret2026!",
            "host_name": "DM2"
        })),
    )
    .await;
    let dm2_tok = camp2["session_token"].as_str().unwrap().to_string();
    let (_, inv2) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-s1e-w2/invites",
        Some(&dm2_tok),
        Some(json!({ "max_uses": 5, "ttl_secs": 3600 })),
    )
    .await;
    let (_, c_join) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "mesa-s1e-w2", "invite_code": inv2["invite_code"], "user_name": "JugadorC" })),
    )
    .await;
    let c_tok = c_join["session_token"].as_str().unwrap().to_string();
    let (mut c_ws, _) = connect_and_auth(&ws_base, "mesa-s1e-w2", &c_tok).await;
    let _ = state;

    // 1. /w JugadorB -> llega solo a JugadorA y JugadorB (ni DM ni El Bardo ni JugadorC reciben nada)
    a_ws.send(Message::Text(
        json!({ "type": "chat", "sender": "Falso", "text": "/w JugadorB llave secreta" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let a_msg = recv_json(&mut a_ws).await;
    let b_msg = recv_json(&mut b_ws).await;
    assert_eq!(a_msg["type"], "chat");
    assert_eq!(a_msg["sender"], "JugadorA (susurro a JugadorB)");
    assert_eq!(a_msg["text"], "llave secreta");
    assert_eq!(b_msg, a_msg);
    assert_no_messages(&mut dm_ws, "DM en susurro a JugadorB").await;
    assert_no_messages(&mut bard_ws, "El Bardo en susurro a JugadorB").await;
    assert_no_messages(&mut c_ws, "JugadorC otra sala").await;

    // 2. /w dm -> llega solo a JugadorA y DM
    a_ws.send(Message::Text(
        json!({ "type": "chat", "sender": "JugadorA", "text": "/w dm sospecho del tabernero" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let a_dm = recv_json(&mut a_ws).await;
    let dm_recv = recv_json(&mut dm_ws).await;
    assert_eq!(a_dm["type"], "chat");
    assert_eq!(a_dm["sender"], "JugadorA (susurro a DM)");
    assert_eq!(dm_recv, a_dm);
    assert_no_messages(&mut b_ws, "JugadorB en susurro a DM").await;
    assert_no_messages(&mut bard_ws, "El Bardo en susurro a DM").await;

    // 3. /whisper con comillas ("El Bardo")
    b_ws.send(Message::Text(
        json!({ "type": "chat", "sender": "JugadorB", "text": "/whisper \"El Bardo\" toca inspiracion" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let b_bard = recv_json(&mut b_ws).await;
    let bard_recv = recv_json(&mut bard_ws).await;
    assert_eq!(b_bard["text"], "toca inspiracion");
    assert_eq!(bard_recv, b_bard);
    assert_no_messages(&mut a_ws, "JugadorA en susurro a El Bardo").await;
    assert_no_messages(&mut dm_ws, "DM en susurro a El Bardo").await;

    // 4. Susurros inválidos o hacia usuario de otra campaña -> invalid_whisper sin fugas ni broadcast
    for bad_w in [
        "/w JugadorC hola desde otra sala",
        "/w FantasmaInexistente hola",
        "/w JugadorB",
        "/w",
    ] {
        a_ws.send(Message::Text(
            json!({ "type": "chat", "sender": "JugadorA", "text": bad_w })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let err = recv_json_of_type(&mut a_ws, "auth_error").await;
        assert_eq!(err["code"], "invalid_whisper");
    }
    assert_no_messages(&mut dm_ws, "DM tras /w inválidos").await;
    assert_no_messages(&mut b_ws, "JugadorB tras /w inválidos").await;
    assert_no_messages(&mut bard_ws, "El Bardo tras /w inválidos").await;
    assert_no_messages(&mut c_ws, "JugadorC tras /w cross-room").await;

    // 5. Regresión S1-D: /gmroll continúa enrutando solo a emisor y DM
    a_ws.send(Message::Text(
        json!({ "type": "chat", "sender": "JugadorA", "text": "/gmroll 1d20+2" })
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    let r_a = recv_json(&mut a_ws).await;
    let r_dm = recv_json(&mut dm_ws).await;
    assert_eq!(r_a["type"], "dice_rolled");
    assert_eq!(r_a["result"]["secret"], true);
    assert_eq!(r_dm, r_a);
    assert_no_messages(&mut b_ws, "JugadorB excluido de /gmroll").await;
    assert_no_messages(&mut bard_ws, "El Bardo excluido de /gmroll").await;

    server_handle.abort();
}

#[tokio::test]
async fn rest_handlers_enforce_validation_fallbacks_and_no_persistence_on_400() {
    let tmp = TempDbFile::new("s1e_rest");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    // 1. POST /api/campaigns: nombre vacío usa fallback al room_id
    let (st_ok, camp_ok) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "   ",
            "room_id": "sala-fallback-nombre",
            "gm_secret": "ClaveRestS1E2026!"
        })),
    )
    .await;
    assert_eq!(st_ok, StatusCode::CREATED);
    assert_eq!(camp_ok["name"], "sala-fallback-nombre");
    let dm_tok = camp_ok["session_token"].as_str().unwrap().to_string();

    // Rechaza longitudes excesivas sin persistir en DB
    let long_250 = "x".repeat(250);
    let (st_bad_camp, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": long_250,
            "room_id": "sala-invalida-larga",
            "gm_secret": "ClaveRestS1E2026!"
        })),
    )
    .await;
    assert_eq!(st_bad_camp, StatusCode::BAD_REQUEST);
    assert!(!state.db.room_exists("sala-invalida-larga"));

    let long_room = "r".repeat(120);
    let (st_bad_rid, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Sala Larga",
            "room_id": long_room,
            "gm_secret": "ClaveRestS1E2026!"
        })),
    )
    .await;
    assert_eq!(st_bad_rid, StatusCode::BAD_REQUEST);
    assert!(!state.db.room_exists(&long_room));

    // 2. POST /api/manuals/import: título vacío conserva fallback a manual_id
    let (st_man_ok, man_ok) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_tok),
        Some(json!({
            "id": "manual-fallback-title",
            "title": "   ",
            "entries": [{
                "id": "ent-ok",
                "category": "feat",
                "name": "Dote Válida"
            }]
        })),
    )
    .await;
    assert_eq!(st_man_ok, StatusCode::CREATED);
    assert_eq!(man_ok["title"], "manual-fallback-title");

    // Manual con entrada sin nombre o título excesivo -> 400 sin persistencia
    let (st_man_bad, _) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_tok),
        Some(json!({
            "id": "manual-rechazado",
            "title": "Manual Bueno",
            "entries": [{
                "id": "ent-bad",
                "category": "feat",
                "name": "   "
            }]
        })),
    )
    .await;
    assert_eq!(st_man_bad, StatusCode::BAD_REQUEST);
    assert!(
        !state
            .db
            .list_manuals()
            .iter()
            .any(|m| m.id == "manual-rechazado")
    );

    // 3. POST /api/compendium: name/category vacíos -> 400 sin persistir
    let comp_count_before = state.db.list_compendium(true).len();
    for bad_comp in [
        json!({ "id": "c-bad-1", "manual_id": "custom-homebrew", "category": "spell", "name": "" }),
        json!({ "id": "c-bad-2", "manual_id": "custom-homebrew", "category": "  ", "name": "Hechizo" }),
    ] {
        let (st, _) = http_json(
            &app,
            Method::POST,
            "/api/compendium",
            Some(&dm_tok),
            Some(bad_comp),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    assert_eq!(state.db.list_compendium(true).len(), comp_count_before);

    // 4. POST /api/assets: rechaza name/url vacíos y acepta data URL > 4 KB (WebP de cliente)
    for bad_asset in [
        json!({ "id": "a-bad-1", "name": "  ", "category": "prop", "url": "/img.png" }),
        json!({ "id": "a-bad-2", "name": "Token", "category": "token", "url": "" }),
    ] {
        let (st, _) = http_json(
            &app,
            Method::POST,
            "/api/assets",
            Some(&dm_tok),
            Some(bad_asset),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    assert!(state.db.list_assets().is_empty());

    let large_webp_data_url = format!("data:image/webp;base64,{}", "A".repeat(8_000));
    let (st_asset_ok, saved_asset) = http_json(
        &app,
        Method::POST,
        "/api/assets",
        Some(&dm_tok),
        Some(json!({
            "id": "a-webp-ok",
            "name": "Retrato WebP",
            "category": "token",
            "url": large_webp_data_url,
            "folder": "Personajes",
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(st_asset_ok, StatusCode::CREATED);
    assert_eq!(saved_asset["id"], "a-webp-ok");
    assert_eq!(state.db.list_assets().len(), 1);

    // 5. POST /api/asset-folders: nombre vacío usa fallback "Nueva carpeta"; nombre excesivo -> 400 sin persistir
    let (st_fld_ok, saved_folder) = http_json(
        &app,
        Method::POST,
        "/api/asset-folders",
        Some(&dm_tok),
        Some(json!({
            "id": "fld-fallback",
            "name": "   ",
            "category": "prop",
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(st_fld_ok, StatusCode::CREATED);
    assert_eq!(saved_folder["name"], "Nueva carpeta");

    let (st_fld_bad, _) = http_json(
        &app,
        Method::POST,
        "/api/asset-folders",
        Some(&dm_tok),
        Some(json!({
            "id": "fld-too-long",
            "name": long_250,
            "category": "prop",
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(st_fld_bad, StatusCode::BAD_REQUEST);
    assert_eq!(state.db.list_asset_folders().len(), 1);
}

#[tokio::test]
async fn inventory_limit_enforced_in_grant_loot_and_buy_shop_item() {
    let (_tmp, state, _app, _ws_base, server_handle, _dm_tok, mut players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_inv_limit", "mesa-s1e-inv", &["Héroe", "Aliado"]).await;
    let (p1_id, _, mut p1_ws) = players.remove(0);
    let (p2_id, _, mut p2_ws) = players.remove(0);

    // Crear dos tokens: Héroe (p1) y Aliado (p2)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "HeroeLleno",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
                "owner": p1_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let tok_full_id = recv_json_of_type(&mut dm_ws, "token_added").await["token"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "AliadoLibre",
                "color": "#10b981",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 50.0,
                "owner": p2_id,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let tok_other_id = recv_json_of_type(&mut dm_ws, "token_added").await["token"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    // Precargar inventario de HeroeLleno con MAX_INVENTORY_ITEMS - 1 objetos y 100 PO
    let mut initial_items = Vec::with_capacity(MAX_INVENTORY_ITEMS - 1);
    initial_items.push(json!({
        "id": "item-cap",
        "name": "PociónBase",
        "quantity": MAX_ITEM_QTY - 1,
        "weight": 0.5,
        "equipped": false,
        "attuned": false
    }));
    for idx in 1..(MAX_INVENTORY_ITEMS - 1) {
        initial_items.push(json!({
            "id": format!("item-{}", idx),
            "name": format!("Objeto {}", idx),
            "quantity": 1,
            "weight": 0.1,
            "equipped": false,
            "attuned": false
        }));
    }
    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_full_id,
                "sheet": {
                    "currency": { "gp": 100 },
                    "inventory": initial_items
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // 1. GrantLoot con 2 entradas del mismo nombre repetido ("ItemNuevo", "itemnuevo") ocupa solo 1 ranura -> llega exactamente a MAX_INVENTORY_ITEMS
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_full_id],
                "items": [
                    { "name": "ItemNuevo", "quantity": 1, "weight": 1.0 },
                    { "name": "itemnuevo", "quantity": 2, "weight": 1.0 }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let loot_fit = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let inv_after_fit = loot_fit["token"]["sheet"]["inventory"].as_array().unwrap();
    assert_eq!(inv_after_fit.len(), MAX_INVENTORY_ITEMS);
    let consolidated = inv_after_fit
        .iter()
        .find(|i| i["name"] == "ItemNuevo")
        .unwrap();
    assert_eq!(consolidated["quantity"], 3);
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // 2. GrantLoot con inventario lleno y un objeto nuevo -> rechazo total sin mutar ni difundir
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_full_id],
                "gp": 25,
                "items": [{ "name": "ObjetoSobrante", "quantity": 1, "weight": 1.0 }]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_full = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(err_full["code"], "invalid_input");
    assert_no_messages(&mut p1_ws, "P1 tras GrantLoot excediendo inventario").await;
    assert_no_messages(&mut p2_ws, "P2 tras GrantLoot excediendo inventario").await;

    // 3. GrantLoot con múltiples tokens donde el receptor de ítems excede -> rechazo atómico (AliadoLibre tampoco recibe monedas)
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_full_id, tok_other_id],
                "gp": 50,
                "split_coins": false,
                "items": [{ "name": "OtroSobrante", "quantity": 1, "weight": 1.0 }]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let err_batch = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(err_batch["code"], "invalid_input");
    assert_no_messages(&mut p1_ws, "P1 tras lote multi-token rechazado").await;
    assert_no_messages(&mut p2_ws, "P2 tras lote multi-token rechazado").await;

    // Verificar en SQLite que ni HeroeLleno ni AliadoLibre sufrieron mutaciones parciales
    let room_snapshot_1 = state.db.load_existing_room("mesa-s1e-inv").unwrap();
    assert_eq!(
        room_snapshot_1.active_scene.tokens[&tok_full_id]
            .sheet
            .currency
            .gp,
        100
    );
    assert_eq!(
        room_snapshot_1.active_scene.tokens[&tok_full_id]
            .sheet
            .inventory
            .len(),
        MAX_INVENTORY_ITEMS
    );
    assert_eq!(
        room_snapshot_1.active_scene.tokens[&tok_other_id]
            .sheet
            .currency
            .gp,
        0
    );
    assert!(
        room_snapshot_1.active_scene.tokens[&tok_other_id]
            .sheet
            .inventory
            .is_empty()
    );

    // 4. GrantLoot con inventario lleno y un objeto YA existente ("ItemNuevo") -> permitido e incrementa cantidad
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_full_id],
                "items": [{ "name": "itemnuevo", "quantity": 2, "weight": 1.0 }]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let loot_stack = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let stack_inv = loot_stack["token"]["sheet"]["inventory"]
        .as_array()
        .unwrap();
    assert_eq!(stack_inv.len(), MAX_INVENTORY_ITEMS);
    let item_stacked = stack_inv.iter().find(|i| i["name"] == "ItemNuevo").unwrap();
    assert_eq!(item_stacked["quantity"], 5);
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;
    drain_until_quiet(&mut p1_ws).await;
    drain_until_quiet(&mut p2_ws).await;

    // 5. BuyShopItem con inventario lleno y objeto nuevo -> rechazo sin descontar oro ni persistir
    p1_ws
        .send(Message::Text(
            json!({
                "type": "buy_shop_item",
                "token_id": tok_full_id,
                "name": "EscudoNuevo",
                "price_gp": 10,
                "weight": 6.0
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let buy_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(buy_err["code"], "invalid_input");
    assert_no_messages(&mut dm_ws, "DM tras BuyShopItem rechazado").await;
    assert_no_messages(&mut p2_ws, "P2 tras BuyShopItem rechazado").await;

    let room_snapshot_2 = state.db.load_existing_room("mesa-s1e-inv").unwrap();
    assert_eq!(
        room_snapshot_2.active_scene.tokens[&tok_full_id]
            .sheet
            .currency
            .gp,
        100
    );
    assert_eq!(
        room_snapshot_2.active_scene.tokens[&tok_full_id]
            .sheet
            .inventory
            .len(),
        MAX_INVENTORY_ITEMS
    );

    // 6. BuyShopItem con inventario lleno y objeto existente ("pociónbase") -> permitido y cantidad acotada a MAX_ITEM_QTY
    for expected_gp in [90, 80] {
        p1_ws
            .send(Message::Text(
                json!({
                    "type": "buy_shop_item",
                    "token_id": tok_full_id,
                    "name": "pociónbase",
                    "price_gp": 10,
                    "weight": 0.5
                })
                .to_string()
                .into(),
            ))
            .await
            .unwrap();
        let bought = recv_json_of_type(&mut dm_ws, "token_updated").await;
        assert_eq!(bought["token"]["sheet"]["currency"]["gp"], expected_gp);
        let bought_inv = bought["token"]["sheet"]["inventory"].as_array().unwrap();
        assert_eq!(bought_inv.len(), MAX_INVENTORY_ITEMS);
        let pot = bought_inv.iter().find(|i| i["id"] == "item-cap").unwrap();
        assert_eq!(pot["quantity"], MAX_ITEM_QTY);
        let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;
        let _ = recv_json_of_type(&mut p2_ws, "token_updated").await;
        drain_until_quiet(&mut dm_ws).await;
        drain_until_quiet(&mut p1_ws).await;
        drain_until_quiet(&mut p2_ws).await;
    }

    let room_snapshot_3 = state.db.load_existing_room("mesa-s1e-inv").unwrap();
    assert_eq!(
        room_snapshot_3.active_scene.tokens[&tok_full_id]
            .sheet
            .currency
            .gp,
        80
    );
    assert_eq!(
        room_snapshot_3.active_scene.tokens[&tok_full_id]
            .sheet
            .inventory[0]
            .quantity,
        MAX_ITEM_QTY
    );

    server_handle.abort();
}

#[tokio::test]
async fn grant_loot_matches_existing_trimmed_name_at_inventory_limit() {
    let (_tmp, state, _app, _ws_base, server_handle, _dm_tok, _players, mut dm_ws) =
        setup_room_with_dm_and_players("s1e_loot_trim", "mesa-s1e-loot-trim", &[]).await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "HeroeEspacios",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let tok_id = recv_json_of_type(&mut dm_ws, "token_added").await["token"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let mut initial_items = Vec::with_capacity(MAX_INVENTORY_ITEMS);
    initial_items.push(json!({
        "id": "item-padded",
        "name": "  Espada  ",
        "quantity": 2,
        "weight": 3.0,
        "equipped": false,
        "attuned": false
    }));
    for idx in 1..MAX_INVENTORY_ITEMS {
        initial_items.push(json!({
            "id": format!("item-trim-{}", idx),
            "name": format!("Objeto {}", idx),
            "quantity": 1,
            "weight": 0.1,
            "equipped": false,
            "attuned": false
        }));
    }

    dm_ws
        .send(Message::Text(
            json!({
                "type": "update_token",
                "id": tok_id,
                "sheet": {
                    "inventory": initial_items
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    drain_until_quiet(&mut dm_ws).await;

    // Otorgar "espada" sin espacios con el inventario en MAX_INVENTORY_ITEMS (500):
    // debe incrementar "  Espada  " (2 -> 5) sin insertar un elemento 501 y conservando su nombre original.
    dm_ws
        .send(Message::Text(
            json!({
                "type": "grant_loot",
                "token_ids": [tok_id],
                "items": [
                    { "name": "espada", "quantity": 3, "weight": 3.0 }
                ]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let updated = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let inv = updated["token"]["sheet"]["inventory"].as_array().unwrap();
    assert_eq!(inv.len(), MAX_INVENTORY_ITEMS);
    let sword = inv.iter().find(|i| i["id"] == "item-padded").unwrap();
    assert_eq!(sword["name"], "  Espada  ");
    assert_eq!(sword["quantity"], 5);

    let room_snapshot = state.db.load_existing_room("mesa-s1e-loot-trim").unwrap();
    let persisted_inv = &room_snapshot.active_scene.tokens[&tok_id].sheet.inventory;
    assert_eq!(persisted_inv.len(), MAX_INVENTORY_ITEMS);
    let persisted_sword = persisted_inv
        .iter()
        .find(|i| i.id == "item-padded")
        .unwrap();
    assert_eq!(persisted_sword.name, "  Espada  ");
    assert_eq!(persisted_sword.quantity, 5);

    server_handle.abort();
}
