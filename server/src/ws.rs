use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        FromRequestParts, Path, Query, State,
    },
    http::{header::AUTHORIZATION, request::Parts, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use futures_util::{SinkExt, StreamExt};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    pin::Pin,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    auth::{
        generate_host_credential, generate_invite_code, generate_session_token,
        hash_host_credential, hash_token, now_unix_secs, sanitize_display_name, SessionIdentity,
        SessionRole, DEFAULT_INVITE_TTL_SECS, DEFAULT_SESSION_TTL_SECS, MAX_INVITE_TTL_SECS,
        MAX_INVITE_USES,
    },
    db::DbWriteError,
    dice::{
        parse_recharge_threshold, roll_expression, roll_initiative_from_dex,
        roll_recharge_with_rule,
    },
    fog_memory::compute_player_active_memory_shapes,
    protocol::{
        AssetFolder, AssetItem, AudioState, AuthSessionResponse, CampaignInfo, CharacterSheet,
        ClientMessage, CompendiumEntry, CreateCampaignResponse, CreateInviteResponse, DrawPoint,
        FogMemorySnapshot, FogReveal, InventoryItem, InviteSummary, LayerConfig, ManualInfo,
        MapDrawing, MonsterTemplate, PinnedTemplate, RoomUser, ServerMessage, SessionSummary, Token,
        Wall,
    },
    state::{AppState, Room, RoomBroadcast, SessionControl},
    validation::{
        MAX_AC, MAX_AURA_RADIUS, MAX_BATCH_SIZE, MAX_CHAT_LEN, MAX_ECONOMY_AMOUNT, MAX_HP,
        MAX_INITIATIVE, MAX_INVENTORY_ITEMS, MAX_ITEM_QTY, MAX_LABEL_LEN, MAX_RADIUS, MAX_TEXT_LEN,
        MAX_TOKEN_SIZE, MAX_UVTT_WALLS, MAX_WEIGHT, MIN_AC, MIN_INITIATIVE, ValidationError,
        movement_blocked_by_walls, parse_whisper_command, validate_ambience,
        validate_character_sheet, validate_coord, validate_display_2d, validate_display_3d,
        validate_drawing, validate_finite_range, validate_grid, validate_layer, validate_monster,
        validate_non_empty_text, validate_pin, validate_prop, validate_team, validate_template,
        validate_text_len, validate_timed_effects, validate_wall, normalize_wall_state,
    },
    visibility::{
        PlayerCombatView, RoomChatVisibility, SceneVisibilitySnapshot, filter_broadcast_for_player,
        filter_for_player, is_layer_hidden_for_players, is_token_owned_by, is_wall_visible_to_players,
        is_token_visible_to_players,
    },
};

#[cfg(test)]
use crate::visibility::project_token_for_player;

#[derive(Serialize)]
pub struct ApiErrorResponse {
    pub error: String,
    pub message: String,
}

fn api_error(status: StatusCode, code: &str, msg: impl Into<String>) -> (StatusCode, Json<ApiErrorResponse>) {
    (
        status,
        Json(ApiErrorResponse {
            error: code.to_string(),
            message: msg.into(),
        }),
    )
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(AUTHORIZATION)?.to_str().ok()?.trim();
    let token = raw.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

fn require_bearer_session(
    headers: &HeaderMap,
    state: &AppState,
    expected_room: Option<&str>,
) -> Result<SessionIdentity, (StatusCode, Json<ApiErrorResponse>)> {
    let Some(token) = extract_bearer_token(headers) else {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Se requiere un token de sesión válido.",
        ));
    };
    let token_hash = hash_token(&token);
    state
        .db
        .validate_session_token(&token_hash, expected_room)
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_session",
                "Sesión inválida, expirada o revocada.",
            )
        })
}

fn require_dm_session(
    headers: &HeaderMap,
    state: &AppState,
    room_id: &str,
) -> Result<SessionIdentity, (StatusCode, Json<ApiErrorResponse>)> {
    let identity = require_bearer_session(headers, state, Some(room_id))?;
    if !identity.role.is_dm() {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Solo el Director de Juego (DM) de esta sala puede realizar esta operación.",
        ));
    }
    Ok(identity)
}

fn require_any_dm_session(
    headers: &HeaderMap,
    state: &AppState,
) -> Result<SessionIdentity, (StatusCode, Json<ApiErrorResponse>)> {
    let identity = require_bearer_session(headers, state, None)?;
    if !identity.role.is_dm() {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Solo un Director de Juego (DM) autenticado puede realizar esta operación.",
        ));
    }
    Ok(identity)
}

pub struct AuthenticatedSession(pub SessionIdentity);

impl FromRequestParts<AppState> for AuthenticatedSession {
    type Rejection = (StatusCode, Json<ApiErrorResponse>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let identity = require_bearer_session(&parts.headers, state, None)?;
        Ok(Self(identity))
    }
}

pub struct AuthenticatedAnyDm(pub SessionIdentity);

impl FromRequestParts<AppState> for AuthenticatedAnyDm {
    type Rejection = (StatusCode, Json<ApiErrorResponse>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let identity = require_any_dm_session(&parts.headers, state)?;
        Ok(Self(identity))
    }
}

pub struct AuthenticatedRoomDm(pub SessionIdentity);

impl FromRequestParts<AppState> for AuthenticatedRoomDm {
    type Rejection = (StatusCode, Json<ApiErrorResponse>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let params = Path::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| api_error(StatusCode::BAD_REQUEST, "invalid_room", "Sala inválida."))?;
        let room_id = params
            .get("room_id")
            .map(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "invalid_room", "Sala inválida."))?;
        let identity = require_dm_session(&parts.headers, state, room_id)?;
        Ok(Self(identity))
    }
}

fn map_db_write_error(err: DbWriteError) -> (StatusCode, Json<ApiErrorResponse>) {
    match err {
        DbWriteError::ProtectedBuiltin => api_error(
            StatusCode::FORBIDDEN,
            "protected_builtin",
            "Los manuales y entradas integradas del sistema no pueden modificarse ni eliminarse.",
        ),
        DbWriteError::NotFound => api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "El recurso solicitado no existe.",
        ),
        DbWriteError::DbError(detail) => {
            warn!("Error interno de SQLite en operación REST: {}", detail);
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "No se pudo completar la operación en la base de datos.",
            )
        }
    }
}

fn to_auth_session_response(identity: &SessionIdentity, token: Option<String>) -> AuthSessionResponse {
    AuthSessionResponse {
        session_id: identity.session_id.clone(),
        room_id: identity.room_id.clone(),
        player_id: identity.player_id.clone(),
        user_name: identity.player_name.clone(),
        role: identity.role.as_str().to_string(),
        is_gm: identity.role.is_dm(),
        created_at: identity.created_at,
        expires_at: identity.expires_at,
        session_token: token,
    }
}

#[derive(Deserialize)]
pub struct CreateCampaignRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub gm_secret: String,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default)]
    pub host_name: Option<String>,
}

#[derive(Deserialize)]
pub struct DmLoginRequest {
    pub room_id: String,
    pub host_credential: String,
    #[serde(default)]
    pub user_name: Option<String>,
}

#[derive(Deserialize)]
pub struct JoinInviteRequest {
    pub room_id: String,
    pub invite_code: String,
    #[serde(default)]
    pub user_name: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateInviteRequest {
    #[serde(default = "default_invite_max_uses")]
    pub max_uses: u32,
    #[serde(default = "default_invite_ttl")]
    pub ttl_secs: i64,
}

fn default_invite_max_uses() -> u32 {
    5
}

fn default_invite_ttl() -> i64 {
    DEFAULT_INVITE_TTL_SECS
}

pub async fn list_campaigns_handler(State(state): State<AppState>) -> Json<Vec<CampaignInfo>> {
    Json(state.db.list_campaigns())
}

pub async fn create_campaign_handler(
    State(state): State<AppState>,
    Json(payload): Json<CreateCampaignRequest>,
) -> Result<(StatusCode, Json<CreateCampaignResponse>), (StatusCode, Json<ApiErrorResponse>)> {
    if let Err(err) = validate_text_len(&payload.name, MAX_LABEL_LEN, "name") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&payload.description, MAX_TEXT_LEN, "description") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Some(ref rid) = payload.room_id {
        if let Err(err) = validate_text_len(rid, 100, "room_id") {
            return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
        }
    }
    let raw_id = payload
        .room_id
        .unwrap_or_default()
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect::<String>();
    let id = if raw_id.is_empty() {
        let slug: String = payload
            .name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        if slug.is_empty() {
            format!("camp-{}", &Uuid::new_v4().to_string()[..6])
        } else {
            format!("{}-{}", slug, &Uuid::new_v4().to_string()[..4])
        }
    } else {
        raw_id
    };
    let name = if payload.name.trim().is_empty() {
        id.clone()
    } else {
        payload.name.trim().to_string()
    };

    let limiter_key = format!("create:{}", id);
    if state.auth_limiter.is_limited(&limiter_key) {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Demasiados intentos de creación para esta sala. Espera un momento antes de volver a intentar.",
        ));
    }

    let provided_secret = payload.gm_secret.trim().to_string();
    let (raw_secret, generated_secret) = if provided_secret.is_empty() {
        let generated = generate_host_credential()
            .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_error", e))?;
        (generated.clone(), Some(generated))
    } else {
        (provided_secret, None)
    };

    let cred_hash = match hash_host_credential(&raw_secret) {
        Ok(h) => h,
        Err(e) => {
            state.auth_limiter.record_failure(&limiter_key);
            return Err(api_error(StatusCode::BAD_REQUEST, "invalid_credential", e));
        }
    };

    if let Err(err) = state
        .db
        .create_campaign(&id, &name, payload.description.trim(), &cred_hash)
    {
        state.auth_limiter.record_failure(&limiter_key);
        return Err(api_error(StatusCode::CONFLICT, "room_exists", err));
    }
    state.auth_limiter.reset(&limiter_key);

    // Pre-crear la sala/escena inicial para que tenga al menos 1 escena
    let _ = state.get_or_create_room(&id).await;
    let info = state.db.get_campaign(&id);

    let session_token = generate_session_token()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_error", e))?;
    let host_name = sanitize_display_name(payload.host_name.as_deref(), "DM");
    let identity = state
        .db
        .create_player_and_session(
            &id,
            &host_name,
            SessionRole::Dm,
            &hash_token(&session_token),
            DEFAULT_SESSION_TTL_SECS,
        )
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "session_error", e))?;

    Ok((
        StatusCode::CREATED,
        Json(CreateCampaignResponse {
            campaign: info,
            host_credential: generated_secret,
            session_token,
            session_id: identity.session_id,
            player_id: identity.player_id,
            role: identity.role.as_str().to_string(),
            expires_at: identity.expires_at,
        }),
    ))
}

pub async fn dm_login_handler(
    State(state): State<AppState>,
    Json(payload): Json<DmLoginRequest>,
) -> Result<Json<AuthSessionResponse>, (StatusCode, Json<ApiErrorResponse>)> {
    let room_id = payload.room_id.trim();
    if room_id.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_room",
            "Debes indicar una sala válida.",
        ));
    }
    let limiter_key = format!("dm:{}", room_id);
    if state.auth_limiter.is_limited(&limiter_key) {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Demasiados intentos fallidos. Espera un momento antes de volver a intentar.",
        ));
    }

    let valid = state.db.room_exists(room_id)
        && state
            .db
            .verify_host_credential(room_id, Some(&payload.host_credential));
    if !valid {
        state.auth_limiter.record_failure(&limiter_key);
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "Credenciales inválidas o sala no disponible.",
        ));
    }

    state.auth_limiter.reset(&limiter_key);
    let session_token = generate_session_token()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_error", e))?;
    let display_name = sanitize_display_name(payload.user_name.as_deref(), "DM");
    let identity = state
        .db
        .create_player_and_session(
            room_id,
            &display_name,
            SessionRole::Dm,
            &hash_token(&session_token),
            DEFAULT_SESSION_TTL_SECS,
        )
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "session_error", e))?;

    Ok(Json(to_auth_session_response(&identity, Some(session_token))))
}

pub async fn join_invite_handler(
    State(state): State<AppState>,
    Json(payload): Json<JoinInviteRequest>,
) -> Result<Json<AuthSessionResponse>, (StatusCode, Json<ApiErrorResponse>)> {
    let room_id = payload.room_id.trim();
    let code = payload.invite_code.trim();
    if room_id.is_empty() || code.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Debes indicar sala y código de invitación.",
        ));
    }
    let limiter_key = format!("inv:{}", room_id);
    if state.auth_limiter.is_limited(&limiter_key) {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Demasiados intentos fallidos. Espera un momento antes de volver a intentar.",
        ));
    }
    if !state.db.room_exists(room_id) {
        state.auth_limiter.record_failure(&limiter_key);
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_invite",
            "Invitación inválida o expirada.",
        ));
    }

    let session_token = generate_session_token()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_error", e))?;
    let display_name = sanitize_display_name(payload.user_name.as_deref(), "Aventurero");
    let identity = match state.db.consume_invite_and_create_session(
        room_id,
        &hash_token(code),
        &display_name,
        &hash_token(&session_token),
        DEFAULT_SESSION_TTL_SECS,
    ) {
        Ok(id) => id,
        Err(_) => {
            state.auth_limiter.record_failure(&limiter_key);
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_invite",
                "Invitación inválida o expirada.",
            ));
        }
    };

    state.auth_limiter.reset(&limiter_key);
    Ok(Json(to_auth_session_response(&identity, Some(session_token))))
}

pub async fn get_session_handler(
    AuthenticatedSession(identity): AuthenticatedSession,
) -> Json<AuthSessionResponse> {
    Json(to_auth_session_response(&identity, None))
}

pub async fn logout_handler(
    headers: HeaderMap,
    State(state): State<AppState>,
) -> StatusCode {
    if let Some(token) = extract_bearer_token(&headers) {
        if let Some(session_id) = state.db.revoke_session_by_token_hash(&hash_token(&token)) {
            state
                .notify_session_control(&session_id, SessionControl::Logout)
                .await;
        }
    }
    StatusCode::NO_CONTENT
}

pub async fn create_invite_handler(
    AuthenticatedRoomDm(identity): AuthenticatedRoomDm,
    Path(room_id): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<CreateInviteRequest>,
) -> Result<(StatusCode, Json<CreateInviteResponse>), (StatusCode, Json<ApiErrorResponse>)> {
    let invite_code = generate_invite_code()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "entropy_error", e))?;
    let max_uses = payload.max_uses.clamp(1, MAX_INVITE_USES);
    let ttl_secs = payload.ttl_secs.clamp(60, MAX_INVITE_TTL_SECS);
    let invite = state
        .db
        .create_invite(
            &room_id,
            &identity.player_id,
            &hash_token(&invite_code),
            max_uses,
            ttl_secs,
        )
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "invite_error", e))?;

    Ok((
        StatusCode::CREATED,
        Json(CreateInviteResponse {
            invite,
            invite_code,
        }),
    ))
}

pub async fn list_invites_handler(
    AuthenticatedRoomDm(_dm): AuthenticatedRoomDm,
    Path(room_id): Path<String>,
    State(state): State<AppState>,
) -> Json<Vec<InviteSummary>> {
    Json(state.db.list_room_invites(&room_id))
}

pub async fn revoke_invite_handler(
    AuthenticatedRoomDm(_dm): AuthenticatedRoomDm,
    Path((room_id, invite_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    if state.db.revoke_invite(&room_id, &invite_id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Invitación no encontrada.",
        ))
    }
}

pub async fn list_sessions_handler(
    AuthenticatedRoomDm(_dm): AuthenticatedRoomDm,
    Path(room_id): Path<String>,
    State(state): State<AppState>,
) -> Json<Vec<SessionSummary>> {
    Json(state.db.list_room_sessions(&room_id))
}

pub async fn revoke_session_handler(
    AuthenticatedRoomDm(_dm): AuthenticatedRoomDm,
    Path((room_id, session_id)): Path<(String, String)>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    if state.db.revoke_session_by_id(&room_id, &session_id) {
        state
            .notify_session_control(
                &session_id,
                SessionControl::Revoked("Tu sesión fue revocada por el DM.".to_string()),
            )
            .await;
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Sesión no encontrada.",
        ))
    }
}

pub async fn delete_campaign_handler(
    AuthenticatedRoomDm(_dm): AuthenticatedRoomDm,
    Path(room_id): Path<String>,
    State(state): State<AppState>,
) -> StatusCode {
    let sessions = state.db.list_room_sessions(&room_id);
    for s in sessions {
        state
            .notify_session_control(
                &s.id,
                SessionControl::Revoked("La campaña fue eliminada.".to_string()),
            )
            .await;
    }
    {
        let mut rooms = state.rooms.write().await;
        rooms.remove(&room_id);
    }
    state.db.delete_campaign(&room_id);
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
pub struct FogMemoryQuery {
    #[serde(default)]
    pub player_id: Option<String>,
}

pub async fn get_fog_memory_handler(
    AuthenticatedSession(identity): AuthenticatedSession,
    Path((room_id, scene_id)): Path<(String, String)>,
    Query(query): Query<FogMemoryQuery>,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ApiErrorResponse>)> {
    if identity.room_id != room_id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "No tenés permiso para consultar la memoria de niebla de otra campaña.",
        ));
    }
    if !state.db.scene_belongs_to_room(&room_id, &scene_id) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "La escena solicitada no existe en esta campaña.",
        ));
    }

    if !identity.role.is_dm() {
        if let Some(ref req_pid) = query.player_id {
            let trimmed = req_pid.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case(&identity.player_id) {
                return Err(api_error(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "No tenés permiso para consultar la memoria de otro jugador.",
                ));
            }
        }
        let snap = state
            .db
            .load_player_fog_memory(&room_id, &scene_id, &identity.player_id);
        return Ok(Json(serde_json::json!({
            "room_id": room_id,
            "scene_id": snap.scene_id,
            "player_id": identity.player_id,
            "revision": snap.revision,
            "shapes": snap.shapes,
        })));
    }

    if let Some(ref req_pid) = query.player_id {
        let trimmed = req_pid.trim();
        if trimmed.is_empty() || !state.db.player_belongs_to_room(&room_id, trimmed) {
            return Err(api_error(
                StatusCode::NOT_FOUND,
                "not_found",
                "El jugador indicado no pertenece a esta campaña.",
            ));
        }
        let snap = state.db.load_player_fog_memory(&room_id, &scene_id, trimmed);
        return Ok(Json(serde_json::json!({
            "room_id": room_id,
            "scene_id": snap.scene_id,
            "player_id": trimmed,
            "revision": snap.revision,
            "shapes": snap.shapes,
        })));
    }

    let list = state.db.list_scene_fog_memory(&room_id, &scene_id);
    let players: Vec<serde_json::Value> = list
        .into_iter()
        .map(|(player_id, snap)| {
            serde_json::json!({
                "player_id": player_id,
                "revision": snap.revision,
                "shapes": snap.shapes,
            })
        })
        .collect();
    Ok(Json(serde_json::json!({
        "room_id": room_id,
        "scene_id": scene_id,
        "players": players,
    })))
}

pub async fn delete_fog_memory_handler(
    AuthenticatedSession(identity): AuthenticatedSession,
    Path((room_id, scene_id)): Path<(String, String)>,
    Query(query): Query<FogMemoryQuery>,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ApiErrorResponse>)> {
    if identity.room_id != room_id || !identity.role.is_dm() {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Solo el Director de Juego (DM) de esta sala puede limpiar la memoria explorada.",
        ));
    }
    if !state.db.scene_belongs_to_room(&room_id, &scene_id) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "La escena solicitada no existe en esta campaña.",
        ));
    }

    let target_pid = match query.player_id {
        Some(ref raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || !state.db.player_belongs_to_room(&room_id, trimmed) {
                return Err(api_error(
                    StatusCode::NOT_FOUND,
                    "not_found",
                    "El jugador indicado no pertenece a esta campaña.",
                ));
            }
            Some(trimmed.to_string())
        }
        None => None,
    };

    let reset_revisions = state
        .db
        .reset_fog_memory(&room_id, &scene_id, target_pid.as_deref())
        .unwrap_or_default();

    let maybe_room = {
        let rooms = state.rooms.read().await;
        rooms.get(&room_id).cloned()
    };
    if let Some(room) = maybe_room {
        let active_scene_id = room.active_scene_id.read().await.clone();
        if active_scene_id == scene_id {
            broadcast_fog_memory_reset(&room, &scene_id, &reset_revisions, target_pid.as_deref())
                .await;
        }
    }

    Ok(Json(serde_json::json!({
        "ok": true,
        "scene_id": scene_id,
        "player_id": target_pid,
    })))
}

#[derive(Deserialize)]
pub struct ImportManualRequest {
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub entries: Vec<CompendiumEntryInput>,
    #[serde(default)]
    pub monsters: Vec<MonsterTemplate>,
}

#[derive(Deserialize)]
pub struct CompendiumEntryInput {
    #[serde(default)]
    pub id: String,
    pub category: String,
    pub name: String,
    #[serde(default)]
    pub data: serde_json::Value,
    #[serde(default)]
    pub mechanics: serde_json::Value,
    #[serde(default)]
    pub data_json: Option<String>,
    #[serde(default)]
    pub mechanics_json: Option<String>,
}

#[derive(Deserialize)]
pub struct ToggleManualRequest {
    pub enabled: bool,
}

pub async fn list_manuals_handler(State(state): State<AppState>) -> Json<Vec<ManualInfo>> {
    Json(state.db.list_manuals())
}

pub async fn import_manual_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    State(state): State<AppState>,
    Json(payload): Json<ImportManualRequest>,
) -> Result<(StatusCode, Json<ManualInfo>), (StatusCode, Json<ApiErrorResponse>)> {
    if let Some(ref mid) = payload.id {
        if let Err(err) = validate_text_len(mid, 100, "id") {
            return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
        }
    }
    if let Err(err) = validate_text_len(&payload.title, MAX_LABEL_LEN, "title") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&payload.version, 64, "version") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&payload.author, MAX_LABEL_LEN, "author") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&payload.description, MAX_TEXT_LEN, "description") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if payload.entries.len() > 5_000 || payload.monsters.len() > 1_000 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "El manual excede el tamaño máximo permitido.",
        ));
    }
    for entry in &payload.entries {
        if let Err(err) = validate_non_empty_text(&entry.name, MAX_LABEL_LEN, "entry.name") {
            return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
        }
        if let Err(err) = validate_non_empty_text(&entry.category, 64, "entry.category") {
            return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
        }
    }
    for monster in &payload.monsters {
        if let Err(err) = validate_monster(monster) {
            return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
        }
    }
    let raw_id = payload.id.unwrap_or_default().trim().to_string();
    let manual_id = if raw_id.is_empty() {
        format!("manual-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        raw_id
    };
    let manual = ManualInfo {
        id: manual_id.clone(),
        title: if payload.title.trim().is_empty() {
            manual_id.clone()
        } else {
            payload.title.trim().to_string()
        },
        version: if payload.version.trim().is_empty() {
            "1.0".to_string()
        } else {
            payload.version.trim().to_string()
        },
        author: payload.author.trim().to_string(),
        description: payload.description.trim().to_string(),
        is_builtin: false,
        enabled: true,
        entry_count: payload.entries.len(),
    };
    let entries: Vec<CompendiumEntry> = payload
        .entries
        .into_iter()
        .map(|e| CompendiumEntry {
            id: if e.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                e.id
            },
            manual_id: manual_id.clone(),
            category: e.category,
            name: e.name,
            data_json: e
                .data_json
                .unwrap_or_else(|| serde_json::to_string(&e.data).unwrap_or_else(|_| "{}".into())),
            mechanics_json: e.mechanics_json.unwrap_or_else(|| {
                serde_json::to_string(&e.mechanics).unwrap_or_else(|_| "{}".into())
            }),
        })
        .collect();
    state
        .db
        .import_manual(&manual, &entries, &payload.monsters)
        .map_err(map_db_write_error)?;
    Ok((StatusCode::CREATED, Json(manual)))
}

pub async fn toggle_manual_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    Path(id): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<ToggleManualRequest>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    if state.db.toggle_manual(&id, payload.enabled) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Manual no encontrado.",
        ))
    }
}

pub async fn delete_manual_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    state.db.delete_manual(&id).map_err(map_db_write_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_compendium_handler(State(state): State<AppState>) -> Json<Vec<CompendiumEntry>> {
    Json(state.db.list_compendium(true))
}

pub async fn upsert_compendium_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    State(state): State<AppState>,
    Json(mut entry): Json<CompendiumEntry>,
) -> Result<Json<CompendiumEntry>, (StatusCode, Json<ApiErrorResponse>)> {
    if let Err(err) = validate_non_empty_text(&entry.name, MAX_LABEL_LEN, "name") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_non_empty_text(&entry.category, 64, "category") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&entry.data_json, 200_000, "data_json") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&entry.mechanics_json, 200_000, "mechanics_json") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if entry.id.trim().is_empty() {
        entry.id = Uuid::new_v4().to_string();
    }
    if entry.manual_id.trim().is_empty() {
        entry.manual_id = "custom-homebrew".to_string();
    }
    state
        .db
        .upsert_compendium_entry(&entry)
        .map_err(map_db_write_error)?;
    Ok(Json(entry))
}

pub async fn delete_compendium_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    state
        .db
        .delete_compendium_entry(&id)
        .map_err(map_db_write_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_assets_handler(
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Json<Vec<AssetItem>> {
    if require_any_dm_session(&headers, &state).is_ok() {
        Json(state.db.list_assets())
    } else {
        Json(state.db.list_public_assets())
    }
}

pub async fn create_asset_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    State(state): State<AppState>,
    Json(mut asset): Json<AssetItem>,
) -> Result<(StatusCode, Json<AssetItem>), (StatusCode, Json<ApiErrorResponse>)> {
    if let Err(err) = validate_non_empty_text(&asset.name, MAX_LABEL_LEN, "name") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_non_empty_text(&asset.url, 4_000_000, "url") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&asset.category, 64, "category") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&asset.folder, MAX_LABEL_LEN, "folder") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if asset.id.trim().is_empty() {
        asset.id = Uuid::new_v4().to_string();
    }
    if asset.created_at == 0 {
        asset.created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
    }
    state.db.save_asset(&asset);
    Ok((StatusCode::CREATED, Json(asset)))
}

pub async fn delete_asset_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    if state.db.delete_asset(&id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Recurso no encontrado.",
        ))
    }
}

pub async fn list_asset_folders_handler(
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Json<Vec<AssetFolder>> {
    if require_any_dm_session(&headers, &state).is_ok() {
        Json(state.db.list_asset_folders())
    } else {
        Json(state.db.list_public_asset_folders())
    }
}

pub async fn save_asset_folder_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    State(state): State<AppState>,
    Json(mut folder): Json<AssetFolder>,
) -> Result<(StatusCode, Json<AssetFolder>), (StatusCode, Json<ApiErrorResponse>)> {
    if let Err(err) = validate_text_len(&folder.name, MAX_LABEL_LEN, "name") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if let Err(err) = validate_text_len(&folder.category, 64, "category") {
        return Err(api_error(StatusCode::BAD_REQUEST, err.code, err.message));
    }
    if folder.id.trim().is_empty() {
        folder.id = Uuid::new_v4().to_string();
    }
    if folder.name.trim().is_empty() {
        folder.name = "Nueva carpeta".to_string();
    }
    state.db.save_asset_folder(&folder);
    Ok((StatusCode::CREATED, Json(folder)))
}

pub async fn delete_asset_folder_handler(
    AuthenticatedAnyDm(_dm): AuthenticatedAnyDm,
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, Json<ApiErrorResponse>)> {
    if state.db.delete_asset_folder(&id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Carpeta no encontrada.",
        ))
    }
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(room_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, room_id, state))
}

async fn recv_room_msg(rx: &mut Option<broadcast::Receiver<RoomBroadcast>>) -> Option<RoomBroadcast> {
    match rx {
        Some(r) => loop {
            match r.recv().await {
                Ok(msg) => return Some(msg),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        },
        None => std::future::pending().await,
    }
}

fn send_room_broadcast(room: &Room, event: RoomBroadcast) {
    let _ = room.tx.send(event);
}

#[cfg(test)]
fn project_server_message_for_recipient(
    msg: &ServerMessage,
    identity: &SessionIdentity,
    layers_state: &HashMap<String, LayerConfig>,
    visible_token_ids: Option<&HashSet<String>>,
) -> Option<ServerMessage> {
    filter_for_player(msg, identity, layers_state, visible_token_ids)
}

fn send_auth_error(tx_direct: &mpsc::UnboundedSender<String>, code: &str, message: &str) {
    if let Ok(json) = serde_json::to_string(&ServerMessage::AuthError {
        code: code.to_string(),
        message: message.to_string(),
    }) {
        let _ = tx_direct.send(json);
    }
}

fn send_validation_error(tx_direct: &mpsc::UnboundedSender<String>, err: ValidationError) {
    send_auth_error(tx_direct, err.code, &err.message);
}

fn require_dm_ws(
    identity: &SessionIdentity,
    tx_direct: &mpsc::UnboundedSender<String>,
    action: &str,
) -> bool {
    if identity.role.is_dm() {
        return true;
    }
    send_auth_error(
        tx_direct,
        "forbidden",
        &format!("Solo el Director de Juego puede {}.", action),
    );
    false
}

fn is_layer_locked(layers_state: &HashMap<String, LayerConfig>, layer: &str) -> bool {
    let key = if layer.trim().is_empty() {
        "tokens"
    } else {
        layer.trim()
    };
    layers_state.get(key).map(|cfg| cfg.locked).unwrap_or(false)
}

fn duration_until_unix_ts(expires_at: i64) -> Duration {
    if expires_at <= 0 {
        return Duration::ZERO;
    }
    let target = UNIX_EPOCH + Duration::from_secs(expires_at as u64);
    target
        .duration_since(SystemTime::now())
        .unwrap_or(Duration::ZERO)
}

async fn wait_for_session_expiry(sleep_opt: &mut Option<Pin<Box<tokio::time::Sleep>>>) {
    match sleep_opt {
        Some(sleep) => sleep.as_mut().await,
        None => std::future::pending().await,
    }
}

fn session_control_error(ctrl: SessionControl) -> (&'static str, String) {
    match ctrl {
        SessionControl::Revoked(msg) => ("session_revoked", msg),
        SessionControl::Replaced => (
            "session_replaced",
            "Tu sesión se abrió en otra conexión.".to_string(),
        ),
        SessionControl::Logout => ("logged_out", "Sesión cerrada.".to_string()),
    }
}

async fn close_ws_with_auth_error(
    ws_sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    code: &str,
    message: String,
    unregister: Option<(&AppState, &str, u64)>,
) {
    if let Ok(json) = serde_json::to_string(&ServerMessage::AuthError {
        code: code.to_string(),
        message,
    }) {
        let _ = ws_sender.send(Message::Text(json.into())).await;
        let _ = ws_sender.close().await;
    }
    if let Some((state, session_id, conn_id)) = unregister {
        state.unregister_active_session(session_id, conn_id).await;
    }
}

fn can_control_token(
    token: &Token,
    identity: &SessionIdentity,
    layers_state: &HashMap<String, LayerConfig>,
) -> bool {
    if identity.role.is_dm() {
        return true;
    }
    if is_layer_locked(layers_state, &token.layer) {
        return false;
    }
    is_token_owned_by(token, identity)
}

async fn build_welcome_snapshot(room: &Room, player_id: &str, state: &AppState) -> ServerMessage {
    let initial_tokens = {
        let tokens = room.tokens.read().await;
        tokens.values().cloned().collect()
    };
    let initial_map = room.map_url.read().await.clone();
    let grid_snapshot = room.grid.read().await.clone();
    let combat_snapshot = room.combat.read().await.clone();
    let fog_snapshot = room.fog.read().await.clone();
    let walls_snapshot = room.walls.read().await.clone();
    let templates_snapshot = room.templates.read().await.clone();
    let drawings_snapshot = room.drawings.read().await.clone();
    let weather_snapshot = room.weather.read().await.clone();
    let ambient_snapshot = room.ambient_light.read().await.clone();
    let props_snapshot = room.props.read().await.clone();
    let pins_snapshot = room.pins.read().await.clone();
    let layers_snapshot = room.layers_state.read().await.clone();
    let camera_locked_snapshot = *room.camera_locked.read().await;
    let spawn_zone_snapshot = room.spawn_zone.read().await.clone();
    let ambience_snapshot = room.ambience.read().await.clone();
    let audio_snapshot = room.audio.read().await.clone();
    let scenes_snapshot = room.scenes.read().await.clone();
    let active_scene_id = room.active_scene_id.read().await.clone();
    let bestiary_snapshot = state.db.list_bestiary();
    let campaign_snapshot = state.db.get_campaign(&room.id);
    let all_handouts = state.db.list_handouts(&room.id);

    ServerMessage::Welcome {
        user_id: player_id.to_string(),
        room_id: room.id.clone(),
        tokens: initial_tokens,
        map_url: initial_map,
        grid: grid_snapshot,
        round: combat_snapshot.round,
        active_turn_id: combat_snapshot.active_turn_id,
        fog_enabled: fog_snapshot.enabled,
        fog_explorer: fog_snapshot.explorer_mode,
        fog_reveals: fog_snapshot.reveals,
        fog_memory: FogMemorySnapshot {
            scene_id: active_scene_id.clone(),
            revision: 0,
            shapes: Vec::new(),
        },
        walls: walls_snapshot,
        templates: templates_snapshot,
        drawings: drawings_snapshot,
        weather: weather_snapshot,
        ambient_light: ambient_snapshot,
        props: props_snapshot,
        pins: pins_snapshot,
        layers_state: layers_snapshot,
        camera_locked: camera_locked_snapshot,
        spawn_zone: spawn_zone_snapshot,
        ambience: ambience_snapshot,
        audio: audio_snapshot,
        scenes: scenes_snapshot,
        active_scene_id,
        bestiary: bestiary_snapshot,
        campaign: campaign_snapshot,
        users: Vec::new(),
        handouts: all_handouts,
    }
}

async fn handle_socket(socket: WebSocket, room_id: String, state: AppState) {
    let conn_id = state.allocate_conn_id();
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (tx_direct, mut rx_direct) = mpsc::unbounded_channel::<String>();
    let (tx_ctrl, mut rx_ctrl) = mpsc::unbounded_channel::<SessionControl>();

    let mut auth_identity: Option<SessionIdentity> = None;
    let mut room_opt: Option<Room> = None;
    let mut rx_room: Option<broadcast::Receiver<RoomBroadcast>> = None;
    let mut expiry_sleep: Option<Pin<Box<tokio::time::Sleep>>> = None;
    let mut visible_tokens_for_conn: HashSet<String> = HashSet::new();
    let mut combat_view_for_conn = PlayerCombatView::default();

    info!(
        "Conexión WebSocket entrante en sala '{}' (conn={})",
        room_id, conn_id
    );

    'ws_loop: loop {
        tokio::select! {
            biased;
            Some(ctrl) = rx_ctrl.recv() => {
                let (code, message) = session_control_error(ctrl);
                close_ws_with_auth_error(&mut ws_sender, code, message, None).await;
                break;
            }
            _ = wait_for_session_expiry(&mut expiry_sleep) => {
                close_ws_with_auth_error(
                    &mut ws_sender,
                    "session_expired",
                    "Tu sesión expiró.".to_string(),
                    None,
                )
                .await;
                break;
            }
            Some(msg) = rx_direct.recv() => {
                if ws_sender.send(Message::Text(msg.into())).await.is_err() {
                    break;
                }
            }
            Some(evt) = recv_room_msg(&mut rx_room) => {
                if let Some(ref identity) = auth_identity {
                    let mut projected_msgs = filter_broadcast_for_player(
                        &evt,
                        identity,
                        &mut visible_tokens_for_conn,
                        &mut combat_view_for_conn,
                    );
                    if !identity.role.is_dm() {
                        for projected in &mut projected_msgs {
                            if let ServerMessage::SceneSwitched {
                                active_scene_id,
                                fog_enabled,
                                fog_explorer,
                                fog_memory,
                                ..
                            } = projected
                            {
                                if *fog_enabled && *fog_explorer {
                                    if let Some(ref snap) = evt.visibility_snapshot {
                                        let candidates =
                                            compute_player_active_memory_shapes(snap, identity);
                                        let _ = state.db.merge_player_fog_memory(
                                            &identity.room_id,
                                            active_scene_id,
                                            &identity.player_id,
                                            &candidates,
                                        );
                                    }
                                    *fog_memory = state.db.load_player_fog_memory(
                                        &identity.room_id,
                                        active_scene_id,
                                        &identity.player_id,
                                    );
                                } else {
                                    *fog_memory = FogMemorySnapshot {
                                        scene_id: active_scene_id.clone(),
                                        revision: 0,
                                        shapes: Vec::new(),
                                    };
                                }
                            }
                        }
                    }
                    for projected in projected_msgs {
                        if let Ok(json) = serde_json::to_string(&projected) {
                            if ws_sender.send(Message::Text(json.into())).await.is_err() {
                                break 'ws_loop;
                            }
                        }
                    }
                }
            }
            maybe_ws = ws_receiver.next() => {
                let Some(Ok(msg)) = maybe_ws else {
                    break;
                };
                let Message::Text(text) = msg else {
                    if matches!(msg, Message::Close(_)) {
                        break;
                    }
                    continue;
                };

                let parsed = match serde_json::from_str::<ClientMessage>(&text) {
                    Ok(m) => m,
                    Err(err) => {
                        warn!("Mensaje inválido en conn {}: {}", conn_id, err);
                        send_auth_error(
                            &tx_direct,
                            "invalid_payload",
                            "Payload inválido o malformado.",
                        );
                        continue;
                    }
                };

                if matches!(
                    parsed,
                    ClientMessage::RollInitiative { .. } | ClientMessage::RollRecharge { .. }
                ) {
                    let allowed_keys: &[&str] = match parsed {
                        ClientMessage::RollInitiative { .. } => &["type", "token_id"],
                        ClientMessage::RollRecharge { .. } => &["type", "token_id", "action_id"],
                        _ => &[],
                    };
                    let has_only_allowed = serde_json::from_str::<serde_json::Value>(&text)
                        .ok()
                        .and_then(|v| v.as_object().cloned())
                        .is_some_and(|obj| {
                            obj.keys().all(|k| allowed_keys.contains(&k.as_str()))
                        });
                    if !has_only_allowed {
                        send_auth_error(
                            &tx_direct,
                            "invalid_payload",
                            "La solicitud no acepta campos arbitrarios del cliente.",
                        );
                        continue;
                    }
                }

                if let ClientMessage::Ping { timestamp } = parsed {
                    if let Ok(pong) = serde_json::to_string(&ServerMessage::Pong { timestamp }) {
                        let _ = tx_direct.send(pong);
                    }
                    continue;
                }

                if matches!(parsed, ClientMessage::Logout) {
                    if let Some(ref identity) = auth_identity {
                        state
                            .db
                            .revoke_session_by_id(&identity.room_id, &identity.session_id);
                        close_ws_with_auth_error(
                            &mut ws_sender,
                            "logged_out",
                            "Sesión cerrada.".to_string(),
                            Some((&state, &identity.session_id, conn_id)),
                        )
                        .await;
                    } else {
                        close_ws_with_auth_error(
                            &mut ws_sender,
                            "logged_out",
                            "Sesión cerrada.".to_string(),
                            None,
                        )
                        .await;
                    }
                    break;
                }

                let auth_attempt = match &parsed {
                    ClientMessage::Authenticate {
                        session_token,
                        host_credential,
                        invite_code,
                        user_name,
                    } => Some((
                        session_token.clone(),
                        host_credential.clone(),
                        invite_code.clone(),
                        user_name.clone(),
                    )),
                    ClientMessage::Join {
                        user_name,
                        is_gm: _,
                        gm_secret,
                        session_token,
                        invite_code,
                    } => Some((
                        session_token.clone(),
                        gm_secret.clone(),
                        invite_code.clone(),
                        Some(user_name.clone()),
                    )),
                    _ => None,
                };

                if let Some((session_token, host_credential, invite_code, user_name)) = auth_attempt {
                    if auth_identity.is_some() {
                        send_auth_error(
                            &tx_direct,
                            "already_authenticated",
                            "La conexión ya está autenticada.",
                        );
                        continue;
                    }

                    let auth_res: Result<(SessionIdentity, Option<String>), (&str, String)> = async {
                        if let Some(tok) = session_token
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let identity = state
                                .db
                                .validate_session_token(&hash_token(tok), Some(&room_id))
                                .ok_or((
                                    "invalid_session",
                                    "Sesión inválida, expirada o perteneciente a otra sala."
                                        .to_string(),
                                ))?;
                            return Ok((identity, None));
                        }

                        if let Some(code) = invite_code
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let key = format!("ws_inv:{}", room_id);
                            if state.auth_limiter.is_limited(&key) {
                                return Err((
                                    "rate_limited",
                                    "Demasiados intentos fallidos. Espera un momento.".to_string(),
                                ));
                            }
                            if !state.db.room_exists(&room_id) {
                                state.auth_limiter.record_failure(&key);
                                return Err((
                                    "invalid_invite",
                                    "Invitación inválida o expirada.".to_string(),
                                ));
                            }
                            let new_token = generate_session_token().map_err(|_| {
                                ("internal_error", "No se pudo emitir la sesión.".to_string())
                            })?;
                            let display_name =
                                sanitize_display_name(user_name.as_deref(), "Aventurero");
                            match state.db.consume_invite_and_create_session(
                                &room_id,
                                &hash_token(code),
                                &display_name,
                                &hash_token(&new_token),
                                DEFAULT_SESSION_TTL_SECS,
                            ) {
                                Ok(identity) => {
                                    state.auth_limiter.reset(&key);
                                    return Ok((identity, Some(new_token)));
                                }
                                Err(_) => {
                                    state.auth_limiter.record_failure(&key);
                                    return Err((
                                        "invalid_invite",
                                        "Invitación inválida o expirada.".to_string(),
                                    ));
                                }
                            }
                        }

                        if let Some(cred) = host_credential
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let key = format!("ws_dm:{}", room_id);
                            if state.auth_limiter.is_limited(&key) {
                                return Err((
                                    "rate_limited",
                                    "Demasiados intentos fallidos. Espera un momento.".to_string(),
                                ));
                            }
                            let ok = state.db.room_exists(&room_id)
                                && state.db.verify_host_credential(&room_id, Some(cred));
                            if !ok {
                                state.auth_limiter.record_failure(&key);
                                return Err((
                                    "invalid_credentials",
                                    "Credencial de anfitrión inválida o sala no disponible."
                                        .to_string(),
                                ));
                            }
                            state.auth_limiter.reset(&key);
                            let new_token = generate_session_token().map_err(|_| {
                                ("internal_error", "No se pudo emitir la sesión.".to_string())
                            })?;
                            let display_name = sanitize_display_name(user_name.as_deref(), "DM");
                            let identity = state
                                .db
                                .create_player_and_session(
                                    &room_id,
                                    &display_name,
                                    SessionRole::Dm,
                                    &hash_token(&new_token),
                                    DEFAULT_SESSION_TTL_SECS,
                                )
                                .map_err(|_| {
                                    ("internal_error", "No se pudo crear la sesión.".to_string())
                                })?;
                            return Ok((identity, Some(new_token)));
                        }

                        Err((
                            "auth_required",
                            "Se requiere una sesión válida, código de invitación o credencial de DM."
                                .to_string(),
                        ))
                    }
                    .await;

                    match auth_res {
                        Ok((identity, issued_token)) => {
                            let Some(room) = state.get_existing_room(&room_id).await else {
                                send_auth_error(
                                    &tx_direct,
                                    "room_not_found",
                                    "La sala solicitada no está disponible.",
                                );
                                continue;
                            };

                            if now_unix_secs() >= identity.expires_at {
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    "session_expired",
                                    "Tu sesión expiró.".to_string(),
                                    None,
                                )
                                .await;
                                break;
                            }

                            let mut init_expiry = Box::pin(tokio::time::sleep(
                                duration_until_unix_ts(identity.expires_at),
                            ));

                            state
                                .register_active_session(&identity.session_id, conn_id, tx_ctrl.clone())
                                .await;

                            let is_gm = identity.role.is_dm();
                            let mut welcome = tokio::select! {
                                biased;
                                Some(ctrl) = rx_ctrl.recv() => {
                                    let (code, message) = session_control_error(ctrl);
                                    close_ws_with_auth_error(
                                        &mut ws_sender,
                                        code,
                                        message,
                                        Some((&state, &identity.session_id, conn_id)),
                                    )
                                    .await;
                                    break;
                                }
                                _ = init_expiry.as_mut() => {
                                    close_ws_with_auth_error(
                                        &mut ws_sender,
                                        "session_expired",
                                        "Tu sesión expiró.".to_string(),
                                        Some((&state, &identity.session_id, conn_id)),
                                    )
                                    .await;
                                    break;
                                }
                                w = build_welcome_snapshot(&room, &identity.player_id, &state) => w,
                            };

                            if let Ok(ctrl) = rx_ctrl.try_recv() {
                                let (code, message) = session_control_error(ctrl);
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    code,
                                    message,
                                    Some((&state, &identity.session_id, conn_id)),
                                )
                                .await;
                                break;
                            }

                            if now_unix_secs() >= identity.expires_at {
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    "session_expired",
                                    "Tu sesión expiró.".to_string(),
                                    Some((&state, &identity.session_id, conn_id)),
                                )
                                .await;
                                break;
                            }

                            let mut users_guard = tokio::select! {
                                biased;
                                Some(ctrl) = rx_ctrl.recv() => {
                                    let (code, message) = session_control_error(ctrl);
                                    close_ws_with_auth_error(
                                        &mut ws_sender,
                                        code,
                                        message,
                                        Some((&state, &identity.session_id, conn_id)),
                                    )
                                    .await;
                                    break;
                                }
                                _ = init_expiry.as_mut() => {
                                    close_ws_with_auth_error(
                                        &mut ws_sender,
                                        "session_expired",
                                        "Tu sesión expiró.".to_string(),
                                        Some((&state, &identity.session_id, conn_id)),
                                    )
                                    .await;
                                    break;
                                }
                                guard = room.users.write() => guard,
                            };

                            if let Ok(ctrl) = rx_ctrl.try_recv() {
                                drop(users_guard);
                                let (code, message) = session_control_error(ctrl);
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    code,
                                    message,
                                    Some((&state, &identity.session_id, conn_id)),
                                )
                                .await;
                                break;
                            }

                            if now_unix_secs() >= identity.expires_at {
                                drop(users_guard);
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    "session_expired",
                                    "Tu sesión expiró.".to_string(),
                                    Some((&state, &identity.session_id, conn_id)),
                                )
                                .await;
                                break;
                            }

                            users_guard.insert(
                                identity.player_id.clone(),
                                RoomUser {
                                    user_id: identity.player_id.clone(),
                                    user_name: identity.player_name.clone(),
                                    is_gm,
                                },
                            );
                            let users_list: Vec<RoomUser> = users_guard.values().cloned().collect();
                            drop(users_guard);

                            let (welcome_layers, raw_welcome_round) = match &mut welcome {
                                ServerMessage::Welcome {
                                    users,
                                    layers_state,
                                    round,
                                    ..
                                } => {
                                    *users = users_list.clone();
                                    (layers_state.clone(), *round)
                                }
                                _ => (HashMap::new(), 1),
                            };

                            let Some(mut projected_welcome) = filter_for_player(
                                &welcome,
                                &identity,
                                &welcome_layers,
                                None,
                            ) else {
                                let mut users = room.users.write().await;
                                users.remove(&identity.player_id);
                                drop(users);
                                close_ws_with_auth_error(
                                    &mut ws_sender,
                                    "internal_error",
                                    "No se pudo inicializar el estado de la sala.".to_string(),
                                    Some((&state, &identity.session_id, conn_id)),
                                )
                                .await;
                                break;
                            };

                            if !is_gm {
                                let room_vis_snap = room.visibility_snapshot().await;
                                if room_vis_snap.fog_enabled && room_vis_snap.fog_explorer {
                                    let candidates = compute_player_active_memory_shapes(
                                        &room_vis_snap,
                                        &identity,
                                    );
                                    let _ = state.db.merge_player_fog_memory(
                                        &room.id,
                                        &room_vis_snap.scene_id,
                                        &identity.player_id,
                                        &candidates,
                                    );
                                    let loaded_mem = state.db.load_player_fog_memory(
                                        &room.id,
                                        &room_vis_snap.scene_id,
                                        &identity.player_id,
                                    );
                                    if let ServerMessage::Welcome {
                                        ref mut fog_memory, ..
                                    } = projected_welcome
                                    {
                                        *fog_memory = loaded_mem;
                                    }
                                }
                                if let ServerMessage::Welcome {
                                    ref tokens,
                                    round: proj_round,
                                    ref active_turn_id,
                                    ..
                                } = projected_welcome
                                {
                                    visible_tokens_for_conn =
                                        tokens.iter().map(|t| t.id.clone()).collect();
                                    combat_view_for_conn = PlayerCombatView::from_welcome(
                                        proj_round,
                                        active_turn_id.clone(),
                                        raw_welcome_round,
                                    );
                                }
                            } else {
                                visible_tokens_for_conn.clear();
                                combat_view_for_conn = PlayerCombatView::default();
                            }

                            let handouts_for_user = match &projected_welcome {
                                ServerMessage::Welcome { handouts, .. } => handouts.clone(),
                                _ => Vec::new(),
                            };

                            rx_room = Some(room.tx.subscribe());

                            if let Ok(json) = serde_json::to_string(&ServerMessage::AuthResult {
                                session_id: identity.session_id.clone(),
                                room_id: identity.room_id.clone(),
                                player_id: identity.player_id.clone(),
                                user_name: identity.player_name.clone(),
                                role: identity.role.as_str().to_string(),
                                is_gm,
                                expires_at: identity.expires_at,
                                session_token: issued_token,
                            }) {
                                let _ = tx_direct.send(json);
                            }

                            if let Ok(json) = serde_json::to_string(&projected_welcome) {
                                let _ = tx_direct.send(json);
                            }

                            if let Ok(json) = serde_json::to_string(&ServerMessage::JoinResult {
                                is_gm,
                                reason: None,
                            }) {
                                let _ = tx_direct.send(json);
                            }

                            if let Ok(json) = serde_json::to_string(&ServerMessage::HandoutsUpdated {
                                handouts: handouts_for_user,
                            }) {
                                let _ = tx_direct.send(json);
                            }

                            send_room_broadcast(
                                &room,
                                RoomBroadcast::public(ServerMessage::UserJoined {
                                    user_id: identity.player_id.clone(),
                                    user_name: identity.player_name.clone(),
                                }),
                            );
                            send_room_broadcast(
                                &room,
                                RoomBroadcast::public(ServerMessage::UsersUpdated {
                                    users: users_list,
                                }),
                            );

                            info!(
                                "Sesión '{}' autenticada en sala '{}' con rol '{}'",
                                identity.session_id,
                                identity.room_id,
                                identity.role.as_str()
                            );
                            expiry_sleep = Some(init_expiry);
                            auth_identity = Some(identity);
                            room_opt = Some(room);
                        }
                        Err((code, reason)) => {
                            send_auth_error(&tx_direct, code, &reason);
                            if let Ok(json) = serde_json::to_string(&ServerMessage::JoinResult {
                                is_gm: false,
                                reason: Some(reason),
                            }) {
                                let _ = tx_direct.send(json);
                            }
                        }
                    }
                    continue;
                }

                let Some(ref identity) = auth_identity else {
                    send_auth_error(
                        &tx_direct,
                        "unauthenticated",
                        "Debes autenticarte antes de ejecutar acciones en la sala.",
                    );
                    continue;
                };

                if now_unix_secs() >= identity.expires_at {
                    close_ws_with_auth_error(
                        &mut ws_sender,
                        "session_expired",
                        "Tu sesión expiró.".to_string(),
                        None,
                    )
                    .await;
                    break;
                }

                let room_clone = room_opt
                    .as_ref()
                    .expect("room debe estar presente tras autenticar");
                let state_clone = &state;
                let tx_direct_clone = &tx_direct;

                if !identity.authenticated || identity.room_id != room_clone.id {
                    send_auth_error(
                        tx_direct_clone,
                        "forbidden",
                        "Tu sesión autenticada no corresponde a esta sala.",
                    );
                    continue;
                }

                match parsed {
                    ClientMessage::Ping { .. }
                    | ClientMessage::Join { .. }
                    | ClientMessage::Authenticate { .. }
                    | ClientMessage::Logout => {}
                    ClientMessage::Chat { sender: _, text } => {
                        let trimmed = text.trim();
                        if let Err(err) = validate_non_empty_text(trimmed, MAX_CHAT_LEN, "text") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        if let Some((formula, secret)) = parse_chat_roll_command(trimmed) {
                            handle_dice_roll(identity, formula, secret, room_clone, tx_direct_clone);
                        } else {
                            match parse_whisper_command(trimmed) {
                                Err(err) => {
                                    send_validation_error(tx_direct_clone, err);
                                    continue;
                                }
                                Ok(Some((target_raw, body))) => {
                                    let users_map = room_clone.users.read().await;
                                    let (recipient_ids, target_display): (HashSet<String>, String) =
                                        if target_raw.eq_ignore_ascii_case("dm")
                                            || target_raw.eq_ignore_ascii_case("gm")
                                        {
                                            let dm_ids: HashSet<String> = users_map
                                                .values()
                                                .filter(|u| u.is_gm)
                                                .map(|u| u.user_id.clone())
                                                .collect();
                                            if dm_ids.is_empty() {
                                                send_auth_error(
                                                    tx_direct_clone,
                                                    "invalid_whisper",
                                                    "Destinatario no disponible en esta sala.",
                                                );
                                                continue;
                                            }
                                            (dm_ids, "DM".to_string())
                                        } else {
                                            let matches: Vec<&RoomUser> = users_map
                                                .values()
                                                .filter(|u| {
                                                    u.user_id == target_raw
                                                        || u.user_name.eq_ignore_ascii_case(target_raw)
                                                })
                                                .collect();
                                            if matches.is_empty() {
                                                send_auth_error(
                                                    tx_direct_clone,
                                                    "invalid_whisper",
                                                    "Destinatario no disponible en esta sala.",
                                                );
                                                continue;
                                            }
                                            if matches.len() > 1 {
                                                send_auth_error(
                                                    tx_direct_clone,
                                                    "invalid_whisper",
                                                    "Destinatario ambiguo en esta sala.",
                                                );
                                                continue;
                                            }
                                            let target_user = matches[0];
                                            let mut ids = HashSet::new();
                                            ids.insert(target_user.user_id.clone());
                                            (ids, target_user.user_name.clone())
                                        };
                                    drop(users_map);

                                    let mut audience_ids = recipient_ids;
                                    audience_ids.insert(identity.player_id.clone());
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::for_users(
                                            ServerMessage::Chat {
                                                sender: format!(
                                                    "{} (susurro a {})",
                                                    identity.player_name, target_display
                                                ),
                                                text: body.to_string(),
                                            },
                                            audience_ids,
                                        ),
                                    );
                                }
                                Ok(None) => {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::public(ServerMessage::Chat {
                                            sender: identity.player_name.clone(),
                                            text,
                                        }),
                                    );
                                }
                            }
                        }
                    }
                    ClientMessage::RollDice {
                        sender: _,
                        formula,
                        secret,
                    } => {
                        handle_dice_roll(
                            identity,
                            &formula,
                            secret,
                            room_clone,
                            tx_direct_clone,
                        );
                    }
                    ClientMessage::RollInitiative { token_id } => {
                        if let Err(err) =
                            validate_non_empty_text(&token_id, MAX_LABEL_LEN, "token_id")
                        {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        let scene_id = room_clone.active_scene_id.read().await.clone();
                        let layers_snapshot = room_clone.layers_state.read().await.clone();
                        let outcome = {
                            let mut tokens = room_clone.tokens.write().await;
                            match tokens.get(&token_id).cloned() {
                                None => Err((
                                    "not_found",
                                    "El token indicado no existe en la escena.",
                                )),
                                Some(target) => {
                                    if !can_control_token(&target, identity, &layers_snapshot) {
                                        Err((
                                            "forbidden",
                                            "No tenés permiso para tirar iniciativa con este token.",
                                        ))
                                    } else {
                                        let patrol_id = target
                                            .patrol_id
                                            .as_deref()
                                            .map(str::trim)
                                            .filter(|s| !s.is_empty())
                                            .map(str::to_string);

                                        let mut affected_ids: Vec<String> = match patrol_id.as_deref()
                                        {
                                            Some(pid) => tokens
                                                .values()
                                                .filter(|t| {
                                                    t.patrol_id.as_deref().map(str::trim)
                                                        == Some(pid)
                                                })
                                                .map(|t| t.id.clone())
                                                .collect(),
                                            None => vec![token_id.clone()],
                                        };
                                        affected_ids.sort();

                                        let all_allowed = affected_ids.iter().all(|id| {
                                            tokens.get(id).is_some_and(|m| {
                                                can_control_token(m, identity, &layers_snapshot)
                                            })
                                        });
                                        if !all_allowed {
                                            Err((
                                                "forbidden",
                                                "No tenés permiso para tirar iniciativa para todos los miembros de la patrulla.",
                                            ))
                                        } else {
                                            let rolled = roll_initiative_from_dex(
                                                target.sheet.dex,
                                                state_clone.rng.as_ref(),
                                            );
                                            let mut candidates: Vec<Token> =
                                                Vec::with_capacity(affected_ids.len());
                                            for id in &affected_ids {
                                                if let Some(m) = tokens.get(id) {
                                                    let mut cand = m.clone();
                                                    cand.initiative = Some(rolled.total);
                                                    candidates.push(cand);
                                                }
                                            }
                                            if !state_clone.db.save_tokens_in_scene(
                                                &room_clone.id,
                                                &scene_id,
                                                &candidates,
                                            ) {
                                                Err((
                                                    "internal_error",
                                                    "No se pudo persistir la tirada de iniciativa.",
                                                ))
                                            } else {
                                                for cand in &candidates {
                                                    tokens.insert(cand.id.clone(), cand.clone());
                                                }
                                                Ok((target, candidates, rolled))
                                            }
                                        }
                                    }
                                }
                            }
                        };

                        match outcome {
                            Err((code, msg)) => {
                                send_auth_error(tx_direct_clone, code, msg);
                            }
                            Ok((target, updated, rolled)) => {
                                let vis_snapshot = room_clone.visibility_snapshot().await;
                                if updated.len() == 1 {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::with_snapshot(
                                            ServerMessage::TokenUpdated {
                                                token: updated[0].clone(),
                                            },
                                            vis_snapshot.clone(),
                                        ),
                                    );
                                    let msg_text = format!(
                                        "Iniciativa: {} ({})",
                                        rolled.total, rolled.formula
                                    );
                                    let target_is_rival =
                                        target.team.trim().eq_ignore_ascii_case("rivals");
                                    if !is_token_visible_to_players(&target, &layers_snapshot)
                                        || target_is_rival
                                    {
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                                sender: target.label,
                                                text: msg_text,
                                            }),
                                        );
                                    } else if target.hide_name {
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                                sender: target.label,
                                                text: msg_text.clone(),
                                            }),
                                        );
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::players_only_with_snapshot(
                                                ServerMessage::Chat {
                                                    sender: "Criatura desconocida".to_string(),
                                                    text: msg_text,
                                                },
                                                vis_snapshot,
                                                RoomChatVisibility::RequireAnyTokenVisible(vec![
                                                    target.id,
                                                ]),
                                            ),
                                        );
                                    } else {
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                                sender: target.label.clone(),
                                                text: msg_text.clone(),
                                            }),
                                        );
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::players_only_with_snapshot(
                                                ServerMessage::Chat {
                                                    sender: target.label,
                                                    text: msg_text,
                                                },
                                                vis_snapshot,
                                                RoomChatVisibility::RequireAnyTokenVisible(vec![
                                                    target.id,
                                                ]),
                                            ),
                                        );
                                    }
                                } else {
                                    let total_members = updated.len();
                                    let non_rival_visible_ids: Vec<String> = updated
                                        .iter()
                                        .filter(|t| {
                                            is_token_visible_to_players(t, &layers_snapshot)
                                                && !t.team.trim().eq_ignore_ascii_case("rivals")
                                        })
                                        .map(|t| t.id.clone())
                                        .collect();
                                    let visible_members = updated
                                        .iter()
                                        .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                                        .count();
                                    let has_any_hidden = visible_members < total_members;
                                    let has_any_rival = updated
                                        .iter()
                                        .any(|t| t.team.trim().eq_ignore_ascii_case("rivals"));
                                    let has_any_hide_name = updated.iter().any(|t| t.hide_name);
                                    let all_public =
                                        !has_any_hidden && !has_any_rival && !has_any_hide_name;
                                    let dm_text = format!(
                                        "Iniciativa de patrulla ({} tokens): {} ({})",
                                        total_members,
                                        rolled.total,
                                        rolled.formula
                                    );
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::with_snapshot(
                                            ServerMessage::TokensUpdated { tokens: updated },
                                            vis_snapshot.clone(),
                                        ),
                                    );
                                    if all_public && !vis_snapshot.fog_enabled {
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::public(ServerMessage::Chat {
                                                sender: target.label,
                                                text: dm_text,
                                            }),
                                        );
                                    } else {
                                        send_room_broadcast(
                                            room_clone,
                                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                                sender: target.label,
                                                text: dm_text,
                                            }),
                                        );
                                        if !non_rival_visible_ids.is_empty() {
                                            let player_text = format!(
                                                "Iniciativa: {} ({})",
                                                rolled.total, rolled.formula
                                            );
                                            send_room_broadcast(
                                                room_clone,
                                                RoomBroadcast::players_only_with_snapshot(
                                                    ServerMessage::Chat {
                                                        sender: "Criatura desconocida".to_string(),
                                                        text: player_text,
                                                    },
                                                    vis_snapshot,
                                                    RoomChatVisibility::RequireAnyTokenVisible(
                                                        non_rival_visible_ids,
                                                    ),
                                                ),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    ClientMessage::RollRecharge {
                        token_id,
                        action_id,
                    } => {
                        if let Err(err) =
                            validate_non_empty_text(&token_id, MAX_LABEL_LEN, "token_id").and_then(
                                |_| validate_non_empty_text(&action_id, MAX_LABEL_LEN, "action_id"),
                            )
                        {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        let scene_id = room_clone.active_scene_id.read().await.clone();
                        let layers_snapshot = room_clone.layers_state.read().await.clone();
                        let outcome = {
                            let mut tokens = room_clone.tokens.write().await;
                            match tokens.get(&token_id).cloned() {
                                None => Err((
                                    "not_found",
                                    "El token indicado no existe en la escena.",
                                )),
                                Some(tok) => {
                                    if !can_control_token(&tok, identity, &layers_snapshot) {
                                        Err((
                                            "forbidden",
                                            "No tenés permiso para tirar recarga con este token.",
                                        ))
                                    } else {
                                        let action_idx_opt = tok
                                            .sheet
                                            .actions
                                            .iter()
                                            .position(|a| a.id == action_id);
                                        match action_idx_opt {
                                            None => Err((
                                                "not_found",
                                                "La acción indicada no existe en la ficha del token.",
                                            )),
                                            Some(action_idx) => {
                                                let act = &tok.sheet.actions[action_idx];
                                                match act.recharge.as_deref() {
                                                    None => Err((
                                                        "invalid_input",
                                                        "La acción indicada no tiene regla de recarga.",
                                                    )),
                                                    Some(raw_rule) => {
                                                        if parse_recharge_threshold(raw_rule).is_none()
                                                        {
                                                            Err((
                                                                "invalid_input",
                                                                "La acción no posee una regla de recarga 1d6 válida (4-6, 5-6 o 6).",
                                                            ))
                                                        } else if act.recharged {
                                                            Err((
                                                                "already_recharged",
                                                                "La habilidad ya está recargada y disponible.",
                                                            ))
                                                        } else {
                                                            match roll_recharge_with_rule(
                                                                raw_rule,
                                                                state_clone.rng.as_ref(),
                                                            ) {
                                                                Err(msg) => {
                                                                    Err(("invalid_input", msg))
                                                                }
                                                                Ok(rolled) => {
                                                                    let action_name =
                                                                        act.name.clone();
                                                                    if rolled.recharged {
                                                                        let mut candidate =
                                                                            tok.clone();
                                                                        candidate.sheet.actions
                                                                            [action_idx]
                                                                            .recharged = true;
                                                                        if !state_clone
                                                                            .db
                                                                            .save_tokens_in_scene(
                                                                                &room_clone.id,
                                                                                &scene_id,
                                                                                std::slice::from_ref(
                                                                                    &candidate,
                                                                                ),
                                                                            )
                                                                        {
                                                                            Err((
                                                                                "internal_error",
                                                                                "No se pudo persistir el estado de recarga.",
                                                                            ))
                                                                        } else {
                                                                            tokens.insert(
                                                                                token_id.clone(),
                                                                                candidate.clone(),
                                                                            );
                                                                            Ok((
                                                                                candidate,
                                                                                action_name,
                                                                                rolled,
                                                                                true,
                                                                            ))
                                                                        }
                                                                    } else {
                                                                        Ok((
                                                                            tok,
                                                                            action_name,
                                                                            rolled,
                                                                            false,
                                                                        ))
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        };

                        match outcome {
                            Err((code, msg)) => {
                                send_auth_error(tx_direct_clone, code, msg);
                            }
                            Ok((updated_tok, action_name, rolled, state_changed)) => {
                                let vis_snapshot = room_clone.visibility_snapshot().await;
                                if state_changed {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::with_snapshot(
                                            ServerMessage::TokenUpdated {
                                                token: updated_tok.clone(),
                                            },
                                            vis_snapshot.clone(),
                                        ),
                                    );
                                }
                                let text = format!(
                                    "🎲 Recarga {}: sacó {} en 1d6 — {}",
                                    action_name,
                                    rolled.d6,
                                    if rolled.recharged {
                                        "¡Habilidad recargada!"
                                    } else {
                                        "sigue agotada."
                                    }
                                );
                                if !is_token_visible_to_players(&updated_tok, &layers_snapshot)
                                    || updated_tok.team.eq_ignore_ascii_case("rivals")
                                {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::dm_only(ServerMessage::Chat {
                                            sender: updated_tok.label,
                                            text,
                                        }),
                                    );
                                } else if updated_tok.hide_name {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::dm_only(ServerMessage::Chat {
                                            sender: updated_tok.label,
                                            text: text.clone(),
                                        }),
                                    );
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::players_only_with_snapshot(
                                            ServerMessage::Chat {
                                                sender: "Criatura desconocida".to_string(),
                                                text,
                                            },
                                            vis_snapshot,
                                            RoomChatVisibility::RequireAnyTokenVisible(vec![
                                                updated_tok.id,
                                            ]),
                                        ),
                                    );
                                } else {
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::dm_only(ServerMessage::Chat {
                                            sender: updated_tok.label.clone(),
                                            text: text.clone(),
                                        }),
                                    );
                                    send_room_broadcast(
                                        room_clone,
                                        RoomBroadcast::players_only_with_snapshot(
                                            ServerMessage::Chat {
                                                sender: updated_tok.label,
                                                text,
                                            },
                                            vis_snapshot,
                                            RoomChatVisibility::RequireAnyTokenVisible(vec![
                                                updated_tok.id,
                                            ]),
                                        ),
                                    );
                                }
                            }
                        }
                    }
                ClientMessage::MoveToken { id, x, y } => {
                    if let Err(err) = validate_coord(x, y) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let walls_snapshot = if identity.role.is_dm() {
                        Vec::new()
                    } else {
                        room_clone.walls.read().await.clone()
                    };
                    let outcome: Result<(Token, Vec<DrawPoint>), (&'static str, &'static str)> = {
                        let mut tokens = room_clone.tokens.write().await;
                        match tokens.get_mut(&id) {
                            None => Err(("not_found", "El token indicado no existe en la escena.")),
                            Some(token) => {
                                if !can_control_token(token, identity, &layers_snapshot) {
                                    Err(("forbidden", "No tenés permiso para mover este token."))
                                } else if !identity.role.is_dm()
                                    && movement_blocked_by_walls(
                                        token.x,
                                        token.y,
                                        x,
                                        y,
                                        &walls_snapshot,
                                    )
                                {
                                    Err((
                                        "move_blocked",
                                        "Movimiento bloqueado por un muro o puerta cerrada.",
                                    ))
                                } else {
                                    let trail = vec![
                                        DrawPoint {
                                            x: token.x,
                                            y: token.y,
                                        },
                                        DrawPoint { x, y },
                                    ];
                                    token.x = x;
                                    token.y = y;
                                    token.last_trail = trail.clone();
                                    Ok((token.clone(), trail))
                                }
                            }
                        }
                    };
                    match outcome {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok((tok, trail)) => {
                            state_clone.db.save_token(&room_clone.id, &scene_id, &tok);
                            let vis_snapshot = room_clone.visibility_snapshot().await;
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokenMoved {
                                        id,
                                        x,
                                        y,
                                        last_trail: trail,
                                    },
                                    vis_snapshot.clone(),
                                ),
                            );
                            record_and_broadcast_fog_memory_for_snapshot(
                                room_clone,
                                &state_clone,
                                &vis_snapshot,
                            )
                            .await;
                        }
                    }
                }
                ClientMessage::MoveTokens { moves } => {
                    if moves.is_empty() {
                        continue;
                    }
                    if moves.len() > MAX_BATCH_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El lote de movimiento excede el máximo permitido.",
                        );
                        continue;
                    }
                    let mut coord_err = None;
                    for mv in &moves {
                        if let Err(err) = validate_coord(mv.x, mv.y) {
                            coord_err = Some(err);
                            break;
                        }
                    }
                    if let Some(err) = coord_err {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let walls_snapshot = if identity.role.is_dm() {
                        Vec::new()
                    } else {
                        room_clone.walls.read().await.clone()
                    };
                    let outcome: Result<Vec<Token>, (&'static str, &'static str)> = {
                        let mut tokens = room_clone.tokens.write().await;
                        let mut auth_err: Option<(&'static str, &'static str)> = None;
                        for mv in &moves {
                            match tokens.get(&mv.id) {
                                None => {
                                    auth_err = Some((
                                        "not_found",
                                        "Uno o más tokens indicados no existen en la escena.",
                                    ));
                                    break;
                                }
                                Some(token) if !can_control_token(token, identity, &layers_snapshot) => {
                                    auth_err = Some((
                                        "forbidden",
                                        "No tenés permiso para mover uno o más tokens seleccionados.",
                                    ));
                                    break;
                                }
                                Some(token)
                                    if !identity.role.is_dm()
                                        && movement_blocked_by_walls(
                                            token.x,
                                            token.y,
                                            mv.x,
                                            mv.y,
                                            &walls_snapshot,
                                        ) =>
                                {
                                    auth_err = Some((
                                        "move_blocked",
                                        "Movimiento bloqueado por un muro o puerta cerrada.",
                                    ));
                                    break;
                                }
                                Some(_) => {}
                            }
                        }
                        if let Some(err) = auth_err {
                            Err(err)
                        } else {
                            let mut to_save: Vec<Token> = Vec::with_capacity(moves.len());
                            for mv in &moves {
                                if let Some(token) = tokens.get_mut(&mv.id) {
                                    token.last_trail = vec![
                                        DrawPoint {
                                            x: token.x,
                                            y: token.y,
                                        },
                                        DrawPoint { x: mv.x, y: mv.y },
                                    ];
                                    token.x = mv.x;
                                    token.y = mv.y;
                                    to_save.push(token.clone());
                                }
                            }
                            Ok(to_save)
                        }
                    };
                    match outcome {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok(to_save) => {
                            for tok in &to_save {
                                state_clone.db.save_token(&room_clone.id, &scene_id, tok);
                            }
                            let vis_snapshot = room_clone.visibility_snapshot().await;
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokensMoved { moves },
                                    vis_snapshot.clone(),
                                ),
                            );
                            record_and_broadcast_fog_memory_for_snapshot(
                                room_clone,
                                &state_clone,
                                &vis_snapshot,
                            )
                            .await;
                        }
                    }
                }
                ClientMessage::DuplicateToken { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "duplicar tokens") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let gs = room_clone.grid.read().await.size.max(20.0);
                    let duplicated = {
                        let mut tokens = room_clone.tokens.write().await;
                        if let Some(orig) = tokens.get(&id).cloned() {
                            // Extraer nombre base sin sufijo numérico (ej: "Goblin 2" -> "Goblin")
                            let trimmed = orig.label.trim();
                            let base = match trimmed.rsplit_once(' ') {
                                Some((prefix, suffix))
                                    if suffix.chars().all(|c| c.is_ascii_digit()) =>
                                {
                                    prefix.trim()
                                }
                                _ => trimmed,
                            };
                            let existing_labels: std::collections::HashSet<String> =
                                tokens.values().map(|t| t.label.clone()).collect();
                            let mut idx = 2usize;
                            let new_label = loop {
                                let candidate = format!("{} {}", base, idx);
                                if !existing_labels.contains(&candidate) {
                                    break candidate;
                                }
                                idx += 1;
                            };
                            let mut clone = orig;
                            clone.id = Uuid::new_v4().to_string();
                            clone.label = new_label;
                            clone.x += gs;
                            tokens.insert(clone.id.clone(), clone.clone());
                            Some(clone)
                        } else {
                            None
                        }
                    };
                    if let Some(token) = duplicated {
                        state_clone.db.save_token(&room_clone.id, &scene_id, &token);
                        let vis_snapshot = room_clone.visibility_snapshot().await;
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::TokenAdded { token },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    }
                }
                ClientMessage::FocusCamera { x, y, zoom } => {
                    if !require_dm_ws(identity, tx_direct_clone, "enfocar la cámara global") {
                        continue;
                    }
                    if let Err(err) = validate_coord(x, y) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if let Some(z) = zoom {
                        if let Err(err) = validate_finite_range(z, 0.05, 20.0, "zoom") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::CameraFocused { x, y, zoom }),
                    );
                }
                ClientMessage::SetAmbientLight { ambient } => {
                    if !require_dm_ws(identity, tx_direct_clone, "cambiar la iluminación ambiental")
                    {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&ambient, 64, "ambient") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut a = room_clone.ambient_light.write().await;
                        *a = ambient.clone();
                    }
                    state_clone
                        .db
                        .save_ambient_light(&room_clone.id, &scene_id, &ambient);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::AmbientLightUpdated { ambient }),
                    );
                }
                ClientMessage::ImportUvtt {
                    map_url,
                    grid,
                    mut walls,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "importar mapas UVTT") {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&map_url, 16_000_000, "map_url") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if let Err(err) = validate_grid(&grid) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if walls.len() > MAX_UVTT_WALLS {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El mapa UVTT excede el máximo de muros permitido.",
                        );
                        continue;
                    }
                    let mut wall_err = None;
                    for w in &mut walls {
                        if let Err(err) = validate_wall(w.x1, w.y1, w.x2, w.y2, &w.kind) {
                            wall_err = Some(err);
                            break;
                        }
                        normalize_wall_state(w);
                    }
                    if let Some(err) = wall_err {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut m = room_clone.map_url.write().await;
                        *m = Some(map_url.clone());
                    }
                    {
                        let mut g = room_clone.grid.write().await;
                        *g = grid.clone();
                    }
                    {
                        let mut wl = room_clone.walls.write().await;
                        *wl = walls.clone();
                    }
                    state_clone
                        .db
                        .save_map(&room_clone.id, &scene_id, Some(&map_url));
                    state_clone.db.save_grid(&room_clone.id, &scene_id, &grid);
                    state_clone.db.save_walls(&room_clone.id, &scene_id, &walls);

                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::MapUpdated { url: Some(map_url) }),
                    );
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::GridUpdated { grid },
                            vis_snapshot.clone(),
                        ),
                    );
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::WallsUpdated { walls },
                            vis_snapshot.clone(),
                        ),
                    );
                    record_and_broadcast_fog_memory_for_snapshot(
                        room_clone,
                        &state_clone,
                        &vis_snapshot,
                    )
                    .await;
                }
                ClientMessage::AwardXp {
                    token_ids,
                    xp_each,
                    reason,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "otorgar experiencia") {
                        continue;
                    }
                    if token_ids.is_empty() || token_ids.len() > MAX_BATCH_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Debes seleccionar entre 1 y 200 tokens para otorgar experiencia.",
                        );
                        continue;
                    }
                    if xp_each == 0 || xp_each > MAX_ECONOMY_AMOUNT as u32 {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "La cantidad de experiencia debe estar entre 1 y 10000000.",
                        );
                        continue;
                    }
                    if let Err(err) = validate_text_len(&reason, MAX_LABEL_LEN, "reason") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let mut updated_list: Vec<Token> = Vec::new();
                    let mut level_ups_dm: Vec<String> = Vec::new();
                    let mut level_ups_players: Vec<String> = Vec::new();
                    let missing_id = {
                        let mut tokens = room_clone.tokens.write().await;
                        let missing = token_ids.iter().find(|tid| !tokens.contains_key(*tid)).cloned();
                        if missing.is_none() {
                            for tid in &token_ids {
                                if let Some(tok) = tokens.get_mut(tid) {
                                    tok.sheet.xp = tok.sheet.xp.saturating_add(xp_each);
                                    let req = next_level_xp_5e(tok.sheet.level);
                                    if tok.sheet.level < 20 && tok.sheet.xp >= req {
                                        level_ups_dm.push(format!(
                                            "⬆️ ¡{} alcanzó {} PX y puede subir a nivel {}!",
                                            tok.label,
                                            tok.sheet.xp,
                                            tok.sheet.level + 1
                                        ));
                                        if is_token_visible_to_players(tok, &layers_snapshot) {
                                            let vis_label = if tok.hide_name {
                                                "Criatura desconocida"
                                            } else {
                                                tok.label.as_str()
                                            };
                                            level_ups_players.push(format!(
                                                "⬆️ ¡{} alcanzó {} PX y puede subir a nivel {}!",
                                                vis_label,
                                                tok.sheet.xp,
                                                tok.sheet.level + 1
                                            ));
                                        }
                                    }
                                    updated_list.push(tok.clone());
                                }
                            }
                        }
                        missing
                    };
                    if missing_id.is_some() {
                        send_auth_error(
                            tx_direct_clone,
                            "not_found",
                            "Uno o más tokens indicados no existen en la escena.",
                        );
                        continue;
                    }
                    {
                        let mut player_visible_ids: Vec<String> = Vec::new();
                        for tok in &updated_list {
                            state_clone.db.save_token(&room_clone.id, &scene_id, tok);
                            if is_token_visible_to_players(tok, &layers_snapshot) {
                                player_visible_ids.push(tok.id.clone());
                            }
                        }
                        let vis_snapshot = room_clone.visibility_snapshot().await;
                        for tok in &updated_list {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokenUpdated { token: tok.clone() },
                                    vis_snapshot.clone(),
                                ),
                            );
                        }
                        let dm_names: Vec<String> =
                            updated_list.iter().map(|t| t.label.clone()).collect();
                        let player_names: Vec<String> = updated_list
                            .iter()
                            .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                            .map(|t| {
                                if t.hide_name {
                                    "Criatura desconocida".to_string()
                                } else {
                                    t.label.clone()
                                }
                            })
                            .collect();
                        let reason_str = if reason.trim().is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", reason.trim())
                        };
                        let dm_summary = format!(
                            "⭐ +{} PX otorgados a {}{}.",
                            xp_each,
                            dm_names.join(", "),
                            reason_str
                        );
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                sender: "Experiencia".to_string(),
                                text: dm_summary,
                            }),
                        );
                        if !player_names.is_empty() {
                            let player_summary = format!(
                                "⭐ +{} PX otorgados a {}{}.",
                                xp_each,
                                player_names.join(", "),
                                reason_str
                            );
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::players_only_with_snapshot(
                                    ServerMessage::Chat {
                                        sender: "Experiencia".to_string(),
                                        text: player_summary,
                                    },
                                    vis_snapshot.clone(),
                                    RoomChatVisibility::RequireAllTokensVisible(
                                        player_visible_ids.clone(),
                                    ),
                                ),
                            );
                        }
                        for msg in level_ups_dm {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::dm_only(ServerMessage::Chat {
                                    sender: "Subida de Nivel".to_string(),
                                    text: msg,
                                }),
                            );
                        }
                        for msg in level_ups_players {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::players_only_with_snapshot(
                                    ServerMessage::Chat {
                                        sender: "Subida de Nivel".to_string(),
                                        text: msg,
                                    },
                                    vis_snapshot.clone(),
                                    RoomChatVisibility::RequireAllTokensVisible(
                                        player_visible_ids.clone(),
                                    ),
                                ),
                            );
                        }
                    }
                }
                ClientMessage::AddToken {
                    label,
                    color,
                    size,
                    layer,
                    x,
                    y,
                    hp,
                    max_hp,
                    ac,
                    avatar,
                    vision_range,
                    owner,
                    team,
                    hide_name,
                    light_radius,
                    light_color,
                    display_2d,
                    display_3d,
                    model_id,
                    sheet,
                } => {
                    if let Err(err) = validate_non_empty_text(&label, MAX_LABEL_LEN, "label")
                        .and_then(|_| validate_non_empty_text(&color, 64, "color"))
                        .and_then(|_| validate_coord(x, y))
                        .and_then(|_| validate_layer(&layer))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if size == 0 || size > MAX_TOKEN_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El tamaño del token está fuera de rango.",
                        );
                        continue;
                    }
                    if hp < 0 || hp > MAX_HP || max_hp < 1 || max_hp > MAX_HP {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Los PG del token están fuera del rango permitido.",
                        );
                        continue;
                    }
                    if !(MIN_AC..=MAX_AC).contains(&ac) {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "La CA del token está fuera del rango permitido.",
                        );
                        continue;
                    }
                    if let Some(vr) = vision_range {
                        if let Err(err) = validate_finite_range(vr, 0.0, MAX_RADIUS, "vision_range") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(lr) = light_radius {
                        if let Err(err) = validate_finite_range(lr, 0.0, MAX_RADIUS, "light_radius") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref t) = team {
                        if let Err(err) = validate_team(t) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref d2) = display_2d {
                        if let Err(err) = validate_display_2d(d2) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref d3) = display_3d {
                        if let Err(err) = validate_display_3d(d3) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref sh) = sheet {
                        if let Err(err) = validate_character_sheet(sh) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let (effective_layer, effective_owner, resolved_team, effective_hide_name) =
                        if identity.role.is_dm() {
                            let rt = team.unwrap_or_else(|| {
                                if layer == "rivals" || layer == "gm" {
                                    "rivals".to_string()
                                } else {
                                    "players".to_string()
                                }
                            });
                            (layer, owner, rt, hide_name.unwrap_or(false))
                        } else {
                            if is_layer_locked(&layers_snapshot, "tokens") {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "La capa de tokens está bloqueada por el DM.",
                                );
                                continue;
                            }
                            let req_layer = layer.trim();
                            if !req_layer.is_empty() && !req_layer.eq_ignore_ascii_case("tokens") {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "Solo el DM puede crear tokens fuera de la capa de personajes.",
                                );
                                continue;
                            }
                            if team
                                .as_deref()
                                .map(str::trim)
                                .is_some_and(|t| !t.eq_ignore_ascii_case("players"))
                            {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "Solo el DM puede crear tokens de otro bando.",
                                );
                                continue;
                            }
                            if hide_name == Some(true) {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "Solo el DM puede ocultar la identidad de un token.",
                                );
                                continue;
                            }
                            (
                                "tokens".to_string(),
                                Some(identity.player_id.clone()),
                                "players".to_string(),
                                false,
                            )
                        };
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let token = Token {
                        id: Uuid::new_v4().to_string(),
                        label,
                        color,
                        size: size.max(1),
                        layer: effective_layer,
                        x,
                        y,
                        hp,
                        max_hp: max_hp.max(1),
                        ac,
                        initiative: None,
                        avatar,
                        aura_radius: 0,
                        aura_color: "#38bdf8".to_string(),
                        vision_range: vision_range.unwrap_or(250.0),
                        conditions: Vec::new(),
                        patrol_id: None,
                        owner: effective_owner,
                        temp_hp: 0,
                        rotation: 0.0,
                        vision_angle: 360.0,
                        timed_effects: Vec::new(),
                        team: resolved_team,
                        hide_name: effective_hide_name,
                        light_radius: light_radius.unwrap_or(0.0).max(0.0),
                        light_color: light_color.unwrap_or_else(|| "#f59e0b".to_string()),
                        display_2d: display_2d.unwrap_or_else(|| "circle".to_string()),
                        display_3d: display_3d.unwrap_or_else(|| "standee".to_string()),
                        model_id,
                        last_trail: Vec::new(),
                        sheet: sheet.unwrap_or_else(CharacterSheet::default),
                    };
                    {
                        let mut tokens = room_clone.tokens.write().await;
                        tokens.insert(token.id.clone(), token.clone());
                    }
                    state_clone.db.save_token(&room_clone.id, &scene_id, &token);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::TokenAdded { token },
                            vis_snapshot.clone(),
                        ),
                    );
                    record_and_broadcast_fog_memory_for_snapshot(
                        room_clone,
                        &state_clone,
                        &vis_snapshot,
                    )
                    .await;
                }
                ClientMessage::UpdateToken {
                    id,
                    label,
                    color,
                    size,
                    layer,
                    hp,
                    max_hp,
                    ac,
                    initiative,
                    avatar,
                    aura_radius,
                    aura_color,
                    vision_range,
                    conditions,
                    owner,
                    team,
                    hide_name,
                    light_radius,
                    light_color,
                    display_2d,
                    display_3d,
                    model_id,
                    temp_hp,
                    rotation,
                    vision_angle,
                    timed_effects,
                    sheet,
                } => {
                    if let Some(ref v) = label {
                        if let Err(err) = validate_non_empty_text(v, MAX_LABEL_LEN, "label") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref v) = color {
                        if let Err(err) = validate_non_empty_text(v, 64, "color") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = size {
                        if v == 0 || v > MAX_TOKEN_SIZE {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "El tamaño del token está fuera de rango.",
                            );
                            continue;
                        }
                    }
                    if let Some(ref v) = layer {
                        if let Err(err) = validate_layer(v) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = max_hp {
                        if v < 1 || v > MAX_HP {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "Los PG máximos están fuera de rango.",
                            );
                            continue;
                        }
                    }
                    if let Some(v) = hp {
                        if v < 0 || v > MAX_HP {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "Los PG deben estar entre 0 y el máximo permitido.",
                            );
                            continue;
                        }
                    }
                    if let Some(v) = ac {
                        if !(MIN_AC..=MAX_AC).contains(&v) {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "La CA está fuera de rango.",
                            );
                            continue;
                        }
                    }
                    if let Some(Some(v)) = initiative {
                        if !(MIN_INITIATIVE..=MAX_INITIATIVE).contains(&v) {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "La iniciativa está fuera de rango.",
                            );
                            continue;
                        }
                    }
                    if let Some(Some(ref v)) = avatar {
                        if let Err(err) = validate_text_len(v, 500_000, "avatar") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = aura_radius {
                        if v > MAX_AURA_RADIUS {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "El radio de aura excede el máximo permitido.",
                            );
                            continue;
                        }
                    }
                    if let Some(v) = vision_range {
                        if let Err(err) = validate_finite_range(v, 0.0, MAX_RADIUS, "vision_range") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref conds) = conditions {
                        if conds.len() > 50 {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "Demasiadas condiciones en el token.",
                            );
                            continue;
                        }
                    }
                    if let Some(ref v) = team {
                        if let Err(err) = validate_team(v) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = light_radius {
                        if let Err(err) = validate_finite_range(v, 0.0, MAX_RADIUS, "light_radius") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref v) = display_2d {
                        if let Err(err) = validate_display_2d(v) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref v) = display_3d {
                        if let Err(err) = validate_display_3d(v) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = temp_hp {
                        if v < 0 || v > MAX_HP {
                            send_auth_error(
                                tx_direct_clone,
                                "invalid_input",
                                "Los PG temporales no pueden ser negativos ni excesivos.",
                            );
                            continue;
                        }
                    }
                    if let Some(v) = rotation {
                        if let Err(err) = validate_finite_range(v, -36_000.0, 36_000.0, "rotation") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(v) = vision_angle {
                        if let Err(err) = validate_finite_range(v, 1.0, 360.0, "vision_angle") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref effects) = timed_effects {
                        if let Err(err) = validate_timed_effects(effects) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    if let Some(ref sh) = sheet {
                        if let Err(err) = validate_character_sheet(sh) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let outcome: Result<(Token, bool), (&'static str, &'static str)> = {
                        let mut tokens = room_clone.tokens.write().await;
                        match tokens.get_mut(&id) {
                            None => Err(("not_found", "El token indicado no existe en la escena.")),
                            Some(token) => {
                                if !can_control_token(token, identity, &layers_snapshot) {
                                    Err(("forbidden", "No tenés permiso para modificar este token."))
                                } else if !identity.role.is_dm()
                                    && (owner.as_ref().is_some_and(|v| *v != token.owner)
                                        || layer
                                            .as_ref()
                                            .is_some_and(|v| !v.eq_ignore_ascii_case(&token.layer))
                                        || team
                                            .as_ref()
                                            .is_some_and(|v| !v.eq_ignore_ascii_case(&token.team))
                                        || hide_name.as_ref().is_some_and(|&v| v != token.hide_name))
                                {
                                    Err((
                                        "forbidden",
                                        "Solo el DM puede cambiar propietario, capa, bando o visibilidad del nombre.",
                                    ))
                                } else {
                                    let was_visible =
                                        is_token_visible_to_players(token, &layers_snapshot);
                                    if let Some(v) = label {
                                        token.label = v;
                                    }
                                    if let Some(v) = color {
                                        token.color = v;
                                    }
                                    if let Some(v) = size {
                                        token.size = v.clamp(1, 6);
                                    }
                                    if let Some(v) = layer {
                                        token.layer = v;
                                    }
                                    if let Some(v) = max_hp {
                                        token.max_hp = v.max(1);
                                    }
                                    if let Some(v) = hp {
                                        token.hp = v.clamp(0, token.max_hp);
                                    }
                                    if let Some(v) = ac {
                                        token.ac = v;
                                    }
                                    if let Some(v) = initiative {
                                        token.initiative = v;
                                    }
                                    if let Some(v) = avatar {
                                        token.avatar = v.and_then(|s| {
                                            let trimmed = s.trim().to_string();
                                            if trimmed.is_empty() {
                                                None
                                            } else {
                                                Some(trimmed)
                                            }
                                        });
                                    }
                                    if let Some(v) = aura_radius {
                                        token.aura_radius = v;
                                    }
                                    if let Some(v) = aura_color {
                                        token.aura_color = v;
                                    }
                                    if let Some(v) = vision_range {
                                        token.vision_range = v;
                                    }
                                    if let Some(v) = conditions {
                                        token.conditions = v;
                                    }
                                    if let Some(v) = owner {
                                        token.owner = v.and_then(|s| {
                                            let trimmed = s.trim().to_string();
                                            if trimmed.is_empty() {
                                                None
                                            } else {
                                                Some(trimmed)
                                            }
                                        });
                                    }
                                    if let Some(v) = team {
                                        token.team = v;
                                    }
                                    if let Some(v) = hide_name {
                                        token.hide_name = v;
                                    }
                                    if let Some(v) = light_radius {
                                        token.light_radius = v.max(0.0);
                                    }
                                    if let Some(v) = light_color {
                                        token.light_color = v;
                                    }
                                    if let Some(v) = display_2d {
                                        token.display_2d = v;
                                    }
                                    if let Some(v) = display_3d {
                                        token.display_3d = v;
                                    }
                                    if let Some(v) = model_id {
                                        token.model_id = v.and_then(|s| {
                                            let trimmed = s.trim().to_string();
                                            if trimmed.is_empty() {
                                                None
                                            } else {
                                                Some(trimmed)
                                            }
                                        });
                                    }
                                    if let Some(v) = temp_hp {
                                        token.temp_hp = v.max(0);
                                    }
                                    if let Some(v) = rotation {
                                        token.rotation = v;
                                    }
                                    if let Some(v) = vision_angle {
                                        token.vision_angle = v.clamp(15.0, 360.0);
                                    }
                                    if let Some(v) = timed_effects {
                                        token.timed_effects = v;
                                    }
                                    if let Some(v) = sheet {
                                        token.sheet = v;
                                    }
                                    Ok((token.clone(), was_visible))
                                }
                            }
                        }
                    };
                    match outcome {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok((token, was_visible)) => {
                            state_clone.db.save_token(&room_clone.id, &scene_id, &token);
                            let vis_snapshot = room_clone.visibility_snapshot().await;
                            let is_visible = is_token_visible_to_players(&token, &layers_snapshot);
                            if !vis_snapshot.fog_enabled && !was_visible && is_visible {
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::dm_only(ServerMessage::TokenUpdated {
                                        token: token.clone(),
                                    }),
                                );
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::players_only_with_snapshot(
                                        ServerMessage::TokenAdded { token },
                                        vis_snapshot.clone(),
                                        RoomChatVisibility::Unrestricted,
                                    ),
                                );
                            } else {
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::with_snapshot(
                                        ServerMessage::TokenUpdated { token },
                                        vis_snapshot.clone(),
                                    ),
                                );
                            }
                            record_and_broadcast_fog_memory_for_snapshot(
                                room_clone,
                                &state_clone,
                                &vis_snapshot,
                            )
                            .await;
                        }
                    }
                }
                ClientMessage::SetLayerState {
                    layer,
                    hidden,
                    locked,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "modificar el estado de las capas")
                    {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&layer, 64, "layer")
                        .and_then(|_| validate_layer(&layer))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let (prev_hidden, snapshot) = {
                        let mut ls = room_clone.layers_state.write().await;
                        let prev = is_layer_hidden_for_players(&ls, &layer);
                        ls.insert(
                            layer.clone(),
                            crate::protocol::LayerConfig { hidden, locked },
                        );
                        (prev, ls.clone())
                    };
                    state_clone
                        .db
                        .save_layers_state(&room_clone.id, &scene_id, &snapshot);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::LayerStateUpdated {
                                layers_state: snapshot.clone(),
                            },
                            vis_snapshot.clone(),
                        ),
                    );
                    record_and_broadcast_fog_memory_for_snapshot(
                        room_clone,
                        &state_clone,
                        &vis_snapshot,
                    )
                    .await;
                    let now_hidden = is_layer_hidden_for_players(&snapshot, &layer);
                    if prev_hidden != now_hidden && !layer.trim().eq_ignore_ascii_case("gm") {
                        let props_list = room_clone.props.read().await.clone();
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::players_only(
                                ServerMessage::PropsUpdated { props: props_list },
                                snapshot.clone(),
                            ),
                        );
                        let drawings_list = room_clone.drawings.read().await.clone();
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::players_only(
                                ServerMessage::DrawingsUpdated {
                                    drawings: drawings_list,
                                },
                                snapshot,
                            ),
                        );
                    }
                }
                ClientMessage::SetCameraLock { locked } => {
                    if !require_dm_ws(
                        identity,
                        tx_direct_clone,
                        "bloquear o desbloquear la cámara",
                    ) {
                        continue;
                    }
                    {
                        let mut cl = room_clone.camera_locked.write().await;
                        *cl = locked;
                    }
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::CameraLockUpdated { locked }),
                    );
                }
                ClientMessage::SetSpawnZone { spawn_zone } => {
                    if !require_dm_ws(identity, tx_direct_clone, "definir la zona de aparición") {
                        continue;
                    }
                    if let Some(ref sz) = spawn_zone {
                        if let Err(err) = validate_coord(sz.x, sz.y) {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut sz = room_clone.spawn_zone.write().await;
                        *sz = spawn_zone.clone();
                    }
                    state_clone
                        .db
                        .save_spawn_zone(&room_clone.id, &scene_id, spawn_zone.as_ref());
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::dm_only(ServerMessage::SpawnZoneUpdated { spawn_zone }),
                    );
                }
                ClientMessage::GroupHpAdjust { token_ids, delta } => {
                    if token_ids.is_empty() || token_ids.len() > MAX_BATCH_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Debes indicar entre 1 y 200 tokens para ajustar PG.",
                        );
                        continue;
                    }
                    if delta == 0 || delta == i32::MIN || delta.unsigned_abs() > MAX_HP as u32 {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El ajuste de PG está fuera del rango permitido.",
                        );
                        continue;
                    }
                    {
                        let scene_id = room_clone.active_scene_id.read().await.clone();
                        let layers_snapshot = room_clone.layers_state.read().await.clone();
                        let abs_delta = delta.unsigned_abs() as i32;
                        let outcome: Result<Vec<Token>, (&'static str, &'static str)> = {
                            let mut tokens = room_clone.tokens.write().await;
                            let mut auth_err: Option<(&'static str, &'static str)> = None;
                            for tid in &token_ids {
                                match tokens.get(tid) {
                                    None => {
                                        auth_err = Some((
                                            "not_found",
                                            "Uno o más tokens indicados no existen en la escena.",
                                        ));
                                        break;
                                    }
                                    Some(tok) if !can_control_token(tok, identity, &layers_snapshot) => {
                                        auth_err = Some((
                                            "forbidden",
                                            "No tenés permiso para ajustar los PG de uno o más tokens.",
                                        ));
                                        break;
                                    }
                                    Some(_) => {}
                                }
                            }
                            if let Some(err) = auth_err {
                                Err(err)
                            } else {
                                let mut list = Vec::new();
                                for tid in &token_ids {
                                    if let Some(tok) = tokens.get_mut(tid) {
                                        if delta < 0 {
                                            let mut dmg = abs_delta;
                                            if tok.temp_hp > 0 {
                                                let absorbed = tok.temp_hp.min(dmg);
                                                tok.temp_hp = tok.temp_hp.saturating_sub(absorbed);
                                                dmg = dmg.saturating_sub(absorbed);
                                            }
                                            tok.hp = tok.hp.saturating_sub(dmg).max(0);
                                        } else {
                                            tok.hp = tok.hp.saturating_add(abs_delta).min(tok.max_hp);
                                        }
                                        list.push(tok.clone());
                                    }
                                }
                                Ok(list)
                            }
                        };
                        let updated_list = match outcome {
                            Err((code, msg)) => {
                                send_auth_error(tx_direct_clone, code, msg);
                                continue;
                            }
                            Ok(list) => list,
                        };
                        for tok in &updated_list {
                            state_clone.db.save_token(&room_clone.id, &scene_id, tok);
                        }
                        if !updated_list.is_empty() {
                            let dm_names: Vec<String> =
                                updated_list.iter().map(|t| t.label.clone()).collect();
                            let player_visible_ids: Vec<String> = updated_list
                                .iter()
                                .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                                .map(|t| t.id.clone())
                                .collect();
                            let player_names: Vec<String> = updated_list
                                .iter()
                                .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                                .map(|t| {
                                    if t.hide_name {
                                        "Criatura desconocida".to_string()
                                    } else {
                                        t.label.clone()
                                    }
                                })
                                .collect();
                            let vis_snapshot = room_clone.visibility_snapshot().await;
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokensUpdated {
                                        tokens: updated_list,
                                    },
                                    vis_snapshot.clone(),
                                ),
                            );
                            let dm_msg = if delta < 0 {
                                format!(
                                    "💥 {} de daño aplicado a: {}.",
                                    abs_delta,
                                    dm_names.join(", ")
                                )
                            } else {
                                format!("💚 +{} PG curados a: {}.", abs_delta, dm_names.join(", "))
                            };
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::dm_only(ServerMessage::Chat {
                                    sender: "Sesión".to_string(),
                                    text: dm_msg,
                                }),
                            );
                            if !player_names.is_empty() {
                                let player_msg = if delta < 0 {
                                    format!(
                                        "💥 {} de daño aplicado a: {}.",
                                        abs_delta,
                                        player_names.join(", ")
                                    )
                                } else {
                                    format!(
                                        "💚 +{} PG curados a: {}.",
                                        abs_delta,
                                        player_names.join(", ")
                                    )
                                };
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::players_only_with_snapshot(
                                        ServerMessage::Chat {
                                            sender: "Sesión".to_string(),
                                            text: player_msg,
                                        },
                                        vis_snapshot,
                                        RoomChatVisibility::RequireAllTokensVisible(
                                            player_visible_ids,
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                }
                ClientMessage::GroupRest { kind, token_ids } => {
                    if token_ids.is_empty()
                        && !require_dm_ws(identity, tx_direct_clone, "aplicar descanso grupal a toda la mesa")
                    {
                        continue;
                    }
                    if kind != "short" && kind != "long" {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El tipo de descanso debe ser 'short' o 'long'.",
                        );
                        continue;
                    }
                    if token_ids.len() > MAX_BATCH_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Demasiados tokens seleccionados para descanso.",
                        );
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let is_long = kind == "long";
                    let outcome: Result<Vec<Token>, (&'static str, &'static str)> = {
                        let mut tokens = room_clone.tokens.write().await;
                        let target_ids_res: Result<Vec<String>, (&'static str, &'static str)> =
                            if token_ids.is_empty() {
                                Ok(tokens
                                    .values()
                                    .filter(|t| t.team == "players")
                                    .map(|t| t.id.clone())
                                    .collect())
                            } else {
                                let mut auth_err: Option<(&'static str, &'static str)> = None;
                                for tid in &token_ids {
                                    match tokens.get(tid) {
                                        None => {
                                            auth_err = Some((
                                                "not_found",
                                                "Uno o más tokens indicados no existen en la escena.",
                                            ));
                                            break;
                                        }
                                        Some(tok)
                                            if !can_control_token(tok, identity, &layers_snapshot) =>
                                        {
                                            auth_err = Some((
                                                "forbidden",
                                                "No tenés permiso para aplicar descanso a uno o más tokens.",
                                            ));
                                            break;
                                        }
                                        Some(_) => {}
                                    }
                                }
                                match auth_err {
                                    Some(err) => Err(err),
                                    None => Ok(token_ids),
                                }
                            };
                        target_ids_res.map(|target_ids| {
                            let mut list = Vec::new();
                            for tid in target_ids {
                                if let Some(tok) = tokens.get_mut(&tid) {
                                    if is_long {
                                        tok.hp = tok.max_hp;
                                        tok.temp_hp = 0;
                                        tok.sheet.death_saves_success = 0;
                                        tok.sheet.death_saves_fail = 0;
                                        for slot in &mut tok.sheet.spell_slots {
                                            slot.used = 0;
                                        }
                                        tok.sheet.spell_points_current = tok.sheet.spell_points_max;
                                        let recover = (tok.sheet.level / 2).max(1);
                                        tok.sheet.hit_dice_used =
                                            tok.sheet.hit_dice_used.saturating_sub(recover);
                                        for res in &mut tok.sheet.resources {
                                            res.current = res.max;
                                        }
                                    } else {
                                        if tok.sheet.hit_dice_used < tok.sheet.level
                                            && tok.hp < tok.max_hp
                                        {
                                            tok.sheet.hit_dice_used += 1;
                                            let con_mod = (tok.sheet.con - 10).div_euclid(2);
                                            let heal =
                                                ((tok.sheet.hit_die as i32) / 2 + 1 + con_mod)
                                                    .max(1);
                                            tok.hp = (tok.hp + heal).min(tok.max_hp);
                                        }
                                        if tok.sheet.pact_magic {
                                            for slot in &mut tok.sheet.spell_slots {
                                                slot.used = 0;
                                            }
                                        }
                                        for res in &mut tok.sheet.resources {
                                            if res.reset_on == "short" {
                                                res.current = res.max;
                                            }
                                        }
                                    }
                                    list.push(tok.clone());
                                }
                            }
                            list
                        })
                    };
                    let updated_list = match outcome {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok(list) => list,
                    };
                    for tok in &updated_list {
                        state_clone.db.save_token(&room_clone.id, &scene_id, tok);
                    }
                    if !updated_list.is_empty() {
                        let dm_names: Vec<String> =
                            updated_list.iter().map(|t| t.label.clone()).collect();
                        let player_visible_ids: Vec<String> = updated_list
                            .iter()
                            .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                            .map(|t| t.id.clone())
                            .collect();
                        let player_names: Vec<String> = updated_list
                            .iter()
                            .filter(|t| is_token_visible_to_players(t, &layers_snapshot))
                            .map(|t| {
                                if t.hide_name {
                                    "Criatura desconocida".to_string()
                                } else {
                                    t.label.clone()
                                }
                            })
                            .collect();
                        let vis_snapshot = room_clone.visibility_snapshot().await;
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::TokensUpdated {
                                    tokens: updated_list,
                                },
                                vis_snapshot.clone(),
                            ),
                        );
                        let rest_label = if is_long {
                            "🌙 Descanso largo completado"
                        } else {
                            "⛺ Descanso corto completado"
                        };
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::Chat {
                                sender: "Sesión".to_string(),
                                text: format!("{}: {}.", rest_label, dm_names.join(", ")),
                            }),
                        );
                        if !player_names.is_empty() {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::players_only_with_snapshot(
                                    ServerMessage::Chat {
                                        sender: "Sesión".to_string(),
                                        text: format!("{}: {}.", rest_label, player_names.join(", ")),
                                    },
                                    vis_snapshot,
                                    RoomChatVisibility::RequireAllTokensVisible(
                                        player_visible_ids,
                                    ),
                                ),
                            );
                        }
                    }
                }
                ClientMessage::RemoveToken { id } => {
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let removed = {
                        let mut tokens = room_clone.tokens.write().await;
                        match tokens.get(&id) {
                            None => Err(("not_found", "El token indicado no existe en la escena.")),
                            Some(tok) if !can_control_token(tok, identity, &layers_snapshot) => {
                                Err(("forbidden", "No tenés permiso para eliminar este token."))
                            }
                            Some(tok) => {
                                let was_vis = is_token_visible_to_players(tok, &layers_snapshot);
                                tokens.remove(&id);
                                Ok(was_vis)
                            }
                        }
                    };
                    let _was_visible = match removed {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok(v) => v,
                    };
                    state_clone.db.delete_token(&room_clone.id, &id);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::TokenRemoved { id: id.clone() },
                            vis_snapshot,
                        ),
                    );
                    let cleared_turn = {
                        let mut combat = room_clone.combat.write().await;
                        if combat.active_turn_id.as_deref() == Some(&id) {
                            combat.active_turn_id = None;
                            state_clone
                                .db
                                .save_combat(&room_clone.id, combat.round, None);
                            Some(combat.round)
                        } else {
                            None
                        }
                    };
                    if let Some(round) = cleared_turn {
                        let turn_snapshot = room_clone.visibility_snapshot().await;
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::TurnUpdated {
                                    round,
                                    active_turn_id: None,
                                },
                                turn_snapshot,
                            ),
                        );
                    }
                }
                ClientMessage::NextTurn => {
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    if !identity.role.is_dm() {
                        let active_id_opt = room_clone.combat.read().await.active_turn_id.clone();
                        let allowed = match active_id_opt {
                            None => false,
                            Some(ref active_id) => {
                                let tokens = room_clone.tokens.read().await;
                                tokens
                                    .get(active_id)
                                    .is_some_and(|tok| can_control_token(tok, identity, &layers_snapshot))
                            }
                        };
                        if !allowed {
                            send_auth_error(
                                tx_direct_clone,
                                "forbidden",
                                "Solo el DM o el propietario del token activo puede avanzar el turno.",
                            );
                            continue;
                        }
                    }
                    let ordered: Vec<String> = {
                        let tokens = room_clone.tokens.read().await;
                        let mut list: Vec<&Token> = tokens
                            .values()
                            .filter(|t| t.initiative.is_some())
                            .collect();
                        list.sort_by(|a, b| {
                            b.initiative
                                .unwrap_or(0)
                                .cmp(&a.initiative.unwrap_or(0))
                                .then_with(|| a.label.cmp(&b.label))
                        });
                        list.into_iter().map(|t| t.id.clone()).collect()
                    };

                    let mut combat = room_clone.combat.write().await;
                    if ordered.is_empty() {
                        combat.active_turn_id = None;
                    } else if let Some(curr) = &combat.active_turn_id {
                        if let Some(idx) = ordered.iter().position(|id| id == curr) {
                            if idx + 1 < ordered.len() {
                                combat.active_turn_id = Some(ordered[idx + 1].clone());
                            } else {
                                combat.round += 1;
                                combat.active_turn_id = Some(ordered[0].clone());
                            }
                        } else {
                            combat.active_turn_id = Some(ordered[0].clone());
                        }
                    } else {
                        combat.active_turn_id = Some(ordered[0].clone());
                    }

                    let next_active_id = combat.active_turn_id.clone();
                    let next_round = combat.round;
                    drop(combat);

                    state_clone.db.save_combat(
                        &room_clone.id,
                        next_round,
                        next_active_id.as_deref(),
                    );

                    let turn_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::TurnUpdated {
                                round: next_round,
                                active_turn_id: next_active_id.clone(),
                            },
                            turn_snapshot.clone(),
                        ),
                    );

                    // Tirada automática de recarga (ej. Recarga 5-6) al iniciar turno de la criatura
                    if let Some(ref tid) = next_active_id {
                        let scene_id = room_clone.active_scene_id.read().await.clone();
                        let mut dm_msgs: Vec<String> = Vec::new();
                        let mut player_msgs: Vec<String> = Vec::new();
                        let mut updated_tok: Option<Token> = None;
                        {
                            let mut tokens = room_clone.tokens.write().await;
                            if let Some(tok) = tokens.get_mut(tid) {
                                let is_vis = is_token_visible_to_players(tok, &layers_snapshot);
                                let player_tok_name = if tok.hide_name {
                                    "Criatura desconocida"
                                } else {
                                    tok.label.as_str()
                                };
                                let mut changed = false;
                                for act in tok.sheet.actions.iter_mut() {
                                    if let Some(ref rec_str) = act.recharge {
                                        if !act.recharged {
                                            if let Some(min_val) =
                                                parse_recharge_threshold(rec_str)
                                            {
                                                let roll = state_clone.rng.roll_inclusive(1, 6);
                                                if roll >= min_val {
                                                    act.recharged = true;
                                                    changed = true;
                                                    dm_msgs.push(format!(
                                                        "🎲 Recarga {} ({}): sacó {} en 1d6 — ¡Habilidad recargada!",
                                                        act.name, tok.label, roll
                                                    ));
                                                    if is_vis
                                                        && !tok.team.eq_ignore_ascii_case("rivals")
                                                    {
                                                        player_msgs.push(format!(
                                                            "🎲 Recarga {} ({}): sacó {} en 1d6 — ¡Habilidad recargada!",
                                                            act.name, player_tok_name, roll
                                                        ));
                                                    }
                                                } else {
                                                    dm_msgs.push(format!(
                                                        "🎲 Recarga {} ({}): sacó {} en 1d6 — aún no se recarga.",
                                                        act.name, tok.label, roll
                                                    ));
                                                    if is_vis
                                                        && !tok.team.eq_ignore_ascii_case("rivals")
                                                    {
                                                        player_msgs.push(format!(
                                                            "🎲 Recarga {} ({}): sacó {} en 1d6 — aún no se recarga.",
                                                            act.name, player_tok_name, roll
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if !tok.timed_effects.is_empty() {
                                    let mut kept = Vec::new();
                                    for mut eff in tok.timed_effects.drain(..) {
                                        if eff.rounds_left <= 1 {
                                            dm_msgs.push(format!(
                                                "⏳ Expiró efecto \"{}\" en {}.",
                                                eff.name, tok.label
                                            ));
                                            if is_vis {
                                                player_msgs.push(format!(
                                                    "⏳ Expiró efecto \"{}\" en {}.",
                                                    eff.name, player_tok_name
                                                ));
                                            }
                                        } else {
                                            eff.rounds_left -= 1;
                                            kept.push(eff);
                                        }
                                    }
                                    tok.timed_effects = kept;
                                    changed = true;
                                }
                                if changed {
                                    updated_tok = Some(tok.clone());
                                }
                            }
                        }
                        let post_turn_snapshot = if let Some(tok) = updated_tok {
                            state_clone.db.save_token(&room_clone.id, &scene_id, &tok);
                            let snap = room_clone.visibility_snapshot().await;
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokenUpdated { token: tok },
                                    snap.clone(),
                                ),
                            );
                            snap
                        } else {
                            turn_snapshot
                        };
                        for msg_txt in dm_msgs {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::dm_only(ServerMessage::Chat {
                                    sender: "Combate".to_string(),
                                    text: msg_txt,
                                }),
                            );
                        }
                        for msg_txt in player_msgs {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::players_only_with_snapshot(
                                    ServerMessage::Chat {
                                        sender: "Combate".to_string(),
                                        text: msg_txt,
                                    },
                                    post_turn_snapshot.clone(),
                                    RoomChatVisibility::RequireAnyTokenVisible(vec![tid.clone()]),
                                ),
                            );
                        }
                    }
                }
                ClientMessage::ResetCombat => {
                    if !require_dm_ws(identity, tx_direct_clone, "reiniciar el combate") {
                        continue;
                    }
                    {
                        let mut combat = room_clone.combat.write().await;
                        combat.round = 1;
                        combat.active_turn_id = None;
                    }
                    state_clone.db.save_combat(&room_clone.id, 1, None);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::TurnUpdated {
                                round: 1,
                                active_turn_id: None,
                            },
                            vis_snapshot,
                        ),
                    );
                }
                ClientMessage::SetMap { url } => {
                    if !require_dm_ws(identity, tx_direct_clone, "cambiar el mapa de la escena") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut map_url = room_clone.map_url.write().await;
                        *map_url = url.clone();
                    }
                    state_clone
                        .db
                        .save_map(&room_clone.id, &scene_id, url.as_deref());
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::MapUpdated { url }),
                    );
                }
                ClientMessage::SetGrid { mut grid } => {
                    if !require_dm_ws(identity, tx_direct_clone, "modificar la cuadrícula") {
                        continue;
                    }
                    if let Err(err) = validate_grid(&grid) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    grid.size = grid.size.clamp(20.0, 150.0);
                    grid.alpha = grid.alpha.clamp(0.0, 1.0);
                    grid.map_cols = grid.map_cols.clamp(0.0, 500.0).round();
                    grid.map_rows = grid.map_rows.clamp(0.0, 500.0).round();
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut g = room_clone.grid.write().await;
                        *g = grid.clone();
                    }
                    state_clone.db.save_grid(&room_clone.id, &scene_id, &grid);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::GridUpdated { grid },
                            vis_snapshot,
                        ),
                    );
                }
                ClientMessage::SetFog {
                    enabled,
                    explorer_mode,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "configurar la niebla de guerra") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let (prev_enabled, prev_explorer, snapshot) = {
                        let mut fog = room_clone.fog.write().await;
                        let prev = (fog.enabled, fog.explorer_mode);
                        fog.enabled = enabled;
                        fog.explorer_mode = explorer_mode;
                        (prev.0, prev.1, fog.clone())
                    };
                    state_clone.db.save_fog(
                        &room_clone.id,
                        &scene_id,
                        snapshot.enabled,
                        snapshot.explorer_mode,
                        &snapshot.reveals,
                    );
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::FogUpdated {
                                enabled: snapshot.enabled,
                                explorer_mode: snapshot.explorer_mode,
                                reveals: snapshot.reveals,
                                reset_memory: false,
                            },
                            vis_snapshot.clone(),
                        ),
                    );
                    if snapshot.enabled && snapshot.explorer_mode {
                        if !prev_enabled || !prev_explorer {
                            send_full_fog_memory_to_connected_players(
                                room_clone,
                                &state_clone,
                                &vis_snapshot,
                            )
                            .await;
                        } else {
                            record_and_broadcast_fog_memory_for_snapshot(
                                room_clone,
                                &state_clone,
                                &vis_snapshot,
                            )
                            .await;
                        }
                    }
                }
                ClientMessage::RevealFog { x, y, r } => {
                    if !require_dm_ws(identity, tx_direct_clone, "revelar niebla de guerra") {
                        continue;
                    }
                    if let Err(err) = validate_coord(x, y)
                        .and_then(|_| validate_finite_range(r, 1.0, MAX_RADIUS, "r"))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let snapshot = {
                        let mut fog = room_clone.fog.write().await;
                        fog.reveals.push(FogReveal { x, y, r: r.max(10.0) });
                        fog.clone()
                    };
                    state_clone.db.save_fog(
                        &room_clone.id,
                        &scene_id,
                        snapshot.enabled,
                        snapshot.explorer_mode,
                        &snapshot.reveals,
                    );
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::FogUpdated {
                                enabled: snapshot.enabled,
                                explorer_mode: snapshot.explorer_mode,
                                reveals: snapshot.reveals,
                                reset_memory: false,
                            },
                            vis_snapshot,
                        ),
                    );
                }
                ClientMessage::ResetFog => {
                    if !require_dm_ws(identity, tx_direct_clone, "reiniciar la niebla de guerra") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let snapshot = {
                        let mut fog = room_clone.fog.write().await;
                        fog.reveals.clear();
                        fog.clone()
                    };
                    state_clone.db.save_fog(
                        &room_clone.id,
                        &scene_id,
                        snapshot.enabled,
                        snapshot.explorer_mode,
                        &snapshot.reveals,
                    );
                    let reset_revisions = state_clone
                        .db
                        .reset_fog_memory(&room_clone.id, &scene_id, None)
                        .unwrap_or_default();
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_snapshot(
                            ServerMessage::FogUpdated {
                                enabled: snapshot.enabled,
                                explorer_mode: snapshot.explorer_mode,
                                reveals: snapshot.reveals,
                                reset_memory: true,
                            },
                            vis_snapshot,
                        ),
                    );
                    broadcast_fog_memory_reset(room_clone, &scene_id, &reset_revisions, None).await;
                }
                ClientMessage::ResetFogMemory { player_id, scene_id } => {
                    if !require_dm_ws(
                        identity,
                        tx_direct_clone,
                        "limpiar la memoria explorada de niebla",
                    ) {
                        continue;
                    }
                    let active_scene_id = room_clone.active_scene_id.read().await.clone();
                    let target_scene_id = match scene_id {
                        Some(ref raw) => {
                            let trimmed = raw.trim();
                            if trimmed.is_empty()
                                || !state_clone
                                    .db
                                    .scene_belongs_to_room(&room_clone.id, trimmed)
                            {
                                send_auth_error(
                                    tx_direct_clone,
                                    "not_found",
                                    "La escena especificada no pertenece a esta campaña.",
                                );
                                continue;
                            }
                            trimmed.to_string()
                        }
                        None => active_scene_id.clone(),
                    };
                    let target_pid = match player_id {
                        Some(ref raw) => {
                            let trimmed = raw.trim();
                            if trimmed.is_empty()
                                || !state_clone
                                    .db
                                    .player_belongs_to_room(&room_clone.id, trimmed)
                            {
                                send_auth_error(
                                    tx_direct_clone,
                                    "not_found",
                                    "El jugador especificado no pertenece a esta sala.",
                                );
                                continue;
                            }
                            Some(trimmed.to_string())
                        }
                        None => None,
                    };
                    let reset_revisions = state_clone
                        .db
                        .reset_fog_memory(&room_clone.id, &target_scene_id, target_pid.as_deref())
                        .unwrap_or_default();
                    if target_scene_id == active_scene_id {
                        broadcast_fog_memory_reset(
                            room_clone,
                            &target_scene_id,
                            &reset_revisions,
                            target_pid.as_deref(),
                        )
                        .await;
                    }
                }
                ClientMessage::RequestFogMemory { scene_id, player_id } => {
                    let active_scene_id = room_clone.active_scene_id.read().await.clone();
                    let target_scene_id = match scene_id {
                        Some(ref raw) => {
                            let trimmed = raw.trim();
                            if trimmed.is_empty()
                                || !state_clone
                                    .db
                                    .scene_belongs_to_room(&identity.room_id, trimmed)
                            {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "La escena solicitada no pertenece a tu campaña.",
                                );
                                continue;
                            }
                            trimmed.to_string()
                        }
                        None => active_scene_id.clone(),
                    };

                    let target_pid = if !identity.role.is_dm() {
                        if let Some(ref req_pid) = player_id {
                            let trimmed = req_pid.trim();
                            if !trimmed.is_empty()
                                && !trimmed.eq_ignore_ascii_case(&identity.player_id)
                            {
                                send_auth_error(
                                    tx_direct_clone,
                                    "forbidden",
                                    "No tenés permiso para consultar la memoria de otro jugador.",
                                );
                                continue;
                            }
                        }
                        identity.player_id.clone()
                    } else if let Some(ref req_pid) = player_id {
                        let trimmed = req_pid.trim();
                        if trimmed.is_empty()
                            || !state_clone
                                .db
                                .player_belongs_to_room(&identity.room_id, trimmed)
                        {
                            send_auth_error(
                                tx_direct_clone,
                                "not_found",
                                "El jugador especificado no pertenece a esta sala.",
                            );
                            continue;
                        }
                        trimmed.to_string()
                    } else {
                        identity.player_id.clone()
                    };

                    let is_active_explorer = if target_scene_id == active_scene_id {
                        let fog = room_clone.fog.read().await;
                        fog.enabled && fog.explorer_mode
                    } else {
                        state_clone
                            .db
                            .load_scene_for_room(&identity.room_id, &target_scene_id)
                            .map(|s| s.fog_enabled && s.fog_explorer)
                            .unwrap_or(false)
                    };

                    let snap = if !identity.role.is_dm() && !is_active_explorer {
                        FogMemorySnapshot {
                            scene_id: target_scene_id.clone(),
                            revision: 0,
                            shapes: Vec::new(),
                        }
                    } else {
                        state_clone.db.load_player_fog_memory(
                            &identity.room_id,
                            &target_scene_id,
                            &target_pid,
                        )
                    };

                    if let Ok(json) = serde_json::to_string(&ServerMessage::FogMemoryUpdated {
                        scene_id: snap.scene_id,
                        revision: snap.revision,
                        reset: true,
                        added_shapes: snap.shapes,
                    }) {
                        let _ = tx_direct_clone.send(json);
                    }
                }
                ClientMessage::AddWall {
                    x1,
                    y1,
                    x2,
                    y2,
                    kind,
                    locked,
                    secret,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "añadir muros o puertas") {
                        continue;
                    }
                    if let Err(err) = validate_wall(x1, y1, x2, y2, &kind) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let mut new_wall = Wall {
                        id: Uuid::new_v4().to_string(),
                        x1,
                        y1,
                        x2,
                        y2,
                        kind,
                        open: false,
                        locked,
                        secret,
                        revealed: false,
                    };
                    normalize_wall_state(&mut new_wall);
                    let visible_to_players = is_wall_visible_to_players(&new_wall);
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let walls_snapshot = {
                        let mut walls = room_clone.walls.write().await;
                        walls.push(new_wall);
                        walls.clone()
                    };
                    state_clone
                        .db
                        .save_walls(&room_clone.id, &scene_id, &walls_snapshot);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    if visible_to_players {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::WallsUpdated {
                                    walls: walls_snapshot,
                                },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    } else {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: walls_snapshot,
                            }),
                        );
                    }
                }
                ClientMessage::UpdateWall {
                    id,
                    x1,
                    y1,
                    x2,
                    y2,
                    kind,
                    open,
                    locked,
                    secret,
                    revealed,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "editar muros o puertas") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let update_res: Result<(Vec<Wall>, bool, bool), ValidationError> = {
                        let mut walls = room_clone.walls.write().await;
                        match walls.iter_mut().find(|w| w.id == id) {
                            None => Err(ValidationError::with_code(
                                "not_found",
                                "El muro o puerta indicado no existe.",
                            )),
                            Some(w) => {
                                let was_visible = is_wall_visible_to_players(w);
                                let mut candidate = w.clone();
                                if let Some(v) = x1 {
                                    candidate.x1 = v;
                                }
                                if let Some(v) = y1 {
                                    candidate.y1 = v;
                                }
                                if let Some(v) = x2 {
                                    candidate.x2 = v;
                                }
                                if let Some(v) = y2 {
                                    candidate.y2 = v;
                                }
                                if let Some(v) = kind {
                                    candidate.kind = v;
                                }
                                if let Some(v) = open {
                                    candidate.open = v;
                                }
                                if let Some(v) = locked {
                                    candidate.locked = v;
                                }
                                if let Some(v) = secret {
                                    candidate.secret = v;
                                }
                                if let Some(v) = revealed {
                                    candidate.revealed = v;
                                }
                                if let Err(err) = validate_wall(
                                    candidate.x1,
                                    candidate.y1,
                                    candidate.x2,
                                    candidate.y2,
                                    &candidate.kind,
                                ) {
                                    Err(err)
                                } else {
                                    normalize_wall_state(&mut candidate);
                                    let now_visible = is_wall_visible_to_players(&candidate);
                                    if was_visible && !now_visible && open.is_none() {
                                        candidate.open = false;
                                    }
                                    *w = candidate;
                                    Ok((walls.clone(), was_visible, now_visible))
                                }
                            }
                        }
                    };
                    let (walls_snapshot, was_visible, now_visible) = match update_res {
                        Ok(res) => res,
                        Err(err) => {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    };
                    state_clone
                        .db
                        .save_walls(&room_clone.id, &scene_id, &walls_snapshot);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    if was_visible && !now_visible {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: walls_snapshot,
                            }),
                        );
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::players_only_with_snapshot(
                                ServerMessage::WallRemoved { id },
                                vis_snapshot.clone(),
                                RoomChatVisibility::Unrestricted,
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    } else if !was_visible && !now_visible {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: walls_snapshot,
                            }),
                        );
                    } else {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::WallsUpdated {
                                    walls: walls_snapshot,
                                },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    }
                }
                ClientMessage::ToggleDoor { id } => {
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let toggle_res: Result<(Vec<Wall>, bool), (&'static str, &'static str)> = {
                        let mut walls = room_clone.walls.write().await;
                        match walls.iter_mut().find(|w| w.id == id) {
                            None => {
                                if identity.role.is_dm() {
                                    Err(("not_found", "No se encontró la puerta indicada."))
                                } else {
                                    Err(("forbidden", "No tenés permiso para operar esta puerta."))
                                }
                            }
                            Some(w) if w.kind != "door" => {
                                if identity.role.is_dm() {
                                    Err(("not_found", "No se encontró la puerta indicada."))
                                } else {
                                    Err(("forbidden", "No tenés permiso para operar esta puerta."))
                                }
                            }
                            Some(w) if !identity.role.is_dm() && !is_wall_visible_to_players(w) => {
                                Err(("forbidden", "No tenés permiso para operar esta puerta."))
                            }
                            Some(w) if !identity.role.is_dm() && w.locked => {
                                Err(("forbidden", "No tenés permiso para operar esta puerta."))
                            }
                            Some(w) => {
                                if identity.role.is_dm() && w.locked {
                                    w.locked = false;
                                    w.open = true;
                                } else {
                                    w.open = !w.open;
                                }
                                normalize_wall_state(w);
                                let visible_to_players = is_wall_visible_to_players(w);
                                Ok((walls.clone(), visible_to_players))
                            }
                        }
                    };
                    let (walls_snapshot, visible_to_players) = match toggle_res {
                        Ok(res) => res,
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                    };
                    state_clone
                        .db
                        .save_walls(&room_clone.id, &scene_id, &walls_snapshot);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    if visible_to_players {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::WallsUpdated {
                                    walls: walls_snapshot,
                                },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    } else {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: walls_snapshot,
                            }),
                        );
                    }
                }
                ClientMessage::RemoveWall { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar muros o puertas") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let remove_res: Result<(Vec<Wall>, bool), ValidationError> = {
                        let mut walls = room_clone.walls.write().await;
                        match walls.iter().find(|w| w.id == id) {
                            None => Err(ValidationError::with_code(
                                "not_found",
                                "El muro o puerta indicado no existe.",
                            )),
                            Some(w) => {
                                let was_vis = is_wall_visible_to_players(w);
                                walls.retain(|item| item.id != id);
                                Ok((walls.clone(), was_vis))
                            }
                        }
                    };
                    let (walls_snapshot, was_visible) = match remove_res {
                        Ok(res) => res,
                        Err(err) => {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                    };
                    state_clone
                        .db
                        .save_walls(&room_clone.id, &scene_id, &walls_snapshot);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    if was_visible {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::WallsUpdated {
                                    walls: walls_snapshot,
                                },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    } else {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: walls_snapshot,
                            }),
                        );
                    }
                }
                ClientMessage::ClearWalls => {
                    if !require_dm_ws(identity, tx_direct_clone, "limpiar los muros de la escena") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let had_visible = {
                        let mut walls = room_clone.walls.write().await;
                        let had_vis = walls.iter().any(is_wall_visible_to_players);
                        walls.clear();
                        had_vis
                    };
                    state_clone.db.save_walls(&room_clone.id, &scene_id, &[]);
                    let vis_snapshot = room_clone.visibility_snapshot().await;
                    if had_visible {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::WallsUpdated { walls: Vec::new() },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    } else {
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::dm_only(ServerMessage::WallsUpdated {
                                walls: Vec::new(),
                            }),
                        );
                    }
                }
                ClientMessage::AddTemplate {
                    kind,
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    label,
                } => {
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    if !identity.role.is_dm() && is_layer_locked(&layers_snapshot, "tokens") {
                        send_auth_error(
                            tx_direct_clone,
                            "forbidden",
                            "La capa táctica está bloqueada por el DM.",
                        );
                        continue;
                    }
                    if let Err(err) = validate_template(&kind, x1, y1, x2, y2)
                        .and_then(|_| validate_text_len(&color, 64, "color"))
                        .and_then(|_| validate_text_len(&label, MAX_LABEL_LEN, "label"))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let list = {
                        let mut tpls = room_clone.templates.write().await;
                        tpls.push(PinnedTemplate {
                            id: Uuid::new_v4().to_string(),
                            kind,
                            x1,
                            y1,
                            x2,
                            y2,
                            color,
                            label,
                        });
                        tpls.clone()
                    };
                    state_clone.db.save_templates(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::TemplatesUpdated { templates: list }),
                    );
                }
                ClientMessage::RemoveTemplate { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar plantillas") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let list = {
                        let mut tpls = room_clone.templates.write().await;
                        tpls.retain(|t| t.id != id);
                        tpls.clone()
                    };
                    state_clone.db.save_templates(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::TemplatesUpdated { templates: list }),
                    );
                }
                ClientMessage::ClearTemplates => {
                    if !require_dm_ws(identity, tx_direct_clone, "limpiar plantillas") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut tpls = room_clone.templates.write().await;
                        tpls.clear();
                    }
                    state_clone.db.save_templates(&room_clone.id, &scene_id, &[]);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::TemplatesUpdated {
                            templates: Vec::new(),
                        }),
                    );
                }
                ClientMessage::AddDrawing {
                    kind,
                    points,
                    x,
                    y,
                    text,
                    color,
                    layer,
                } => {
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let effective_layer = if identity.role.is_dm() {
                        layer
                    } else {
                        let req_layer = layer.trim();
                        if (!req_layer.is_empty() && !req_layer.eq_ignore_ascii_case("tokens"))
                            || is_layer_locked(&layers_snapshot, "tokens")
                        {
                            send_auth_error(
                                tx_direct_clone,
                                "forbidden",
                                "Los jugadores solo pueden dibujar en la capa de tokens cuando no está bloqueada.",
                            );
                            continue;
                        }
                        "tokens".to_string()
                    };
                    let pts_pairs: Vec<(f64, f64)> = points.iter().map(|p| (p.x, p.y)).collect();
                    if let Err(err) = validate_drawing(&kind, &pts_pairs, x, y, &text, &effective_layer)
                        .and_then(|_| validate_text_len(&color, 64, "color"))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let list = {
                        let mut drw = room_clone.drawings.write().await;
                        drw.push(MapDrawing {
                            id: Uuid::new_v4().to_string(),
                            kind,
                            points,
                            x,
                            y,
                            text,
                            color,
                            layer: effective_layer,
                        });
                        drw.clone()
                    };
                    state_clone.db.save_drawings(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::DrawingsUpdated { drawings: list },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::RemoveDrawing { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar dibujos del mapa") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let list = {
                        let mut drw = room_clone.drawings.write().await;
                        drw.retain(|d| d.id != id);
                        drw.clone()
                    };
                    state_clone.db.save_drawings(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::DrawingsUpdated { drawings: list },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::ClearDrawings => {
                    if !require_dm_ws(identity, tx_direct_clone, "limpiar dibujos del mapa") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    {
                        let mut drw = room_clone.drawings.write().await;
                        drw.clear();
                    }
                    state_clone.db.save_drawings(&room_clone.id, &scene_id, &[]);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::DrawingsUpdated {
                                drawings: Vec::new(),
                            },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::SetWeather { weather } => {
                    if !require_dm_ws(identity, tx_direct_clone, "cambiar el clima") {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&weather, 64, "weather") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut w = room_clone.weather.write().await;
                        *w = weather.clone();
                    }
                    state_clone
                        .db
                        .save_weather(&room_clone.id, &scene_id, &weather);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::WeatherUpdated { weather }),
                    );
                }
                ClientMessage::SetAmbience { ambience } => {
                    if !require_dm_ws(identity, tx_direct_clone, "modificar el ambiente de la escena")
                    {
                        continue;
                    }
                    if let Err(err) = validate_ambience(&ambience) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    {
                        let mut am = room_clone.ambience.write().await;
                        *am = ambience.clone();
                    }
                    state_clone
                        .db
                        .save_ambience(&room_clone.id, &scene_id, &ambience);

                    let mapped_ambient = match ambience.light_preset.as_str() {
                        "night" | "full_moon" => "night",
                        "dawn" | "dusk" | "overcast" => "dusk",
                        _ => "day",
                    }
                    .to_string();
                    {
                        let mut al = room_clone.ambient_light.write().await;
                        *al = mapped_ambient.clone();
                    }
                    state_clone
                        .db
                        .save_ambient_light(&room_clone.id, &scene_id, &mapped_ambient);

                    let mapped_weather = if ambience.weather_preset == "storm"
                        || ambience.auto_lightning
                    {
                        "storm"
                    } else if ambience.snow_pct > 0.0
                        || matches!(ambience.weather_preset.as_str(), "snow" | "blizzard")
                    {
                        "snow"
                    } else if ambience.rain_pct > 0.0
                        || matches!(ambience.weather_preset.as_str(), "rain" | "drizzle")
                    {
                        "rain"
                    } else if ambience.wind_speed > 0.5
                        || matches!(ambience.weather_preset.as_str(), "autumn_wind" | "dust")
                    {
                        "wind"
                    } else {
                        "none"
                    }
                    .to_string();
                    {
                        let mut w = room_clone.weather.write().await;
                        *w = mapped_weather.clone();
                    }
                    state_clone
                        .db
                        .save_weather(&room_clone.id, &scene_id, &mapped_weather);

                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::AmbienceUpdated { ambience }),
                    );
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::AmbientLightUpdated {
                            ambient: mapped_ambient,
                        }),
                    );
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::WeatherUpdated {
                            weather: mapped_weather,
                        }),
                    );
                }
                ClientMessage::TriggerLightning => {
                    if !require_dm_ws(identity, tx_direct_clone, "activar efectos de tormenta") {
                        continue;
                    }
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::LightningTriggered),
                    );
                }
                ClientMessage::CreateScene { name } => {
                    if !require_dm_ws(identity, tx_direct_clone, "crear escenas") {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&name, MAX_LABEL_LEN, "name") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let loaded = state_clone.db.create_scene(&room_clone.id, &name);
                    let scenes = state_clone.db.list_scenes(&room_clone.id);
                    apply_loaded_scene(room_clone, loaded, scenes).await;
                }
                ClientMessage::CloneScene { name } => {
                    if !require_dm_ws(identity, tx_direct_clone, "clonar escenas") {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&name, MAX_LABEL_LEN, "name") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let src_id = room_clone.active_scene_id.read().await.clone();
                    if let Some(loaded) = state_clone.db.clone_scene(&room_clone.id, &src_id, &name)
                    {
                        let scenes = state_clone.db.list_scenes(&room_clone.id);
                        apply_loaded_scene(room_clone, loaded, scenes).await;
                    }
                }
                ClientMessage::SwitchScene { scene_id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "cambiar de escena") {
                        continue;
                    }
                    if let Some(loaded) = state_clone
                        .db
                        .load_scene_for_room(&room_clone.id, &scene_id)
                    {
                        if state_clone.db.set_active_scene(&room_clone.id, &scene_id) {
                            let scenes = state_clone.db.list_scenes(&room_clone.id);
                            apply_loaded_scene(room_clone, loaded, scenes).await;
                        } else {
                            send_auth_error(
                                tx_direct_clone,
                                "not_found",
                                "La escena solicitada no pertenece a esta sala.",
                            );
                        }
                    } else {
                        send_auth_error(
                            tx_direct_clone,
                            "not_found",
                            "La escena solicitada no pertenece a esta sala.",
                        );
                    }
                }
                ClientMessage::DeleteScene { scene_id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar escenas") {
                        continue;
                    }
                    if let Some(fallback_id) =
                        state_clone.db.delete_scene(&room_clone.id, &scene_id)
                    {
                        let current_active = room_clone.active_scene_id.read().await.clone();
                        let was_active = current_active == scene_id;
                        let target_id = if was_active {
                            state_clone.db.set_active_scene(&room_clone.id, &fallback_id);
                            fallback_id
                        } else {
                            current_active
                        };
                        let scenes = state_clone.db.list_scenes(&room_clone.id);
                        if was_active {
                            if let Some(loaded) = state_clone
                                .db
                                .load_scene_for_room(&room_clone.id, &target_id)
                            {
                                apply_loaded_scene(room_clone, loaded, scenes).await;
                                continue;
                            }
                        }
                        {
                            let mut s = room_clone.scenes.write().await;
                            *s = scenes.clone();
                        }
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::ScenesUpdated {
                                scenes,
                                active_scene_id: target_id,
                            }),
                        );
                    } else {
                        send_auth_error(
                            tx_direct_clone,
                            "not_found",
                            "No se pudo eliminar la escena en esta sala.",
                        );
                    }
                }
                ClientMessage::SaveMonster { mut monster } => {
                    if !require_dm_ws(identity, tx_direct_clone, "guardar monstruos en el bestiario")
                    {
                        continue;
                    }
                    if let Err(err) = validate_monster(&monster) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if monster.id.trim().is_empty() {
                        monster.id = Uuid::new_v4().to_string();
                    }
                    state_clone.db.save_monster(&monster);
                    let list = state_clone.db.list_bestiary();
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::dm_only(ServerMessage::BestiaryUpdated { bestiary: list }),
                    );
                }
                ClientMessage::DeleteMonster { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar monstruos del bestiario")
                    {
                        continue;
                    }
                    state_clone.db.delete_monster(&id);
                    let list = state_clone.db.list_bestiary();
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::dm_only(ServerMessage::BestiaryUpdated { bestiary: list }),
                    );
                }
                ClientMessage::SpawnEncounter {
                    entries,
                    roll_hp,
                    patrol_initiative,
                    layer,
                    origin_x,
                    origin_y,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "desplegar encuentros") {
                        continue;
                    }
                    if entries.is_empty() || entries.len() > 50 {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Debes indicar entre 1 y 50 tipos de criaturas para desplegar.",
                        );
                        continue;
                    }
                    if entries.iter().any(|e| e.count == 0 || e.count > 24) {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "La cantidad por entrada del encuentro debe estar entre 1 y 24.",
                        );
                        continue;
                    }
                    if let Err(err) = validate_coord(origin_x, origin_y)
                        .and_then(|_| validate_layer(&layer))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let grid_cfg = room_clone.grid.read().await.clone();
                    let gs = grid_cfg.size.max(20.0);

                    let mut spawned: Vec<Token> = Vec::new();
                    let mut col_idx: u32 = 0;
                    let mut row_idx: u32 = 0;

                    for entry in entries {
                        let count = entry.count.clamp(1, 24);
                        let Some(monster) = state_clone.db.get_monster(&entry.monster_id) else {
                            continue;
                        };

                        let existing_same = {
                            let tokens = room_clone.tokens.read().await;
                            tokens
                                .values()
                                .filter(|t| {
                                    t.label == monster.name
                                        || t.label.starts_with(&format!("{} ", monster.name))
                                })
                                .count()
                        };

                        let dex_mod = (monster.dex - 10).div_euclid(2);
                        let shared_init = if patrol_initiative {
                            let mut rng = rand::rng();
                            Some(rng.random_range(1..=20) + dex_mod)
                        } else {
                            None
                        };
                        let patrol_group_id = if patrol_initiative && count > 1 {
                            Some(Uuid::new_v4().to_string())
                        } else {
                            None
                        };

                        let size = monster.size.max(1);
                        let half_span = (size as f64 * gs) / 2.0;
                        let vision_px = if monster.darkvision_ft > 0 {
                            ((monster.darkvision_ft as f64) / 5.0) * gs
                        } else {
                            5.0 * gs
                        };

                        for i in 0..count {
                            let label = if count > 1 || existing_same > 0 {
                                format!("{} {}", monster.name, existing_same + (i as usize) + 1)
                            } else {
                                monster.name.clone()
                            };

                            let hp_val = if roll_hp && !monster.hp_formula.trim().is_empty() {
                                roll_expression(&monster.hp_formula, false)
                                    .map(|r| r.total.max(1))
                                    .unwrap_or_else(|_| monster.hp_avg.max(1))
                            } else {
                                monster.hp_avg.max(1)
                            };

                            let init_val = if let Some(shared) = shared_init {
                                Some(shared)
                            } else {
                                let mut rng = rand::rng();
                                Some(rng.random_range(1..=20) + dex_mod)
                            };

                            let raw_x = origin_x + (col_idx as f64) * gs * (size as f64);
                            let raw_y = origin_y + (row_idx as f64) * gs * (size as f64);
                            let snapped_x =
                                ((raw_x - grid_cfg.offset_x - half_span) / gs).round() * gs
                                    + half_span
                                    + grid_cfg.offset_x;
                            let snapped_y =
                                ((raw_y - grid_cfg.offset_y - half_span) / gs).round() * gs
                                    + half_span
                                    + grid_cfg.offset_y;

                            col_idx += 1;
                            if col_idx >= 4 {
                                col_idx = 0;
                                row_idx += 1;
                            }

                            let prof = match monster.cr.as_str() {
                                "5" | "6" | "7" | "8" => 3,
                                "9" | "10" | "11" | "12" => 4,
                                "13" | "14" | "15" | "16" => 5,
                                "17" | "18" | "19" | "20" => 6,
                                _ => 2,
                            };

                            let tok = Token {
                                id: Uuid::new_v4().to_string(),
                                label,
                                x: snapped_x,
                                y: snapped_y,
                                color: monster.color.clone(),
                                size,
                                layer: layer.clone(),
                                hp: hp_val,
                                max_hp: hp_val,
                                ac: monster.ac,
                                initiative: init_val,
                                avatar: monster.avatar.clone(),
                                aura_radius: 0,
                                aura_color: monster.color.clone(),
                                vision_range: vision_px,
                                conditions: Vec::new(),
                                patrol_id: patrol_group_id.clone(),
                                owner: None,
                                temp_hp: 0,
                                rotation: 0.0,
                                vision_angle: 360.0,
                                timed_effects: Vec::new(),
                                team: "rivals".to_string(),
                                hide_name: false,
                                light_radius: 0.0,
                                light_color: "#f59e0b".to_string(),
                                display_2d: "circle".to_string(),
                                display_3d: "standee".to_string(),
                                model_id: None,
                                last_trail: Vec::new(),
                                sheet: CharacterSheet {
                                    race_class: format!(
                                        "{} · VD {} ({} PX)",
                                        monster.creature_type, monster.cr, monster.xp
                                    ),
                                    str: monster.str,
                                    dex: monster.dex,
                                    con: monster.con,
                                    int: monster.int,
                                    wis: monster.wis,
                                    cha: monster.cha,
                                    proficiency: prof,
                                    speed: monster.speed,
                                    notes: monster.traits.clone(),
                                    actions: monster
                                        .actions
                                        .iter()
                                        .map(|a| {
                                            let mut c = a.clone();
                                            c.recharged = true;
                                            c
                                        })
                                        .collect(),
                                    ..CharacterSheet::default()
                                },
                            };

                            state_clone.db.save_token(&room_clone.id, &scene_id, &tok);
                            spawned.push(tok);
                        }
                    }

                    if !spawned.is_empty() {
                        {
                            let mut tokens = room_clone.tokens.write().await;
                            for t in &spawned {
                                tokens.insert(t.id.clone(), t.clone());
                            }
                        }
                        let vis_snapshot = room_clone.visibility_snapshot().await;
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::with_snapshot(
                                ServerMessage::TokensAdded { tokens: spawned },
                                vis_snapshot.clone(),
                            ),
                        );
                        record_and_broadcast_fog_memory_for_snapshot(
                            room_clone,
                            &state_clone,
                            &vis_snapshot,
                        )
                        .await;
                    }
                }
                    ClientMessage::PingMap {
                        sender: _,
                        x,
                        y,
                        color,
                    } => {
                        if let Err(err) = validate_coord(x, y)
                            .and_then(|_| validate_text_len(&color, 64, "color"))
                        {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::MapPinged {
                                sender: identity.player_name.clone(),
                                x,
                                y,
                                color,
                            }),
                        );
                    }
                    ClientMessage::UpdateCampaign {
                        name,
                        description,
                        gm_secret,
                        private_notes,
                        allow_guest,
                        disabled_manuals,
                    } => {
                        if !require_dm_ws(identity, tx_direct_clone, "modificar la campaña") {
                            continue;
                        }
                        if let Err(err) = validate_non_empty_text(&name, MAX_LABEL_LEN, "name")
                            .and_then(|_| validate_text_len(&description, MAX_TEXT_LEN, "description"))
                        {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        let next_cred_hash: Option<String> = match gm_secret
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            Some(raw_secret) => match hash_host_credential(raw_secret) {
                                Ok(h) => Some(h),
                                Err(msg) => {
                                    send_auth_error(
                                        tx_direct_clone,
                                        "invalid_credential",
                                        &msg,
                                    );
                                    continue;
                                }
                            },
                            None => None,
                        };
                        let updated = state_clone.db.update_campaign(
                            &room_clone.id,
                            name.trim(),
                            description.trim(),
                            next_cred_hash.as_deref(),
                            private_notes.as_deref(),
                            allow_guest,
                            disabled_manuals.as_deref(),
                        );
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::CampaignUpdated {
                                campaign: updated,
                            }),
                        );
                    }
                ClientMessage::UpsertHandout { mut handout } => {
                    if !require_dm_ws(identity, tx_direct_clone, "crear o editar notas del diario")
                    {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&handout.title, MAX_LABEL_LEN, "handout.title")
                        .and_then(|_| validate_text_len(&handout.content, 200_000, "handout.content"))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if handout.id.trim().is_empty() {
                        handout.id = Uuid::new_v4().to_string();
                    }
                    if handout.folder.trim().is_empty() {
                        handout.folder = "General".to_string();
                    }
                    handout.updated_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    if !state_clone.db.upsert_handout(&room_clone.id, &handout) {
                        send_auth_error(
                            tx_direct_clone,
                            "forbidden",
                            "No tenés permiso para modificar notas de otra sala.",
                        );
                        continue;
                    }
                    let handouts = state_clone.db.list_handouts(&room_clone.id);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::HandoutsUpdated { handouts }),
                    );
                }
                ClientMessage::DeleteHandout { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar notas del diario") {
                        continue;
                    }
                    state_clone.db.delete_handout(&room_clone.id, &id);
                    let handouts = state_clone.db.list_handouts(&room_clone.id);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::HandoutsUpdated { handouts }),
                    );
                }
                ClientMessage::ShowHandoutToPlayers { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "mostrar notas a los jugadores")
                    {
                        continue;
                    }
                    if let Some(handout) = state_clone
                        .db
                        .show_handout_to_players(&room_clone.id, &id)
                    {
                        let handouts = state_clone.db.list_handouts(&room_clone.id);
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::HandoutsUpdated { handouts }),
                        );
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::HandoutPresented { handout }),
                        );
                    }
                }
                ClientMessage::AddProp { mut prop } => {
                    if !require_dm_ws(identity, tx_direct_clone, "añadir objetos al mapa") {
                        continue;
                    }
                    if let Err(err) = validate_prop(&prop) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    if prop.id.trim().is_empty() {
                        prop.id = Uuid::new_v4().to_string();
                    }
                    let list = {
                        let mut props = room_clone.props.write().await;
                        props.push(prop);
                        props.clone()
                    };
                    state_clone.db.save_props(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::PropsUpdated { props: list },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::UpdateProp { prop } => {
                    if !require_dm_ws(identity, tx_direct_clone, "modificar objetos del mapa") {
                        continue;
                    }
                    if let Err(err) = validate_prop(&prop) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let list = {
                        let mut props = room_clone.props.write().await;
                        if let Some(slot) = props.iter_mut().find(|p| p.id == prop.id) {
                            *slot = prop;
                            Some(props.clone())
                        } else {
                            None
                        }
                    };
                    let Some(list) = list else {
                        send_auth_error(
                            tx_direct_clone,
                            "not_found",
                            "El objeto del mapa indicado no existe en la escena.",
                        );
                        continue;
                    };
                    state_clone.db.save_props(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::PropsUpdated { props: list },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::RemoveProp { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar objetos del mapa") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let list = {
                        let mut props = room_clone.props.write().await;
                        props.retain(|p| p.id != id);
                        props.clone()
                    };
                    state_clone.db.save_props(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::PropsUpdated { props: list },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::ClearProps => {
                    if !require_dm_ws(identity, tx_direct_clone, "limpiar objetos del mapa") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    {
                        let mut props = room_clone.props.write().await;
                        props.clear();
                    }
                    state_clone.db.save_props(&room_clone.id, &scene_id, &[]);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::with_layers(
                            ServerMessage::PropsUpdated { props: Vec::new() },
                            layers_snapshot,
                        ),
                    );
                }
                ClientMessage::AddPin { mut pin } => {
                    if !require_dm_ws(identity, tx_direct_clone, "añadir marcadores en el mapa") {
                        continue;
                    }
                    if let Err(err) = validate_pin(&pin) {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    if pin.id.trim().is_empty() {
                        pin.id = Uuid::new_v4().to_string();
                    }
                    let list = {
                        let mut pins = room_clone.pins.write().await;
                        pins.push(pin);
                        pins.clone()
                    };
                    state_clone.db.save_pins(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::PinsUpdated { pins: list }),
                    );
                }
                ClientMessage::RemovePin { id } => {
                    if !require_dm_ws(identity, tx_direct_clone, "eliminar marcadores del mapa") {
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let list = {
                        let mut pins = room_clone.pins.write().await;
                        pins.retain(|p| p.id != id);
                        pins.clone()
                    };
                    state_clone.db.save_pins(&room_clone.id, &scene_id, &list);
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::PinsUpdated { pins: list }),
                    );
                }
                ClientMessage::GrantLoot {
                    token_ids,
                    gp,
                    sp,
                    cp,
                    split_coins,
                    items,
                    source_name,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "otorgar botín o monedas") {
                        continue;
                    }
                    if token_ids.is_empty() || token_ids.len() > MAX_BATCH_SIZE {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Debes seleccionar entre 1 y 200 tokens para otorgar botín.",
                        );
                        continue;
                    }
                    if gp < 0
                        || sp < 0
                        || cp < 0
                        || gp > MAX_ECONOMY_AMOUNT
                        || sp > MAX_ECONOMY_AMOUNT
                        || cp > MAX_ECONOMY_AMOUNT
                    {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Las monedas del botín no pueden ser negativas ni exceder el límite permitido.",
                        );
                        continue;
                    }
                    if items.len() > 100 {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "Demasiados objetos en un solo botín.",
                        );
                        continue;
                    }
                    if let Err(err) = validate_text_len(&source_name, MAX_LABEL_LEN, "source_name") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let mut item_err = None;
                    for item in &items {
                        if let Err(err) = validate_non_empty_text(&item.name, MAX_LABEL_LEN, "item.name")
                            .and_then(|_| validate_finite_range(item.weight, 0.0, MAX_WEIGHT, "item.weight"))
                        {
                            item_err = Some(err);
                            break;
                        }
                        if item.quantity == 0 || item.quantity > MAX_ITEM_QTY {
                            item_err = Some(ValidationError::invalid(
                                "La cantidad del objeto de botín debe estar entre 1 y 1000000.",
                            ));
                            break;
                        }
                    }
                    if let Some(err) = item_err {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    {
                        let scene_id = room_clone.active_scene_id.read().await.clone();
                        let layers_snapshot = room_clone.layers_state.read().await.clone();
                        let count = token_ids.len() as i32;
                        let each_gp = if split_coins && count > 1 { gp / count } else { gp };
                        let each_sp = if split_coins && count > 1 { sp / count } else { sp };
                        let each_cp = if split_coins && count > 1 { cp / count } else { cp };
                        let outcome: Result<Vec<Token>, (&'static str, &'static str)> = {
                            let mut tokens = room_clone.tokens.write().await;
                            let mut pre_err: Option<(&'static str, &'static str)> = None;
                            for (idx, tid) in token_ids.iter().enumerate() {
                                match tokens.get(tid) {
                                    None => {
                                        pre_err = Some((
                                            "not_found",
                                            "Uno o más tokens indicados no existen en la escena.",
                                        ));
                                        break;
                                    }
                                    Some(tok) => {
                                        let gp_ok = tok
                                            .sheet
                                            .currency
                                            .gp
                                            .checked_add(each_gp)
                                            .is_some_and(|v| v <= MAX_ECONOMY_AMOUNT);
                                        let sp_ok = tok
                                            .sheet
                                            .currency
                                            .sp
                                            .checked_add(each_sp)
                                            .is_some_and(|v| v <= MAX_ECONOMY_AMOUNT);
                                        let cp_ok = tok
                                            .sheet
                                            .currency
                                            .cp
                                            .checked_add(each_cp)
                                            .is_some_and(|v| v <= MAX_ECONOMY_AMOUNT);
                                        if !gp_ok || !sp_ok || !cp_ok {
                                            pre_err = Some((
                                                "invalid_input",
                                                "La suma de monedas excede el límite permitido.",
                                            ));
                                            break;
                                        }
                                        if idx == 0 && !items.is_empty() {
                                            let existing_names: HashSet<String> = tok
                                                .sheet
                                                .inventory
                                                .iter()
                                                .map(|i| i.name.trim().to_ascii_lowercase())
                                                .collect();
                                            let mut new_names: HashSet<String> = HashSet::new();
                                            for item in &items {
                                                let normalized =
                                                    item.name.trim().to_ascii_lowercase();
                                                if !existing_names.contains(&normalized) {
                                                    new_names.insert(normalized);
                                                }
                                            }
                                            if tok
                                                .sheet
                                                .inventory
                                                .len()
                                                .saturating_add(new_names.len())
                                                > MAX_INVENTORY_ITEMS
                                            {
                                                pre_err = Some((
                                                    "invalid_input",
                                                    "El inventario excede el límite máximo de objetos.",
                                                ));
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(err) = pre_err {
                                Err(err)
                            } else {
                                let mut list: Vec<Token> = Vec::new();
                                for (idx, tid) in token_ids.iter().enumerate() {
                                    if let Some(tok) = tokens.get_mut(tid) {
                                        tok.sheet.currency.gp = tok.sheet.currency.gp.saturating_add(each_gp);
                                        tok.sheet.currency.sp = tok.sheet.currency.sp.saturating_add(each_sp);
                                        tok.sheet.currency.cp = tok.sheet.currency.cp.saturating_add(each_cp);
                                        if idx == 0 {
                                            for item in &items {
                                                if let Some(existing) = tok
                                                    .sheet
                                                    .inventory
                                                    .iter_mut()
                                                    .find(|i| {
                                                        i.name
                                                            .trim()
                                                            .eq_ignore_ascii_case(item.name.trim())
                                                    })
                                                {
                                                    existing.quantity = existing
                                                        .quantity
                                                        .saturating_add(item.quantity)
                                                        .min(MAX_ITEM_QTY);
                                                } else {
                                                    tok.sheet.inventory.push(InventoryItem {
                                                        id: Uuid::new_v4().to_string(),
                                                        name: item.name.trim().to_string(),
                                                        quantity: item.quantity,
                                                        weight: item.weight,
                                                        equipped: false,
                                                        attuned: false,
                                                    });
                                                }
                                            }
                                        }
                                        list.push(tok.clone());
                                    }
                                }
                                Ok(list)
                            }
                        };
                        let updated_tokens = match outcome {
                            Err((code, msg)) => {
                                send_auth_error(tx_direct_clone, code, msg);
                                continue;
                            }
                            Ok(list) => list,
                        };
                        let mut dm_names: Vec<String> = Vec::new();
                        let mut player_visible_ids: Vec<String> = Vec::new();
                        let mut player_names: Vec<String> = Vec::new();
                        for tok in &updated_tokens {
                            dm_names.push(tok.label.clone());
                            if is_token_visible_to_players(tok, &layers_snapshot) {
                                player_visible_ids.push(tok.id.clone());
                                player_names.push(if tok.hide_name {
                                    "Criatura desconocida".to_string()
                                } else {
                                    tok.label.clone()
                                });
                            }
                            state_clone.db.save_token(&room_clone.id, &scene_id, tok);
                        }
                        let vis_snapshot = room_clone.visibility_snapshot().await;
                        for tok in &updated_tokens {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokenUpdated { token: tok.clone() },
                                    vis_snapshot.clone(),
                                ),
                            );
                        }
                        let item_names: Vec<String> = items
                            .iter()
                            .filter(|i| !i.name.trim().is_empty())
                            .map(|i| format!("{} ×{}", i.name.trim(), i.quantity.max(1)))
                            .collect();
                        let src = if source_name.trim().is_empty() {
                            "Botín".to_string()
                        } else {
                            source_name.trim().to_string()
                        };
                        let mut parts: Vec<String> = Vec::new();
                        if gp != 0 || sp != 0 || cp != 0 {
                            parts.push(format!("{} PO, {} PP, {} PC", gp, sp, cp));
                        }
                        if !item_names.is_empty() {
                            parts.push(item_names.join(", "));
                        }
                        if !parts.is_empty() && !dm_names.is_empty() {
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::dm_only(ServerMessage::Chat {
                                    sender: "Botín".to_string(),
                                    text: format!(
                                        "💰 {} entregado a {}: {}.",
                                        src,
                                        dm_names.join(", "),
                                        parts.join(" + ")
                                    ),
                                }),
                            );
                            if !player_names.is_empty() {
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::players_only_with_snapshot(
                                        ServerMessage::Chat {
                                            sender: "Botín".to_string(),
                                            text: format!(
                                                "💰 {} entregado a {}: {}.",
                                                src,
                                                player_names.join(", "),
                                                parts.join(" + ")
                                            ),
                                        },
                                        vis_snapshot,
                                        RoomChatVisibility::RequireAllTokensVisible(
                                            player_visible_ids,
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                }
                ClientMessage::BuyShopItem {
                    token_id,
                    name,
                    price_gp,
                    weight,
                } => {
                    if let Err(err) = validate_non_empty_text(&name, MAX_LABEL_LEN, "name")
                        .and_then(|_| validate_finite_range(weight, 0.0, MAX_WEIGHT, "weight"))
                    {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    if price_gp < 0 || price_gp > MAX_ECONOMY_AMOUNT {
                        send_auth_error(
                            tx_direct_clone,
                            "invalid_input",
                            "El precio del objeto no puede ser negativo ni exceder el límite permitido.",
                        );
                        continue;
                    }
                    let scene_id = room_clone.active_scene_id.read().await.clone();
                    let layers_snapshot = room_clone.layers_state.read().await.clone();
                    let outcome: Result<Result<Token, String>, (&'static str, &'static str)> = {
                        let mut tokens = room_clone.tokens.write().await;
                        match tokens.get_mut(&token_id) {
                            None => Err(("not_found", "Ficha no encontrada.")),
                            Some(tok) if !can_control_token(tok, identity, &layers_snapshot) => {
                                Err((
                                    "forbidden",
                                    "No tenés permiso para comprar objetos con esta ficha.",
                                ))
                            }
                            Some(tok) => {
                                let existing_idx = tok
                                    .sheet
                                    .inventory
                                    .iter()
                                    .position(|i| i.name.eq_ignore_ascii_case(name.trim()));
                                if existing_idx.is_none()
                                    && tok.sheet.inventory.len() >= MAX_INVENTORY_ITEMS
                                {
                                    Err((
                                        "invalid_input",
                                        "El inventario excede el límite máximo de objetos.",
                                    ))
                                } else if tok.sheet.currency.gp < price_gp {
                                    Ok(Err(format!(
                                        "{} no tiene suficiente oro (necesita {} PO, tiene {} PO).",
                                        tok.label, price_gp, tok.sheet.currency.gp
                                    )))
                                } else {
                                    tok.sheet.currency.gp = tok.sheet.currency.gp.saturating_sub(price_gp);
                                    if let Some(idx) = existing_idx {
                                        tok.sheet.inventory[idx].quantity = tok.sheet.inventory[idx]
                                            .quantity
                                            .saturating_add(1)
                                            .min(MAX_ITEM_QTY);
                                    } else {
                                        tok.sheet.inventory.push(InventoryItem {
                                            id: Uuid::new_v4().to_string(),
                                            name: name.trim().to_string(),
                                            quantity: 1,
                                            weight,
                                            equipped: false,
                                            attuned: false,
                                        });
                                    }
                                    Ok(Ok(tok.clone()))
                                }
                            }
                        }
                    };
                    match outcome {
                        Err((code, msg)) => {
                            send_auth_error(tx_direct_clone, code, msg);
                            continue;
                        }
                        Ok(Ok(tok)) => {
                            state_clone.db.save_token(&room_clone.id, &scene_id, &tok);
                            let dm_label = tok.label.clone();
                            let player_visible = is_token_visible_to_players(&tok, &layers_snapshot);
                            let player_label = if tok.hide_name {
                                "Criatura desconocida".to_string()
                            } else {
                                tok.label.clone()
                            };
                            let tok_id = tok.id.clone();
                            let vis_snapshot = room_clone.visibility_snapshot().await;
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::with_snapshot(
                                    ServerMessage::TokenUpdated { token: tok },
                                    vis_snapshot.clone(),
                                ),
                            );
                            send_room_broadcast(
                                room_clone,
                                RoomBroadcast::dm_only(ServerMessage::Chat {
                                    sender: "Tienda".to_string(),
                                    text: format!(
                                        "🛒 {} compró {} por {} PO.",
                                        dm_label,
                                        name.trim(),
                                        price_gp
                                    ),
                                }),
                            );
                            if player_visible {
                                send_room_broadcast(
                                    room_clone,
                                    RoomBroadcast::players_only_with_snapshot(
                                        ServerMessage::Chat {
                                            sender: "Tienda".to_string(),
                                            text: format!(
                                                "🛒 {} compró {} por {} PO.",
                                                player_label,
                                                name.trim(),
                                                price_gp
                                            ),
                                        },
                                        vis_snapshot,
                                        RoomChatVisibility::RequireAnyTokenVisible(vec![tok_id]),
                                    ),
                                );
                            }
                        }
                        Ok(Err(reason)) => {
                            if let Ok(json) = serde_json::to_string(&ServerMessage::Chat {
                                sender: "Tienda".to_string(),
                                text: reason,
                            }) {
                                let _ = tx_direct_clone.send(json);
                            }
                        }
                    }
                }
                ClientMessage::SetAudio {
                    track,
                    custom_url,
                    playing,
                } => {
                    if !require_dm_ws(identity, tx_direct_clone, "controlar el audio de la sala") {
                        continue;
                    }
                    if let Err(err) = validate_non_empty_text(&track, 128, "track") {
                        send_validation_error(tx_direct_clone, err);
                        continue;
                    }
                    let next_audio = AudioState {
                        track,
                        custom_url,
                        playing,
                    };
                    {
                        let mut aud = room_clone.audio.write().await;
                        *aud = next_audio.clone();
                    }
                    send_room_broadcast(
                        room_clone,
                        RoomBroadcast::public(ServerMessage::AudioUpdated { audio: next_audio }),
                    );
                }
                    ClientMessage::PlaySfx { sfx } => {
                        if !require_dm_ws(identity, tx_direct_clone, "reproducir efectos de sonido")
                        {
                            continue;
                        }
                        if let Err(err) = validate_non_empty_text(&sfx, 128, "sfx") {
                            send_validation_error(tx_direct_clone, err);
                            continue;
                        }
                        send_room_broadcast(
                            room_clone,
                            RoomBroadcast::public(ServerMessage::SfxPlayed { sfx }),
                        );
                    }
                }
            }
        }
    }

    if let (Some(identity), Some(room)) = (auth_identity, room_opt) {
        state
            .unregister_active_session(&identity.session_id, conn_id)
            .await;

        let replaced_by_newer_conn = state
            .active_sessions
            .read()
            .await
            .contains_key(&identity.session_id);

        if !replaced_by_newer_conn {
            let users_list: Vec<RoomUser> = {
                let mut users = room.users.write().await;
                users.remove(&identity.player_id);
                users.values().cloned().collect()
            };
            send_room_broadcast(
                &room,
                RoomBroadcast::public(ServerMessage::UsersUpdated { users: users_list }),
            );
            send_room_broadcast(
                &room,
                RoomBroadcast::public(ServerMessage::UserLeft {
                    user_id: identity.player_id.clone(),
                }),
            );
        }

        info!(
            "Sesión '{}' desconectada de la sala '{}' (conn={})",
            identity.session_id, room_id, conn_id
        );
    } else {
        info!(
            "Conexión no autenticada desconectada de la sala '{}' (conn={})",
            room_id, conn_id
        );
    }
}

async fn apply_loaded_scene(
    room: &crate::state::Room,
    loaded: crate::db::LoadedScene,
    scenes: Vec<crate::protocol::SceneInfo>,
) {
    let tokens_vec: Vec<Token> = loaded.tokens.values().cloned().collect();
    let active_id = loaded.id.clone();

    {
        let mut s = room.active_scene_id.write().await;
        *s = active_id.clone();
    }
    {
        let mut sc = room.scenes.write().await;
        *sc = scenes.clone();
    }
    {
        let mut t = room.tokens.write().await;
        *t = loaded.tokens;
    }
    {
        let mut m = room.map_url.write().await;
        *m = loaded.map_url.clone();
    }
    {
        let mut g = room.grid.write().await;
        *g = loaded.grid.clone();
    }
    {
        let mut f = room.fog.write().await;
        f.enabled = loaded.fog_enabled;
        f.explorer_mode = loaded.fog_explorer;
        f.reveals = loaded.fog_reveals.clone();
    }
    {
        let mut wl = room.walls.write().await;
        *wl = loaded.walls.clone();
    }
    {
        let mut tp = room.templates.write().await;
        *tp = loaded.templates.clone();
    }
    {
        let mut dr = room.drawings.write().await;
        *dr = loaded.drawings.clone();
    }
    {
        let mut w = room.weather.write().await;
        *w = loaded.weather.clone();
    }
    {
        let mut al = room.ambient_light.write().await;
        *al = loaded.ambient_light.clone();
    }
    {
        let mut pr = room.props.write().await;
        *pr = loaded.props.clone();
    }
    {
        let mut pn = room.pins.write().await;
        *pn = loaded.pins.clone();
    }
    {
        let mut ls = room.layers_state.write().await;
        *ls = loaded.layers_state.clone();
    }
    {
        let mut sz = room.spawn_zone.write().await;
        *sz = loaded.spawn_zone.clone();
    }
    {
        let mut am = room.ambience.write().await;
        *am = loaded.ambience.clone();
    }

    let vis_snapshot = room.visibility_snapshot().await;
    send_room_broadcast(
        room,
        RoomBroadcast::public(ServerMessage::ScenesUpdated {
            scenes,
            active_scene_id: active_id.clone(),
        }),
    );

    send_room_broadcast(
        room,
        RoomBroadcast::with_snapshot(
            ServerMessage::SceneSwitched {
                active_scene_id: active_id.clone(),
                tokens: tokens_vec,
                map_url: loaded.map_url,
                grid: loaded.grid,
                fog_enabled: loaded.fog_enabled,
                fog_explorer: loaded.fog_explorer,
                fog_reveals: loaded.fog_reveals,
                fog_memory: FogMemorySnapshot {
                    scene_id: active_id,
                    revision: 0,
                    shapes: Vec::new(),
                },
                walls: loaded.walls,
                templates: loaded.templates,
                drawings: loaded.drawings,
                weather: loaded.weather,
                ambient_light: loaded.ambient_light,
                props: loaded.props,
                pins: loaded.pins,
                layers_state: loaded.layers_state,
                spawn_zone: loaded.spawn_zone,
                ambience: loaded.ambience,
            },
            vis_snapshot,
        ),
    );
}

fn build_player_identity_for_memory(room_id: &str, user: &RoomUser) -> SessionIdentity {
    SessionIdentity {
        session_id: String::new(),
        room_id: room_id.to_string(),
        player_id: user.user_id.clone(),
        player_name: user.user_name.clone(),
        role: if user.is_gm {
            SessionRole::Dm
        } else {
            SessionRole::Player
        },
        authenticated: true,
        created_at: 0,
        expires_at: i64::MAX,
    }
}

async fn record_and_broadcast_fog_memory_for_snapshot(
    room: &Room,
    state: &AppState,
    snap: &SceneVisibilitySnapshot,
) {
    if !snap.fog_enabled || !snap.fog_explorer || snap.scene_id.trim().is_empty() {
        return;
    }
    let players: Vec<RoomUser> = {
        let users = room.users.read().await;
        users.values().filter(|u| !u.is_gm).cloned().collect()
    };
    for user in players {
        let p_ident = build_player_identity_for_memory(&room.id, &user);
        let candidates = compute_player_active_memory_shapes(snap, &p_ident);
        if let Some((revision, added_shapes)) = state.db.merge_player_fog_memory(
            &room.id,
            &snap.scene_id,
            &user.user_id,
            &candidates,
        ) {
            send_room_broadcast(
                room,
                RoomBroadcast::for_users(
                    ServerMessage::FogMemoryUpdated {
                        scene_id: snap.scene_id.clone(),
                        revision,
                        reset: false,
                        added_shapes,
                    },
                    HashSet::from([user.user_id]),
                ),
            );
        }
    }
}

async fn send_full_fog_memory_to_connected_players(
    room: &Room,
    state: &AppState,
    snap: &SceneVisibilitySnapshot,
) {
    if !snap.fog_enabled || !snap.fog_explorer || snap.scene_id.trim().is_empty() {
        return;
    }
    let players: Vec<RoomUser> = {
        let users = room.users.read().await;
        users.values().filter(|u| !u.is_gm).cloned().collect()
    };
    for user in players {
        let p_ident = build_player_identity_for_memory(&room.id, &user);
        let candidates = compute_player_active_memory_shapes(snap, &p_ident);
        let _ = state.db.merge_player_fog_memory(
            &room.id,
            &snap.scene_id,
            &user.user_id,
            &candidates,
        );
        let loaded = state
            .db
            .load_player_fog_memory(&room.id, &snap.scene_id, &user.user_id);
        send_room_broadcast(
            room,
            RoomBroadcast::for_users(
                ServerMessage::FogMemoryUpdated {
                    scene_id: loaded.scene_id,
                    revision: loaded.revision,
                    reset: true,
                    added_shapes: loaded.shapes,
                },
                HashSet::from([user.user_id]),
            ),
        );
    }
}

async fn broadcast_fog_memory_reset(
    room: &Room,
    scene_id: &str,
    reset_revisions: &[(String, u64)],
    target_player_id: Option<&str>,
) {
    let players: Vec<RoomUser> = {
        let users = room.users.read().await;
        users.values().filter(|u| !u.is_gm).cloned().collect()
    };
    let rev_map: HashMap<&str, u64> = reset_revisions
        .iter()
        .map(|(pid, rev)| (pid.as_str(), *rev))
        .collect();
    for user in players {
        if let Some(target_pid) = target_player_id {
            if !user.user_id.eq_ignore_ascii_case(target_pid) {
                continue;
            }
        }
        let revision = rev_map.get(user.user_id.as_str()).copied().unwrap_or(0);
        send_room_broadcast(
            room,
            RoomBroadcast::for_users(
                ServerMessage::FogMemoryUpdated {
                    scene_id: scene_id.to_string(),
                    revision,
                    reset: true,
                    added_shapes: Vec::new(),
                },
                HashSet::from([user.user_id]),
            ),
        );
    }
}

fn next_level_xp_5e(level: u32) -> u32 {
    match level {
        1 => 300,
        2 => 900,
        3 => 2700,
        4 => 6500,
        5 => 14000,
        6 => 23000,
        7 => 34000,
        8 => 48000,
        9 => 64000,
        10 => 85000,
        11 => 100000,
        12 => 120000,
        13 => 140000,
        14 => 165000,
        15 => 195000,
        16 => 225000,
        17 => 265000,
        18 => 305000,
        19 => 355000,
        _ => 355000,
    }
}

fn parse_chat_roll_command(text: &str) -> Option<(&str, bool)> {
    let lower = text.to_lowercase();
    if lower.starts_with("/gmroll ") {
        Some((text[8..].trim(), true))
    } else if lower.starts_with("/gr ") {
        Some((text[4..].trim(), true))
    } else if lower.starts_with("/roll ") {
        Some((text[6..].trim(), false))
    } else if lower.starts_with("/r ") {
        Some((text[3..].trim(), false))
    } else {
        None
    }
}

fn handle_dice_roll(
    identity: &SessionIdentity,
    formula: &str,
    secret: bool,
    room: &crate::state::Room,
    tx_direct: &mpsc::UnboundedSender<String>,
) {
    match roll_expression(formula, secret) {
        Ok(result) => {
            let event = ServerMessage::DiceRolled {
                sender: identity.player_name.clone(),
                result,
            };
            if secret {
                if !identity.role.is_dm() {
                    if let Ok(json) = serde_json::to_string(&event) {
                        let _ = tx_direct.send(json);
                    }
                }
                send_room_broadcast(room, RoomBroadcast::dm_only(event));
            } else {
                send_room_broadcast(room, RoomBroadcast::public(event));
            }
        }
        Err(message) => {
            if let Ok(json) = serde_json::to_string(&ServerMessage::DiceError { message }) {
                let _ = tx_direct.send(json);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::DiceRollResult;
    use crate::protocol::{AmbientSettings, FogReveal, GridConfig, PinnedTemplate, TokenMove, Wall};

    fn dummy_identity(role: SessionRole, player_id: &str) -> SessionIdentity {
        SessionIdentity {
            session_id: "sess-1".to_string(),
            room_id: "mesa-1".to_string(),
            player_id: player_id.to_string(),
            player_name: "Tester".to_string(),
            role,
            authenticated: true,
            created_at: 1,
            expires_at: i64::MAX,
        }
    }

    #[test]
    fn projection_denies_private_direct_and_secret_messages_for_players() {
        let player = dummy_identity(SessionRole::Player, "p1");
        let dm = dummy_identity(SessionRole::Dm, "dm1");
        let layers = HashMap::new();

        let private_and_direct = vec![
            ServerMessage::BestiaryUpdated { bestiary: vec![] },
            ServerMessage::SpawnZoneUpdated { spawn_zone: None },
            ServerMessage::AuthResult {
                session_id: "s".into(),
                room_id: "r".into(),
                player_id: "p2".into(),
                user_name: "otro".into(),
                role: "dm".into(),
                is_gm: true,
                expires_at: 99,
                session_token: Some("tok-secreto".into()),
            },
            ServerMessage::AuthError {
                code: "err".into(),
                message: "msg".into(),
            },
            ServerMessage::JoinResult {
                is_gm: true,
                reason: None,
            },
            ServerMessage::Pong { timestamp: 42 },
            ServerMessage::DiceError {
                message: "bad".into(),
            },
            ServerMessage::DiceRolled {
                sender: "DM".into(),
                result: DiceRollResult {
                    formula: "1d20".into(),
                    groups: vec![],
                    modifier: 0,
                    total: 20,
                    secret: true,
                },
            },
        ];

        for msg in &private_and_direct {
            assert!(
                project_server_message_for_recipient(msg, &player, &layers, None).is_none(),
                "el mensaje no debe llegar a jugadores: {:?}",
                msg
            );
            assert!(
                project_server_message_for_recipient(msg, &dm, &layers, None).is_some(),
                "el DM debe recibir el mensaje completo: {:?}",
                msg
            );
        }
    }

    #[test]
    fn projection_is_fail_closed_for_hidden_or_unscoped_token_events() {
        let player = dummy_identity(SessionRole::Player, "p1");
        let layers = HashMap::new();
        let vis_p1 = HashSet::from(["tok-vis".to_string()]);

        let moved = ServerMessage::TokenMoved {
            id: "tok-gm".into(),
            x: 10.0,
            y: 20.0,
            last_trail: vec![],
        };
        assert!(project_server_message_for_recipient(&moved, &player, &layers, None).is_none());
        assert!(
            project_server_message_for_recipient(&moved, &player, &layers, Some(&vis_p1)).is_none()
        );

        let moved_vis = ServerMessage::TokenMoved {
            id: "tok-vis".into(),
            x: 10.0,
            y: 20.0,
            last_trail: vec![],
        };
        assert!(
            project_server_message_for_recipient(&moved_vis, &player, &layers, Some(&vis_p1))
                .is_some()
        );

        let batch = ServerMessage::TokensMoved {
            moves: vec![
                TokenMove {
                    id: "tok-gm".into(),
                    x: 1.0,
                    y: 2.0,
                },
                TokenMove {
                    id: "tok-vis".into(),
                    x: 3.0,
                    y: 4.0,
                },
            ],
        };
        assert!(project_server_message_for_recipient(&batch, &player, &layers, None).is_none());
        match project_server_message_for_recipient(&batch, &player, &layers, Some(&vis_p1)) {
            Some(ServerMessage::TokensMoved { moves }) => {
                assert_eq!(moves.len(), 1);
                assert_eq!(moves[0].id, "tok-vis");
            }
            other => panic!("resultado inesperado para TokensMoved: {:?}", other),
        }

        let removed = ServerMessage::TokenRemoved {
            id: "tok-gm".into(),
        };
        assert!(project_server_message_for_recipient(&removed, &player, &layers, None).is_none());
        assert!(
            project_server_message_for_recipient(&removed, &player, &layers, Some(&vis_p1))
                .is_none()
        );
        let removed_vis = ServerMessage::TokenRemoved {
            id: "tok-vis".into(),
        };
        assert!(
            project_server_message_for_recipient(&removed_vis, &player, &layers, Some(&vis_p1))
                .is_some()
        );
    }

    #[test]
    fn projection_sanitizes_layer_state_and_allows_explicit_public_variants() {
        let player = dummy_identity(SessionRole::Player, "p1");
        let layers = HashMap::from([
            ("gm".into(), LayerConfig { hidden: true, locked: true }),
            ("tokens".into(), LayerConfig { hidden: false, locked: false }),
        ]);

        match project_server_message_for_recipient(
            &ServerMessage::LayerStateUpdated {
                layers_state: layers.clone(),
            },
            &player,
            &layers,
            None,
        ) {
            Some(ServerMessage::LayerStateUpdated { layers_state }) => {
                assert!(!layers_state.contains_key("gm"));
                assert!(layers_state.contains_key("tokens"));
            }
            other => panic!("resultado inesperado en LayerStateUpdated: {:?}", other),
        }

        let public_msgs = vec![
            ServerMessage::UsersUpdated { users: vec![] },
            ServerMessage::UserJoined {
                user_id: "p2".into(),
                user_name: "Ana".into(),
            },
            ServerMessage::UserLeft {
                user_id: "p2".into(),
            },
            ServerMessage::Chat {
                sender: "Ana".into(),
                text: "Hola".into(),
            },
            ServerMessage::DiceRolled {
                sender: "Ana".into(),
                result: DiceRollResult {
                    formula: "1d20".into(),
                    groups: vec![],
                    modifier: 0,
                    total: 14,
                    secret: false,
                },
            },
            ServerMessage::CameraFocused {
                x: 1.0,
                y: 2.0,
                zoom: Some(1.0),
            },
            ServerMessage::CameraLockUpdated { locked: true },
            ServerMessage::AmbientLightUpdated {
                ambient: "dusk".into(),
            },
            ServerMessage::MapUpdated { url: None },
            ServerMessage::GridUpdated {
                grid: GridConfig::default(),
            },
            ServerMessage::FogUpdated {
                enabled: true,
                explorer_mode: true,
                reveals: vec![FogReveal {
                    x: 10.0,
                    y: 20.0,
                    r: 30.0,
                }],
                reset_memory: false,
            },
            ServerMessage::WallsUpdated {
                walls: vec![Wall {
                    id: "w1".into(),
                    x1: 0.0,
                    y1: 0.0,
                    x2: 10.0,
                    y2: 0.0,
                    kind: "wall".into(),
                    open: false,
                    ..Default::default()
                }],
            },
            ServerMessage::TemplatesUpdated {
                templates: vec![PinnedTemplate {
                    id: "t1".into(),
                    kind: "circle".into(),
                    x1: 0.0,
                    y1: 0.0,
                    x2: 50.0,
                    y2: 0.0,
                    color: "#fff".into(),
                    label: "20ft".into(),
                }],
            },
            ServerMessage::WeatherUpdated {
                weather: "rain".into(),
            },
            ServerMessage::AmbienceUpdated {
                ambience: AmbientSettings::default(),
            },
            ServerMessage::LightningTriggered,
            ServerMessage::AudioUpdated {
                audio: AudioState::default(),
            },
            ServerMessage::SfxPlayed {
                sfx: "boom".into(),
            },
            ServerMessage::MapPinged {
                sender: "Ana".into(),
                x: 50.0,
                y: 60.0,
                color: "#f00".into(),
            },
        ];

        for msg in &public_msgs {
            assert!(
                project_server_message_for_recipient(msg, &player, &layers, None).is_some(),
                "el mensaje público legítimo debe llegar al jugador: {:?}",
                msg
            );
        }
    }

    #[test]
    fn projection_hides_rival_initiative_while_preserving_public_initiatives() {
        let player = dummy_identity(SessionRole::Player, "p1");
        let dm = dummy_identity(SessionRole::Dm, "dm1");
        let layers = HashMap::new();

        let make_tok = |id: &str, team: &str, owner: Option<&str>, init: i32| Token {
            id: id.into(),
            label: format!("Tok-{}", id),
            x: 10.0,
            y: 10.0,
            color: "#fff".into(),
            size: 1,
            layer: "tokens".into(),
            hp: 10,
            max_hp: 10,
            ac: 12,
            initiative: Some(init),
            avatar: None,
            aura_radius: 0,
            aura_color: "#38bdf8".into(),
            vision_range: 250.0,
            conditions: vec![],
            patrol_id: Some("patrol-1".into()),
            owner: owner.map(|s| s.into()),
            temp_hp: 0,
            rotation: 0.0,
            vision_angle: 360.0,
            timed_effects: vec![],
            team: team.into(),
            hide_name: false,
            light_radius: 0.0,
            light_color: "#f59e0b".into(),
            display_2d: "circle".into(),
            display_3d: "standee".into(),
            model_id: None,
            last_trail: vec![],
            sheet: CharacterSheet::default(),
        };

        let own_pc = make_tok("own", "players", Some("p1"), 18);
        let other_pc = make_tok("other", "players", Some("p2"), 14);
        let ally_npc = make_tok("ally", "allies", None, 11);
        let rival = make_tok("rival", "rivals", None, 19);
        let rival_ws = make_tok("rival-ws", " RIVALS ", None, 16);

        assert_eq!(
            project_token_for_player(&own_pc, &player, &layers)
                .unwrap()
                .initiative,
            Some(18)
        );
        assert_eq!(
            project_token_for_player(&other_pc, &player, &layers)
                .unwrap()
                .initiative,
            Some(14)
        );
        assert_eq!(
            project_token_for_player(&ally_npc, &player, &layers)
                .unwrap()
                .initiative,
            Some(11)
        );

        for r in [&rival, &rival_ws] {
            let proj = project_token_for_player(r, &player, &layers).unwrap();
            assert_eq!(proj.initiative, None);
            assert_eq!(proj.patrol_id, None);
            assert!(proj.sheet.actions.is_empty());

            match project_server_message_for_recipient(
                &ServerMessage::TokenUpdated { token: r.clone() },
                &dm,
                &layers,
                None,
            ) {
                Some(ServerMessage::TokenUpdated { token }) => {
                    assert_eq!(token.initiative, r.initiative);
                }
                other => panic!("el DM debe recibir la iniciativa real: {:?}", other),
            }
        }
    }
}
