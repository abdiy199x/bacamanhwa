//! Controller katalog — GET /api/titles, /api/search, /api/titles/{id},
//! /api/titles/{id}/chapters, /api/tags (+ alias /api/catalog, /api/manga/*).
//!
//! Kontrak frontend (lib/api.ts): muat awal 16 judul, PAGE_SIZE 16.
//! `limit` default 16, maks 100 (MangaDex); offset+limit <= 10000.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::config::{TTL_CATALOG, TTL_CHAPTER_FEED, TTL_MANGA_DETAIL, TTL_TAGS};
use crate::errors::{ApiError, ApiResult};
use crate::models::manga::{
    ChapterItem, ChapterListResponse, ChapterTranslationInfo, DetailTranslationInfo,
    TitleDetail, TitleSummary,
};
use crate::services::catalog;
use crate::services::chapter_resolver::ChapterResolver;
use crate::services::mangadex::{ListMangaParams, MangaDexManga};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct BrowseQuery {
    /// "kr" | "cn" | "jp" | "all" (default "all").
    pub origin: Option<String>,
    /// UUID tag MangaDex (lihat GET /api/tags). Bukan nama tag — TODO:
    /// resolve nama -> UUID via cache tag bila frontend mengirim nama.
    #[serde(rename = "genre")]
    pub genre: Option<String>,
    /// "ongoing" | "completed" | "hiatus" | "cancelled".
    pub status: Option<String>,
    /// "followed" | "latest" | "rating" (default "latest").
    pub sort: Option<String>,
    /// Judul (dipakai alias /api/catalog?q=...).
    pub q: Option<String>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct ChaptersQuery {
    /// Bahasa pilihan, mis. "id". Default dari config (id,en -> "id").
    pub lang: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseResult {
    pub titles: Vec<TitleSummary>,
    pub total: u64,
}

fn origin_languages(origin: &str) -> Vec<String> {
    match origin {
        "kr" => vec!["ko".to_string()],
        "cn" => vec!["zh".to_string()],
        "jp" => vec!["ja".to_string()],
        _ => vec!["ko".to_string(), "zh".to_string(), "ja".to_string()],
    }
}

fn clamp_limit(limit: Option<u32>) -> u32 {
    limit.unwrap_or(16).clamp(1, 100)
}

fn clamp_offset(offset: Option<u32>, limit: u32) -> u32 {
    // MangaDex: offset + limit <= 10000.
    offset.unwrap_or(0).min(10_000u32.saturating_sub(limit))
}

async fn fetch_browse(
    state: &AppState,
    query: &BrowseQuery,
) -> ApiResult<BrowseResult> {
    let limit = clamp_limit(query.limit);
    let offset = clamp_offset(query.offset, limit);
    let cache_key = format!(
        "catalog:{}:{}:{}:{}:{}:{}:{}",
        query.origin.clone().unwrap_or_else(|| "all".to_string()),
        query.genre.clone().unwrap_or_default(),
        query.status.clone().unwrap_or_default(),
        query.sort.clone().unwrap_or_else(|| "latest".to_string()),
        query.q.clone().unwrap_or_default(),
        offset,
        limit
    );

    // Single-flight: request bersamaan untuk halaman katalog yang sama
    // diserialisasi; yang kedua membaca dari cache.
    let lock = state.inflight.get(&cache_key).await;
    let _guard = lock.lock().await;
    if let Some(hit) = state.cache.get_json::<BrowseResult>(&cache_key).await {
        return Ok(hit);
    }

    let params = ListMangaParams {
        title_query: query.q.clone().filter(|s| !s.trim().is_empty()),
        original_languages: origin_languages(
            query.origin.as_deref().unwrap_or("all"),
        ),
        included_tag_ids: query.genre.clone().into_iter().collect(),
        status: query.status.clone(),
        sort: query.sort.clone().unwrap_or_else(|| "latest".to_string()),
        limit,
        offset,
    };
    let resp = state.mangadex.list_manga(&params).await?;
    let titles: Vec<TitleSummary> = resp
        .data
        .iter()
        .filter_map(catalog::to_title_summary)
        .collect();
    let result = BrowseResult {
        titles,
        total: resp.total,
    };
    state.cache.set_json(&cache_key, &result, TTL_CATALOG).await;
    Ok(result)
}

/// GET /api/titles — katalog + filter (kanonik frontend).
/// Juga dipakai alias GET /api/catalog.
pub async fn browse_titles(
    State(state): State<AppState>,
    Query(query): Query<BrowseQuery>,
) -> ApiResult<Json<BrowseResult>> {
    Ok(Json(fetch_browse(&state, &query).await?))
}

/// GET /api/search?q=... — pencarian judul.
pub async fn search_titles(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<BrowseResult>> {
    if query.q.trim().is_empty() {
        return Err(ApiError::Validation("parameter q tidak boleh kosong".into()));
    }
    let browse = BrowseQuery {
        origin: None,
        genre: None,
        status: None,
        sort: Some("latest".to_string()),
        q: Some(query.q),
        offset: query.offset,
        limit: query.limit,
    };
    Ok(Json(fetch_browse(&state, &browse).await?))
}

/// GET /api/titles/{id} — detail satu judul (alias /api/manga/{id}).
pub async fn get_title(
    State(state): State<AppState>,
    Path(manga_id): Path<String>,
) -> ApiResult<Json<TitleDetail>> {
    let cache_key = format!("manga:{manga_id}");
    let lock = state.inflight.get(&cache_key).await;
    let _guard = lock.lock().await;
    if let Some(hit) = state.cache.get_json::<TitleDetail>(&cache_key).await {
        return Ok(Json(hit));
    }
    let manga = state.mangadex.get_manga(&manga_id).await?;
    let mut detail = catalog::to_title_detail(&manga).ok_or_else(|| {
        ApiError::NotFound("judul di luar cakupan KR/CN/JP".into())
    })?;
    // Auto-wiring translate (§2.6 desain): sinopsis + judul diterjemahkan
    // bila tidak ada versi `id`; hasil ikut di-cache bersama detail
    // (TTL_MANGA_DETAIL). Detail yang di-cache sebelum MT diaktifkan
    // tetap tampil tanpa terjemahan sampai TTL-nya habis — bukan bug.
    enrich_title_translation(&state, &manga, &mut detail).await;
    state
        .cache
        .set_json(&cache_key, &detail, TTL_MANGA_DETAIL)
        .await;
    Ok(Json(detail))
}

/// Nama bahasa untuk catatan MT di detail (Indonesia).
fn display_language_name(lang: &str) -> &'static str {
    match lang {
        "id" => "Bahasa Indonesia",
        "en" => "Bahasa Inggris",
        "ms" => "Bahasa Melayu",
        "pt-br" => "Bahasa Portugis (Brasil)",
        "pt" => "Bahasa Portugis",
        "ja" => "Bahasa Jepang",
        "ko" => "Bahasa Korea",
        "zh" => "Bahasa Mandarin",
        "es" => "Bahasa Spanyol",
        "fr" => "Bahasa Prancis",
        "de" => "Bahasa Jerman",
        "ru" => "Bahasa Rusia",
        "th" => "Bahasa Thailand",
        "vi" => "Bahasa Vietnam",
        _ => "bahasa lain",
    }
}

/// Auto-wiring translate untuk detail judul (§2.6 desain).
/// - `title` tetap teks asli; terjemahannya (bila ada) di `titleTranslated`.
/// - `description` diganti di tempat oleh teks MT bila berhasil; bila MT
///   gagal / anggaran habis, sinopsis asli tetap tampil + flag
///   `translationFailed` (detail TIDAK 500 karena MT — hanya endpoint
///   eksplisit `POST /api/translate/metadata` yang 502).
/// - Bila MT mati (MT_ENABLED=false): semua flag default, teks asli,
///   tanpa panggilan provider.
async fn enrich_title_translation(
    state: &AppState,
    manga: &MangaDexManga,
    detail: &mut TitleDetail,
) {
    let mut info = DetailTranslationInfo::default();
    let Some(attrs) = manga.attributes.as_ref() else {
        detail.translation = info;
        return;
    };
    if !state.translation.enabled() {
        detail.translation = info;
        return;
    }
    // Judul — terjemahan disimpan terpisah di `titleTranslated`.
    let (title_text, title_lang) =
        catalog::title_with_lang(&attrs.title, &attrs.alt_titles, &["id", "en"]);
    if !title_lang.is_empty() && title_lang != "id" && title_text != "Tanpa judul" {
        match state
            .translation
            .translate_text(&title_text, &title_lang, "id")
            .await
        {
            Ok(t) if t.machine_translated => {
                detail.title_translated = Some(t.text);
                info.machine_translated = true;
                info.provider = t.provider.clone();
                info.source_language = Some(t.source_language.clone());
                info.fields_translated.push("title".to_string());
            }
            _ => {
                // MT dicoba tapi gagal (atau anggaran habis): judul asli
                // tetap tampil; tandai supaya UI bisa menawarkan coba lagi.
                info.translation_failed = true;
                info.source_language = Some(title_lang.clone());
            }
        }
    }
    // Sinopsis — diganti di tempat bila MT berhasil.
    if let Some((desc_text, desc_lang)) = catalog::description_with_lang(&attrs.description)
    {
        if desc_lang != "id" {
            match state
                .translation
                .translate_text(&desc_text, &desc_lang, "id")
                .await
            {
                Ok(t) if t.machine_translated => {
                    detail.summary.description = Some(t.text);
                    info.machine_translated = true;
                    // Sinopsis menentukan provider/bahasa sumber di info
                    // (judul bisa beda bahasa sumbernya).
                    info.provider = t.provider.clone();
                    info.source_language = Some(t.source_language.clone());
                    info.fields_translated.push("description".to_string());
                }
                _ => {
                    info.translation_failed = true;
                    info.source_language = Some(desc_lang.clone());
                }
            }
        }
    }
    if info.machine_translated {
        let src = info.source_language.as_deref().unwrap_or("bahasa lain");
        info.note = Some(format!(
            "Diterjemahkan otomatis dari {}. Bukan terjemahan resmi grup scanlation.",
            display_language_name(src)
        ));
    }
    detail.translation = info;
}

/// Isi `translationAvailable` + `translation` satu chapter (desain §1.2).
/// `available` = MT aktif + hosted + bahasa bukan `id`: artinya tombol
/// "Terjemahkan halaman ini" boleh tampil, BUKAN berarti terjemahan
/// sudah di-cache (itu dijawab `GET /api/translate/page/status`).
/// Daftar chapter yang di-cache sebelum MT diaktifkan kehilangan flag
/// ini sampai TTL feed chapter habis — bukan bug.
fn enrich_chapter_translation(state: &AppState, item: &mut ChapterItem) {
    let available =
        state.translation.enabled() && !item.external_only && item.language != "id";
    item.translation_available = available;
    item.translation = if available {
        Some(ChapterTranslationInfo {
            machine_translated: false,
            source_language: item.language.clone(),
            target_language: "id".to_string(),
            note: "Terjemahan mesin tersedia per halaman lewat tombol Terjemahkan."
                .to_string(),
        })
    } else {
        None
    };
}

/// GET /api/tags — daftar tag MangaDex (cache 24 jam).
/// Respons: [{ id, name, group }] — `name` memakai bahasa Inggris dulu.
#[derive(Debug, Serialize)]
pub struct TagItem {
    pub id: String,
    pub name: String,
    pub group: String,
}

pub async fn list_tags(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<TagItem>>> {
    let cache_key = "tags:all";
    let lock = state.inflight.get(cache_key).await;
    let _guard = lock.lock().await;
    if let Some(hit) = state.cache.get_json::<Vec<TagItem>>(cache_key).await {
        return Ok(Json(hit));
    }
    let resp = state.mangadex.list_tags().await?;
    let tags: Vec<TagItem> = resp
        .data
        .into_iter()
        .map(|t| {
            let (name, group) = t
                .attributes
                .map(|a| {
                    (
                        a.name
                            .get("en")
                            .cloned()
                            .or_else(|| a.name.values().next().cloned())
                            .unwrap_or_default(),
                        a.group,
                    )
                })
                .unwrap_or_default();
            TagItem {
                id: t.id,
                name,
                group,
            }
        })
        .collect();
    state.cache.set_json(cache_key, &tags, TTL_TAGS).await;
    Ok(Json(tags))
}

/// GET /api/titles/{id}/chapters?lang=id — daftar chapter ter-resolve.
/// Alias: GET /api/manga/{id}/chapters.
pub async fn get_chapters(
    State(state): State<AppState>,
    Path(manga_id): Path<String>,
    Query(query): Query<ChaptersQuery>,
) -> ApiResult<Json<ChapterListResponse>> {
    // Bahasa yang diminta: query `lang`, lalu default config (id,en).
    let requested = query
        .lang
        .clone()
        .unwrap_or_else(|| state.config.default_languages.first().cloned().unwrap_or_else(|| "id".to_string()));
    let mut preferred: Vec<String> = vec![requested.clone()];
    for lang in &state.config.default_languages {
        if lang != &requested {
            preferred.push(lang.clone());
        }
    }

    let cache_key = format!("chapters:{manga_id}:{}", preferred.join(","));
    let lock = state.inflight.get(&cache_key).await;
    let _guard = lock.lock().await;
    if let Some(hit) = state
        .cache
        .get_json::<ChapterListResponse>(&cache_key)
        .await
    {
        return Ok(Json(hit));
    }

    let resolver = ChapterResolver::new(&state.mangadex);
    let mut chapters = resolver.resolve(&manga_id, &preferred).await?;
    // Auto-wiring translate (§1.2 desain): `translationAvailable` per
    // chapter — sebelum respons di-cache, supaya flag ikut tersimpan.
    for item in chapters.iter_mut() {
        enrich_chapter_translation(&state, item);
    }
    let total = chapters.len();
    let hosted = chapters.iter().filter(|c| !c.external_only).count();
    let response = ChapterListResponse {
        manga_id: manga_id.clone(),
        language_requested: requested,
        hosted_percentage: if total == 0 {
            0.0
        } else {
            hosted as f32 / total as f32 * 100.0
        },
        chapters,
    };
    state
        .cache
        .set_json(&cache_key, &response, TTL_CHAPTER_FEED)
        .await;
    Ok(Json(response))
}

/// GET /api/chapters/{id} — metadata satu chapter (alias rancangan awal).
/// Dipakai reader untuk judul/volume/nomor sebelum memuat halaman.
pub async fn get_chapter_meta(
    State(state): State<AppState>,
    Path(chapter_id): Path<String>,
) -> ApiResult<Json<crate::models::manga::ChapterItem>> {
    let ch = state.mangadex.get_chapter(&chapter_id).await?;
    let variant = crate::services::chapter_resolver::ChapterVariant::from(&ch);
    let requested = state
        .config
        .default_languages
        .first()
        .cloned()
        .unwrap_or_else(|| "id".to_string());
    // Reuse logika banner dari resolver lewat konstruksi manual di sini:
    // satu chapter saja, tanpa fallback (fallback hanya bermakna per manga).
    let hosted = variant.is_hosted();
    // `mismatch` dihitung SEBELUM literal: `variant.language` dipindah
    // ke field `language` di bawah, jadi tidak bisa dipakai lagi sesudahnya
    // (bug laten use-after-move — lolos karena cargo build belum jalan).
    let mismatch = variant.language != requested;
    let mut item = crate::models::manga::ChapterItem {
        id: variant.id,
        number: variant.chapter.unwrap_or_default(),
        title: variant.title,
        language: variant.language,
        external_only: !hosted,
        language_requested: Some(requested.clone()),
        language_mismatch: mismatch,
        banner: if hosted { None } else {
            Some("Chapter ini hanya tersedia sebagai tautan resmi penerbit.".to_string())
        },
        external_url: variant.external_url,
        pages: if hosted { variant.pages } else { 0 },
        translation_available: false,
        translation: None,
    };
    enrich_chapter_translation(&state, &mut item);
    Ok(Json(item))
}

// (Pemetaan origin kr/cn/jp -> ko/zh/ja ada di `origin_languages` di atas;
//  pemetaan balik ada di `models::manga::Origin::from_mangadex_language`.)