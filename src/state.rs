//! AppState — semua dependensi yang di-share handler, dibungkus Arc.
//! Dibangun sekali di main.rs, di-clone murah ke setiap handler Axum.

use std::sync::Arc;

use crate::cache::{KeyedMutex, MemoryCache};
use crate::config::Config;
use crate::rate_limiter::Limiters;
use crate::services::mangadex::MangaDexClient;
use crate::services::page_translator::{
    fallback_page_translator, primary_page_translator, PageTranslator,
};
use crate::services::translation::TranslationService;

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
    /// Layanan translate metadata (DeepL utama + Google cadangan).
    pub translation: Arc<TranslationService>,
    /// Adapter translate halaman utama (TranslateGemma) + cadangan (Gemini).
    pub page_translator: Arc<dyn PageTranslator>,
    pub page_translator_fallback: Option<Arc<dyn PageTranslator>>,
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
        let cache = Arc::new(MemoryCache::new());
        let inflight = Arc::new(KeyedMutex::new());
        let translation = Arc::new(TranslationService::new(
            config.clone(),
            Arc::clone(&cache),
            Arc::clone(&inflight),
            Arc::clone(&limiters),
        ));
        let page_translator = primary_page_translator(&config);
        let page_translator_fallback = fallback_page_translator(&config);
        Self {
            config,
            mangadex,
            limiters,
            cache,
            inflight,
            translation,
            page_translator,
            page_translator_fallback,
        }
    }
}
