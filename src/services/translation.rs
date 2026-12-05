//! Layanan translate metadata — DeepL (utama) + Google (cadangan).
//!
//! Keputusan provider (user, 2026-12-05 — "paling bagus, bukan paling
//! murah", berdasarkan riset Putri):
//! - Utama: **DeepL API** — kualitas EN→ID tertinggi dalam studi yang
//!   dikutip Putri (DeepL 73,1% vs Google 63,4% — sampel kecil, teks
//!   naratif, BUKAN dialog komik; jangan jadikan patokan mutlak).
//! - Cadangan: **Google Cloud Translation** — dipakai HANYA bila DeepL
//!   gagal, bukan load balancing, supaya teks yang sama selalu memberi
//!   hasil yang sama selama cache berlaku.
//!
//! JUJUR SOAL BIAYA — jangan disembunyikan dari user:
//! - DeepL adalah yang TERM AHAL: ~$25–27,50 per 1 juta karakter
//!   (paket baru 2026; cek ulang halaman resmi DeepL sebelum belanja).
//!   Paket gratis DeepL TIDAK cocok untuk produksi: paket lama
//!   (500 ribu karakter/bulan) sudah tidak dijual, paket baru
//!   (Developer) hanya 1 juta karakter SEKALI saja, tidak reset, dan
//!   teks layanan gratis boleh dipakai untuk training + disimpan
//!   permanen. Jangan aktifkan DeepL tanpa API key berbayar.
//! - Google v2 dipakai sebagai cadangan lewat endpoint API-key
//!   (`language/translate/v2`). PENYIMPANGAN dari desain awal yang
//!   menulis "Google v3": v3 butuh OAuth2 service account (bukan API
//!   key) — belum di-wire di skeleton ini. TODO: ganti ke v3 +
//!   service account bila kredensialnya tersedia (lihat
//!   `google_translate` di bawah).
//!
//! Prinsip (dari desain Aldi):
//! - Server-side saja. Browser tidak pernah memanggil provider MT.
//! - Chapter `id` asli tidak pernah diterjemahkan (cek di controller).
//! - Cache dulu: MemoryCache 30 hari, kunci `mt:{provider}:{src}:{tgt}:{sha256}`.
//!   Lapisan Postgres (`translation_cache`, migrasi 000009) BELUM
//!   terhubung — belum ada sqlx di skeleton ini (lihat Cargo.toml TODO
//!   Dona/DB). Sampai sqlx ditambahkan, cache hanya in-memory per
//!   instance + penghitung harian in-memory. JANGAN klaim persistensi
//!   Postgres sudah jalan sebelum sqlx di-wire.
//! - Bila MT mati total: kembalikan teks asli + `translation_failed: true`,
//!   JANGAN 500. Pengecualian: endpoint eksplisit
//!   `POST /api/translate/metadata` mengubahnya menjadi 502 di controller.
//! - Anggaran harian + kuota halaman dihitung in-memory (tanggal WIB)
//!   sampai tabel `translation_usage_daily` terhubung (TODO sqlx).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{FixedOffset, Utc};
use reqwest::{header, Client, StatusCode};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use crate::cache::{KeyedMutex, MemoryCache};
use crate::config::Config;
use crate::errors::ApiError;
use crate::rate_limiter::Limiters;

/// Catatan atribusi yang wajib menyertai SETIAP hasil MT.
pub const MT_NOTE: &str =
    "Diterjemahkan otomatis (mesin). Bukan terjemahan resmi grup scanlation.";

/// Zona waktu reset harian: WIB (UTC+7). Konsisten dengan job cleanup
/// 03:00 WIB yang sudah ada.
fn wib_offset() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).expect("offset WIB valid")
}

/// Tanggal hari ini dalam WIB, format `YYYY-MM-DD`.
fn today_wib() -> String {
    Utc::now()
        .with_timezone(&wib_offset())
        .format("%Y-%m-%d")
        .to_string()
}

/// Detik sampai tengah malam WIB berikutnya (untuk `retry_after_seconds`).
fn seconds_until_midnight_wib() -> u64 {
    let now = Utc::now().with_timezone(&wib_offset());
    let midnight = now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .expect("tengah malam valid")
        .and_local_timezone(wib_offset())
        .single()
        .expect("tengah malam WIB tunggal");
    let next = midnight + chrono::Duration::days(1);
    (next - now).num_seconds().max(1) as u64
}

fn jitter_ms(max_ms: u64) -> u64 {
    // Jitter murah tanpa crate rand: nanos epoch % max.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    if max_ms == 0 {
        0
    } else {
        nanos % max_ms
    }
}

/// SHA-256 hex dari string.
pub fn sha256_hex(data: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// SHA-256 hex dari byte (dipakai untuk hash gambar halaman asli).
pub fn sha256_bytes_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

/// Normalisasi teks sebelum hash/cache: trim + gabungkan whitespace
/// berurutan menjadi satu spasi. Jangan sertakan HTML.
pub fn normalize_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Kunci cache metadata: `mt:{provider}:{src}:{tgt}:{sha256}`.
pub fn metadata_cache_key(provider: &str, source_lang: &str, target_lang: &str, text: &str) -> String {
    let hash = sha256_hex(&format!(
        "{provider}|{source_lang}|{target_lang}|{}",
        normalize_text(text)
    ));
    format!("mt:{provider}:{source_lang}:{target_lang}:{hash}")
}

/// Kunci cache halaman overlay (desain §3.4).
/// `content_hash` = hash konten chapter dari at-home MangaDex
/// (`AtHomeChapter.hash`) — BUKAN SHA-256 byte halaman. Hash chapter
/// tersedia tanpa mengambil byte halaman, sehingga cache bisa dicek
/// SEBELUM byte diambil (desain §3.2; perbaikan penyimpangan #3).
/// Hash chapter berubah bila isi chapter berubah, jadi kunci tetap
/// invalida bila konten berubah. Format kunci berubah dari versi
/// image-hash; entri lama yatim dan hilang bersama TTL — MT belum
/// pernah jalan di production, jadi tidak ada entri live.
pub fn page_cache_key(
    provider: &str,
    chapter_id: &str,
    page_index: usize,
    quality: &str,
    source_lang: &str,
    target_lang: &str,
    mode: &str,
    content_hash: &str,
) -> String {
    format!(
        "page-mt:{provider}:{chapter_id}:{page_index}:{quality}:{source_lang}:{target_lang}:{mode}:{content_hash}"
    )
}

/// Kunci status ringan untuk `GET /api/translate/page/status` — diset
/// bersamaan dengan kunci penuh di atas, supaya status bisa dicek tanpa
/// tahu `image_hash` (yang butuh byte halaman asli).
pub fn page_status_key(
    provider: &str,
    chapter_id: &str,
    page_index: usize,
    quality: &str,
    source_lang: &str,
    target_lang: &str,
    mode: &str,
) -> String {
    format!(
        "page-mt-status:{provider}:{chapter_id}:{page_index}:{quality}:{source_lang}:{target_lang}:{mode}"
    )
}

/// Provider MT metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtProvider {
    Deepl,
    Google,
}

impl MtProvider {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Deepl => "deepl",
            Self::Google => "google",
        }
    }

    pub fn from_config_name(name: &str) -> Self {
        if name.eq_ignore_ascii_case("google") {
            Self::Google
        } else {
            Self::Deepl
        }
    }
}

/// Hasil satu teks yang diterjemahkan (atau gagal diterjemahkan).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatedText {
    pub text: String,
    pub source_language: String,
    pub target_language: String,
    pub machine_translated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// true bila MT gagal total dan `text` adalah teks asli.
    #[serde(default)]
    pub translation_failed: bool,
}

impl TranslatedText {
    fn passthrough(text: &str, source_lang: &str, target_lang: &str) -> Self {
        Self {
            text: text.to_string(),
            source_language: source_lang.to_string(),
            target_language: target_lang.to_string(),
            machine_translated: false,
            provider: None,
            translation_failed: false,
        }
    }

    fn failed(text: &str, source_lang: &str, target_lang: &str) -> Self {
        Self {
            text: text.to_string(),
            source_language: source_lang.to_string(),
            target_language: target_lang.to_string(),
            machine_translated: false,
            provider: None,
            translation_failed: true,
        }
    }
}

/// Layanan translate metadata (DeepL utama + Google cadangan).
///
/// Cache + penghitung harian masih in-memory (lihat header file).
/// Jangan membuat instance ini dua kali — satu per aplikasi (AppState).
pub struct TranslationService {
    http: Client,
    config: Config,
    cache: Arc<MemoryCache>,
    inflight: Arc<KeyedMutex>,
    limiters: Arc<Limiters>,
    /// Karakter MT per tanggal WIB — pengganti sementara tabel
    /// `translation_usage_daily` (TODO: pindah ke Postgres saat sqlx ada).
    daily_chars: Arc<Mutex<HashMap<String, u64>>>,
    /// Halaman translate per (tanggal WIB, subject_key) — pengganti
    /// sementara kolom `pages_translated` di `translation_usage_daily`.
    daily_pages: Arc<Mutex<HashMap<(String, String), u32>>>,
    /// Karakter metadata per (tanggal WIB, subject_key) — batas
    /// per-peminta supaya satu IP tidak bisa menghabiskan seluruh
    /// anggaran harian DeepL (lihat `check_metadata_quota`).
    daily_metadata_chars: Arc<Mutex<HashMap<(String, String), u64>>>,
}

impl TranslationService {
    pub fn new(
        config: Config,
        cache: Arc<MemoryCache>,
        inflight: Arc<KeyedMutex>,
        limiters: Arc<Limiters>,
    ) -> Self {
        if config.mt_enabled {
            if config.mt_provider_fallback == "deepl" && config.mt_deepl_api_key.is_none()
                || config.mt_provider_fallback == "google"
                    && config.mt_google_api_key.is_none()
            {
                tracing::warn!(
                    "provider cadangan MT ({}) tidak punya API key — fallback nonaktif sampai key diisi",
                    config.mt_provider_fallback
                );
            }
            if config.mt_provider == "deepl" {
                tracing::info!(
                    "translate aktif: metadata utama DeepL (termahal, kualitas terbaik), cadangan Google; anggaran harian {} karakter",
                    config.mt_daily_char_budget
                );
            }
            // Peringatan keamanan (lihat docs/SECURITY.md §12): free tier
            // DeepL/Gemini boleh dipakai vendor untuk training. Di
            // production, validasi config sudah menolak DeepL Free dan
            // Gemini tanpa opt-in — peringatan ini untuk dev/staging
            // supaya tidak ada yang menyalakan keduanya diam-diam.
            if config.mt_deepl_api_url.contains("api-free.deepl.com") {
                tracing::warn!(
                    "MT_DEEPL_API_URL masih Free API (api-free.deepl.com) — teks boleh dipakai DeepL untuk training; DILARANG di production"
                );
            }
            if (config.mt_page_provider == "gemini" || config.mt_page_fallback == "gemini")
                && !config.mt_gemini_free_tier_ok
            {
                tracing::warn!(
                    "jalur halaman memakai Gemini free tier tanpa MT_GEMINI_FREE_TIER_OK=true — halaman komik boleh dipakai Google untuk training"
                );
            }
            if config.mt_ip_hash_pepper.is_none() {
                tracing::warn!(
                    "MT_IP_HASH_PEPPER kosong — hash IP kuota tanpa pepper (lemah, mudah di-brute-force); wajib diisi di production"
                );
            }
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest client MT gagal dibangun");
        Self {
            http,
            config,
            cache,
            inflight,
            limiters,
            daily_chars: Arc::new(Mutex::new(HashMap::new())),
            daily_pages: Arc::new(Mutex::new(HashMap::new())),
            daily_metadata_chars: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn enabled(&self) -> bool {
        self.config.mt_enabled
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// TTL cache translate (metadata + overlay halaman).
    fn cache_ttl(&self) -> Duration {
        Duration::from_secs(self.config.mt_translation_cache_ttl_days.max(1) * 24 * 60 * 60)
    }

    // -- Anggaran harian (karakter) ---------------------------------------

    async fn chars_used_today(&self) -> u64 {
        let today = today_wib();
        *self.daily_chars.lock().await.get(&today).unwrap_or(&0)
    }

    async fn record_chars(&self, chars: u64) {
        if chars == 0 {
            return;
        }
        let today = today_wib();
        *self.daily_chars.lock().await.entry(today).or_insert(0) += chars;
    }

    /// Tolak bila anggaran harian akan terlampaui. Anggaran dicek
    /// SEBELUM memanggil provider — bukan setelah.
    async fn check_budget(&self, chars: u64) -> Result<(), ApiError> {
        let used = self.chars_used_today().await;
        if used.saturating_add(chars) > self.config.mt_daily_char_budget {
            tracing::warn!(
                "anggaran MT harian habis: terpakai {used}/{} karakter",
                self.config.mt_daily_char_budget
            );
            return Err(ApiError::TranslationBudgetExceeded(
                seconds_until_midnight_wib(),
            ));
        }
        Ok(())
    }

    // -- Kuota halaman per peminta ----------------------------------------

    /// Kunci subjek kuota dari IP: hash SHA-256 BER-PEPPER, BUKAN IP
    /// mentah dan BUKAN hash tanpa garam. SHA-256 polos dari IP mudah
    /// di-brute-force (ruang IPv4 hanya 2^32) — pepper acak server-side
    /// (`MT_IP_HASH_PEPPER`, wajib di production) membuat hash tidak
    /// bisa dibalik tanpa akses ke server. Bila pepper kosong (dev),
    /// jatuh ke hash tanpa pepper + peringatan startup (lihat `new`).
    /// Jangan pernah log atau kembalikan subject_key ini ke klien.
    pub fn subject_key_for_ip(&self, ip: &str) -> String {
        match &self.config.mt_ip_hash_pepper {
            Some(pepper) => format!("ip:{}", sha256_hex(&format!("{pepper}:ip:{ip}"))),
            None => format!("ip:{}", sha256_hex(&format!("ip:{ip}"))),
        }
    }

    /// Batas karakter metadata per hari PER PEMINTA. Tanpa ini, satu IP
    /// anonim bisa menghabiskan seluruh anggaran harian DeepL lewat
    /// `POST /api/translate/metadata` (biaya + denial untuk semua orang).
    /// Dicek SEBELUM provider dipanggil; dicatat hanya bila ada teks
    /// yang benar-benar diterjemahkan (lihat controller).
    pub async fn check_metadata_quota(
        &self,
        subject_key: &str,
        chars: u64,
    ) -> Result<(), ApiError> {
        let today = today_wib();
        let used = *self
            .daily_metadata_chars
            .lock()
            .await
            .get(&(today, subject_key.to_string()))
            .unwrap_or(&0);
        if used.saturating_add(chars) > self.config.mt_metadata_chars_per_day_per_subject {
            return Err(ApiError::TranslationBudgetExceeded(
                seconds_until_midnight_wib(),
            ));
        }
        Ok(())
    }

    /// Catat karakter metadata yang benar-benar diterjemahkan provider
    /// untuk satu peminta. Cache HIT / passthrough tidak dicatat.
    pub async fn record_metadata_chars(&self, subject_key: &str, chars: u64) {
        if chars == 0 {
            return;
        }
        let today = today_wib();
        *self
            .daily_metadata_chars
            .lock()
            .await
            .entry((today, subject_key.to_string()))
            .or_insert(0) += chars;
    }

    /// Cek kuota halaman hari ini (belum mengurangi — pengurangan hanya
    /// saat provider benar-benar dipanggil, lihat `record_page`).
    pub async fn check_page_quota(
        &self,
        subject_key: &str,
        limit_per_day: u32,
    ) -> Result<(), ApiError> {
        let today = today_wib();
        let used = *self
            .daily_pages
            .lock()
            .await
            .get(&(today, subject_key.to_string()))
            .unwrap_or(&0);
        if used >= limit_per_day {
            return Err(ApiError::TranslationQuotaExceeded(
                seconds_until_midnight_wib(),
            ));
        }
        Ok(())
    }

    /// Catat 1 halaman yang benar-benar diterjemahkan provider.
    /// Cache HIT tidak memanggil ini.
    pub async fn record_page(&self, subject_key: &str) {
        let today = today_wib();
        *self
            .daily_pages
            .lock()
            .await
            .entry((today, subject_key.to_string()))
            .or_insert(0) += 1;
    }

    // -- Cache halaman overlay (dipakai controller translate/page) --------

    pub async fn lookup_page_overlay(&self, key: &str) -> Option<serde_json::Value> {
        self.cache.get_json::<serde_json::Value>(key).await
    }

    pub async fn store_page_overlay(
        &self,
        key: &str,
        status_key: &str,
        value: &serde_json::Value,
    ) {
        let ttl = self.cache_ttl();
        self.cache.set_json(key, value, ttl).await;
        // Status ringan: boolean + TTL yang sama.
        self.cache.set_json(status_key, &true, ttl).await;
    }

    pub async fn page_is_cached(&self, status_key: &str) -> bool {
        self.cache
            .get_json::<bool>(status_key)
            .await
            .unwrap_or(false)
    }

    // -- Translate metadata ------------------------------------------------

    /// Terjemahkan satu teks. Selalu mengembalikan `Ok` kecuali anggaran
    /// habis (429) — kegagalan provider menghasilkan `translation_failed`
    /// dengan teks asli, bukan error, supaya katalog/detail tidak 500.
    pub async fn translate_text(
        &self,
        text: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<TranslatedText, ApiError> {
        let mut out = self
            .translate_texts(std::slice::from_ref(&text.to_string()), source_lang, target_lang)
            .await?;
        Ok(out.pop().unwrap_or_else(|| {
            TranslatedText::passthrough(text, source_lang, target_lang)
        }))
    }

    /// Terjemahkan banyak teks sekaligus (batch maks 50 string /
    /// 5.000 karakter per panggilan provider). Urutan hasil sama dengan
    /// urutan input.
    pub async fn translate_texts(
        &self,
        texts: &[String],
        source_lang: &str,
        target_lang: &str,
    ) -> Result<Vec<TranslatedText>, ApiError> {
        let source_lang = source_lang.to_lowercase();
        let target_lang = target_lang.to_lowercase();
        let mut results: Vec<Option<TranslatedText>> = Vec::with_capacity(texts.len());

        // 1. Passthrough: teks kosong atau bahasa sudah sama.
        // 2. Cache HIT langsung.
        // 3. Sisanya dikumpulkan untuk panggilan provider.
        let mut pending: Vec<(usize, String, String)> = Vec::new(); // (idx, teks, normalisasi)
        for (idx, text) in texts.iter().enumerate() {
            let normalized = normalize_text(text);
            if normalized.is_empty() || source_lang == target_lang {
                results.push(Some(TranslatedText::passthrough(
                    text,
                    &source_lang,
                    &target_lang,
                )));
                continue;
            }
            results.push(None);
            pending.push((idx, text.clone(), normalized));
        }
        if pending.is_empty() {
            return Ok(results.into_iter().map(|r| r.unwrap()).collect());
        }
        if !self.config.mt_enabled {
            // Fitur mati: kembalikan teks asli dengan flag gagal, jangan 500.
            for (idx, text, _) in &pending {
                results[*idx] = Some(TranslatedText::failed(
                    text,
                    &source_lang,
                    &target_lang,
                ));
            }
            return Ok(results.into_iter().map(|r| r.unwrap()).collect());
        }

        let primary = MtProvider::from_config_name(&self.config.mt_provider);
        let fallback = MtProvider::from_config_name(&self.config.mt_provider_fallback);

        // Cache lookup per teks (sebelum batching).
        let mut misses: Vec<(usize, String, String)> = Vec::new();
        for (idx, text, normalized) in pending {
            let key = metadata_cache_key(primary.name(), &source_lang, &target_lang, &normalized);
            if let Some(hit) = self.cache.get_json::<TranslatedText>(&key).await {
                results[idx] = Some(hit);
            } else {
                misses.push((idx, text, normalized));
            }
        }
        if misses.is_empty() {
            return Ok(results.into_iter().map(|r| r.unwrap()).collect());
        }

        // Batching: maks 50 string dan 5.000 karakter per chunk.
        let mut chunks: Vec<Vec<(usize, String, String)>> = vec![Vec::new()];
        let mut chunk_chars = 0usize;
        for item in misses {
            let len = item.2.chars().count();
            if (!chunks.last().expect("chunk ada").is_empty()
                && (chunks.last().expect("chunk ada").len() >= 50
                    || chunk_chars + len > 5000))
            {
                chunks.push(Vec::new());
                chunk_chars = 0;
            }
            chunk_chars += len;
            chunks.last_mut().expect("chunk ada").push(item);
        }

        for chunk in chunks {
            let chunk_chars: usize = chunk.iter().map(|(_, _, n)| n.chars().count()).sum();
            // Anggaran dicek sebelum provider dipanggil.
            self.check_budget(chunk_chars as u64).await?;
            // Single-flight per chunk: hash gabungan teks chunk.
            let chunk_key = {
                let joined = chunk
                    .iter()
                    .map(|(_, _, n)| n.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("mt-batch:{}", sha256_hex(&joined))
            };
            let lock = self.inflight.get(&chunk_key).await;
            let _guard = lock.lock().await;
            // Cek ulang cache di dalam lock (request lain mungkin sudah mengisi).
            let mut still_missing: Vec<(usize, String, String)> = Vec::new();
            for (idx, text, normalized) in chunk {
                let key =
                    metadata_cache_key(primary.name(), &source_lang, &target_lang, &normalized);
                if let Some(hit) = self.cache.get_json::<TranslatedText>(&key).await {
                    results[idx] = Some(hit);
                } else {
                    still_missing.push((idx, text, normalized));
                }
            }
            if still_missing.is_empty() {
                continue;
            }

            // Panggil provider: utama (maks 2x) lalu cadangan (1x).
            let texts_only: Vec<String> =
                still_missing.iter().map(|(_, _, n)| n.clone()).collect();
            let translated = self
                .call_with_fallback(&texts_only, &source_lang, &target_lang, primary, fallback)
                .await;
            match translated {
                Ok((provider, outputs)) if outputs.len() == still_missing.len() => {
                    // Bucket karakter MT: catat pemakaian SETELAH berhasil.
                    self.limiters
                        .mt
                        .acquire_n(chunk_chars as f64)
                        .await;
                    self.record_chars(chunk_chars as u64).await;
                    for ((idx, text, normalized), out) in
                        still_missing.into_iter().zip(outputs.into_iter())
                    {
                        let entry = TranslatedText {
                            text: out,
                            source_language: source_lang.clone(),
                            target_language: target_lang.clone(),
                            machine_translated: true,
                            provider: Some(provider.name().to_string()),
                            translation_failed: false,
                        };
                        let key = metadata_cache_key(
                            provider.name(),
                            &source_lang,
                            &target_lang,
                            &normalized,
                        );
                        self.cache.set_json(&key, &entry, self.cache_ttl()).await;
                        results[idx] = Some(entry);
                        let _ = text;
                    }
                }
                Ok((provider, _)) => {
                    // Provider mengembalikan jumlah teks yang tidak cocok
                    // dengan yang diminta — jangan isi setengah-setengah,
                    // tandai seluruh chunk sebagai gagal.
                    tracing::warn!(
                        "provider MT {} mengembalikan jumlah teks yang tidak cocok dengan permintaan",
                        provider.name()
                    );
                    for (idx, text, _) in still_missing {
                        results[idx] = Some(TranslatedText::failed(
                            &text, &source_lang, &target_lang,
                        ));
                    }
                }
                Err(_) => {
                    // MT mati total: teks asli + flag gagal (bukan 500).
                    tracing::warn!(
                        "semua provider MT gagal untuk batch {} teks ({} -> {})",
                        texts_only.len(),
                        source_lang,
                        target_lang
                    );
                    for (idx, text, _) in still_missing {
                        results[idx] = Some(TranslatedText::failed(
                            &text, &source_lang, &target_lang,
                        ));
                    }
                }
            }
        }

        Ok(results.into_iter().map(|r| r.unwrap()).collect())
    }

    /// Panggil provider utama (maks 2 percobaan) lalu cadangan (1x).
    /// Mengembalikan (provider-yang-berhasil, hasil) atau error terakhir.
    async fn call_with_fallback(
        &self,
        texts: &[String],
        source_lang: &str,
        target_lang: &str,
        primary: MtProvider,
        fallback: MtProvider,
    ) -> Result<(MtProvider, Vec<String>), ApiError> {
        // Circuit breaker MT: bila terbuka, langsung ke cadangan.
        let breaker_open = self.limiters.mt_breaker.is_open().await;
        if !breaker_open {
            let mut last_err: Option<ApiError> = None;
            for attempt in 1..=2u32 {
                match tokio::time::timeout(
                    Duration::from_secs(5),
                    self.call_provider(primary, texts, source_lang, target_lang),
                )
                .await
                {
                    Ok(Ok(out)) => {
                        self.limiters.mt_breaker.record_success().await;
                        return Ok((primary, out));
                    }
                    Ok(Err(err)) => {
                        if matches!(err, ApiError::UpstreamRateLimited(_)) {
                            self.limiters.mt_breaker.record_rate_limited().await;
                        }
                        tracing::warn!(
                            "provider MT {} gagal (percobaan {attempt}/2): {err}",
                            primary.name()
                        );
                        last_err = Some(err);
                    }
                    Err(_) => {
                        tracing::warn!(
                            "provider MT {} timeout 5 dtk (percobaan {attempt}/2)",
                            primary.name()
                        );
                        last_err = Some(ApiError::UpstreamUnavailable);
                    }
                }
                if attempt == 1 {
                    tokio::time::sleep(Duration::from_millis(500 + jitter_ms(500))).await;
                }
            }
            // Cadangan hanya dicoba bila providernya berbeda.
            if fallback != primary {
                match tokio::time::timeout(
                    Duration::from_secs(5),
                    self.call_provider(fallback, texts, source_lang, target_lang),
                )
                .await
                {
                    Ok(Ok(out)) => {
                        tracing::info!(
                            "provider MT cadangan {} dipakai setelah {} gagal",
                            fallback.name(),
                            primary.name()
                        );
                        return Ok((fallback, out));
                    }
                    Ok(Err(err)) => {
                        tracing::warn!("provider MT cadangan {} gagal: {err}", fallback.name());
                        last_err = Some(err);
                    }
                    Err(_) => {
                        tracing::warn!("provider MT cadangan {} timeout 5 dtk", fallback.name());
                        last_err = Some(ApiError::UpstreamUnavailable);
                    }
                }
            }
            Err(last_err.unwrap_or(ApiError::UpstreamUnavailable))
        } else {
            // Breaker terbuka: cadangan saja (sekali). Bila cadangan sama
            // dengan utama, tidak ada jalan lain — gagal dengan jujur.
            if fallback == primary {
                tracing::warn!("circuit breaker MT terbuka dan tidak ada cadangan berbeda");
                return Err(ApiError::UpstreamUnavailable);
            }
            match tokio::time::timeout(
                Duration::from_secs(5),
                self.call_provider(fallback, texts, source_lang, target_lang),
            )
            .await
            {
                Ok(Ok(out)) => Ok((fallback, out)),
                Ok(Err(err)) => Err(err),
                Err(_) => Err(ApiError::UpstreamUnavailable),
            }
        }
    }

    async fn call_provider(
        &self,
        provider: MtProvider,
        texts: &[String],
        source_lang: &str,
        target_lang: &str,
    ) -> Result<Vec<String>, ApiError> {
        match provider {
            MtProvider::Deepl => {
                self.deepl_translate(texts, source_lang, target_lang).await
            }
            MtProvider::Google => {
                self.google_translate(texts, source_lang, target_lang).await
            }
        }
    }

    // -- DeepL ---------------------------------------------------------------

    /// POST form ke DeepL API. `auth_key` dikirim sebagai field form
    /// (cara yang didokumentasikan DeepL) — JANGAN pernah log body ini.
    async fn deepl_translate(
        &self,
        texts: &[String],
        source_lang: &str,
        target_lang: &str,
    ) -> Result<Vec<String>, ApiError> {
        let key = self
            .config
            .mt_deepl_api_key
            .clone()
            .ok_or_else(|| ApiError::internal_msg("MT_DEEPL_API_KEY belum dikonfigurasi"))?;
        let url = self.config.mt_deepl_api_url.clone();
        let mut pairs: Vec<(String, String)> = vec![("auth_key".to_string(), key)];
        for text in texts {
            pairs.push(("text".to_string(), text.clone()));
        }
        pairs.push((
            "source_lang".to_string(),
            deepl_lang_code(source_lang),
        ));
        pairs.push(("target_lang".to_string(), deepl_lang_code(target_lang)));
        let body = form_urlencode(&pairs);

        let resp = self
            .http
            .post(&url)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|err| {
                tracing::warn!("DeepL tidak terjangkau: {err}");
                ApiError::UpstreamUnavailable
            })?;
        match resp.status() {
            StatusCode::OK => {
                let parsed: DeeplResponse = resp.json().await.map_err(|err| {
                    tracing::warn!("respons DeepL tidak valid: {err}");
                    ApiError::UpstreamUnavailable
                })?;
                Ok(parsed.translations.into_iter().map(|t| t.text).collect())
            }
            StatusCode::TOO_MANY_REQUESTS => {
                let retry_after = parse_retry_after_header(&resp);
                Err(ApiError::UpstreamRateLimited(retry_after))
            }
            status if status.is_server_error() => Err(ApiError::UpstreamUnavailable),
            status => {
                // 4xx (mis. 403 auth) — jangan log body (bisa berisi key).
                tracing::warn!("DeepL mengembalikan status {status}");
                Err(ApiError::UpstreamUnavailable)
            }
        }
    }

    // -- Google (cadangan, endpoint v2 API key) ------------------------------
    //
    // PENYIMPANGAN dari desain awal (yang menulis "Google v3"): v3 butuh
    // OAuth2 service account, bukan API key — belum ada alur kredensialnya
    // di skeleton ini. v2 dengan API key dipakai sebagai cadangan sampai
    // service account di-wire (TODO). Perilaku dari sisi pemanggil sama:
    // teks masuk, teks terjemahan keluar.
    //
    // KEAMANAN (temuan review Awi, 2026-12-05): API key Google DULU
    // dikirim sebagai query string `?key=...`. Display error reqwest
    // menyertakan URL lengkap, sehingga key bisa bocor ke LOG saat
    // request gagal. Sekarang key dikirim lewat header `x-goog-api-key`
    // (pola yang sama dengan Gemini di page_translator.rs) — JANGAN
    // kembalikan ke query string.

    async fn google_translate(
        &self,
        texts: &[String],
        source_lang: &str,
        target_lang: &str,
    ) -> Result<Vec<String>, ApiError> {
        let key = self
            .config
            .mt_google_api_key
            .clone()
            .ok_or_else(|| ApiError::internal_msg("MT_GOOGLE_API_KEY belum dikonfigurasi"))?;
        let url = "https://translation.googleapis.com/language/translate/v2";
        let body = serde_json::json!({
            "q": texts,
            "source": source_lang,
            "target": target_lang,
            "format": "text",
        });
        let resp = self
            .http
            .post(url)
            .header("x-goog-api-key", key)
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                tracing::warn!("Google Translation tidak terjangkau: {err}");
                ApiError::UpstreamUnavailable
            })?;
        match resp.status() {
            StatusCode::OK => {
                let parsed: GoogleV2Response = resp.json().await.map_err(|err| {
                    tracing::warn!("respons Google Translation tidak valid: {err}");
                    ApiError::UpstreamUnavailable
                })?;
                Ok(parsed
                    .data
                    .translations
                    .into_iter()
                    .map(|t| unescape_html_entities(&t.translated_text))
                    .collect())
            }
            StatusCode::TOO_MANY_REQUESTS => {
                let retry_after = parse_retry_after_header(&resp);
                Err(ApiError::UpstreamRateLimited(retry_after))
            }
            status if status.is_server_error() => Err(ApiError::UpstreamUnavailable),
            status => {
                tracing::warn!("Google Translation mengembalikan status {status}");
                Err(ApiError::UpstreamUnavailable)
            }
        }
    }
}

/// Kode bahasa DeepL: huruf besar, `zh` -> `ZH` (DeepL memakai ZH).
fn deepl_lang_code(lang: &str) -> String {
    match lang.to_lowercase().as_str() {
        "zh" | "zh-cn" | "zh-tw" => "ZH".to_string(),
        other => other.to_uppercase(),
    }
}

/// Encode pasangan form `application/x-www-form-urlencoded` secara manual.
/// (reqwest di skeleton ini tidak mengaktifkan fitur `form`, jadi jangan
/// pakai `.form()` — tidak akan terkompilasi.)
fn form_urlencode(pairs: &[(String, String)]) -> String {
    fn encode(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        for byte in value.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(byte as char)
                }
                b' ' => out.push('+'),
                _ => out.push_str(&format!("%{byte:02X}")),
            }
        }
        out
    }
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_retry_after_header(resp: &reqwest::Response) -> u64 {
    resp.headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(5)
        .min(60)
}

/// Google v2 mengembalikan `translatedText` dengan HTML entities
/// (mis. `&#39;`). Buka yang umum saja — jangan pakai parser HTML.
fn unescape_html_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

#[derive(Debug, Deserialize)]
struct DeeplResponse {
    #[serde(default)]
    translations: Vec<DeeplTranslation>,
}

#[derive(Debug, Deserialize)]
struct DeeplTranslation {
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
struct GoogleV2Response {
    data: GoogleV2Data,
}

#[derive(Debug, Deserialize)]
struct GoogleV2Data {
    #[serde(default)]
    translations: Vec<GoogleV2Translation>,
}

#[derive(Debug, Deserialize)]
struct GoogleV2Translation {
    #[serde(rename = "translatedText", default)]
    translated_text: String,
}

// --- Tes unit yang bisa jalan tanpa API key ---------------------------------
// (cargo test --lib translation — tidak butuh network / DB.)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_menggabungkan_whitespace() {
        assert_eq!(normalize_text("  Ayo\n  pergi!  "), "Ayo pergi!");
    }

    #[test]
    fn cache_key_stabil_untuk_teks_sama() {
        let a = metadata_cache_key("deepl", "en", "id", "Hello  world");
        let b = metadata_cache_key("deepl", "en", "id", "Hello world");
        assert_eq!(a, b);
        let c = metadata_cache_key("google", "en", "id", "Hello world");
        assert_ne!(a, c);
    }

    #[test]
    fn deepl_kode_bahasa() {
        assert_eq!(deepl_lang_code("zh"), "ZH");
        assert_eq!(deepl_lang_code("en"), "EN");
        assert_eq!(deepl_lang_code("id"), "ID");
    }

    #[test]
    fn form_urlencode_mengode_spasi_dan_simbol() {
        let body = form_urlencode(&[("text".to_string(), "Ayo pergi!".to_string())]);
        assert_eq!(body, "text=Ayo+pergi%21");
    }

    #[test]
    fn unescape_html_entities_google_v2() {
        assert_eq!(
            unescape_html_entities("It&#39;s &amp; ok"),
            "It's & ok"
        );
    }
}
