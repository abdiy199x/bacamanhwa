//! Controller translate — `POST /api/translate/metadata`,
//! `POST /api/translate/page`, `GET /api/translate/page/status`.
//!
//! Kontrak: docs/API_CONTRACT.md §10. Aturan yang ditegakkan di sini
//! (bukan di service):
//! - Chapter `id` asli TIDAK PERNAH diterjemahkan → 409
//!   TRANSLATION_NOT_NEEDED.
//! - Chapter external-only (hanya tautan resmi) → 404 NOT_FOUND.
//! - `pageIndex` di luar jumlah halaman → 404 NOT_FOUND.
//! - Bahasa target saat ini hanya `id` → selain itu 400.
//! - Kuota halaman dihitung HANYA saat provider benar-benar dipanggil
//!   (cache HIT tidak mengurangi kuota).
//! - Mode `image` belum didukung adapter tahap ini → 501.
//! - IP klien untuk kuota diambil dari koneksi TCP langsung
//!   (`ConnectInfo`), BUKAN dari header — kecuali server berjalan di
//!   belakang reverse proxy tepercaya (`TRUSTED_PROXY=true`, lihat
//!   config.rs). Header X-Forwarded-For/X-Real-IP bisa dipalsukan siapa
//!   saja bila dipercaya begitu saja, dan pemalsuan itu mengakali kuota
//!   translate (temuan review Awi, 2026-12-05 — dulu header dipercaya
//!   tanpa syarat).
//! - Byte halaman asli hanya di memori selama proses translate, lalu
//!   dibuang — tidak pernah disimpan.

use std::collections::HashMap;
use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};

use crate::controllers::pages::{get_at_home_cached, page_cdn_url};
use crate::errors::{ApiError, ApiResult};
use crate::services::chapter_resolver::ChapterVariant;
use crate::services::page_translator::TranslatedPage;
use crate::services::translation::{
    normalize_text, page_cache_key, page_status_key, sha256_bytes_hex, MT_NOTE,
};
use crate::state::AppState;

/// Batas ukuran halaman yang dibaca ke memori untuk translate.
/// Halaman manga normal jauh di bawah ini; di atas itu ditolak supaya
/// satu halaman raksasa tidak menghabiskan memori worker.
const MAX_PAGE_BYTES: usize = 15 * 1024 * 1024;

fn is_uuid_like(value: &str) -> bool {
    value.len() == 36
        && value
            .chars()
            .enumerate()
            .all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
}

/// IP klien untuk kuota.
///
/// Aturan (temuan review Awi, 2026-12-05): header X-Forwarded-For /
/// X-Real-IP HANYA dipercaya bila `TRUSTED_PROXY=true`, yaitu bila
/// server berjalan di belakang reverse proxy tepercaya yang menghapus
/// dan menulis ulang header itu. Bila false (default — server langsung
/// menghadap internet), IP diambil dari alamat koneksi TCP
/// (`ConnectInfo`) dan header diabaikan sepenuhnya, supaya penyerang
/// tidak bisa memalsukan IP untuk mengakali kuota translate dan
/// menghabiskan anggaran DeepL.
fn client_ip(
    headers: &HeaderMap,
    trusted_proxy: bool,
    peer_addr: Option<SocketAddr>,
) -> String {
    if trusted_proxy {
        if let Some(forwarded) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
        {
            if let Some(first) = forwarded.split(',').next() {
                let ip = first.trim();
                if !ip.is_empty() {
                    return ip.to_string();
                }
            }
        }
        if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            if !real_ip.trim().is_empty() {
                return real_ip.trim().to_string();
            }
        }
    }
    match peer_addr {
        Some(addr) => addr.ip().to_string(),
        None => "unknown".to_string(),
    }
}

fn quota_subject(
    state: &AppState,
    headers: &HeaderMap,
    peer_addr: Option<SocketAddr>,
) -> String {
    let ip = client_ip(headers, state.config.trusted_proxy, peer_addr);
    state.translation.subject_key_for_ip(&ip)
}

fn validate_quality(quality: &Option<String>) -> ApiResult<String> {
    match quality.as_deref() {
        None | Some("saver") => Ok("saver".to_string()),
        Some("full") => Ok("full".to_string()),
        Some(other) => Err(ApiError::Validation(format!(
            "quality tidak dikenal: {other} (pilih saver/full)"
        ))),
    }
}

fn validate_mode(mode: &Option<String>) -> ApiResult<String> {
    match mode.as_deref() {
        None | Some("overlay") => Ok("overlay".to_string()),
        Some("image") => Ok("image".to_string()),
        Some(other) => Err(ApiError::Validation(format!(
            "mode tidak dikenal: {other} (pilih overlay/image)"
        ))),
    }
}

// -- POST /api/translate/metadata ---------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateMetadataRequest {
    pub manga_id: String,
    pub fields: Vec<String>,
    pub target_lang: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldTranslation {
    pub text: String,
    pub source_language: String,
    pub machine_translated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataTranslations {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<FieldTranslation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<FieldTranslation>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateMetadataResponse {
    pub manga_id: String,
    pub target_lang: String,
    pub translations: MetadataTranslations,
    pub note: String,
}

/// Pilih teks sumber dari map bahasa MangaDex: `id` dulu (sudah
/// Indonesia — tidak perlu MT), lalu `en`, lalu bahasa asli judul,
/// lalu bahasa apa pun yang ada.
fn pick_source_text(
    map: &HashMap<String, String>,
    original_lang: &str,
) -> Option<(String, String)> {
    if let Some(text) = map.get("id") {
        return Some(("id".to_string(), text.clone()));
    }
    if let Some(text) = map.get("en") {
        return Some(("en".to_string(), text.clone()));
    }
    if let Some(text) = map.get(original_lang) {
        return Some((original_lang.to_string(), text.clone()));
    }
    map.iter()
        .next()
        .map(|(lang, text)| (lang.clone(), text.clone()))
}

/// POST /api/translate/metadata — terjemahkan judul/sinopsis satu judul.
/// Endpoint eksplisit: bila MT gagal total, kembalikan 502 (berbeda
/// dengan alur katalog/detail yang memakai teks asli + flag gagal).
pub async fn translate_metadata(
    State(state): State<AppState>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(req): Json<TranslateMetadataRequest>,
) -> ApiResult<Json<TranslateMetadataResponse>> {
    if !is_uuid_like(&req.manga_id) {
        return Err(ApiError::Validation(
            "mangaId harus UUID 36 karakter".into(),
        ));
    }
    if req.fields.is_empty()
        || req
            .fields
            .iter()
            .any(|f| f != "title" && f != "description")
    {
        return Err(ApiError::Validation(
            "fields hanya boleh berisi title/description".into(),
        ));
    }
    if req.target_lang != "id" {
        return Err(ApiError::Validation(
            "targetLang saat ini hanya id".into(),
        ));
    }
    if !state.translation.enabled() {
        return Err(ApiError::NotImplemented(
            "fitur translate belum diaktifkan (MT_ENABLED=false)".into(),
        ));
    }

    let manga = state.mangadex.get_manga(&req.manga_id).await?;
    // MangaAttributes tidak derive Default — bangun kosong secara eksplisit.
    let attrs = manga.attributes.unwrap_or_else(|| {
        crate::services::mangadex::MangaAttributes {
            title: HashMap::new(),
            alt_titles: Vec::new(),
            description: HashMap::new(),
            original_language: String::new(),
            status: String::new(),
            tags: Vec::new(),
            year: None,
        }
    });
    let original_lang = attrs.original_language.clone();

    let mut out = MetadataTranslations {
        title: None,
        description: None,
    };
    // Fase 1 — rencanakan: field mana yang butuh MT (sumber bukan `id`).
    // Field berbahasa `id` langsung jadi passthrough (bukan hasil MT,
    // tidak memakan kuota/anggaran).
    let mut to_translate: Vec<(&String, String, String)> = Vec::new();
    for field in &req.fields {
        let map = if field == "title" {
            &attrs.title
        } else {
            &attrs.description
        };
        let Some((source_lang, text)) = pick_source_text(map, &original_lang) else {
            continue;
        };
        if source_lang == "id" {
            // Sudah Bahasa Indonesia — bukan hasil MT.
            let entry = FieldTranslation {
                text,
                source_language: "id".to_string(),
                machine_translated: false,
                provider: None,
            };
            if field == "title" {
                out.title = Some(entry);
            } else {
                out.description = Some(entry);
            }
            continue;
        }
        to_translate.push((field, source_lang, text));
    }

    // Fase 2 — kuota metadata PER PEMINTA (temuan review Awi, 2026-12-05).
    // Tanpa ini, satu IP anonim bisa menghabiskan seluruh anggaran harian
    // DeepL lewat endpoint ini (biaya + denial untuk semua orang).
    // Dihitung dari teks yang akan dikirim — perkiraan konservatif:
    // cache HIT ikut dihitung (lebih ketat, bukan lebih longgar).
    let subject = quota_subject(&state, &headers, Some(peer));
    let chars_to_translate: u64 = to_translate
        .iter()
        .map(|(_, _, text)| normalize_text(text).chars().count() as u64)
        .sum();
    state
        .translation
        .check_metadata_quota(&subject, chars_to_translate)
        .await?;

    // Fase 3 — terjemahkan. Gagal total di satu field = 502 (kontrak
    // endpoint eksplisit); pemakaian per peminta baru dicatat bila
    // seluruh field berhasil — anggaran global sudah dicatat di dalam
    // service untuk teks yang berhasil.
    for (field, source_lang, text) in to_translate {
        let translated = state
            .translation
            .translate_text(&text, &source_lang, &req.target_lang)
            .await?;
        if translated.translation_failed {
            // Endpoint eksplisit: gagal total = 502, bukan teks asli.
            return Err(ApiError::UpstreamUnavailable);
        }
        let entry = FieldTranslation {
            text: translated.text,
            source_language: translated.source_language,
            machine_translated: true,
            provider: translated.provider,
        };
        if field == "title" {
            out.title = Some(entry);
        } else {
            out.description = Some(entry);
        }
    }
    state
        .translation
        .record_metadata_chars(&subject, chars_to_translate)
        .await;

    Ok(Json(TranslateMetadataResponse {
        manga_id: req.manga_id,
        target_lang: req.target_lang,
        translations: out,
        note: MT_NOTE.to_string(),
    }))
}

// -- POST /api/translate/page -------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatePageRequest {
    pub manga_id: String,
    pub chapter_id: String,
    pub page_index: usize,
    pub target_lang: String,
    pub quality: Option<String>,
    pub mode: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatePageResponse {
    pub manga_id: String,
    pub chapter_id: String,
    pub page_index: usize,
    pub quality: String,
    pub source_language: String,
    pub target_language: String,
    pub machine_translated: bool,
    pub provider: String,
    pub cached: bool,
    #[serde(default)]
    pub boxes: Vec<crate::services::page_translator::TextBox>,
    pub untranslated_boxes: u32,
    pub note: String,
}

/// POST /api/translate/page — terjemahkan SATU halaman (on-demand).
/// Alur: validasi -> resolve chapter -> at-home (info server) -> cek
/// cache (kunci hash chapter) -> kuota -> ambil byte halaman -> adapter.
/// Cache HIT tidak mengambil byte halaman, tidak mengurangi kuota, dan
/// tidak memanggil provider.
pub async fn translate_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(req): Json<TranslatePageRequest>,
) -> ApiResult<Json<TranslatePageResponse>> {
    if !is_uuid_like(&req.manga_id) || !is_uuid_like(&req.chapter_id) {
        return Err(ApiError::Validation(
            "mangaId dan chapterId harus UUID 36 karakter".into(),
        ));
    }
    if req.target_lang != "id" {
        return Err(ApiError::Validation(
            "targetLang saat ini hanya id".into(),
        ));
    }
    let quality = validate_quality(&req.quality)?;
    let mode = validate_mode(&req.mode)?;
    if !state.translation.enabled() {
        return Err(ApiError::NotImplemented(
            "fitur translate belum diaktifkan (MT_ENABLED=false)".into(),
        ));
    }
    if mode == "image"
        && !state.page_translator.supports_image_mode()
        && !state
            .page_translator_fallback
            .as_ref()
            .map(|t| t.supports_image_mode())
            .unwrap_or(false)
    {
        return Err(ApiError::NotImplemented(
            "mode image belum didukung adapter translate halaman tahap ini (pakai mode overlay)".into(),
        ));
    }

    // Resolve chapter: chapterId adalah varian hasil resolver, jadi
    // GET /chapter/{id} memberi bahasa/jumlah halaman varian itu.
    let chapter = state.mangadex.get_chapter(&req.chapter_id).await?;
    let variant = ChapterVariant::from(&chapter);
    if variant.language == "id" {
        return Err(ApiError::TranslationNotNeeded(
            "chapter ini sudah berbahasa Indonesia".into(),
        ));
    }
    if variant.external_url.is_some() || variant.pages == 0 {
        return Err(ApiError::NotFound(
            "chapter ini hanya tersedia sebagai tautan resmi penerbit, jadi tidak bisa diterjemahkan".into(),
        ));
    }
    if req.page_index as u32 >= variant.pages {
        return Err(ApiError::NotFound(format!(
            "halaman {} tidak ada di chapter ini",
            req.page_index
        )));
    }
    let source_lang = variant.language.clone();

    // At-home dulu (jalur yang SAMA dengan /api/page, cache 10 mnt,
    // bucket at-home) — hanya untuk info server + daftar filename,
    // BELUM mengambil byte halaman.
    let saver = quality == "saver";
    let server = get_at_home_cached(&state, &req.chapter_id).await?;
    let filenames = server.chapter.filenames(saver);
    let filename = filenames.get(req.page_index).ok_or_else(|| {
        ApiError::NotFound(format!(
            "halaman {} tidak ada di chapter ini",
            req.page_index
        ))
    })?;

    // Cache DULU (desain §3.2 — perbaikan penyimpangan #3): kunci memakai
    // hash konten chapter dari at-home (`server.chapter.hash`), yang
    // tersedia tanpa mengambil byte halaman. Jadi cache HIT tidak
    // mengambil byte, tidak mengurangi kuota, dan tidak memanggil
    // provider. Hash chapter berubah bila isi chapter berubah, jadi
    // kunci tetap invalida bila konten berubah.
    let primary_name = state.page_translator.name();
    let cache_key = page_cache_key(
        primary_name,
        &req.chapter_id,
        req.page_index,
        &quality,
        &source_lang,
        &req.target_lang,
        &mode,
        &server.chapter.hash,
    );
    let status_key = page_status_key(
        primary_name,
        &req.chapter_id,
        req.page_index,
        &quality,
        &source_lang,
        &req.target_lang,
        &mode,
    );
    if let Some(hit) = state.translation.lookup_page_overlay(&cache_key).await {
        if let Ok(page) = serde_json::from_value::<TranslatedPage>(hit) {
            return Ok(Json(TranslatePageResponse {
                manga_id: req.manga_id,
                chapter_id: req.chapter_id,
                page_index: req.page_index,
                quality,
                source_language: source_lang,
                target_language: req.target_lang,
                machine_translated: true,
                provider: page.provider,
                cached: true,
                boxes: page.boxes,
                untranslated_boxes: page.untranslated_boxes,
                note: MT_NOTE.to_string(),
            }));
        }
        // Cache korup (bukan TranslatedPage): lanjut ke provider.
        tracing::warn!("cache overlay halaman korup, diterjemahkan ulang");
    }

    // Kuota — dicek SETELAH cache (HIT tidak mengurangi kuota) dan
    // SEBELUM ambil byte (MISS yang kehabisan kuota tidak membuang egress).
    // Auth masih 501: semua peminta dihitung anonim per IP (hash).
    let subject = quota_subject(&state, &headers, Some(peer));
    state
        .translation
        .check_page_quota(&subject, state.config.mt_translate_pages_per_day_anon)
        .await?;

    // MISS: ambil SATU byte halaman (stream ke memori, bukan disk).
    let url = page_cdn_url(&server, filename, saver);
    let upstream = state.mangadex.get_image_bytes_stream(&url).await?;
    if let Some(len) = upstream.headers().get(axum::http::header::CONTENT_LENGTH) {
        if let Ok(len) = len.to_str().unwrap_or("0").parse::<usize>() {
            if len > MAX_PAGE_BYTES {
                return Err(ApiError::Validation(
                    "halaman terlalu besar untuk diterjemahkan".into(),
                ));
            }
        }
    }
    let bytes = upstream.bytes().await.map_err(|err| {
        tracing::warn!("gagal membaca byte halaman {url}: {err}");
        ApiError::UpstreamUnavailable
    })?;
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(ApiError::Validation(
            "halaman terlalu besar untuk diterjemahkan".into(),
        ));
    }
    // Hash byte hanya untuk jejak audit (kunci cache kini memakai hash
    // chapter, bukan hash byte — lihat atas).
    tracing::debug!(
        "translate halaman {}/{} ({}): {} byte, sha256 {}",
        req.chapter_id,
        req.page_index,
        quality,
        bytes.len(),
        sha256_bytes_hex(&bytes)
    );

    // Adapter utama, lalu cadangan bila utama tidak tersedia/gagal.
    let translated = match state
        .page_translator
        .translate_page(&bytes, &source_lang, &req.target_lang)
        .await
    {
        Ok(page) => page,
        Err(first_err) => {
            let fallback = state.page_translator_fallback.clone();
            match fallback {
                Some(fb) => match fb.translate_page(&bytes, &source_lang, &req.target_lang).await
                {
                    Ok(page) => page,
                    Err(second_err) => {
                        tracing::warn!(
                            "translate halaman gagal: utama ({first_err}) + cadangan ({second_err})"
                        );
                        return Err(prefer_upstream_error(first_err, second_err));
                    }
                },
                None => return Err(first_err),
            }
        }
    };

    // Simpan ke cache + catat pemakaian (hanya saat provider dipanggil).
    let value = serde_json::to_value(&translated).map_err(|err| {
        tracing::error!("gagal serialisasi hasil translate halaman: {err}");
        ApiError::internal_msg("gagal menyimpan hasil terjemahan")
    })?;
    state
        .translation
        .store_page_overlay(&cache_key, &status_key, &value)
        .await;
    state.translation.record_page(&subject).await;
    // Karakter teks sumber tidak dicatat ke anggaran di jalur halaman —
    // halaman dibatasi kuota halaman (§4.1 desain), bukan anggaran
    // karakter. Anggaran karakter hanya untuk jalur metadata.

    Ok(Json(TranslatePageResponse {
        manga_id: req.manga_id,
        chapter_id: req.chapter_id,
        page_index: req.page_index,
        quality,
        source_language: source_lang,
        target_language: req.target_lang,
        machine_translated: true,
        provider: translated.provider,
        cached: false,
        boxes: translated.boxes,
        untranslated_boxes: translated.untranslated_boxes,
        note: MT_NOTE.to_string(),
    }))
}

/// Bila kedua adapter gagal: utamakan `NotImplemented` hanya bila
/// KEDUANYA NotImplemented (mis. tidak ada key sama sekali); selain itu
/// 502 UPSTREAM_UNAVAILABLE. Jangan membocorkan detail internal.
fn prefer_upstream_error(first: ApiError, second: ApiError) -> ApiError {
    if matches!(first, ApiError::NotImplemented(_))
        && matches!(second, ApiError::NotImplemented(_))
    {
        ApiError::NotImplemented(
            "layanan translate halaman belum dikonfigurasi (periksa MT_OCR_API_URL / MT_GEMINI_API_KEY)".into(),
        )
    } else {
        ApiError::UpstreamUnavailable
    }
}

// -- GET /api/translate/page/status -------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageStatusQuery {
    pub chapter_id: String,
    pub page_index: usize,
    pub quality: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageStatusResponse {
    pub chapter_id: String,
    pub page_index: usize,
    pub cached: bool,
    pub target_lang: String,
    pub mode: String,
}

/// GET /api/translate/page/status — apakah halaman ini sudah pernah
/// diterjemahkan (ada di cache)? Tanpa memanggil provider MT.
/// Dipakai reader untuk badge "Terjemahan tersedia". Bila MT mati,
/// kembalikan `cached: false` (bukan error) supaya reader tetap jalan.
pub async fn page_translation_status(
    State(state): State<AppState>,
    Query(query): Query<PageStatusQuery>,
) -> ApiResult<Json<PageStatusResponse>> {
    if !is_uuid_like(&query.chapter_id) {
        return Err(ApiError::Validation(
            "chapterId harus UUID 36 karakter".into(),
        ));
    }
    let quality = validate_quality(&query.quality)?;
    let mut cached = false;
    if state.translation.enabled() {
        if let Ok(chapter) = state.mangadex.get_chapter(&query.chapter_id).await {
            let variant = ChapterVariant::from(&chapter);
            if variant.external_url.is_none() && variant.pages > 0 {
                let source_lang = variant.language.clone();
                for provider in std::iter::once(state.page_translator.name())
                    .chain(
                        state
                            .page_translator_fallback
                            .as_ref()
                            .map(|t| t.name()),
                    )
                {
                    let key = page_status_key(
                        provider,
                        &query.chapter_id,
                        query.page_index,
                        &quality,
                        &source_lang,
                        "id",
                        "overlay",
                    );
                    if state.translation.page_is_cached(&key).await {
                        cached = true;
                        break;
                    }
                }
            }
        }
    }
    Ok(Json(PageStatusResponse {
        chapter_id: query.chapter_id,
        page_index: query.page_index,
        cached,
        target_lang: "id".to_string(),
        mode: "overlay".to_string(),
    }))
}
