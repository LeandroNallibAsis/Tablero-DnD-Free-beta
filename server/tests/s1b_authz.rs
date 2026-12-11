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
    auth::{hash_token, SessionRole},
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
    for _ in 0..20 {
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

#[tokio::test]
async fn rest_authorization_rejects_unauth_player_expired_revoked_cross_room_and_protects_builtins()
{
    let tmp = TempDbFile::new("s1b_rest");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    // Bootstrap campaña Alfa (DM Alfa) y Beta (DM Beta)
    let (st_a, camp_a) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Alfa",
            "room_id": "sala-alfa",
            "gm_secret": "ClaveDMAlfa2026!",
            "host_name": "DMAlfa"
        })),
    )
    .await;
    assert_eq!(st_a, StatusCode::CREATED);
    let dm_alfa = camp_a["session_token"].as_str().unwrap().to_string();

    let (st_b, camp_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Beta",
            "room_id": "sala-beta",
            "gm_secret": "ClaveDMBeta2026!",
            "host_name": "DMBeta"
        })),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let dm_beta = camp_b["session_token"].as_str().unwrap().to_string();

    // Invitación y sesión de jugador en sala-alfa
    let (st_inv, inv_res) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-alfa/invites",
        Some(&dm_alfa),
        Some(json!({ "max_uses": 2, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(st_inv, StatusCode::CREATED);
    let inv_code = inv_res["invite_code"].as_str().unwrap().to_string();

    let (st_p, p_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "sala-alfa",
            "invite_code": inv_code,
            "user_name": "JugadorAlfa"
        })),
    )
    .await;
    assert_eq!(st_p, StatusCode::OK);
    let player_tok = p_res["session_token"].as_str().unwrap().to_string();

    // Token expirado y token revocado directamente en DB
    let expired_tok = "vtt_rest_expired_token";
    let revoked_tok = "vtt_rest_revoked_token";
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        let pid: String = p_res["player_id"].as_str().unwrap().to_string();
        conn.execute(
            "INSERT INTO auth_sessions (id, room_id, player_id, role, token_hash, created_at, expires_at, revoked_at, last_seen_at)
             VALUES ('s-exp', 'sala-alfa', ?1, 'dm', ?2, 100, 200, NULL, 100)",
            params![&pid, hash_token(expired_tok)],
        )
        .unwrap();
        state
            .db
            .create_player_and_session(
                "sala-alfa",
                "DMRevocado",
                SessionRole::Dm,
                &hash_token(revoked_tok),
                3600,
            )
            .unwrap();
        let rev_id: String = conn
            .query_row(
                "SELECT id FROM auth_sessions WHERE token_hash = ?1",
                params![hash_token(revoked_tok)],
                |r| r.get(0),
            )
            .unwrap();
        assert!(state.db.revoke_session_by_id("sala-alfa", &rev_id));
    }

    // Sembrar manual, entrada de compendio, carpeta y asset custom como DM para probar modificaciones/deletes
    let (m_imp, _) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_alfa),
        Some(json!({
            "id": "manual-homebrew-1",
            "title": "Homebrew 1",
            "entries": [{
                "id": "hb-entry-1",
                "category": "feat",
                "name": "Dote Propia"
            }]
        })),
    )
    .await;
    assert_eq!(m_imp, StatusCode::CREATED);

    let (a_imp, asset_created) = http_json(
        &app,
        Method::POST,
        "/api/assets",
        Some(&dm_alfa),
        Some(json!({
            "id": "asset-custom-1",
            "name": "Espada",
            "category": "prop",
            "url": "/assets/sword.png",
            "folder": "General",
            "visibility": "public"
        })),
    )
    .await;
    assert_eq!(a_imp, StatusCode::CREATED);
    let asset_id = asset_created["id"].as_str().unwrap().to_string();

    let (f_imp, _) = http_json(
        &app,
        Method::POST,
        "/api/asset-folders",
        Some(&dm_alfa),
        Some(json!({
            "id": "folder-custom-1",
            "name": "MapasDM",
            "category": "map",
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(f_imp, StatusCode::CREATED);

    // Matriz de rutas mutantes protegidas
    let endpoints: Vec<(Method, String, Option<Value>)> = vec![
        (Method::DELETE, "/api/campaigns/sala-alfa".into(), None),
        (
            Method::POST,
            "/api/manuals/import".into(),
            Some(json!({ "id": "manual-hack", "title": "Hack" })),
        ),
        (
            Method::POST,
            "/api/manuals/manual-homebrew-1/toggle".into(),
            Some(json!({ "enabled": false })),
        ),
        (Method::DELETE, "/api/manuals/manual-homebrew-1".into(), None),
        (
            Method::POST,
            "/api/compendium".into(),
            Some(json!({
                "id": "hb-entry-hack",
                "manual_id": "custom-homebrew",
                "category": "feat",
                "name": "Hack"
            })),
        ),
        (Method::DELETE, "/api/compendium/hb-entry-1".into(), None),
        (
            Method::POST,
            "/api/assets".into(),
            Some(json!({ "id": "", "name": "Hack", "category": "prop", "url": "/a.png" })),
        ),
        (
            Method::DELETE,
            format!("/api/assets/{}", asset_id),
            None,
        ),
        (
            Method::POST,
            "/api/asset-folders".into(),
            Some(json!({ "id": "", "name": "CarpetaHack", "category": "all", "visibility": "public" })),
        ),
        (Method::DELETE, "/api/asset-folders/folder-custom-1".into(), None),
    ];

    for (method, path, body) in &endpoints {
        // Sin token -> 401
        let (st_no, _) = http_json(&app, method.clone(), path, None, body.clone()).await;
        assert_eq!(st_no, StatusCode::UNAUTHORIZED, "sin token en {}", path);

        // Token inválido -> 401
        let (st_bad, _) =
            http_json(&app, method.clone(), path, Some("vtt_invalido"), body.clone()).await;
        assert_eq!(st_bad, StatusCode::UNAUTHORIZED, "token inválido en {}", path);

        // Token expirado -> 401
        let (st_exp, _) =
            http_json(&app, method.clone(), path, Some(expired_tok), body.clone()).await;
        assert_eq!(st_exp, StatusCode::UNAUTHORIZED, "token expirado en {}", path);

        // Token revocado -> 401
        let (st_rev, _) =
            http_json(&app, method.clone(), path, Some(revoked_tok), body.clone()).await;
        assert_eq!(st_rev, StatusCode::UNAUTHORIZED, "token revocado en {}", path);

        // Sesión de jugador intentando operación DM -> 403
        let (st_pl, _) =
            http_json(&app, method.clone(), path, Some(&player_tok), body.clone()).await;
        assert_eq!(st_pl, StatusCode::FORBIDDEN, "jugador en {}", path);
    }

    // Verificar que las denegaciones anteriores NO modificaron SQLite
    assert!(state.db.room_exists("sala-alfa"));
    let (_, manuals_after) = http_json(&app, Method::GET, "/api/manuals", None, None).await;
    assert!(manuals_after
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "manual-homebrew-1" && m["enabled"] == true));
    assert!(!manuals_after
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "manual-hack"));
    let (_, assets_after) = http_json(&app, Method::GET, "/api/assets", None, None).await;
    assert_eq!(assets_after.as_array().unwrap().len(), 1);
    let (_, folders_after) = http_json(&app, Method::GET, "/api/asset-folders", None, None).await;
    assert_eq!(folders_after.as_array().unwrap().len(), 1);

    // DM de sala-beta no puede borrar sala-alfa (401 por expected_room mismatch)
    let (cross_del, _) = http_json(
        &app,
        Method::DELETE,
        "/api/campaigns/sala-alfa",
        Some(&dm_beta),
        None,
    )
    .await;
    assert_eq!(cross_del, StatusCode::UNAUTHORIZED);
    assert!(state.db.room_exists("sala-alfa"));

    // Protección de manuales y entradas builtin incluso para un DM autenticado (403)
    let builtin_manual_id = manuals_after
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["is_builtin"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, comp_list) = http_json(&app, Method::GET, "/api/compendium", None, None).await;
    let builtin_entry_id = comp_list
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["manual_id"] == builtin_manual_id)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (del_builtin_m, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/manuals/{}", builtin_manual_id),
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(del_builtin_m, StatusCode::FORBIDDEN);

    let (overwrite_builtin_m, _) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_alfa),
        Some(json!({ "id": builtin_manual_id, "title": "Sobrescrito" })),
    )
    .await;
    assert_eq!(overwrite_builtin_m, StatusCode::FORBIDDEN);

    let (upsert_builtin_e, _) = http_json(
        &app,
        Method::POST,
        "/api/compendium",
        Some(&dm_alfa),
        Some(json!({
            "id": builtin_entry_id,
            "manual_id": "custom-homebrew",
            "category": "spell",
            "name": "Alterado"
        })),
    )
    .await;
    assert_eq!(upsert_builtin_e, StatusCode::FORBIDDEN);

    let (del_builtin_e, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/compendium/{}", builtin_entry_id),
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(del_builtin_e, StatusCode::FORBIDDEN);

    // DM válido puede operar sobre recursos custom y borrar su propia campaña
    let (ok_tog, _) = http_json(
        &app,
        Method::POST,
        "/api/manuals/manual-homebrew-1/toggle",
        Some(&dm_alfa),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(ok_tog, StatusCode::NO_CONTENT);

    let (ok_del_e, _) = http_json(
        &app,
        Method::DELETE,
        "/api/compendium/hb-entry-1",
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(ok_del_e, StatusCode::NO_CONTENT);

    let (ok_del_m, _) = http_json(
        &app,
        Method::DELETE,
        "/api/manuals/manual-homebrew-1",
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(ok_del_m, StatusCode::NO_CONTENT);

    let (ok_del_a, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/assets/{}", asset_id),
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(ok_del_a, StatusCode::NO_CONTENT);

    let (ok_del_f, _) = http_json(
        &app,
        Method::DELETE,
        "/api/asset-folders/folder-custom-1",
        Some(&dm_alfa),
        None,
    )
    .await;
    assert_eq!(ok_del_f, StatusCode::NO_CONTENT);

    let (ok_del_camp, _) = http_json(
        &app,
        Method::DELETE,
        "/api/campaigns/sala-beta",
        Some(&dm_beta),
        None,
    )
    .await;
    assert_eq!(ok_del_camp, StatusCode::NO_CONTENT);
    assert!(!state.db.room_exists("sala-beta"));

    // Rate limiting en POST /api/campaigns ante conflictos repetidos (10 fallos -> 429)
    for _ in 0..10 {
        let (st_dup, _) = http_json(
            &app,
            Method::POST,
            "/api/campaigns",
            None,
            Some(json!({
                "name": "Duplicada",
                "room_id": "sala-alfa",
                "gm_secret": "OtraClaveFuerte2026!"
            })),
        )
        .await;
        assert_eq!(st_dup, StatusCode::CONFLICT);
    }
    let (st_rl, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Duplicada",
            "room_id": "sala-alfa",
            "gm_secret": "OtraClaveFuerte2026!"
        })),
    )
    .await;
    assert_eq!(st_rl, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn ws_authorization_enforces_dm_only_token_ownership_anti_spoofing_and_no_partial_mutation() {
    let tmp = TempDbFile::new("s1b_ws");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st_c, created) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa S1B",
            "room_id": "mesa-s1b",
            "gm_secret": "DmS1BSecret2026!",
            "host_name": "GandalfDM"
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let dm_tok = created["session_token"].as_str().unwrap().to_string();

    let (st_i, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-s1b/invites",
        Some(&dm_tok),
        Some(json!({ "max_uses": 5, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(st_i, StatusCode::CREATED);
    let invite_code = inv["invite_code"].as_str().unwrap().to_string();

    let (_, p1_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-s1b",
            "invite_code": invite_code,
            "user_name": "Aragorn"
        })),
    )
    .await;
    let p1_tok = p1_res["session_token"].as_str().unwrap().to_string();

    let (_, p2_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-s1b",
            "invite_code": invite_code,
            "user_name": "Legolas"
        })),
    )
    .await;
    let p2_tok = p2_res["session_token"].as_str().unwrap().to_string();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    // 1. Conectar DM, P1 y P2
    let (mut dm_ws, _) = connect_async(format!("{}/mesa-s1b", ws_base)).await.unwrap();
    dm_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_auth = recv_json_of_type(&mut dm_ws, "auth_result").await;
    assert_eq!(dm_auth["role"], "dm");
    let _dm_welcome = recv_json_of_type(&mut dm_ws, "welcome").await;

    let (mut p1_ws, _) = connect_async(format!("{}/mesa-s1b", ws_base)).await.unwrap();
    p1_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": p1_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "auth_result").await;
    let _ = recv_json_of_type(&mut p1_ws, "welcome").await;

    let (mut p2_ws, _) = connect_async(format!("{}/mesa-s1b", ws_base)).await.unwrap();
    p2_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": p2_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p2_ws, "auth_result").await;
    let _ = recv_json_of_type(&mut p2_ws, "welcome").await;

    // Drenar notificaciones iniciales de user_joined en dm_ws
    assert_no_broadcast_of_type(&mut dm_ws, &["token_added"]).await;

    // 2. DM crea un token de Legolas (con oro e iniciativa) y un enemigo sin dueño jugador
    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "LegolasToken",
                "color": "#10b981",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 30,
                "max_hp": 30,
                "ac": 16,
                "owner": "Legolas",
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let legolas_added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let legolas_id = legolas_added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    dm_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "GoblinRival",
                "color": "#ef4444",
                "size": 1,
                "layer": "rivals",
                "x": 300.0,
                "y": 300.0,
                "hp": 12,
                "max_hp": 12,
                "ac": 13,
                "owner": null,
                "team": "rivals"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let goblin_added = recv_json_of_type(&mut dm_ws, "token_added").await;
    let goblin_id = goblin_added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut p1_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    // 3. Aragorn crea su propio token declarando falsamente owner="DM" -> servidor fuerza owner="Aragorn"
    p1_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "AragornToken",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 50.0,
                "y": 50.0,
                "hp": 40,
                "max_hp": 40,
                "ac": 17,
                "owner": "GandalfDM",
                "team": "players"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let aragorn_added = recv_json_of_type(&mut p1_ws, "token_added").await;
    assert_eq!(aragorn_added["token"]["owner"], "Aragorn");
    let aragorn_id = aragorn_added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut dm_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    // Aragorn intenta crear token en capa 'gm' o team 'rivals' o hide_name: true -> forbidden sin broadcast
    for bad_add in [
        json!({ "type": "add_token", "label": "Spy", "color": "#fff", "size": 1, "layer": "gm", "x": 0.0, "y": 0.0 }),
        json!({ "type": "add_token", "label": "Spy", "color": "#fff", "size": 1, "layer": "tokens", "team": "rivals", "x": 0.0, "y": 0.0 }),
        json!({ "type": "add_token", "label": "Spy", "color": "#fff", "size": 1, "layer": "tokens", "hide_name": true, "x": 0.0, "y": 0.0 }),
    ] {
        p1_ws.send(Message::Text(bad_add.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden");
    }
    assert_no_broadcast_of_type(&mut dm_ws, &["token_added"]).await;

    // 4. Aragorn NO puede mover/editar/borrar/ajustar PG/descansar/comprar sobre LegolasToken ni GoblinRival
    let forbidden_on_others = [
        json!({ "type": "move_token", "id": legolas_id, "x": 999.0, "y": 999.0 }),
        json!({
            "type": "move_tokens",
            "moves": [
                { "id": aragorn_id, "x": 60.0, "y": 60.0 },
                { "id": legolas_id, "x": 999.0, "y": 999.0 }
            ]
        }),
        json!({ "type": "update_token", "id": legolas_id, "hp": 1 }),
        json!({ "type": "update_token", "id": goblin_id, "hp": 0 }),
        json!({ "type": "remove_token", "id": legolas_id }),
        json!({ "type": "group_hp_adjust", "token_ids": [aragorn_id, legolas_id], "delta": -10 }),
        json!({ "type": "group_rest", "kind": "long", "token_ids": [] }),
        json!({ "type": "group_rest", "kind": "long", "token_ids": [legolas_id] }),
        json!({ "type": "buy_shop_item", "token_id": legolas_id, "name": "Poción", "price_gp": 5 }),
    ];
    for msg in forbidden_on_others {
        p1_ws.send(Message::Text(msg.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden", "debía prohibir {}", msg);
    }
    assert_no_broadcast_of_type(
        &mut dm_ws,
        &["token_moved", "tokens_moved", "token_updated", "tokens_updated", "token_removed"],
    )
    .await;

    // Aragorn intenta cambiar owner/layer/team/hide_name en SU propio token -> forbidden sin mutar
    for priv_esc in [
        json!({ "type": "update_token", "id": aragorn_id, "owner": "Legolas" }),
        json!({ "type": "update_token", "id": aragorn_id, "layer": "gm" }),
        json!({ "type": "update_token", "id": aragorn_id, "team": "rivals" }),
        json!({ "type": "update_token", "id": aragorn_id, "hide_name": true }),
    ] {
        p1_ws.send(Message::Text(priv_esc.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden");
    }
    assert_no_broadcast_of_type(&mut dm_ws, &["token_updated"]).await;

    // 5. Aragorn intentando operaciones DM-only -> forbidden sin broadcast ni mutación en estado
    let dm_only_msgs = [
        json!({ "type": "duplicate_token", "id": aragorn_id }),
        json!({ "type": "focus_camera", "x": 10.0, "y": 10.0, "zoom": 1.0 }),
        json!({ "type": "set_ambient_light", "ambient": "night" }),
        json!({ "type": "import_uvtt", "map_url": "/m.png", "grid": { "size": 50.0, "offset_x": 0.0, "offset_y": 0.0, "alpha": 0.25 }, "walls": [] }),
        json!({ "type": "award_xp", "token_ids": [aragorn_id], "xp_each": 1000, "reason": "Hack" }),
        json!({ "type": "set_layer_state", "layer": "tokens", "hidden": false, "locked": true }),
        json!({ "type": "set_camera_lock", "locked": true }),
        json!({ "type": "set_spawn_zone", "spawn_zone": { "x": 10.0, "y": 10.0 } }),
        json!({ "type": "reset_combat" }),
        json!({ "type": "set_map", "url": "/evil.png" }),
        json!({ "type": "set_grid", "grid": { "size": 70.0, "offset_x": 0.0, "offset_y": 0.0, "alpha": 0.3 } }),
        json!({ "type": "set_fog", "enabled": false, "explorer_mode": false }),
        json!({ "type": "reveal_fog", "x": 0.0, "y": 0.0, "r": 500.0 }),
        json!({ "type": "reset_fog" }),
        json!({ "type": "add_wall", "x1": 0.0, "y1": 0.0, "x2": 10.0, "y2": 10.0, "kind": "wall" }),
        json!({ "type": "toggle_door", "id": "door-1" }),
        json!({ "type": "remove_wall", "id": "w-1" }),
        json!({ "type": "clear_walls" }),
        json!({ "type": "remove_template", "id": "tpl-1" }),
        json!({ "type": "clear_templates" }),
        json!({ "type": "remove_drawing", "id": "drw-1" }),
        json!({ "type": "clear_drawings" }),
        json!({ "type": "set_weather", "weather": "storm" }),
        json!({ "type": "set_ambience", "ambience": { "light_preset": "night" } }),
        json!({ "type": "trigger_lightning" }),
        json!({ "type": "create_scene", "name": "Escena Hack" }),
        json!({ "type": "clone_scene", "name": "Clon Hack" }),
        json!({ "type": "switch_scene", "scene_id": "otra" }),
        json!({ "type": "delete_scene", "scene_id": "otra" }),
        json!({ "type": "save_monster", "monster": { "id": "m-hack", "name": "Dragon Hack", "creature_type": "Dragón", "size": 2, "color": "#ff0000", "cr": "20", "xp": 25000, "ac": 20, "hp_avg": 200, "hp_formula": "10d20" } }),
        json!({ "type": "delete_monster", "id": "goblin" }),
        json!({ "type": "spawn_encounter", "entries": [], "origin_x": 0.0, "origin_y": 0.0 }),
        json!({ "type": "update_campaign", "name": "Secuestrada", "description": "Hack" }),
        json!({ "type": "upsert_handout", "handout": { "id": "h-1", "title": "Hack", "content": "x", "visible_to_players": true } }),
        json!({ "type": "delete_handout", "id": "h-1" }),
        json!({ "type": "show_handout_to_players", "id": "h-1" }),
        json!({ "type": "add_prop", "prop": { "id": "pr-1", "label": "Bomba", "x": 0.0, "y": 0.0 } }),
        json!({ "type": "update_prop", "prop": { "id": "pr-1", "label": "Bomba", "x": 5.0, "y": 5.0 } }),
        json!({ "type": "remove_prop", "id": "pr-1" }),
        json!({ "type": "clear_props" }),
        json!({ "type": "add_pin", "pin": { "id": "pn-1", "title": "Pin", "color": "#f59e0b", "x": 0.0, "y": 0.0 } }),
        json!({ "type": "remove_pin", "id": "pn-1" }),
        json!({ "type": "grant_loot", "token_ids": [aragorn_id], "gp": 99999 }),
        json!({ "type": "set_audio", "track": "boss", "playing": true }),
        json!({ "type": "play_sfx", "sfx": "explosion" }),
    ];

    for msg in dm_only_msgs {
        p1_ws.send(Message::Text(msg.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut p1_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden", "jugador debió fallar en {}", msg["type"]);
    }
    assert_no_broadcast_of_type(
        &mut dm_ws,
        &[
            "campaign_updated",
            "scenes_updated",
            "scene_switched",
            "fog_updated",
            "walls_updated",
            "map_updated",
            "grid_updated",
            "props_updated",
            "pins_updated",
            "handouts_updated",
            "audio_updated",
            "sfx_played",
            "tokens_updated",
            "token_added",
        ],
    )
    .await;
    assert_eq!(state.db.get_campaign("mesa-s1b").name, "Mesa S1B");

    // 6. Anti-spoofing en Chat, RollDice y PingMap: sender falsificado es reemplazado por identity.player_name
    p1_ws
        .send(Message::Text(
            json!({ "type": "chat", "sender": "GandalfDM", "text": "Soy el DM" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let chat_ev = recv_json_of_type(&mut dm_ws, "chat").await;
    assert_eq!(chat_ev["sender"], "Aragorn");

    p1_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "GandalfDM", "formula": "1d20+5", "secret": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let roll_ev = recv_json_of_type(&mut dm_ws, "dice_rolled").await;
    assert_eq!(roll_ev["sender"], "Aragorn");

    p1_ws
        .send(Message::Text(
            json!({ "type": "ping_map", "sender": "Legolas", "x": 120.0, "y": 140.0, "color": "#38bdf8" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let ping_ev = recv_json_of_type(&mut dm_ws, "map_pinged").await;
    assert_eq!(ping_ev["sender"], "Aragorn");

    // 7. Aragorn sí puede mover, actualizar campos permitidos, recibir loot del DM, comprar para sí y pasar SU turno
    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": aragorn_id, "x": 220.0, "y": 240.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let moved_ev = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(moved_ev["id"], aragorn_id);
    assert_eq!(moved_ev["x"], 220.0);

    // NextTurn falla si aún no hay turno activo o si el turno activo pertenece a otro
    p1_ws
        .send(Message::Text(json!({ "type": "next_turn" }).to_string().into()))
        .await
        .unwrap();
    let nt_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(nt_err["code"], "forbidden");

    // Poner iniciativa al token de Aragorn (iniciativa propia permitida) y avanzar DM hasta su turno
    p1_ws
        .send(Message::Text(
            json!({ "type": "update_token", "id": aragorn_id, "initiative": 20 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut p1_ws, "token_updated").await;

    dm_ws
        .send(Message::Text(json!({ "type": "next_turn" }).to_string().into()))
        .await
        .unwrap();
    let turn_dm = recv_json_of_type(&mut p1_ws, "turn_updated").await;
    assert_eq!(turn_dm["active_turn_id"], aragorn_id);
    let _ = recv_json_of_type(&mut dm_ws, "turn_updated").await;

    // Ahora que el turno activo ES de Aragorn, Aragorn puede avanzar su propio turno hacia el siguiente combatiente (Guerrero, ini 15)
    p1_ws
        .send(Message::Text(json!({ "type": "next_turn" }).to_string().into()))
        .await
        .unwrap();
    let turn_p1 = recv_json_of_type(&mut dm_ws, "turn_updated").await;
    assert_eq!(turn_p1["round"], 1);
    assert_ne!(turn_p1["active_turn_id"], aragorn_id);
    let _ = recv_json_of_type(&mut p1_ws, "turn_updated").await;

    // Ahora el turno pertenece a Guerrero (owner=None): Aragorn NO puede volver a pasar turno ajeno
    p1_ws
        .send(Message::Text(json!({ "type": "next_turn" }).to_string().into()))
        .await
        .unwrap();
    let nt_err_other = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(nt_err_other["code"], "forbidden");

    // DM otorga oro y actualiza campaña correctamente
    dm_ws
        .send(Message::Text(
            json!({ "type": "grant_loot", "token_ids": [aragorn_id], "gp": 50 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let loot_upd = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(loot_upd["token"]["sheet"]["currency"]["gp"], 50);
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;

    p1_ws
        .send(Message::Text(
            json!({ "type": "buy_shop_item", "token_id": aragorn_id, "name": "Cuerda", "price_gp": 10 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let buy_upd = recv_json_of_type(&mut dm_ws, "token_updated").await;
    assert_eq!(buy_upd["token"]["sheet"]["currency"]["gp"], 40);

    // DM bloquea capa "tokens" -> Aragorn ya no puede mover su token ni añadir dibujo
    dm_ws
        .send(Message::Text(
            json!({ "type": "set_layer_state", "layer": "tokens", "hidden": false, "locked": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "layer_state_updated").await;
    let _ = recv_json_of_type(&mut dm_ws, "layer_state_updated").await;

    p1_ws
        .send(Message::Text(
            json!({ "type": "move_token", "id": aragorn_id, "x": 500.0, "y": 500.0 })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let locked_move_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(locked_move_err["code"], "forbidden");

    p1_ws
        .send(Message::Text(
            json!({ "type": "add_drawing", "kind": "text", "x": 10.0, "y": 10.0, "text": "Hola", "color": "#fff", "layer": "tokens" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let locked_draw_err = recv_json_of_type(&mut p1_ws, "auth_error").await;
    assert_eq!(locked_draw_err["code"], "forbidden");

    // 8. Conexión en sala ajena usando sesión de mesa-s1b queda rechazada sin estado
    let (st_c2, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Otra Mesa",
            "room_id": "mesa-ajena",
            "gm_secret": "ClaveAjena2026!"
        })),
    )
    .await;
    assert_eq!(st_c2, StatusCode::CREATED);

    let (mut cross_ws, _) = connect_async(format!("{}/mesa-ajena", ws_base)).await.unwrap();
    cross_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let cross_err = recv_json_of_type(&mut cross_ws, "auth_error").await;
    assert_eq!(cross_err["code"], "invalid_session");

    server_handle.abort();
}
