mod cache;
mod config;
mod models;
mod routes;
mod scrapers;

use crate::cache::FileCache;
use crate::config::AppConfig;
use crate::routes::AppState;
use axum::{
    extract::Request,
    http::{header, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use reqwest::Client;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    dotenvy::from_filename("../.env.local").ok();
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cache_dir = std::env::var("NS_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../tmp/ns-cache"));

    let client = Client::builder()
        .pool_max_idle_per_host(10)
        .build()
        .expect("reqwest client");

    let state = AppState {
        client,
        config: AppConfig::from_env(),
        cache: FileCache::new(cache_dir),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let frontend_dir = std::env::var("FRONTEND_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../frontend/dist"));
    let index_html = frontend_dir.join("index.html");

    let app = Router::new()
        .route("/api/health", get(health))
        // Lists & schedules
        .route("/api/ongoing", get(routes::lists::ongoing))
        .route("/api/ongoing-list", get(routes::lists::ongoing_list))
        .route("/api/completed", get(routes::lists::completed))
        .route("/api/complete-anime", get(routes::lists::complete_anime))
        .route("/api/animelist", get(routes::lists::animelist))
        .route("/api/genres", get(routes::lists::genres))
        .route("/api/genres/:slug", get(routes::lists::genre_detail))
        .route("/api/jadwal", get(routes::lists::jadwal))
        .route("/api/jadwal-waktu", get(routes::lists::jadwal_waktu))
        .route("/api/search", get(routes::lists::search))
        // Anime, episode & batch
        .route("/api/anime/:slug", get(routes::anime::anime_detail))
        .route("/api/anime/:slug/mirrors", get(routes::anime::anime_mirrors))
        .route("/api/episode/:slug", get(routes::anime::episode_detail))
        .route("/api/episode/:slug/mirrors", get(routes::anime::episode_mirrors))
        .route("/api/batch/:slug", get(routes::anime::batch_detail))
        // Kusonime
        .route("/api/kusonime/latest", get(routes::kusonime::latest))
        .route("/api/kusonime/search", get(routes::kusonime::search))
        .route("/api/kusonime/detail/:slug", get(routes::kusonime::detail))
        // Proxies
        .route("/api/img", get(routes::proxy::proxy_img))
        .route("/api/stream", post(routes::proxy::resolve_stream))
        .fallback_service(ServeDir::new(&frontend_dir).not_found_service(ServeFile::new(index_html)))
        .layer(middleware::from_fn(static_cache_and_security_headers))
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3006);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Nimestream Rust backend listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "engine": "rust-axum" }))
}

async fn static_cache_and_security_headers(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    let headers = res.headers_mut();

    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );

    if !headers.contains_key(header::CACHE_CONTROL) {
        if path.starts_with("/assets/") {
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        } else if path.starts_with("/sakuga-vfx/")
            || path.ends_with(".svg")
            || path.ends_with(".png")
        {
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400"),
            );
        }
    }

    res
}
