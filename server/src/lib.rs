pub mod auth;
pub mod bestiary;
pub mod compendium;
pub mod db;
pub mod dice;
pub mod fog_memory;
pub mod protocol;
pub mod state;
pub mod validation;
pub mod visibility;
pub mod ws;

use axum::{
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderValue, Method,
    },
    routing::{delete, get, post},
    Router,
};
use tower_http::cors::CorsLayer;

use crate::{
    state::AppState,
    ws::{
        create_asset_handler, create_campaign_handler, create_invite_handler,
        delete_asset_folder_handler, delete_asset_handler, delete_campaign_handler,
        delete_compendium_handler, delete_fog_memory_handler, delete_manual_handler,
        dm_login_handler, get_fog_memory_handler, get_session_handler, import_manual_handler,
        join_invite_handler, list_asset_folders_handler, list_assets_handler,
        list_campaigns_handler, list_compendium_handler, list_invites_handler,
        list_manuals_handler, list_sessions_handler, logout_handler, revoke_invite_handler,
        revoke_session_handler, save_asset_folder_handler, toggle_manual_handler,
        upsert_compendium_handler, ws_handler,
    },
};

pub fn build_cors_layer() -> CorsLayer {
    let mut origins: Vec<HeaderValue> = vec![
        HeaderValue::from_static("http://localhost:3000"),
        HeaderValue::from_static("http://127.0.0.1:3000"),
        HeaderValue::from_static("http://localhost:5173"),
        HeaderValue::from_static("http://127.0.0.1:5173"),
    ];
    if let Ok(extra) = std::env::var("VTT_ALLOWED_ORIGINS") {
        for raw in extra.split(',') {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                if let Ok(val) = HeaderValue::from_str(trimmed) {
                    origins.push(val);
                }
            }
        }
    }

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([CONTENT_TYPE, AUTHORIZATION])
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .route(
            "/api/campaigns",
            get(list_campaigns_handler).post(create_campaign_handler),
        )
        .route("/api/campaigns/{room_id}", delete(delete_campaign_handler))
        .route("/api/auth/dm-login", post(dm_login_handler))
        .route("/api/auth/join-invite", post(join_invite_handler))
        .route("/api/auth/session", get(get_session_handler))
        .route("/api/auth/logout", post(logout_handler))
        .route(
            "/api/rooms/{room_id}/invites",
            get(list_invites_handler).post(create_invite_handler),
        )
        .route(
            "/api/rooms/{room_id}/invites/{invite_id}",
            delete(revoke_invite_handler),
        )
        .route("/api/rooms/{room_id}/sessions", get(list_sessions_handler))
        .route(
            "/api/rooms/{room_id}/sessions/{session_id}",
            delete(revoke_session_handler),
        )
        .route(
            "/api/rooms/{room_id}/scenes/{scene_id}/fog-memory",
            get(get_fog_memory_handler).delete(delete_fog_memory_handler),
        )
        .route("/api/manuals", get(list_manuals_handler))
        .route("/api/manuals/import", post(import_manual_handler))
        .route("/api/manuals/{id}/toggle", post(toggle_manual_handler))
        .route("/api/manuals/{id}", delete(delete_manual_handler))
        .route(
            "/api/compendium",
            get(list_compendium_handler).post(upsert_compendium_handler),
        )
        .route("/api/compendium/{id}", delete(delete_compendium_handler))
        .route(
            "/api/assets",
            get(list_assets_handler).post(create_asset_handler),
        )
        .route("/api/assets/{id}", delete(delete_asset_handler))
        .route(
            "/api/asset-folders",
            get(list_asset_folders_handler).post(save_asset_folder_handler),
        )
        .route(
            "/api/asset-folders/{id}",
            delete(delete_asset_folder_handler),
        )
        .route("/ws/{room_id}", get(ws_handler))
        .layer(build_cors_layer())
        .with_state(state)
}
