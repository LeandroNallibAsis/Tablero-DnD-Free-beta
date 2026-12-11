use std::path::Path;
use tower_http::services::{ServeDir, ServeFile};
use tracing::info;
use vtt_server::{build_router, db::Db, state::AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let db_path = std::env::var("VTT_DB_PATH").unwrap_or_else(|_| "vtt.db".to_string());
    let db = Db::open(&db_path).expect("No se pudo abrir la base de datos SQLite");
    info!("Base de datos SQLite inicializada en {}", db_path);

    let state = AppState::new(db);
    let mut app = build_router(state);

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

    let port = std::env::var("VTT_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(3000);
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("No se pudo iniciar el listener en el puerto configurado");

    info!("Servidor VTT escuchando en http://{}", addr);

    axum::serve(listener, app)
        .await
        .expect("Error ejecutando el servidor Axum");
}
