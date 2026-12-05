//! AppState — semua dependensi yang di-share handler, dibungkus Arc.
//! Dibangun sekali di main.rs, di-clone murah ke setiap handler Axum.

use std::sync::Arc;

use crate::cache::{KeyedMutex, MemoryCache};
use crate::config::Config;
use crate::rate_limiter::Limiters;
use crate::services::mangadex::MangaDexClient;

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    /// SATU-SATUNYA client yang boleh memanggil MangaDex.
    pub mangadex: Arc<MangaDexClient>,
    pub limiters: Arc<Limiters>,
    pub cache: Arc<MemoryCache>,
    /// Kunci single-flight per cache key: request bersamaan untuk manga /
    /// chapter yang sama diserialisasi, lalu yang kedua kena cache hit.
    pub inflight: Arc<KeyedMutex>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let limiters = Arc::new(Limiters::new(
            config.mangadex_global_rps,
            config.mangadex_athome_rpm,
        ));
        let mangadex = Arc::new(MangaDexClient::new(
            config.mangadex_base_url.clone(),
            config.mangadex_user_agent.clone(),
            Arc::clone(&limiters),
        ));
        Self {
            config,
            mangadex,
            limiters,
            cache: Arc::new(MemoryCache::new()),
            inflight: Arc::new(KeyedMutex::new()),
        }
    }
}
