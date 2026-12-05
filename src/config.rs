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
        Ok(())
    }
}
