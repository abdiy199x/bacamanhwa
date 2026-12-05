//! Baca Manhua — entry point.
//! Single binary: Axum + Tokio. Laravel Rust (beta) memakai fondasi yang
//! sama; routing framework-nya nanti tinggal menggantikan Router Axum di
//! sini bila API-nya sudah dikonfirmasi (lihat Cargo.toml).
//!
//! Alur startup: baca config dari env -> bangun AppState (MangaDex client,
//! dua token bucket, cache) -> gabung router API + web -> serve.

mod cache;
mod config;
mod controllers;
mod errors;
mod jobs;
mod models;
mod rate_limiter;
mod routes;
mod services;
mod state;

use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    // LOG_LEVEL dari env (lihat .env.example). Default: info.
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::try_new("baca_manhua=info,tower_http=info")
                    .expect("filter log statis valid")
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = config::Config::from_env();
    if let Err(err) = config.validate() {
        // Gagal cepat (fail fast) daripada jalan dengan config berbahaya
        // di production — mis. User-Agent masih placeholder.
        tracing::error!("config tidak valid: {err}");
        std::process::exit(1);
    }

    let app_state = state::AppState::new(config.clone());
    let app = routes::router(app_state);

    let addr = SocketAddr::new(config.app_host, config.app_port);
    tracing::info!("Baca Manhua backend jalan di http://{addr} (env={})", config.app_env);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("gagal bind APP_HOST:APP_PORT — cek apakah port sudah dipakai");

    // `into_make_service_with_connect_info`: handler butuh alamat koneksi
    // TCP asli (ConnectInfo) untuk kuota translate — header
    // X-Forwarded-For TIDAK dipercaya kecuali TRUSTED_PROXY=true
    // (lihat src/controllers/translation.rs, temuan review Awi).
    let app = app.into_make_service_with_connect_info::<SocketAddr>();

    // Graceful shutdown: Ctrl-C / SIGTERM selesaikan request yang jalan.
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server berhenti dengan error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("gagal memasang handler Ctrl-C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("gagal memasang handler SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown diminta, menyelesaikan request yang sedang jalan...");
}
