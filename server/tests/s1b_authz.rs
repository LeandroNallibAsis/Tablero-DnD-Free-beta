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
    db::{Db, DbWriteError},
    protocol::{CompendiumEntry, ManualInfo, Token},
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
    let (_, folders_public) = http_json(&app, Method::GET, "/api/asset-folders", None, None).await;
    assert_eq!(folders_public.as_array().unwrap().len(), 0);
    let (_, folders_dm) =
        http_json(&app, Method::GET, "/api/asset-folders", Some(&dm_alfa), None).await;
    assert_eq!(folders_dm.as_array().unwrap().len(), 1);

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
    let p1_id = p1_res["player_id"].as_str().unwrap().to_string();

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
    let p2_id = p2_res["player_id"].as_str().unwrap().to_string();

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
                "owner": p2_id,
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

    // 3. Aragorn crea su propio token declarando falsamente owner="DM" -> servidor fuerza owner=player_id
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
    assert_eq!(aragorn_added["token"]["owner"], p1_id);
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

#[tokio::test]
async fn token_ownership_uses_stable_player_id_even_with_duplicate_display_names() {
    let tmp = TempDbFile::new("s1b_dup_names");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Homónimos",
            "room_id": "mesa-dup",
            "gm_secret": "ClaveHom2026!",
            "host_name": "DMHom"
        })),
    )
    .await;
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    let (_, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-dup/invites",
        Some(&dm_tok),
        Some(json!({ "max_uses": 5, "ttl_secs": 3600 })),
    )
    .await;
    let code = inv["invite_code"].as_str().unwrap().to_string();

    // Dos jugadores distintos con exactamente el mismo nombre visible "Aragorn"
    let (_, p1) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "mesa-dup", "invite_code": code, "user_name": "Aragorn" })),
    )
    .await;
    let (_, p2) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({ "room_id": "mesa-dup", "invite_code": code, "user_name": "Aragorn" })),
    )
    .await;
    let p1_tok = p1["session_token"].as_str().unwrap().to_string();
    let p1_id = p1["player_id"].as_str().unwrap().to_string();
    let p2_tok = p2["session_token"].as_str().unwrap().to_string();
    let p2_id = p2["player_id"].as_str().unwrap().to_string();
    assert_ne!(p1_id, p2_id);

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/mesa-dup", ws_base)).await.unwrap();
    dm_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": dm_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "welcome").await;

    let (mut p1_ws, _) = connect_async(format!("{}/mesa-dup", ws_base)).await.unwrap();
    p1_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": p1_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p1_ws, "welcome").await;

    let (mut p2_ws, _) = connect_async(format!("{}/mesa-dup", ws_base)).await.unwrap();
    p2_ws
        .send(Message::Text(json!({ "type": "authenticate", "session_token": p2_tok }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut p2_ws, "welcome").await;

    // P1 crea un token -> el propietario almacenado es p1_id (no "Aragorn")
    p1_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "MontarazUno",
                "color": "#2563eb",
                "size": 1,
                "layer": "tokens",
                "x": 100.0,
                "y": 100.0,
                "hp": 30,
                "max_hp": 30,
                "ac": 16
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let added = recv_json_of_type(&mut p1_ws, "token_added").await;
    assert_eq!(added["token"]["owner"], p1_id);
    let tok_id = added["token"]["id"].as_str().unwrap().to_string();
    let _ = recv_json_of_type(&mut dm_ws, "token_added").await;
    let _ = recv_json_of_type(&mut p2_ws, "token_added").await;

    // P2 (mismo nombre "Aragorn") intenta todas las operaciones protegidas -> TODAS rechazadas
    let p2_attacks = [
        json!({ "type": "move_token", "id": tok_id, "x": 450.0, "y": 450.0 }),
        json!({ "type": "move_tokens", "moves": [{ "id": tok_id, "x": 450.0, "y": 450.0 }] }),
        json!({ "type": "update_token", "id": tok_id, "label": "Robado", "hp": 1 }),
        json!({ "type": "group_hp_adjust", "token_ids": [tok_id], "delta": -15 }),
        json!({ "type": "group_rest", "kind": "long", "token_ids": [tok_id] }),
        json!({ "type": "buy_shop_item", "token_id": tok_id, "name": "Espada", "price_gp": 0 }),
        json!({ "type": "remove_token", "id": tok_id }),
    ];
    for msg in p2_attacks {
        p2_ws.send(Message::Text(msg.to_string().into())).await.unwrap();
        let err = recv_json_of_type(&mut p2_ws, "auth_error").await;
        assert_eq!(err["code"], "forbidden", "homónimo P2 debió fallar en {}", msg["type"]);
    }
    assert_no_broadcast_of_type(
        &mut dm_ws,
        &["token_moved", "tokens_moved", "token_updated", "tokens_updated", "token_removed"],
    )
    .await;

    // P1 conserva el control sobre su token
    p1_ws
        .send(Message::Text(json!({ "type": "move_token", "id": tok_id, "x": 180.0, "y": 190.0 }).to_string().into()))
        .await
        .unwrap();
    let mv_ok = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(mv_ok["id"], tok_id);
    assert_eq!(mv_ok["x"], 180.0);

    // El DM conserva control administrativo (puede editar y eliminar)
    dm_ws
        .send(Message::Text(json!({ "type": "update_token", "id": tok_id, "hp": 25 }).to_string().into()))
        .await
        .unwrap();
    let dm_upd = recv_json_of_type(&mut p1_ws, "token_updated").await;
    assert_eq!(dm_upd["token"]["hp"], 25);

    dm_ws
        .send(Message::Text(json!({ "type": "remove_token", "id": tok_id }).to_string().into()))
        .await
        .unwrap();
    let dm_rem = recv_json_of_type(&mut p1_ws, "token_removed").await;
    assert_eq!(dm_rem["id"], tok_id);

    server_handle.abort();
}

#[tokio::test]
async fn legacy_token_owner_migration_resolves_unique_and_protects_ambiguous() {
    let tmp = TempDbFile::new("s1b_legacy_tok_owner");
    let p_uniq_tok = generate_session_token().unwrap();
    let p_dup1_tok = generate_session_token().unwrap();
    let p_dup2_tok = generate_session_token().unwrap();
    let dm_tok = generate_session_token().unwrap();

    // Sembrar base heredada con jugadores homónimos ("Duplicado") y jugador único ("Unico")
    {
        let db_init = Db::open(tmp.path_str()).unwrap();
        drop(db_init);
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "INSERT INTO campaigns (id, name, description, gm_secret, created_at) VALUES ('sala-mig', 'Migración', '', '', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO rooms (id, active_scene_id, round, active_turn_id) VALUES ('sala-mig', 'sc-mig', 1, NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO scenes (id, room_id, name, map_url, fog_enabled, fog_reveals_json, weather) VALUES ('sc-mig', 'sala-mig', 'Escena 1', NULL, 0, '[]', 'none')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO room_players (id, room_id, display_name, role, created_at) VALUES
             ('pid-dm', 'sala-mig', 'DM', 'dm', 1000),
             ('pid-unico', 'sala-mig', 'Unico', 'player', 1000),
             ('pid-dup-1', 'sala-mig', 'Duplicado', 'player', 1000),
             ('pid-dup-2', 'sala-mig', 'Duplicado', 'player', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO auth_sessions (id, room_id, player_id, role, token_hash, created_at, expires_at, revoked_at, last_seen_at) VALUES
             ('s-dm', 'sala-mig', 'pid-dm', 'dm', ?1, 1000, 9999999999, NULL, 1000),
             ('s-unico', 'sala-mig', 'pid-unico', 'player', ?2, 1000, 9999999999, NULL, 1000),
             ('s-dup1', 'sala-mig', 'pid-dup-1', 'player', ?3, 1000, 9999999999, NULL, 1000),
             ('s-dup2', 'sala-mig', 'pid-dup-2', 'player', ?4, 1000, 9999999999, NULL, 1000)",
            params![
                hash_token(&dm_tok),
                hash_token(&p_uniq_tok),
                hash_token(&p_dup1_tok),
                hash_token(&p_dup2_tok)
            ],
        )
        .unwrap();

        let make_tok = |id: &str, label: &str, owner: &str| {
            let mut t: Token = serde_json::from_value(json!({
                "id": id,
                "label": label,
                "x": 50.0,
                "y": 50.0,
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "hp": 20,
                "max_hp": 20,
                "ac": 14,
                "owner": owner,
                "team": "players"
            }))
            .unwrap();
            t.owner = Some(owner.to_string());
            serde_json::to_string(&t).unwrap()
        };

        conn.execute(
            "INSERT INTO tokens (id, scene_id, data_json) VALUES
             ('tok-unico', 'sc-mig', ?1),
             ('tok-ambig', 'sc-mig', ?2),
             ('tok-desc', 'sc-mig', ?3)",
            params![
                make_tok("tok-unico", "TokenUnico", "Unico"),
                make_tok("tok-ambig", "TokenAmbiguo", "Duplicado"),
                make_tok("tok-desc", "TokenDesconocido", "Fantasma")
            ],
        )
        .unwrap();
    }

    // Al abrir Db debe migrar tok-unico -> pid-unico, pero NO asignar tok-ambig ni tok-desc
    let db = Db::open(tmp.path_str()).unwrap();
    let loaded = db.load_existing_room("sala-mig").unwrap();
    assert_eq!(loaded.active_scene.tokens["tok-unico"].owner.as_deref(), Some("pid-unico"));
    assert_eq!(loaded.active_scene.tokens["tok-ambig"].owner.as_deref(), Some("Duplicado"));
    assert_eq!(loaded.active_scene.tokens["tok-desc"].owner.as_deref(), Some("Fantasma"));

    let state = AppState::new(db);
    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/sala-mig", ws_base)).await.unwrap();
    dm_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": dm_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "welcome").await;

    let (mut uniq_ws, _) = connect_async(format!("{}/sala-mig", ws_base)).await.unwrap();
    uniq_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": p_uniq_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut uniq_ws, "welcome").await;

    let (mut dup1_ws, _) = connect_async(format!("{}/sala-mig", ws_base)).await.unwrap();
    dup1_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": p_dup1_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut dup1_ws, "welcome").await;

    let (mut dup2_ws, _) = connect_async(format!("{}/sala-mig", ws_base)).await.unwrap();
    dup2_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": p_dup2_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut dup2_ws, "welcome").await;

    // Unico puede mover su token migrado
    uniq_ws
        .send(Message::Text(json!({ "type": "move_token", "id": "tok-unico", "x": 120.0, "y": 130.0 }).to_string().into()))
        .await
        .unwrap();
    let mv_u = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(mv_u["id"], "tok-unico");

    // Ninguno de los jugadores llamados "Duplicado" puede controlar tok-ambig ni tok-desc
    for ws in [&mut dup1_ws, &mut dup2_ws] {
        ws.send(Message::Text(json!({ "type": "move_token", "id": "tok-ambig", "x": 99.0, "y": 99.0 }).to_string().into())).await.unwrap();
        let e1 = recv_json_of_type(ws, "auth_error").await;
        assert_eq!(e1["code"], "forbidden");

        ws.send(Message::Text(json!({ "type": "move_token", "id": "tok-desc", "x": 99.0, "y": 99.0 }).to_string().into())).await.unwrap();
        let e2 = recv_json_of_type(ws, "auth_error").await;
        assert_eq!(e2["code"], "forbidden");
    }

    // DM reasigna tok-ambig a pid-dup-2 -> solo pid-dup-2 adquiere control; pid-dup-1 sigue denegado
    dm_ws
        .send(Message::Text(json!({ "type": "update_token", "id": "tok-ambig", "owner": "pid-dup-2" }).to_string().into()))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dup2_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut dup1_ws, "token_updated").await;
    let _ = recv_json_of_type(&mut dm_ws, "token_updated").await;

    dup1_ws
        .send(Message::Text(json!({ "type": "move_token", "id": "tok-ambig", "x": 200.0, "y": 200.0 }).to_string().into()))
        .await
        .unwrap();
    let d1_err = recv_json_of_type(&mut dup1_ws, "auth_error").await;
    assert_eq!(d1_err["code"], "forbidden");

    dup2_ws
        .send(Message::Text(json!({ "type": "move_token", "id": "tok-ambig", "x": 210.0, "y": 210.0 }).to_string().into()))
        .await
        .unwrap();
    let d2_mv = recv_json_of_type(&mut dm_ws, "token_moved").await;
    assert_eq!(d2_mv["id"], "tok-ambig");

    server_handle.abort();
}

#[tokio::test]
async fn ws_session_expiration_enforces_active_close_and_blocks_post_expiry_mutations() {
    let tmp = TempDbFile::new("s1b_ws_expiry");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Expiración",
            "room_id": "mesa-exp",
            "gm_secret": "ClaveExp2026!",
            "host_name": "DMExp"
        })),
    )
    .await;
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    // Sesión de jugador con vencimiento corto (2s efectivos en DB) y otra sesión revocable
    let short_tok = generate_session_token().unwrap();
    let short_id = state
        .db
        .create_player_and_session(
            "mesa-exp",
            "Efimero",
            SessionRole::Player,
            &hash_token(&short_tok),
            60,
        )
        .unwrap();
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        let short_exp = now_unix_secs() + 2;
        conn.execute(
            "UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2",
            params![short_exp, &short_id.session_id],
        )
        .unwrap();
    }

    let rev_tok = generate_session_token().unwrap();
    let rev_id = state
        .db
        .create_player_and_session(
            "mesa-exp",
            "Revocable",
            SessionRole::Player,
            &hash_token(&rev_tok),
            3600,
        )
        .unwrap();

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/mesa-exp", ws_base)).await.unwrap();
    dm_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": dm_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "welcome").await;

    let (mut short_ws, _) = connect_async(format!("{}/mesa-exp", ws_base)).await.unwrap();
    short_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": short_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut short_ws, "welcome").await;

    let (mut rev_ws, _) = connect_async(format!("{}/mesa-exp", ws_base)).await.unwrap();
    rev_ws.send(Message::Text(json!({ "type": "authenticate", "session_token": rev_tok }).to_string().into())).await.unwrap();
    let _ = recv_json_of_type(&mut rev_ws, "welcome").await;

    // Mientras la sesión corta está vigente, puede operar normalmente (crear su token)
    short_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "HeroeEfimero",
                "color": "#3b82f6",
                "size": 1,
                "layer": "tokens",
                "x": 60.0,
                "y": 60.0,
                "hp": 10,
                "max_hp": 10,
                "ac": 12
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut dm_ws, "token_added").await;

    // Sin desconectarse voluntariamente, el servidor cierra al vencer el TTL de 1s emitiendo session_expired
    let exp_err = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        recv_json_of_type(&mut short_ws, "auth_error"),
    )
    .await
    .expect("el servidor debe cerrar activamente la conexión al expirar");
    assert_eq!(exp_err["code"], "session_expired");

    // Intentar enviar otra operación luego de expirar no produce ninguna mutación ni broadcast
    let _ = short_ws
        .send(Message::Text(
            json!({
                "type": "add_token",
                "label": "PostExpiracion",
                "color": "#ff0000",
                "size": 1,
                "layer": "tokens",
                "x": 90.0,
                "y": 90.0
            })
            .to_string()
            .into(),
        ))
        .await;
    assert_no_broadcast_of_type(&mut dm_ws, &["token_added", "chat"]).await;

    // Sesión vigente (DM) y revocación manual siguen funcionando normalmente
    dm_ws
        .send(Message::Text(json!({ "type": "chat", "sender": "DMExp", "text": "Sigo activo" }).to_string().into()))
        .await
        .unwrap();
    let dm_chat = recv_json_of_type(&mut rev_ws, "chat").await;
    assert_eq!(dm_chat["text"], "Sigo activo");

    let (rev_st, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/rooms/mesa-exp/sessions/{}", rev_id.session_id),
        Some(&dm_tok),
        None,
    )
    .await;
    assert_eq!(rev_st, StatusCode::NO_CONTENT);
    let rev_err = recv_json_of_type(&mut rev_ws, "auth_error").await;
    assert_eq!(rev_err["code"], "session_revoked");

    server_handle.abort();
}

#[tokio::test]
async fn sqlite_manual_and_compendium_atomicity_and_error_propagation() {
    let tmp = TempDbFile::new("s1b_db_atomicity");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa DB",
            "room_id": "mesa-db",
            "gm_secret": "ClaveDbAtom2026!"
        })),
    )
    .await;
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    // 1. Importación exitosa
    let ok_manual = ManualInfo {
        id: "manual-ok".into(),
        title: "Manual OK".into(),
        version: "1.0".into(),
        author: "Tester".into(),
        description: "OK".into(),
        is_builtin: false,
        enabled: true,
        entry_count: 1,
    };
    let ok_entry = CompendiumEntry {
        id: "entry-ok".into(),
        manual_id: "manual-ok".into(),
        category: "feat".into(),
        name: "Dote OK".into(),
        data_json: "{}".into(),
        mechanics_json: "{}".into(),
    };
    state.db.import_manual(&ok_manual, &[ok_entry], &[]).unwrap();
    assert!(state.db.list_manuals().iter().any(|m| m.id == "manual-ok"));
    assert!(state.db.list_compendium(false).iter().any(|e| e.id == "entry-ok"));

    // 2. Fallo a mitad de import_manual -> rollback total (ni manual ni entradas parciales persisten, REST 500 sin detalle SQLite)
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER fail_compendium_insert
             BEFORE INSERT ON compendium_entries
             WHEN NEW.manual_id = 'manual-fallido'
             BEGIN
                 SELECT RAISE(ABORT, 'detalle interno secreto');
             END;",
        )
        .unwrap();
    }
    let (imp_err_st, imp_err_body) = http_json(
        &app,
        Method::POST,
        "/api/manuals/import",
        Some(&dm_tok),
        Some(json!({
            "id": "manual-fallido",
            "title": "Manual Fallido",
            "entries": [{ "id": "e-fail-1", "category": "feat", "name": "No Debe Persistir" }]
        })),
    )
    .await;
    assert_eq!(imp_err_st, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(imp_err_body["error"], "internal_error");
    assert!(!imp_err_body.to_string().contains("detalle interno secreto"));
    assert!(!state.db.list_manuals().iter().any(|m| m.id == "manual-fallido"));
    assert!(!state.db.list_compendium(false).iter().any(|e| e.id == "e-fail-1"));

    // 3. Fallo en upsert_compendium_entry -> no deja manual vacío huérfano
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "DROP TRIGGER fail_compendium_insert;
             CREATE TRIGGER fail_upsert_entry
             BEFORE INSERT ON compendium_entries
             WHEN NEW.manual_id = 'manual-huerfano'
             BEGIN
                 SELECT RAISE(ABORT, 'fallo upsert');
             END;",
        )
        .unwrap();
    }
    let orphan_entry = CompendiumEntry {
        id: "e-orphan".into(),
        manual_id: "manual-huerfano".into(),
        category: "spell".into(),
        name: "Hechizo Fallido".into(),
        data_json: "{}".into(),
        mechanics_json: "{}".into(),
    };
    assert!(matches!(
        state.db.upsert_compendium_entry(&orphan_entry),
        Err(DbWriteError::DbError(_))
    ));
    assert!(!state.db.list_manuals().iter().any(|m| m.id == "manual-huerfano"));

    // Upsert exitoso cuando no hay fallo
    let custom_entry = CompendiumEntry {
        id: "e-custom-ok".into(),
        manual_id: "custom-homebrew".into(),
        category: "spell".into(),
        name: "Rayo Nuevo".into(),
        data_json: "{}".into(),
        mechanics_json: "{}".into(),
    };
    state.db.upsert_compendium_entry(&custom_entry).unwrap();
    assert!(state.db.list_compendium(false).iter().any(|e| e.id == "e-custom-ok"));

    // 4. Fallo durante delete_manual tras borrar entradas -> rollback conserva manual Y sus entradas
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "DROP TRIGGER fail_upsert_entry;
             CREATE TRIGGER fail_manual_delete
             BEFORE DELETE ON manuals
             WHEN OLD.id = 'manual-ok'
             BEGIN
                 SELECT RAISE(ABORT, 'fallo delete manual');
             END;",
        )
        .unwrap();
    }
    assert!(matches!(state.db.delete_manual("manual-ok"), Err(DbWriteError::DbError(_))));
    assert!(state.db.list_manuals().iter().any(|m| m.id == "manual-ok"));
    assert!(state.db.list_compendium(false).iter().any(|e| e.id == "entry-ok"));

    // Al quitar trigger, delete_manual elimina manual y entradas atómicamente; builtin sigue protegido
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch("DROP TRIGGER fail_manual_delete;").unwrap();
    }
    state.db.delete_manual("manual-ok").unwrap();
    assert!(!state.db.list_manuals().iter().any(|m| m.id == "manual-ok"));
    assert!(!state.db.list_compendium(false).iter().any(|e| e.id == "entry-ok"));

    let builtin_id = state
        .db
        .list_manuals()
        .into_iter()
        .find(|m| m.is_builtin)
        .unwrap()
        .id;
    assert_eq!(state.db.delete_manual(&builtin_id), Err(DbWriteError::ProtectedBuiltin));
}

#[tokio::test]
async fn rest_auth_order_runs_before_json_deserialization() {
    let tmp = TempDbFile::new("s1b_rest_order");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state);

    // Bootstrap campaña + login DM + invitación (públicos deben seguir funcionando)
    let (st_c, created) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Orden",
            "room_id": "mesa-orden",
            "gm_secret": "ClaveOrden2026!"
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);

    let (st_login, login_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/dm-login",
        None,
        Some(json!({ "room_id": "mesa-orden", "host_credential": "ClaveOrden2026!" })),
    )
    .await;
    assert_eq!(st_login, StatusCode::OK);
    let dm_tok = login_res["session_token"].as_str().unwrap().to_string();

    let (st_inv, inv_res) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-orden/invites",
        Some(&dm_tok),
        Some(json!({ "max_uses": 2 })),
    )
    .await;
    assert_eq!(st_inv, StatusCode::CREATED);
    let (st_join, player_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-orden",
            "invite_code": inv_res["invite_code"],
            "user_name": "P1"
        })),
    )
    .await;
    assert_eq!(st_join, StatusCode::OK);
    let player_tok = player_res["session_token"].as_str().unwrap().to_string();

    let protected_posts = [
        ("/api/manuals/import", json!({ "id": "m-o", "title": "M" })),
        ("/api/compendium", json!({ "id": "c-o", "manual_id": "custom-homebrew", "category": "feat", "name": "C" })),
        ("/api/assets", json!({ "id": "", "name": "A", "category": "prop", "url": "/a.png" })),
        ("/api/asset-folders", json!({ "id": "", "name": "F", "category": "all", "visibility": "public" })),
    ];

    for (path, valid_body) in &protected_posts {
        // Sin token + JSON válido -> 401
        let (st_no_valid, _) = http_json(&app, Method::POST, path, None, Some(valid_body.clone())).await;
        assert_eq!(st_no_valid, StatusCode::UNAUTHORIZED, "sin token válido en {}", path);

        // Sin token + JSON incompleto/inválido -> 401 (NUNCA 422)
        let raw_bad_req = Request::builder()
            .method(Method::POST)
            .uri(*path)
            .header("content-type", "application/json")
            .body(Body::from("{malformed_json"))
            .unwrap();
        let resp_bad_no_tok = app.clone().oneshot(raw_bad_req).await.unwrap();
        assert_eq!(
            resp_bad_no_tok.status(),
            StatusCode::UNAUTHORIZED,
            "sin token + JSON inválido en {}",
            path
        );

        let (st_empty_no_tok, _) = http_json(&app, Method::POST, path, None, Some(json!({}))).await;
        assert_eq!(
            st_empty_no_tok,
            StatusCode::UNAUTHORIZED,
            "sin token + JSON vacío en {}",
            path
        );

        // Token jugador + JSON inválido -> 403 antes que 422
        let (st_pl_bad, _) = http_json(&app, Method::POST, path, Some(&player_tok), Some(json!({}))).await;
        assert_eq!(st_pl_bad, StatusCode::FORBIDDEN, "jugador + JSON vacío en {}", path);

        // Token jugador + JSON válido -> 403
        let (st_pl, _) = http_json(&app, Method::POST, path, Some(&player_tok), Some(valid_body.clone())).await;
        assert_eq!(st_pl, StatusCode::FORBIDDEN, "jugador en {}", path);

        // Token DM + JSON inválido -> 422 (validación JSON normal tras autenticar)
        let (st_dm_bad, _) = http_json(&app, Method::POST, path, Some(&dm_tok), Some(json!({}))).await;
        assert_eq!(st_dm_bad, StatusCode::UNPROCESSABLE_ENTITY, "DM + JSON vacío en {}", path);

        // Token DM + JSON válido -> 200/201
        let (st_dm_ok, _) = http_json(&app, Method::POST, path, Some(&dm_tok), Some(valid_body.clone())).await;
        assert!(
            st_dm_ok == StatusCode::OK || st_dm_ok == StatusCode::CREATED,
            "DM válido en {} devolvió {}",
            path,
            st_dm_ok
        );
    }

    assert!(created["session_token"].as_str().is_some());
}

#[tokio::test]
async fn ws_session_expiration_during_and_before_initialization() {
    let tmp = TempDbFile::new("s1b_ws_init_exp");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Init Exp",
            "room_id": "mesa-init-exp",
            "gm_secret": "ClaveInit2026!",
            "host_name": "DMInit"
        })),
    )
    .await;
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();

    // Token secreto para un handout visible que no debe filtrarse si expira al inicializar
    let room = state.get_existing_room("mesa-init-exp").await.unwrap();
    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    // 1. Sesión ya expirada antes de inicializar -> rechazada sin recibir bienvenida ni datos de sala
    let pre_exp_tok = generate_session_token().unwrap();
    let pre_exp_id = state
        .db
        .create_player_and_session(
            "mesa-init-exp",
            "PreExpirado",
            SessionRole::Player,
            &hash_token(&pre_exp_tok),
            60,
        )
        .unwrap();
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2",
            params![now_unix_secs() - 5, &pre_exp_id.session_id],
        )
        .unwrap();
    }

    let (mut pre_ws, _) = connect_async(format!("{}/mesa-init-exp", ws_base))
        .await
        .unwrap();
    pre_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": pre_exp_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let pre_err = recv_json_of_type(&mut pre_ws, "auth_error").await;
    assert_eq!(pre_err["code"], "invalid_session");
    assert_no_broadcast_of_type(
        &mut pre_ws,
        &[
            "auth_result",
            "welcome",
            "handouts_updated",
            "users_updated",
        ],
    )
    .await;

    // 2. Sesión válida al validar credencial que expira durante build_welcome_snapshot()
    let dur_tok = generate_session_token().unwrap();
    let dur_id = state
        .db
        .create_player_and_session(
            "mesa-init-exp",
            "DuranteInit",
            SessionRole::Player,
            &hash_token(&dur_tok),
            60,
        )
        .unwrap();
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2",
            params![now_unix_secs() + 1, &dur_id.session_id],
        )
        .unwrap();
    }

    // Bloqueamos determinísticamente room.tokens mientras el servidor intenta construir el snapshot
    let tokens_guard = room.tokens.write().await;

    let (mut dur_ws, _) = connect_async(format!("{}/mesa-init-exp", ws_base))
        .await
        .unwrap();
    dur_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dur_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let mut received_types: Vec<String> = Vec::new();
    let saw_close_or_eof: bool;
    loop {
        let next_res = tokio::time::timeout(std::time::Duration::from_secs(3), dur_ws.next())
            .await
            .expect("el vencimiento durante inicialización debe cortar el socket antes de 3s");
        match next_res {
            None => {
                saw_close_or_eof = true;
                break;
            }
            Some(Ok(Message::Close(_))) => {
                saw_close_or_eof = true;
                break;
            }
            Some(Ok(Message::Text(txt))) => {
                let v: Value = serde_json::from_str(&txt).unwrap();
                received_types.push(v["type"].as_str().unwrap_or("").to_string());
                if v["type"] == "auth_error" {
                    assert_eq!(v["code"], "session_expired");
                }
            }
            Some(Ok(_)) => {}
            Some(Err(_)) => {
                saw_close_or_eof = true;
                break;
            }
        }
    }
    assert!(saw_close_or_eof, "el socket debe cerrarse al expirar durante init");
    assert_eq!(
        received_types,
        vec!["auth_error".to_string()],
        "no deben enviarse auth_result, welcome, handouts ni users tras expirar durante init"
    );

    drop(tokens_guard);
    tokio::task::yield_now().await;
    assert!(
        !room.users.read().await.contains_key(&dur_id.player_id),
        "el jugador expirado durante init no debe quedar registrado en room.users"
    );

    // 3. Sesión vigente recibe bienvenida y opera normalmente; logout y revocación siguen funcionando
    let ok_tok = generate_session_token().unwrap();
    let _ok_id = state
        .db
        .create_player_and_session(
            "mesa-init-exp",
            "Vigente",
            SessionRole::Player,
            &hash_token(&ok_tok),
            3600,
        )
        .unwrap();
    let rev_tok = generate_session_token().unwrap();
    let rev_id = state
        .db
        .create_player_and_session(
            "mesa-init-exp",
            "ARevocar",
            SessionRole::Player,
            &hash_token(&rev_tok),
            3600,
        )
        .unwrap();

    let (mut ok_ws, _) = connect_async(format!("{}/mesa-init-exp", ws_base))
        .await
        .unwrap();
    ok_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": ok_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let ok_auth = recv_json_of_type(&mut ok_ws, "auth_result").await;
    assert_eq!(ok_auth["user_name"], "Vigente");
    let _ = recv_json_of_type(&mut ok_ws, "welcome").await;

    let (mut rev_ws, _) = connect_async(format!("{}/mesa-init-exp", ws_base))
        .await
        .unwrap();
    rev_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": rev_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let _ = recv_json_of_type(&mut rev_ws, "welcome").await;

    ok_ws
        .send(Message::Text(
            json!({ "type": "chat", "sender": "Vigente", "text": "Hola sala" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let chat_ev = recv_json_of_type(&mut rev_ws, "chat").await;
    assert_eq!(chat_ev["text"], "Hola sala");

    // Revocación vía REST sigue cerrando el socket
    let (rev_st, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/rooms/mesa-init-exp/sessions/{}", rev_id.session_id),
        Some(&dm_tok),
        None,
    )
    .await;
    assert_eq!(rev_st, StatusCode::NO_CONTENT);
    let rev_err = recv_json_of_type(&mut rev_ws, "auth_error").await;
    assert_eq!(rev_err["code"], "session_revoked");

    // Logout por WS sigue cerrando el socket
    ok_ws
        .send(Message::Text(json!({ "type": "logout" }).to_string().into()))
        .await
        .unwrap();
    let logout_err = recv_json_of_type(&mut ok_ws, "auth_error").await;
    assert_eq!(logout_err["code"], "logged_out");

    server_handle.abort();
}

#[tokio::test]
async fn ws_session_expiration_while_waiting_for_room_users_lock() {
    let tmp = TempDbFile::new("s1b_ws_users_lock_exp");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (_, camp) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Lock Users",
            "room_id": "mesa-lock-exp",
            "gm_secret": "ClaveLock2026!",
            "host_name": "DMLock"
        })),
    )
    .await;
    let dm_tok = camp["session_token"].as_str().unwrap().to_string();
    let room = state.get_existing_room("mesa-lock-exp").await.unwrap();
    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    let (mut dm_ws, _) = connect_async(format!("{}/mesa-lock-exp", ws_base))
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
    let _ = recv_json_of_type(&mut dm_ws, "welcome").await;
    let _ = recv_json_of_type(&mut dm_ws, "users_updated").await;

    // Sesión con vencimiento controlable (2s) y sesión de control vigente
    let exp_tok = generate_session_token().unwrap();
    let exp_id = state
        .db
        .create_player_and_session(
            "mesa-lock-exp",
            "BloqueadoExp",
            SessionRole::Player,
            &hash_token(&exp_tok),
            60,
        )
        .unwrap();
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2",
            params![now_unix_secs() + 2, &exp_id.session_id],
        )
        .unwrap();
    }

    let ctrl_tok = generate_session_token().unwrap();
    let ctrl_id = state
        .db
        .create_player_and_session(
            "mesa-lock-exp",
            "ControlVigente",
            SessionRole::Player,
            &hash_token(&ctrl_tok),
            3600,
        )
        .unwrap();

    // Retenemos room.users.write() para que el snapshot termine y el registro quede esperando el bloqueo
    let users_guard = room.users.write().await;

    let (mut exp_ws, _) = connect_async(format!("{}/mesa-lock-exp", ws_base))
        .await
        .unwrap();
    exp_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": exp_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    // Mientras espera el bloqueo (antes de expirar), no debe haber recibido ningún mensaje inicial ni emitido broadcasts
    let early_msg = tokio::time::timeout(std::time::Duration::from_millis(250), exp_ws.next()).await;
    assert!(
        early_msg.is_err(),
        "mientras espera room.users.write() no debe recibir AuthResult, Welcome, JoinResult ni HandoutsUpdated: {:?}",
        early_msg
    );
    assert_no_broadcast_of_type(&mut dm_ws, &["user_joined", "users_updated"]).await;

    // Mantener users_guard retenido hasta que venza la sesión (~2s)
    let mut received_types: Vec<String> = Vec::new();
    let saw_close_or_eof: bool;
    loop {
        let next_res = tokio::time::timeout(std::time::Duration::from_secs(4), exp_ws.next())
            .await
            .expect("la espera del bloqueo debe abortar con session_expired al vencer");
        match next_res {
            None => {
                saw_close_or_eof = true;
                break;
            }
            Some(Ok(Message::Close(_))) => {
                saw_close_or_eof = true;
                break;
            }
            Some(Ok(Message::Text(txt))) => {
                let v: Value = serde_json::from_str(&txt).unwrap();
                received_types.push(v["type"].as_str().unwrap_or("").to_string());
                if v["type"] == "auth_error" {
                    assert_eq!(v["code"], "session_expired");
                }
            }
            Some(Ok(_)) => {}
            Some(Err(_)) => {
                saw_close_or_eof = true;
                break;
            }
        }
    }
    assert!(saw_close_or_eof);
    assert_eq!(received_types, vec!["auth_error".to_string()]);
    assert_no_broadcast_of_type(&mut dm_ws, &["user_joined", "users_updated"]).await;

    drop(users_guard);
    tokio::task::yield_now().await;
    assert!(
        !room.users.read().await.contains_key(&exp_id.player_id),
        "el jugador expirado esperando room.users.write() no debe quedar registrado"
    );

    // Caso de control: sesión vigente espera el bloqueo y al liberarse se inicializa normalmente
    let users_guard_ctrl = room.users.write().await;
    let (mut ctrl_ws, _) = connect_async(format!("{}/mesa-lock-exp", ws_base))
        .await
        .unwrap();
    ctrl_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": ctrl_tok })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let ctrl_early = tokio::time::timeout(std::time::Duration::from_millis(150), ctrl_ws.next()).await;
    assert!(ctrl_early.is_err());

    drop(users_guard_ctrl);

    let auth_res = recv_json_of_type(&mut ctrl_ws, "auth_result").await;
    assert_eq!(auth_res["player_id"], ctrl_id.player_id);
    let welcome = recv_json_of_type(&mut ctrl_ws, "welcome").await;
    assert!(
        welcome["users"]
            .as_array()
            .unwrap()
            .iter()
            .any(|u| u["user_id"] == ctrl_id.player_id)
    );
    let join_res = recv_json_of_type(&mut ctrl_ws, "join_result").await;
    assert_eq!(join_res["reason"], Value::Null);
    let _ = recv_json_of_type(&mut ctrl_ws, "handouts_updated").await;

    let dm_joined = recv_json_of_type(&mut dm_ws, "user_joined").await;
    assert_eq!(dm_joined["user_id"], ctrl_id.player_id);
    let dm_users = recv_json_of_type(&mut dm_ws, "users_updated").await;
    assert!(
        dm_users["users"]
            .as_array()
            .unwrap()
            .iter()
            .any(|u| u["user_id"] == ctrl_id.player_id)
    );
    assert!(room.users.read().await.contains_key(&ctrl_id.player_id));

    server_handle.abort();
}
