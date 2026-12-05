mod bestiary;
mod compendium;
mod db;
mod dice;
mod protocol;
mod state;
mod ws;

use axum::{
    routing::{delete, get, post},
    Router,
};
use std::path::Path;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};
use tracing::info;

use crate::{
    db::Db,
    state::AppState,
    ws::{
        create_asset_handler, create_campaign_handler, delete_asset_folder_handler,
        delete_asset_handler, delete_campaign_handler, delete_compendium_handler,
        delete_manual_handler, import_manual_handler, list_asset_folders_handler,
        list_assets_handler, list_campaigns_handler, list_compendium_handler,
        list_manuals_handler, save_asset_folder_handler, toggle_manual_handler,
        upsert_compendium_handler, ws_handler,
    },
};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let db = Db::open("vtt.db").expect("No se pudo abrir la base de datos SQLite vtt.db");
    info!("Base de datos SQLite inicializada en vtt.db");

    let state = AppState::new(db);

    let mut app = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route(
            "/api/campaigns",
            get(list_campaigns_handler).post(create_campaign_handler),
        )
        .route("/api/campaigns/{room_id}", delete(delete_campaign_handler))
        .route("/api/manuals", get(list_manuals_handler))
        .route("/api/manuals/import", post(import_manual_handler))
        .route("/api/manuals/{id}/toggle", post(toggle_manual_handler))
        .route("/api/manuals/{id}", delete(delete_manual_handler))
        .route(
            "/api/compendium",
            get(list_compendium_handler).post(upsert_compendium_handler),
        )
        .route("/api/compendium/{id}", delete(delete_compendium_handler))
        .route("/api/assets", get(list_assets_handler).post(create_asset_handler))
        .route("/api/assets/{id}", delete(delete_asset_handler))
        .route(
            "/api/asset-folders",
            get(list_asset_folders_handler).post(save_asset_folder_handler),
        )
        .route("/api/asset-folders/{id}", delete(delete_asset_folder_handler))
        .route("/ws/{room_id}", get(ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    // Servir frontend compilado si existe (modo ejecutable único)
    let dist_dir = if Path::new("dist").exists() {
        Some("dist")
    } else if Path::new("../client/dist").exists() {
        Some("../client/dist")
    } else {
        None
    };

    if let Some(dir) = dist_dir {
        let index_file = format!("{}/index.html", dir);
        info!("Sirviendo frontend estático desde '{}'", dir);
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index_file)));
    }

    let addr = "0.0.0.0:3000";
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("No se pudo iniciar el listener en el puerto 3000");

    info!("Servidor VTT escuchando en http://{}", addr);

    axum::serve(listener, app)
        .await
        .expect("Error ejecutando el servidor Axum");
}
