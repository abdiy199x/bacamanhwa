//! Config via environment — SATU-SATUNYA sumber config.
//! Nilai default di sini aman untuk dev lokal; production WAJIB diisi lewat
//! `.env` / environment hosting (lihat `.env.example` — file itu milik Awi,
//! jangan isi nilai asli di sana).
//!
//! TIDAK ADA secret di kode. Yang disebut "secret" (APP_KEY, password DB /
//! Redis) hanya dibaca dari env dan tidak pernah di-log.

use std::net::IpAddr;
use std::time::Duration;

/// TTL cache — lihat docs/API_CONTRACT.md §7 dan src/cache/mod.rs.
/// At-home TIDAK BOLEH > 10 menit: baseUrl MangaDex sementara (~15 mnt).
pub const TTL_CATALOG: Duration = Duration::from_secs(20 * 60); // 15-30 mnt
pub const TTL_MANGA_DETAIL: Duration = Duration::from_secs(3 * 60 * 60); // 1-6 jam
pub const TTL_TAGS: Duration = Duration::from_secs(24 * 60 * 60);
pub const TTL_CHAPTER_FEED: Duration = Duration::from_secs(12 * 60); // 10-15 mnt
pub const TTL_AT_HOME: Duration = Duration::from_secs(10 * 60); // MAKS 10 mnt

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: String, // local | staging | production
    pub app_host: IpAddr,
    pub app_port: u16,
    pub app_url: String,
    pub database_url: Option<String>,
    pub redis_url: Option<String>,

    /// Base URL MangaDex API v5. Default https://api.mangadex.org.
    pub mangadex_base_url: String,
    /// User-Agent deskriptif — WAJIB. UA kosong -> HTTP 400 dari MangaDex.
    /// TODO (deploy): isi kontak maintainer asli, mis.
    /// `BacaManhua/1.0 (contact: admin@domain-asli.example)`.
    pub mangadex_user_agent: String,
    /// Batas internal — SELALU di bawah batas MangaDex (global ~5/dtk,
    /// at-home 40/mnt). Jangan naikkan tanpa persetujuan.
    pub mangadex_global_rps: f64,   // default 4
    pub mangadex_athome_rpm: f64,   // default 35
    /// Bahasa pilihan user, urutan preferensi, dipisah koma. Default: id,en.
    pub default_languages: Vec<String>,
    /// Rate limit API internal per menit per IP (lihat .env.example).
    pub rate_limit_api_per_minute: u32,

    // --- Translate otomatis (MT) — lihat docs/API_CONTRACT.md §10 ---
    // Semua key HANYA dari env/Vault, tidak pernah di-log atau di-commit.
    // MT mati (false) = fitur translate nonaktif, endpoint mengembalikan
    // 501 — jangan pernah jalan dengan key placeholder.
    /// Saklar utama fitur translate. Default false (mati) supaya tidak
    /// ada tagihan MT yang tidak disengaja.
    pub mt_enabled: bool,
    /// Provider metadata utama: "deepl" (kualitas terbaik) atau "google".
    pub mt_provider: String,
    /// Provider metadata cadangan bila utama gagal: "google" | "deepl".
    pub mt_provider_fallback: String,
    /// DeepL API key. Endpoint default = Free API (api-free.deepl.com);
    /// bila memakai paket berbayar, isi MT_DEEPL_API_URL dengan
    /// https://api.deepl.com/v2/translate.
    pub mt_deepl_api_key: Option<String>,
    pub mt_deepl_api_url: String,
    /// Google Cloud Translation (fallback). Dipakai lewat endpoint v2
    /// dengan API key — v3 butuh OAuth2 service account (TODO, lihat
    /// src/services/translation.rs).
    pub mt_google_api_key: Option<String>,
    /// Provider halaman: "translate_gemma" (self-hosted via Ollama,
    /// utama) atau "gemini" (cadangan/pilot).
    pub mt_page_provider: String,
    pub mt_page_fallback: String,
    /// Ollama (TranslateGemma 4B). Default http://127.0.0.1:11434.
    pub mt_ollama_base_url: String,
    pub mt_ollama_model: String,
    /// Sidecar OCR untuk jalur TranslateGemma (kontrak JSON di
    /// src/services/page_translator.rs). Kosong = OCR belum ada, jalur
    /// TranslateGemma gagal dan fallback ke Gemini.
    pub mt_ocr_api_url: Option<String>,
    pub mt_ocr_api_key: Option<String>,
    /// Gemini free tier (cadangan halaman). Model default gemini-2.5-flash.
    pub mt_gemini_api_key: Option<String>,
    pub mt_gemini_model: String,
    /// Anggaran karakter MT per hari (semua provider). Default 2.000.000.
    pub mt_daily_char_budget: u64,
    /// Kuota halaman translate per hari: anonim (per IP hash) / login.
    pub mt_translate_pages_per_day_anon: u32, // default 10
    pub mt_translate_pages_per_day_user: u32, // default 30
    /// TTL cache translate: metadata/halaman overlay (hari) + gambar
    /// hasil translate mode image (hari).
    pub mt_translation_cache_ttl_days: u64, // default 30
    pub mt_translated_image_ttl_days: u64,  // default 7
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    env(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}

impl Config {
    pub fn from_env() -> Self {
        // TODO: Laravel Rust memuat `.env` sendiri via scaffold. Di skeleton
        // Axum-first ini, `.env` dimuat oleh proses yang menjalankan binary
        // (mis. `laravel dev` / systemd / docker). Jangan tambahkan crate
        // dotenv di sini tanpa sinkronisasi dengan scaffold resmi.
        let languages = env("DEFAULT_LANGUAGES").unwrap_or_else(|| "id,en".to_string());
        Self {
            app_env: env("APP_ENV").unwrap_or_else(|| "local".to_string()),
            app_host: env_parse("APP_HOST", "127.0.0.1".parse().expect("default host valid")),
            app_port: env_parse("APP_PORT", 8000),
            app_url: env("APP_URL").unwrap_or_else(|| "http://127.0.0.1:8000".to_string()),
            database_url: env("DATABASE_URL"),
            redis_url: env("REDIS_URL"),
            mangadex_base_url: env("MANGADEX_BASE_URL")
                .unwrap_or_else(|| "https://api.mangadex.org".to_string()),
            mangadex_user_agent: env("APP_USER_AGENT")
                .unwrap_or_else(|| "BacaManhua/0.1.0 (contact: TODO-isi-kontak-maintainer)".to_string()),
            mangadex_global_rps: env_parse("MANGADEX_GLOBAL_RPS", 4.0),
            mangadex_athome_rpm: env_parse("MANGADEX_ATHOME_RPM", 35.0),
            default_languages: languages
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
            rate_limit_api_per_minute: env_parse("RATE_LIMIT_API_PER_MINUTE", 60),
            mt_enabled: env_parse("MT_ENABLED", false),
            mt_provider: env("MT_PROVIDER").unwrap_or_else(|| "deepl".to_string()),
            mt_provider_fallback: env("MT_PROVIDER_FALLBACK")
                .unwrap_or_else(|| "google".to_string()),
            mt_deepl_api_key: env("MT_DEEPL_API_KEY"),
            mt_deepl_api_url: env("MT_DEEPL_API_URL")
                .unwrap_or_else(|| "https://api-free.deepl.com/v2/translate".to_string()),
            mt_google_api_key: env("MT_GOOGLE_API_KEY"),
            mt_page_provider: env("MT_PAGE_PROVIDER")
                .unwrap_or_else(|| "translate_gemma".to_string()),
            mt_page_fallback: env("MT_PAGE_FALLBACK")
                .unwrap_or_else(|| "gemini".to_string()),
            mt_ollama_base_url: env("MT_OLLAMA_BASE_URL")
                .unwrap_or_else(|| "http://127.0.0.1:11434".to_string()),
            mt_ollama_model: env("MT_OLLAMA_MODEL")
                .unwrap_or_else(|| "translate-gemma:4b".to_string()),
            mt_ocr_api_url: env("MT_OCR_API_URL"),
            mt_ocr_api_key: env("MT_OCR_API_KEY"),
            mt_gemini_api_key: env("MT_GEMINI_API_KEY"),
            mt_gemini_model: env("MT_GEMINI_MODEL")
                .unwrap_or_else(|| "gemini-2.5-flash".to_string()),
            mt_daily_char_budget: env_parse("MT_DAILY_CHAR_BUDGET", 2_000_000u64),
            mt_translate_pages_per_day_anon: env_parse(
                "MT_TRANSLATE_PAGES_PER_DAY_ANON",
                10u32,
            ),
            mt_translate_pages_per_day_user: env_parse(
                "MT_TRANSLATE_PAGES_PER_DAY_USER",
                30u32,
            ),
            mt_translation_cache_ttl_days: env_parse("MT_TRANSLATION_CACHE_TTL_DAYS", 30u64),
            mt_translated_image_ttl_days: env_parse("MT_TRANSLATED_IMAGE_TTL_DAYS", 7u64),
        }
    }

    /// Validasi saat startup. Production lebih ketat: jangan jalan dengan
    /// placeholder — itu akan diblokir MangaDex (UA kosong/placeholder) atau
    /// membuka celah (tanpa DATABASE_URL).
    pub fn validate(&self) -> Result<(), String> {
        if self.mangadex_global_rps > 5.0 {
            return Err(format!(
                "MANGADEX_GLOBAL_RPS={} melebihi batas MangaDex ~5 req/detik",
                self.mangadex_global_rps
            ));
        }
        if self.mangadex_athome_rpm > 40.0 {
            return Err(format!(
                "MANGADEX_ATHOME_RPM={} melebihi batas MangaDex 40/menit",
                self.mangadex_athome_rpm
            ));
        }
        if self.app_env == "production" {
            if self.mangadex_user_agent.contains("CHANGE_ME")
                || self.mangadex_user_agent.contains("TODO-isi-kontak")
            {
                return Err(
                    "APP_USER_AGENT masih placeholder — isi kontak maintainer asli di production"
                        .to_string(),
                );
            }
            if self.database_url.is_none() {
                return Err("DATABASE_URL wajib di production".to_string());
            }
        }
        // Translate: fail fast bila diaktifkan tanpa key provider utama.
        // Cadangan yang key-nya kosong hanya dicatat (log di TranslationService),
        // bukan error startup — fitur tetap jalan dengan provider utama saja.
        if self.mt_enabled {
            match self.mt_provider.as_str() {
                "deepl" if self.mt_deepl_api_key.is_none() => {
                    return Err(
                        "MT_ENABLED=true dengan MT_PROVIDER=deepl tapi MT_DEEPL_API_KEY kosong — isi key di Vault/env atau set MT_ENABLED=false"
                            .to_string(),
                    );
                }
                "google" if self.mt_google_api_key.is_none() => {
                    return Err(
                        "MT_ENABLED=true dengan MT_PROVIDER=google tapi MT_GOOGLE_API_KEY kosong — isi key di Vault/env atau set MT_ENABLED=false"
                            .to_string(),
                    );
                }
                _ => {}
            }
            if self.mt_page_provider == "gemini" && self.mt_gemini_api_key.is_none()
                && self.mt_page_fallback == "gemini"
            {
                return Err(
                    "MT_PAGE_PROVIDER dan MT_PAGE_FALLBACK keduanya gemini tapi MT_GEMINI_API_KEY kosong"
                        .to_string(),
                );
            }
        }
        Ok(())
    }
}
