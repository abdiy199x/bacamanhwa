//! MangaDex client — SATU-SATUNYA tempat yang memanggil MangaDex.
//!
//! Aturan keras (lihat README + docs/API_CONTRACT.md):
//! - Server-only: tidak ada CORS di MangaDex, browser tidak boleh memanggil.
//! - Tanpa API key (bacaan publik). Jangan simpan kredensial MangaDex user.
//! - User-Agent deskriptif wajib (kosong -> HTTP 400).
//! - Global ~5 req/dtk -> bucket 4/dtk; at-home 40/mnt -> bucket 35/mnt.
//! - 429: hormati `Retry-After`, backoff eksponensial + jitter, maks 3x
//!   percobaan; circuit breaker setelah 3x 429 berturut-turut (60 dtk).
//! - At-home gagal: panggil `/at-home/server/{id}` SEKALI lagi untuk
//!   server lain; jangan retry tanpa batas.
//! - Jangan simpan byte gambar; jangan cache baseUrl > 10 menit.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{header, Client, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::errors::ApiError;
use crate::rate_limiter::Limiters;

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

/// Amplop respons list MangaDex: `{ result, response, data, limit, offset, total }`.
#[derive(Debug, Clone, Deserialize)]
pub struct ListResponse<T> {
    pub data: Vec<T>,
    #[serde(default)]
    pub total: u64,
}

/// Amplop respons satu objek: `{ result, response, data }`.
#[derive(Debug, Clone, Deserialize)]
pub struct SingleResponse<T> {
    pub data: T,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Relationship {
    #[serde(rename = "type")]
    pub rel_type: String,
    pub id: String,
    #[serde(default)]
    pub attributes: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MangaAttributes {
    #[serde(default)]
    pub title: HashMap<String, String>,
    #[serde(default)]
    pub alt_titles: Vec<HashMap<String, String>>,
    #[serde(default)]
    pub description: HashMap<String, String>,
    #[serde(rename = "originalLanguage", default)]
    pub original_language: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub tags: Vec<MangaDexTag>,
    #[serde(default)]
    pub year: Option<u16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MangaDexTag {
    pub id: String,
    #[serde(default)]
    pub attributes: Option<TagAttributes>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TagAttributes {
    #[serde(default)]
    pub name: HashMap<String, String>,
    #[serde(default)]
    pub group: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MangaDexManga {
    pub id: String,
    #[serde(default)]
    pub attributes: Option<MangaAttributes>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChapterAttributes {
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub chapter: Option<String>, // string desimal, bisa null (oneshot)
    #[serde(default)]
    pub title: Option<String>,
    #[serde(rename = "translatedLanguage", default)]
    pub translated_language: String,
    #[serde(rename = "externalUrl", default)]
    pub external_url: Option<String>,
    #[serde(default)]
    pub pages: u32,
    #[serde(rename = "publishAt", default)]
    pub publish_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MangaDexChapter {
    pub id: String,
    #[serde(default)]
    pub attributes: Option<ChapterAttributes>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
}

/// Respons `GET /at-home/server/{chapterId}`.
/// `baseUrl` sementara (~15 mnt) & geo-optimized — JANGAN di-cache >10 mnt,
/// JANGAN di-hardcode. URL halaman:
/// `{baseUrl}/{quality}/{hash}/{filename}` (quality = "data" | "data-saver").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtHomeServer {
    #[serde(rename = "baseUrl")]
    pub base_url: String,
    pub chapter: AtHomeChapter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtHomeChapter {
    pub hash: String,
    #[serde(default)]
    pub data: Vec<String>,
    #[serde(rename = "dataSaver", default)]
    pub data_saver: Vec<String>,
}

impl AtHomeChapter {
    pub fn filenames(&self, saver: bool) -> &[String] {
        if saver {
            &self.data_saver
        } else {
            &self.data
        }
    }
}

/// Parameter list katalog (dipetakan dari query `/api/titles`).
#[derive(Debug, Clone, Default)]
pub struct ListMangaParams {
    pub title_query: Option<String>,
    /// Filter `originalLanguage[]`: ["ko"], ["zh"], ["ja"], atau ketiganya.
    pub original_languages: Vec<String>,
    /// UUID tag yang harus ada (includedTags[]). Kosong = tanpa filter.
    pub included_tag_ids: Vec<String>,
    pub status: Option<String>, // ongoing | completed | hiatus | cancelled
    /// latest | rating | followed — dipetakan ke order MangaDex.
    pub sort: String,
    pub limit: u32,  // maks 100 (MangaDex); default 16 (kontrak frontend)
    pub offset: u32, // offset + limit <= 10000 (MangaDex)
}

#[derive(Debug, Clone)]
pub struct MangaDexClient {
    http: Client,
    base_url: String,
    limiters: Arc<Limiters>,
}

impl MangaDexClient {
    pub fn new(base_url: String, user_agent: String, limiters: Arc<Limiters>) -> Self {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::USER_AGENT,
            header::HeaderValue::from_str(&user_agent)
                .unwrap_or_else(|_| header::HeaderValue::from_static("BacaManhua/0.1.0")),
        );
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );
        let http = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest client gagal dibangun");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            limiters,
        }
    }

    // -- Panggilan ber-rate-limit + retry ---------------------------------
    //
    // `send_json` dipakai semua GET API MangaDex (bukan at-home).
    // `send_athome` memakai bucket at-home TAMBAHAN.
    // Keduanya: cek circuit breaker -> ambil token -> kirim -> 429/5xx
    // di-retry dengan backoff + jitter (maks 3 percobaan).

    async fn send_json<T: DeserializeOwned>(
        &self,
        url: reqwest::Url,
        athome: bool,
    ) -> Result<T, ApiError> {
        if self.limiters.breaker.is_open().await {
            let secs = self.limiters.breaker.retry_after_seconds().await;
            return Err(ApiError::UpstreamRateLimited(secs));
        }
        self.limiters.global.acquire().await;
        if athome {
            self.limiters.athome.acquire().await;
        }

        let mut attempt = 0u32;
        loop {
            attempt += 1;
            let resp = self.http.get(url.clone()).send().await.map_err(|err| {
                tracing::warn!("MangaDex tidak terjangkau ({url}): {err}");
                ApiError::UpstreamUnavailable
            })?;

            match resp.status() {
                StatusCode::OK => {
                    self.limiters.breaker.record_success().await;
                    return resp.json::<T>().await.map_err(|err| {
                        tracing::warn!("respons MangaDex tidak valid ({url}): {err}");
                        ApiError::UpstreamUnavailable
                    });
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    self.limiters.breaker.record_rate_limited().await;
                    let retry_after = parse_retry_after(&resp);
                    if attempt >= 3 {
                        return Err(ApiError::UpstreamRateLimited(retry_after));
                    }
                    let backoff = backoff_delay(attempt, retry_after);
                    tracing::warn!(
                        "MangaDex 429 ({url}), percobaan {attempt}/3, tunggu {backoff:?}"
                    );
                    tokio::time::sleep(backoff).await;
                    // Token ulang sebelum retry — 429 tetap memakan kuota.
                    self.limiters.global.acquire().await;
                    if athome {
                        self.limiters.athome.acquire().await;
                    }
                }
                StatusCode::NOT_FOUND => {
                    return Err(ApiError::NotFound("judul/chapter tidak ditemukan di MangaDex".into()));
                }
                StatusCode::FORBIDDEN => {
                    // 403 persisten = kemungkinan IP diblokir setelah 429
                    // berulang. Jangan retry membabi buta — log keras.
                    tracing::error!("MangaDex 403 ({url}) — kemungkinan IP diblokir, periksa rate limit");
                    return Err(ApiError::UpstreamUnavailable);
                }
                status if status.is_server_error() => {
                    if attempt >= 2 {
                        return Err(ApiError::UpstreamUnavailable);
                    }
                    tokio::time::sleep(backoff_delay(attempt, 1)).await;
                }
                status => {
                    tracing::warn!("MangaDex status tak terduga {status} ({url})");
                    return Err(ApiError::UpstreamUnavailable);
                }
            }
        }
    }

    // -- Endpoint MangaDex -------------------------------------------------

    /// GET /manga — katalog / pencarian.
    pub async fn list_manga(
        &self,
        params: &ListMangaParams,
    ) -> Result<ListResponse<MangaDexManga>, ApiError> {
        let mut url = reqwest::Url::parse(&format!("{}/manga", self.base_url))
            .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        {
            let mut q = url.query_pairs_mut();
            if let Some(title) = &params.title_query {
                q.append_pair("title", title);
            }
            for lang in &params.original_languages {
                q.append_pair("originalLanguage[]", lang);
            }
            for tag in &params.included_tag_ids {
                q.append_pair("includedTags[]", tag);
            }
            if let Some(status) = &params.status {
                q.append_pair("status[]", status);
            }
            match params.sort.as_str() {
                "rating" => {
                    q.append_pair("order[rating]", "desc");
                }
                "followed" => {
                    q.append_pair("order[followedCount]", "desc");
                }
                _ => {
                    // "latest" (default): chapter terbaru yang diunggah dulu.
                    q.append_pair("order[latestUploadedChapter]", "desc");
                }
            }
            q.append_pair("limit", &params.limit.min(100).to_string());
            q.append_pair("offset", &params.offset.to_string());
            q.append_pair("includes[]", "cover_art");
            q.append_pair("includes[]", "author");
            q.append_pair("includes[]", "artist");
            // Konten eksplisit (pornographic) TIDAK diminta — reader umum.
            // TODO: jadikan konfigurasi bila kebijakan konten berubah.
            q.append_pair("contentRating[]", "safe");
            q.append_pair("contentRating[]", "suggestive");
            q.append_pair("contentRating[]", "erotica");
        }
        self.send_json(url, false).await
    }

    /// GET /manga/{id} (+ cover, author, artist).
    pub async fn get_manga(&self, manga_id: &str) -> Result<MangaDexManga, ApiError> {
        let mut url = reqwest::Url::parse(&format!("{}/manga/{manga_id}", self.base_url))
            .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        url.query_pairs_mut()
            .append_pair("includes[]", "cover_art")
            .append_pair("includes[]", "author")
            .append_pair("includes[]", "artist");
        let resp: SingleResponse<MangaDexManga> = self.send_json(url, false).await?;
        Ok(resp.data)
    }

    /// GET /manga/tag — daftar tag (UUID stabil + group). Cache 24 jam
    /// di handler, bukan di sini.
    pub async fn list_tags(&self) -> Result<ListResponse<MangaDexTag>, ApiError> {
        let url = reqwest::Url::parse(&format!("{}/manga/tag", self.base_url))
            .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        self.send_json(url, false).await
    }

    /// GET /manga/{id}/feed — satu halaman feed chapter.
    /// `languages` kosong = SEMUA bahasa (dipakai resolver untuk fallback).
    pub async fn get_manga_feed(
        &self,
        manga_id: &str,
        languages: &[String],
        offset: u32,
    ) -> Result<ListResponse<MangaDexChapter>, ApiError> {
        let mut url =
            reqwest::Url::parse(&format!("{}/manga/{manga_id}/feed", self.base_url))
                .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        {
            let mut q = url.query_pairs_mut();
            for lang in languages {
                q.append_pair("translatedLanguage[]", lang);
            }
            q.append_pair("limit", "100");
            q.append_pair("offset", &offset.to_string());
            q.append_pair("order[chapter]", "asc");
            q.append_pair("order[volume]", "asc");
            q.append_pair("contentRating[]", "safe");
            q.append_pair("contentRating[]", "suggestive");
            q.append_pair("contentRating[]", "erotica");
        }
        self.send_json(url, false).await
    }

    /// GET /chapter/{id} — metadata satu chapter.
    pub async fn get_chapter(&self, chapter_id: &str) -> Result<MangaDexChapter, ApiError> {
        let url = reqwest::Url::parse(&format!("{}/chapter/{chapter_id}", self.base_url))
            .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        let resp: SingleResponse<MangaDexChapter> = self.send_json(url, false).await?;
        Ok(resp.data)
    }

    /// GET /at-home/server/{chapterId} — server + hash + daftar file.
    /// Bucket at-home (35/mnt) dipakai DI SINI, bukan di caller.
    /// Hasilnya di-cache handler MAKS 10 menit (TTL_AT_HOME).
    pub async fn get_at_home_server(
        &self,
        chapter_id: &str,
    ) -> Result<AtHomeServer, ApiError> {
        let url =
            reqwest::Url::parse(&format!("{}/at-home/server/{chapter_id}", self.base_url))
                .map_err(|_| ApiError::internal_msg("MANGADEX_BASE_URL tidak valid"))?;
        // At-home gagal sekali: send_json sudah retry 429/5xx terbatas.
        // JANGAN panggil ulang tanpa batas — node lain tidak dijamin ada.
        self.send_json(url, true).await
    }

    /// GET mentah ke URL gambar (cover / halaman) untuk proxy stream-through.
    /// Dipakai HANYA oleh /api/cover dan /api/page. Response di-stream ke
    /// klien, TIDAK disimpan ke disk dan TIDAK di-cache sebagai byte.
    pub async fn get_image_bytes_stream(
        &self,
        url: &str,
    ) -> Result<reqwest::Response, ApiError> {
        // Catatan: ini memanggil uploads.mangadex.org / *.mangadex.network
        // (CDN gambar), BUKAN api.mangadex.org — jadi tidak memakan bucket
        // API 4/dtk. Tetap dibatasi: hanya dipanggil per halaman/cover yang
        // benar-benar diminta user (progresif), bukan prefetch massal.
        let resp = self.http.get(url).send().await.map_err(|err| {
            tracing::warn!("CDN gambar MangaDex tidak terjangkau ({url}): {err}");
            ApiError::UpstreamUnavailable
        })?;
        if !resp.status().is_success() {
            return Err(ApiError::UpstreamUnavailable);
        }
        Ok(resp)
    }
}

fn parse_retry_after(resp: &reqwest::Response) -> u64 {
    resp.headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(5)
        .min(60)
}

fn backoff_delay(attempt: u32, retry_after_secs: u64) -> Duration {
    // Exponential backoff (2^attempt detik) + jitter <=500ms, tapi hormati
    // Retry-After bila lebih besar.
    let exp = Duration::from_secs(1u64 << attempt.min(4));
    let base = exp.max(Duration::from_secs(retry_after_secs));
    base + Duration::from_millis(jitter_ms(500))
}
