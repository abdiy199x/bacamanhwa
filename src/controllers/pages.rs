//! Controller gambar + halaman — proxy stream-through.
//!
//! Kontrak frontend (QA-04, lib/api.ts):
//! - Cover & halaman SELALU lewat `/api/cover` dan `/api/page`.
//! - Klien TIDAK PERNAH fetch langsung ke uploads.mangadex.org.
//! - Reader memuat halaman PROGRESIF (per halaman saat dibutuhkan),
//!   bukan semua halaman full+saver di awal (QA-01).
//!
//! Trade-off yang dicatat (lihat docs/API_CONTRACT.md §9): proxy
//! stream-through menaikkan egress server dibanding `<img>` langsung ke
//! CDN. Itu keputusan frontend yang sudah berjalan; backend TIDAK
//! menyimpan byte gambar ke disk (re-hosting dilarang) dan TIDAK
//! mem-prefetch. Bila egress jadi masalah, keputusan ini harus diubah
//! bersama (frontend + QA), bukan diam-diam di backend.
//!
//! At-home: respons `/at-home/server/{id}` di-cache MAKS 10 menit;
//! setiap halaman dalam chapter yang sama memakai cache itu, jadi 1
//! chapter = 1 panggilan at-home per 10 menit (bukan 1 per halaman).

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use futures_util::StreamExt;
use serde::Deserialize;

use crate::config::TTL_AT_HOME;
use crate::errors::{ApiError, ApiResult};
use crate::models::manga::ChapterPagesResponse;
use crate::services::catalog;
use crate::services::mangadex::AtHomeServer;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct QualityQuery {
    /// "saver" (default — Hemat Data) atau "full".
    pub quality: Option<String>,
}

fn is_saver(quality: &Option<String>) -> bool {
    matches!(quality.as_deref(), None | Some("saver"))
}

/// Ambil AtHomeServer dari cache (10 mnt) atau upstream (bucket at-home).
/// `pub(crate)` supaya controller translate/page memakai jalur yang SAMA —
/// jangan menulis jalur pengambilan at-home kedua.
pub(crate) async fn get_at_home_cached(
    state: &AppState,
    chapter_id: &str,
) -> ApiResult<AtHomeServer> {
    let cache_key = format!("athome:{chapter_id}");
    let lock = state.inflight.get(&cache_key).await;
    let _guard = lock.lock().await;
    if let Some(hit) = state.cache.get_json::<AtHomeServer>(&cache_key).await {
        return Ok(hit);
    }
    let server = state.mangadex.get_at_home_server(chapter_id).await?;
    // JANGAN naikkan TTL ini di atas 10 menit — baseUrl sementara.
    state
        .cache
        .set_json(&cache_key, &server, TTL_AT_HOME)
        .await;
    Ok(server)
}

pub(crate) fn page_cdn_url(server: &AtHomeServer, filename: &str, saver: bool) -> String {
    let quality = if saver { "data-saver" } else { "data" };
    format!(
        "{}/{}/{}/{}",
        server.base_url, quality, server.chapter.hash, filename
    )
}

/// GET /api/chapters/{id}/pages?quality=saver|full — ALIAS rancangan awal.
/// Mengembalikan daftar URL halaman LEWAT PROXY (bukan URL CDN mentah).
/// Frontend kanonik memakai /api/page per halaman; endpoint ini ada agar
/// kontrak lama tetap jalan dan untuk debugging.
pub async fn get_chapter_pages(
    State(state): State<AppState>,
    Path(chapter_id): Path<String>,
    Query(query): Query<QualityQuery>,
) -> ApiResult<Json<ChapterPagesResponse>> {
    let saver = is_saver(&query.quality);
    let server = get_at_home_cached(&state, &chapter_id).await?;
    let filenames = server.chapter.filenames(saver);
    let total = filenames.len();
    let pages = (0..total)
        .map(|i| {
            format!(
                "/api/page/{chapter_id}/{i}?quality={}",
                if saver { "saver" } else { "full" }
            )
        })
        .collect();
    Ok(Json(ChapterPagesResponse {
        chapter_id,
        quality: if saver { "saver".into() } else { "full".into() },
        pages,
        total_pages: total,
    }))
}

/// GET /api/page/{chapterId}/{pageIndex}?quality=saver|full
/// Stream-through SATU halaman. Dipanggil per halaman saat dibutuhkan.
pub async fn page_image(
    State(state): State<AppState>,
    Path((chapter_id, page_index)): Path<(String, usize)>,
    Query(query): Query<QualityQuery>,
) -> ApiResult<Response> {
    let saver = is_saver(&query.quality);
    let server = get_at_home_cached(&state, &chapter_id).await?;
    let filenames = server.chapter.filenames(saver);
    let filename = filenames.get(page_index).ok_or_else(|| {
        ApiError::NotFound(format!("halaman {page_index} tidak ada di chapter ini"))
    })?;
    let url = page_cdn_url(&server, filename, saver);
    stream_image(&state, &url).await
}

/// GET /api/cover/{titleId}?quality=saver|full — stream-through cover.
/// `quality=saver` -> thumb .256.jpg; `full` -> .512.jpg.
pub async fn cover_image(
    State(state): State<AppState>,
    Path(title_id): Path<String>,
    Query(query): Query<QualityQuery>,
) -> ApiResult<Response> {
    // Filename cover dari detail manga (di-cache 3 jam di get_manga —
    // di sini ambil langsung + cache ringan di handler tidak diperlukan
    // karena get_manga sendiri tidak di-cache di level ini; TODO: pakai
    // cache detail yang sama dengan controller katalog bila sudah ada
    // cache service terpusat).
    let manga = state.mangadex.get_manga(&title_id).await?;
    let filename = catalog::cover_filename(&manga).ok_or_else(|| {
        ApiError::NotFound("cover tidak ditemukan untuk judul ini".into())
    })?;
    let url = catalog::cover_cdn_url(&title_id, &filename, is_saver(&query.quality));
    stream_image(&state, &url).await
}

/// Stream respons gambar upstream ke klien tanpa menyimpan byte.
/// Meneruskan Content-Type / Content-Length bila ada; Cache-Control
/// dibatasi 10 menit (selaras TTL at-home, bukan cache panjang).
async fn stream_image(state: &AppState, url: &str) -> ApiResult<Response> {
    let upstream = state.mangadex.get_image_bytes_stream(url).await?;
    let mut headers = HeaderMap::new();
    if let Some(ct) = upstream.headers().get(header::CONTENT_TYPE) {
        headers.insert(header::CONTENT_TYPE, ct.clone());
    }
    if let Some(len) = upstream.headers().get(header::CONTENT_LENGTH) {
        headers.insert(header::CONTENT_LENGTH, len.clone());
    }
    headers.insert(
        header::CACHE_CONTROL,
        "public, max-age=600".parse().expect("header valid"),
    );
    let stream = upstream.bytes_stream().map(|item| {
        item.map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))
    });
    let mut response = (StatusCode::OK, Body::from_stream(stream)).into_response();
    response.headers_mut().extend(headers);
    Ok(response)
}
