//! Jobs — pekerjaan latar (queue + scheduler Laravel Rust).
//! TODO: daftarkan ke scheduler Laravel Rust (`laravel schedule`) atau,
//! sementara, ke `tokio::time::interval` di main.rs. JANGAN taruh
//! panggilan `/at-home/server` di job massal — at-home hanya on-demand
//! saat user membuka reader (risiko rate limit).

pub mod cleanup_cache;
pub mod refresh_catalog;
