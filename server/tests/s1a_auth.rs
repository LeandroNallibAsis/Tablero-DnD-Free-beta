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
    auth::{
        generate_invite_code, generate_session_token, hash_host_credential,
        hash_host_credential_for_migration, hash_token, verify_host_credential,
        DEFAULT_SESSION_TTL_SECS,
    },
    build_router,
    db::{migrate_legacy_host_credentials, migrate_legacy_host_credentials_with, Db},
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
        let shm = self.path.with_extension("db-shm");
        let wal = self.path.with_extension("db-wal");
        let _ = std::fs::remove_file(shm);
        let _ = std::fs::remove_file(wal);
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
        serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()))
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
            .expect("stream WS cerrado inesperadamente")
            .expect("error leyendo WS");
        if let Message::Text(txt) = msg {
            return serde_json::from_str(&txt).expect("JSON válido del servidor");
        }
    }
}

async fn recv_json_of_type<S>(ws_rx: &mut S, expected_type: &str) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    for _ in 0..15 {
        let msg = recv_json(ws_rx).await;
        if msg["type"] == expected_type {
            return msg;
        }
    }
    panic!("no se recibió mensaje de tipo '{}'", expected_type);
}

#[tokio::test]
async fn rest_auth_invites_sessions_and_secret_non_exposure() {
    let tmp = TempDbFile::new("s1a_rest");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    // 1. Crear campaña A sin PIN manual -> genera host_credential una sola vez y emite sesión DM
    let (status, created_a) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Alfa",
            "description": "Prueba S1-A",
            "room_id": "sala-alfa",
            "host_name": "MaestroAlfa"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let dm_cred_a = created_a["host_credential"]
        .as_str()
        .expect("debe devolver host_credential autogenerada")
        .to_string();
    assert!(dm_cred_a.starts_with("dm_"));
    let dm_tok_a = created_a["session_token"].as_str().unwrap().to_string();
    assert_eq!(created_a["role"], "dm");

    // No se puede sobrescribir una campaña existente vía POST /api/campaigns
    let (dup_status, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Secuestro",
            "room_id": "sala-alfa",
            "gm_secret": "ClaveSegura1234!"
        })),
    )
    .await;
    assert_eq!(dup_status, StatusCode::CONFLICT);

    // Crear campaña B con credencial propia
    let (status_b, created_b) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Campaña Beta",
            "room_id": "sala-beta",
            "gm_secret": "secreto-beta-99"
        })),
    )
    .await;
    assert_eq!(status_b, StatusCode::CREATED);
    assert!(created_b.get("host_credential").is_none());
    let dm_tok_b = created_b["session_token"].as_str().unwrap().to_string();

    // 2. Login DM válido vs inválido + rate limiting
    let (ok_login, dm_login_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/dm-login",
        None,
        Some(json!({
            "room_id": "sala-alfa",
            "host_credential": dm_cred_a,
            "user_name": "DM2"
        })),
    )
    .await;
    assert_eq!(ok_login, StatusCode::OK);
    assert_eq!(dm_login_res["is_gm"], true);
    assert_eq!(dm_login_res["role"], "dm");

    let (bad_login, _) = http_json(
        &app,
        Method::POST,
        "/api/auth/dm-login",
        None,
        Some(json!({
            "room_id": "sala-alfa",
            "host_credential": "clave-erronea"
        })),
    )
    .await;
    assert_eq!(bad_login, StatusCode::UNAUTHORIZED);

    // 3. Invitaciones: creación solo DM, validación, max_uses=1, sala ajena
    let (unauth_inv, _) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-alfa/invites",
        None,
        Some(json!({ "max_uses": 1, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(unauth_inv, StatusCode::UNAUTHORIZED);

    let (inv_status, inv_resp) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-alfa/invites",
        Some(&dm_tok_a),
        Some(json!({ "max_uses": 1, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(inv_status, StatusCode::CREATED);
    let invite_code = inv_resp["invite_code"].as_str().unwrap().to_string();

    // Usar invitación de sala-alfa en sala-beta debe fallar
    let (cross_inv, _) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "sala-beta",
            "invite_code": invite_code,
            "user_name": "Intruso"
        })),
    )
    .await;
    assert_eq!(cross_inv, StatusCode::UNAUTHORIZED);

    // Invitación válida en sala-alfa -> rol player, no dm
    let (join_ok, player_res) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "sala-alfa",
            "invite_code": invite_code,
            "user_name": "Aragorn"
        })),
    )
    .await;
    assert_eq!(join_ok, StatusCode::OK);
    assert_eq!(player_res["role"], "player");
    assert_eq!(player_res["is_gm"], false);
    let player_tok = player_res["session_token"].as_str().unwrap().to_string();

    // Segundo uso de invitación con max_uses=1 debe fallar
    let (reuse_inv, _) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "sala-alfa",
            "invite_code": invite_code,
            "user_name": "Legolas"
        })),
    )
    .await;
    assert_eq!(reuse_inv, StatusCode::UNAUTHORIZED);

    // Jugador no puede listar ni crear invitaciones/sesiones de la sala (403)
    let (p_create_inv, _) = http_json(
        &app,
        Method::POST,
        "/api/rooms/sala-alfa/invites",
        Some(&player_tok),
        Some(json!({ "max_uses": 2 })),
    )
    .await;
    assert_eq!(p_create_inv, StatusCode::FORBIDDEN);

    let (p_list_sess, _) = http_json(
        &app,
        Method::GET,
        "/api/rooms/sala-alfa/sessions",
        Some(&player_tok),
        None,
    )
    .await;
    assert_eq!(p_list_sess, StatusCode::FORBIDDEN);

    // DM de sala-beta no puede consultar sesiones ni invitaciones de sala-alfa (401/403)
    let (other_dm_sess, _) = http_json(
        &app,
        Method::GET,
        "/api/rooms/sala-alfa/sessions",
        Some(&dm_tok_b),
        None,
    )
    .await;
    assert_eq!(other_dm_sess, StatusCode::UNAUTHORIZED);

    // 4. Ningún endpoint público o de listado expone secretos, hashes ni tokens
    let (list_status, camps_json) = http_json(&app, Method::GET, "/api/campaigns", None, None).await;
    assert_eq!(list_status, StatusCode::OK);
    let camps_str = camps_json.to_string();
    assert!(!camps_str.contains(&dm_cred_a));
    assert!(!camps_str.contains("secreto-beta-99"));
    assert!(!camps_str.contains("argon2"));

    let (inv_list_status, inv_list_json) = http_json(
        &app,
        Method::GET,
        "/api/rooms/sala-alfa/invites",
        Some(&dm_tok_a),
        None,
    )
    .await;
    assert_eq!(inv_list_status, StatusCode::OK);
    let inv_list_str = inv_list_json.to_string();
    assert!(!inv_list_str.contains(&invite_code));
    assert!(!inv_list_str.contains(&hash_token(&invite_code)));

    let (sess_list_status, sess_list_json) = http_json(
        &app,
        Method::GET,
        "/api/rooms/sala-alfa/sessions",
        Some(&dm_tok_a),
        None,
    )
    .await;
    assert_eq!(sess_list_status, StatusCode::OK);
    let sess_list_str = sess_list_json.to_string();
    assert!(!sess_list_str.contains(&dm_tok_a));
    assert!(!sess_list_str.contains(&player_tok));
    assert!(!sess_list_str.contains(&hash_token(&player_tok)));

    // 5. GET /api/auth/session y logout invalidan el token
    let (sess_ok, sess_info) =
        http_json(&app, Method::GET, "/api/auth/session", Some(&player_tok), None).await;
    assert_eq!(sess_ok, StatusCode::OK);
    assert_eq!(sess_info["user_name"], "Aragorn");
    assert!(sess_info.get("session_token").is_none());

    let (logout_st, _) =
        http_json(&app, Method::POST, "/api/auth/logout", Some(&player_tok), None).await;
    assert_eq!(logout_st, StatusCode::NO_CONTENT);

    let (after_logout, _) =
        http_json(&app, Method::GET, "/api/auth/session", Some(&player_tok), None).await;
    assert_eq!(after_logout, StatusCode::UNAUTHORIZED);

    // 6. Rate limiter bloquea tras 10 fallos seguidos (ya hubo 1 fallo previo en sala-beta)
    for i in 0..9 {
        let (st, _) = http_json(
            &app,
            Method::POST,
            "/api/auth/join-invite",
            None,
            Some(json!({
                "room_id": "sala-beta",
                "invite_code": format!("inv_falso_{}", i)
            })),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let (limited_st, _) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "sala-beta",
            "invite_code": "inv_falso_11"
        })),
    )
    .await;
    assert_eq!(limited_st, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn ws_auth_identity_sender_spoof_prevention_reconnection_and_revocation() {
    let tmp = TempDbFile::new("s1a_ws");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state.clone());

    let (st, created) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa WS",
            "room_id": "mesa-ws",
            "gm_secret": "DmClaveWs2026!",
            "host_name": "GandalfDM"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let dm_token = created["session_token"].as_str().unwrap().to_string();

    // Crear invitación para jugador
    let (ist, inv) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-ws/invites",
        Some(&dm_token),
        Some(json!({ "max_uses": 3, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(ist, StatusCode::CREATED);
    let invite_code = inv["invite_code"].as_str().unwrap().to_string();

    // Crear segunda sala para probar aislamiento de sesión
    let (st2, _) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Otra Sala",
            "room_id": "otra-sala",
            "gm_secret": "otra-clave-99"
        })),
    )
    .await;
    assert_eq!(st2, StatusCode::CREATED);

    let (ws_base, server_handle) = spawn_ws_server(state.clone()).await;

    // A) Conexión no autenticada: no recibe Welcome y rechaza operaciones protegidas
    let (mut unauth_ws, _) = connect_async(format!("{}/mesa-ws", ws_base)).await.unwrap();
    unauth_ws
        .send(Message::Text(
            json!({ "type": "chat", "sender": "FalsoDM", "text": "Hola" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let resp1 = recv_json(&mut unauth_ws).await;
    assert_eq!(resp1["type"], "auth_error");
    assert_eq!(resp1["code"], "unauthenticated");

    // Intento de join sin credencial ni invitación debe ser rechazado
    unauth_ws
        .send(Message::Text(
            json!({ "type": "join", "user_name": "Atacante", "is_gm": true })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let resp2 = recv_json(&mut unauth_ws).await;
    assert_eq!(resp2["type"], "auth_error");
    assert_eq!(resp2["code"], "auth_required");

    // B) Jugador entra por invitación declarando is_gm: true -> servidor asigna role=player, is_gm=false
    let (mut player_ws, _) = connect_async(format!("{}/mesa-ws", ws_base)).await.unwrap();
    player_ws
        .send(Message::Text(
            json!({
                "type": "join",
                "user_name": "Frodo",
                "is_gm": true,
                "invite_code": invite_code
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let p_auth = recv_json(&mut player_ws).await;
    assert_eq!(p_auth["type"], "auth_result");
    assert_eq!(p_auth["role"], "player");
    assert_eq!(p_auth["is_gm"], false);
    assert_eq!(p_auth["user_name"], "Frodo");
    let player_session_id = p_auth["session_id"].as_str().unwrap().to_string();
    let player_id = p_auth["player_id"].as_str().unwrap().to_string();
    let player_token = p_auth["session_token"].as_str().unwrap().to_string();

    let p_welcome = recv_json(&mut player_ws).await;
    assert_eq!(p_welcome["type"], "welcome");
    assert_eq!(p_welcome["user_id"], player_id);

    // Consumir join_result, handouts_updated, user_joined, users_updated iniciales
    for _ in 0..4 {
        let _ = recv_json(&mut player_ws).await;
    }

    // C) Suplantación de sender en Chat, RollDice y PingMap es neutralizada por el servidor
    player_ws
        .send(Message::Text(
            json!({ "type": "chat", "sender": "GandalfDM", "text": "Soy el DM falso" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let chat_ev = recv_json(&mut player_ws).await;
    assert_eq!(chat_ev["type"], "chat");
    assert_eq!(chat_ev["sender"], "Frodo");

    player_ws
        .send(Message::Text(
            json!({ "type": "roll_dice", "sender": "Sistema", "formula": "1d20+2", "secret": false })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let roll_ev = recv_json(&mut player_ws).await;
    assert_eq!(roll_ev["type"], "dice_rolled");
    assert_eq!(roll_ev["sender"], "Frodo");

    player_ws
        .send(Message::Text(
            json!({ "type": "ping_map", "sender": "OtroJugador", "x": 100.0, "y": 150.0, "color": "#fff" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let ping_ev = recv_json(&mut player_ws).await;
    assert_eq!(ping_ev["type"], "map_pinged");
    assert_eq!(ping_ev["sender"], "Frodo");

    // D) Usar el token de mesa-ws para conectarse a otra-sala debe rechazarse
    let (mut cross_ws, _) = connect_async(format!("{}/otra-sala", ws_base)).await.unwrap();
    cross_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": player_token })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let cross_err = recv_json(&mut cross_ws).await;
    assert_eq!(cross_err["type"], "auth_error");
    assert_eq!(cross_err["code"], "invalid_session");

    // E) Reconexión con mismo token en mesa-ws preserva identidad y reemplaza conexión previa
    let (mut player_ws2, _) = connect_async(format!("{}/mesa-ws", ws_base)).await.unwrap();
    player_ws2
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": player_token })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let reauth = recv_json(&mut player_ws2).await;
    assert_eq!(reauth["type"], "auth_result");
    assert_eq!(reauth["session_id"], player_session_id);
    assert_eq!(reauth["player_id"], player_id);
    assert_eq!(reauth["role"], "player");

    let replaced_msg = recv_json_of_type(&mut player_ws, "auth_error").await;
    assert_eq!(replaced_msg["type"], "auth_error");
    assert_eq!(replaced_msg["code"], "session_replaced");

    // Drenar mensajes iniciales en player_ws2
    for _ in 0..5 {
        let _ = recv_json(&mut player_ws2).await;
    }

    // F) DM revoca la sesión del jugador -> WS activo recibe session_revoked y reconexión falla
    let (rev_st, _) = http_json(
        &app,
        Method::DELETE,
        &format!("/api/rooms/mesa-ws/sessions/{}", player_session_id),
        Some(&dm_token),
        None,
    )
    .await;
    assert_eq!(rev_st, StatusCode::NO_CONTENT);

    let revoked_msg = recv_json(&mut player_ws2).await;
    assert_eq!(revoked_msg["type"], "auth_error");
    assert_eq!(revoked_msg["code"], "session_revoked");

    let (mut retry_ws, _) = connect_async(format!("{}/mesa-ws", ws_base)).await.unwrap();
    retry_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": player_token })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let retry_err = recv_json(&mut retry_ws).await;
    assert_eq!(retry_err["type"], "auth_error");
    assert_eq!(retry_err["code"], "invalid_session");

    // G) Conexión DM válida + Logout por WebSocket invalida la sesión del DM
    let (mut dm_ws, _) = connect_async(format!("{}/mesa-ws", ws_base)).await.unwrap();
    dm_ws
        .send(Message::Text(
            json!({ "type": "authenticate", "session_token": dm_token })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
    let dm_auth = recv_json(&mut dm_ws).await;
    assert_eq!(dm_auth["type"], "auth_result");
    assert_eq!(dm_auth["is_gm"], true);
    for _ in 0..5 {
        let _ = recv_json(&mut dm_ws).await;
    }
    dm_ws
        .send(Message::Text(json!({ "type": "logout" }).to_string().into()))
        .await
        .unwrap();
    let dm_logout = recv_json_of_type(&mut dm_ws, "auth_error").await;
    assert_eq!(dm_logout["code"], "logged_out");

    let (after_ws_logout, _) =
        http_json(&app, Method::GET, "/api/auth/session", Some(&dm_token), None).await;
    assert_eq!(after_ws_logout, StatusCode::UNAUTHORIZED);

    server_handle.abort();
}

#[test]
fn db_migrates_legacy_plaintext_gm_secret_preserves_data_and_handles_expiry_restart() {
    let tmp = TempDbFile::new("s1a_migration");

    // 1. Crear base SQLite con esquema previo (sin tablas S1-A) y datos existentes
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "
            CREATE TABLE rooms (id TEXT PRIMARY KEY, active_scene_id TEXT NOT NULL, round INTEGER NOT NULL DEFAULT 1, active_turn_id TEXT);
            CREATE TABLE scenes (id TEXT PRIMARY KEY, room_id TEXT NOT NULL, name TEXT NOT NULL, map_url TEXT, fog_enabled INTEGER NOT NULL DEFAULT 0, fog_reveals_json TEXT NOT NULL DEFAULT '[]', weather TEXT NOT NULL DEFAULT 'none');
            CREATE TABLE tokens (id TEXT PRIMARY KEY, scene_id TEXT NOT NULL, data_json TEXT NOT NULL);
            CREATE TABLE campaigns (id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', gm_secret TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL DEFAULT 0);
            INSERT INTO campaigns (id, name, description, gm_secret, created_at)
            VALUES ('mesa-legacy', 'Mesa Antigua', 'Con datos', 'pin123', 1000);
            INSERT INTO rooms (id, active_scene_id, round, active_turn_id)
            VALUES ('mesa-legacy', 'sc-legacy', 3, NULL);
            INSERT INTO scenes (id, room_id, name, map_url, fog_enabled, fog_reveals_json, weather)
            VALUES ('sc-legacy', 'mesa-legacy', 'Mazmorra Antigua', NULL, 0, '[]', 'none');
            ",
        )
        .unwrap();
    }

    // 2. Abrir Db (debe migrar pin123 a Argon2id, limpiar gm_secret y preservar sala/escena)
    let session_tok = generate_session_token().unwrap();
    let invite_code = generate_invite_code().unwrap();
    {
        let db = Db::open(tmp.path_str()).unwrap();
        let loaded = db.load_existing_room("mesa-legacy").unwrap();
        assert_eq!(loaded.round, 3);
        assert_eq!(loaded.active_scene_id, "sc-legacy");

        // El secreto migrado sigue validando vía Argon2id, y un secreto erróneo falla
        assert!(db.verify_host_credential("mesa-legacy", Some("pin123")));
        assert!(!db.verify_host_credential("mesa-legacy", Some("otro")));
        assert!(!db.verify_host_credential("mesa-legacy", None));

        // Verificar que campaigns.gm_secret en disco fue limpiado
        let conn = Connection::open(tmp.path_str()).unwrap();
        let raw_secret: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'mesa-legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(raw_secret, "");

        // Crear sesión e invitación expirada y válida
        let identity = db
            .create_player_and_session(
                "mesa-legacy",
                "DM-Legacy",
                vtt_server::auth::SessionRole::Dm,
                &hash_token(&session_tok),
                DEFAULT_SESSION_TTL_SECS,
            )
            .unwrap();
        assert!(identity.authenticated);

        db.create_invite(
            "mesa-legacy",
            &identity.player_id,
            &hash_token(&invite_code),
            2,
            3600,
        )
        .unwrap();

        // Insertar invitación expirada y sesión expirada en DB para verificar rechazo
        let expired_tok = "vtt_expired_test_token";
        conn.execute(
            "INSERT INTO auth_sessions (id, room_id, player_id, role, token_hash, created_at, expires_at, revoked_at, last_seen_at)
             VALUES ('sess-exp', 'mesa-legacy', ?1, 'player', ?2, 100, 200, NULL, 100)",
            params![&identity.player_id, hash_token(expired_tok)],
        )
        .unwrap();
        assert!(db
            .validate_session_token(&hash_token(expired_tok), Some("mesa-legacy"))
            .is_none());

        let expired_inv = "inv_expired_test_code";
        conn.execute(
            "INSERT INTO room_invites (id, room_id, code_hash, created_by_player_id, max_uses, uses_count, expires_at, revoked_at, created_at)
             VALUES ('inv-exp', 'mesa-legacy', ?1, ?2, 5, 0, 200, NULL, 100)",
            params![hash_token(expired_inv), &identity.player_id],
        )
        .unwrap();
        assert!(db
            .consume_invite_and_create_session(
                "mesa-legacy",
                &hash_token(expired_inv),
                "Tardío",
                &hash_token("vtt_tardio"),
                3600,
            )
            .is_err());
    }

    // 3. Simular reinicio del servidor reabriendo la misma DB
    {
        let db_restarted = Db::open(tmp.path_str()).unwrap();
        let validated = db_restarted
            .validate_session_token(&hash_token(&session_tok), Some("mesa-legacy"))
            .expect("la sesión debe sobrevivir al reinicio del servidor");
        assert_eq!(validated.player_name, "DM-Legacy");
        assert!(validated.role.is_dm());

        // Invitación creada antes del reinicio sigue siendo válida
        let joined = db_restarted
            .consume_invite_and_create_session(
                "mesa-legacy",
                &hash_token(&invite_code),
                "Bardo",
                &hash_token("vtt_bardo_session"),
                3600,
            )
            .unwrap();
        assert!(!joined.role.is_dm());
    }
}

#[tokio::test]
async fn rest_rejects_weak_manual_dm_credentials_and_never_stores_plaintext() {
    let tmp = TempDbFile::new("s1a_cred_policy");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state);

    // 1. Rechazar credenciales manuales cortas o débiles con 400 Bad Request
    for weak in ["1234", "Abc123!@#", "aaaaaaaaaaaa", "123456789012"] {
        let (st, err_body) = http_json(
            &app,
            Method::POST,
            "/api/campaigns",
            None,
            Some(json!({
                "name": "Mesa Débil",
                "room_id": "mesa-debil",
                "gm_secret": weak
            })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        assert_eq!(err_body["error"], "invalid_credential");
    }

    // 2. Aceptar credencial manual fuerte y validar login posterior
    let strong = "GuardianMesa2026!";
    let (ok_st, created) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Fuerte",
            "room_id": "mesa-fuerte",
            "gm_secret": strong,
            "host_name": "DM-Fuerte"
        })),
    )
    .await;
    assert_eq!(ok_st, StatusCode::CREATED);
    assert!(created.get("host_credential").is_none());

    // Verificar que en SQLite solo se guarda Argon2id y nunca texto plano
    {
        let conn = Connection::open(tmp.path_str()).unwrap();
        let legacy_col: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'mesa-fuerte'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(legacy_col, "");

        let stored_hash: String = conn
            .query_row(
                "SELECT credential_hash FROM room_host_credentials WHERE room_id = 'mesa-fuerte'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(stored_hash.starts_with("$argon2id$"));
        assert!(!stored_hash.contains(strong));
    }

    let (login_st, login_body) = http_json(
        &app,
        Method::POST,
        "/api/auth/dm-login",
        None,
        Some(json!({
            "room_id": "mesa-fuerte",
            "host_credential": strong,
            "user_name": "DM-Login"
        })),
    )
    .await;
    assert_eq!(login_st, StatusCode::OK);
    assert_eq!(login_body["role"], "dm");
}

#[tokio::test]
async fn mesa_1_bootstraps_and_supports_dm_and_invite_flow() {
    let tmp = TempDbFile::new("s1a_mesa1");
    let db = Db::open(tmp.path_str()).unwrap();
    let state = AppState::new(db);
    let app = build_router(state);

    // mesa-1 creada como sala estándar con credencial fuerte y unión por invitación
    let (st, created) = http_json(
        &app,
        Method::POST,
        "/api/campaigns",
        None,
        Some(json!({
            "name": "Mesa Principal",
            "room_id": "mesa-1",
            "gm_secret": "MesaUnoSegura2026!",
            "host_name": "DungeonMaster1"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let dm_token = created["session_token"].as_str().unwrap().to_string();

    let (list_st, list_body) = http_json(&app, Method::GET, "/api/campaigns", None, None).await;
    assert_eq!(list_st, StatusCode::OK);
    let has_mesa_1 = list_body
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "mesa-1" && c["has_gm_pin"] == true);
    assert!(has_mesa_1);

    let (inv_st, inv_body) = http_json(
        &app,
        Method::POST,
        "/api/rooms/mesa-1/invites",
        Some(&dm_token),
        Some(json!({ "max_uses": 2, "ttl_secs": 3600 })),
    )
    .await;
    assert_eq!(inv_st, StatusCode::CREATED);
    let code = inv_body["invite_code"].as_str().unwrap().to_string();

    let (join_st, join_body) = http_json(
        &app,
        Method::POST,
        "/api/auth/join-invite",
        None,
        Some(json!({
            "room_id": "mesa-1",
            "invite_code": code,
            "user_name": "Explorador"
        })),
    )
    .await;
    assert_eq!(join_st, StatusCode::OK);
    assert_eq!(join_body["room_id"], "mesa-1");
    assert_eq!(join_body["role"], "player");
}

#[test]
fn legacy_migration_never_loses_secret_on_hash_or_insert_failure_and_is_idempotent() {
    let tmp = TempDbFile::new("s1a_migration_safety");

    // Inicializar esquema mediante Db::open y luego preparar escenarios de migración
    {
        let _db = Db::open(tmp.path_str()).unwrap();
    }

    // Caso A: Ya existe una credencial Argon2id válida -> conserva el hash existente y limpia gm_secret
    let existing_hash = hash_host_credential("CredencialExistente2026!").unwrap();
    {
        let mut conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "INSERT INTO campaigns (id, name, description, gm_secret, created_at)
             VALUES ('sala-con-hash', 'Con Hash', '', 'viejo-pin', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO room_host_credentials (room_id, credential_hash, created_at, rotated_at)
             VALUES ('sala-con-hash', ?1, 1000, 1000)",
            params![&existing_hash],
        )
        .unwrap();

        let migrated = migrate_legacy_host_credentials(&mut conn).unwrap();
        assert_eq!(migrated, 1);

        let cleared: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'sala-con-hash'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cleared, "");

        let stored_hash: String = conn
            .query_row(
                "SELECT credential_hash FROM room_host_credentials WHERE room_id = 'sala-con-hash'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_hash, existing_hash);
        assert!(verify_host_credential("CredencialExistente2026!", &stored_hash));
    }

    // Caso B: Fallo al generar el hash -> conserva intacto gm_secret y no inserta nada
    {
        let mut conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute(
            "INSERT INTO campaigns (id, name, description, gm_secret, created_at)
             VALUES ('sala-hash-fail', 'Fallo Hash', '', 'secreto-intacto', 1000)",
            [],
        )
        .unwrap();

        let err = migrate_legacy_host_credentials_with(&mut conn, |_| {
            Err("fallo simulado de Argon2".to_string())
        })
        .unwrap_err();
        assert!(err.contains("fallo simulado de Argon2"));

        let still_there: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(still_there, "secreto-intacto");

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM room_host_credentials WHERE room_id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    // Caso C: Fallo de inserción en room_host_credentials -> rollback y conservación de gm_secret
    {
        let mut conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "CREATE TEMP TRIGGER block_cred_insert
             BEFORE INSERT ON room_host_credentials
             WHEN NEW.room_id = 'sala-hash-fail'
             BEGIN
                 SELECT RAISE(ABORT, 'insercion bloqueada');
             END;",
        )
        .unwrap();

        let err = migrate_legacy_host_credentials_with(
            &mut conn,
            hash_host_credential_for_migration,
        )
        .unwrap_err();
        assert!(err.contains("insercion bloqueada"));

        let still_there: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(still_there, "secreto-intacto");

        conn.execute_batch("DROP TRIGGER block_cred_insert;").unwrap();
    }

    // Caso D: Fallo al limpiar gm_secret tras insertar -> la transacción revierte también el INSERT
    {
        let mut conn = Connection::open(tmp.path_str()).unwrap();
        conn.execute_batch(
            "CREATE TEMP TRIGGER block_campaign_clear
             BEFORE UPDATE OF gm_secret ON campaigns
             WHEN OLD.id = 'sala-hash-fail'
             BEGIN
                 SELECT RAISE(ABORT, 'limpieza bloqueada');
             END;",
        )
        .unwrap();

        let err = migrate_legacy_host_credentials(&mut conn).unwrap_err();
        assert!(err.contains("limpieza bloqueada"));

        let still_there: String = conn
            .query_row(
                "SELECT gm_secret FROM campaigns WHERE id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(still_there, "secreto-intacto");

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM room_host_credentials WHERE room_id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);

        conn.execute_batch("DROP TRIGGER block_campaign_clear;").unwrap();
    }

    // Caso E: Reinicio / repetición tras resolver bloqueos -> migra exactamente una vez y luego es idempotente
    {
        let db1 = Db::open(tmp.path_str()).unwrap();
        assert!(db1.verify_host_credential("sala-hash-fail", Some("secreto-intacto")));
        drop(db1);

        let db2 = Db::open(tmp.path_str()).unwrap();
        assert!(db2.verify_host_credential("sala-hash-fail", Some("secreto-intacto")));
        assert!(db2.verify_host_credential("sala-con-hash", Some("CredencialExistente2026!")));

        let mut conn = Connection::open(tmp.path_str()).unwrap();
        let repeated = migrate_legacy_host_credentials(&mut conn).unwrap();
        assert_eq!(repeated, 0);

        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM room_host_credentials WHERE room_id = 'sala-hash-fail'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1);
    }
}
