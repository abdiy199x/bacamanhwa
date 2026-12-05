//! API routes — `/api/*` (JSON).
//!
//! Kanonik = kontrak frontend (`frontend/src/lib/api.ts`):
//!   GET /api/titles, /api/search, /api/titles/{id},
//!   GET /api/titles/{id}/chapters, /api/tags,
//!   GET /api/page/{chapterId}/{pageIndex}, /api/cover/{titleId},
//!   bookmarks + history (501 sampai auth selesai).
//! Alias = rancangan awal Putri (backend-design-laravel-rust.md §3):
//!   GET /api/catalog, /api/manga/{id}, /api/manga/{id}/chapters,
//!   GET /api/chapters/{id}, /api/chapters/{id}/pages.
//! Kedua set memanggil handler yang sama; alias dipertahankan supaya
//! frontend lama / pengujian tidak pecah. Bila QA memutuskan satu
//! kanonik, hapus alias di sini (satu tempat) — lihat docs/API_CONTRACT.md §9.

use axum::{routing::{delete, get, post}, Json, Router};
use serde::Serialize;

use crate::controllers::{bookmarks, catalog, history, pages, translation};
use crate::state::AppState;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "baca-manhua",
        version: env!("CARGO_PKG_VERSION"),
    })
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(health))
        // -- Kanonik (frontend) --
        .route("/api/titles", get(catalog::browse_titles))
        .route("/api/search", get(catalog::search_titles))
        .route("/api/titles/:id", get(catalog::get_title))
        .route("/api/titles/:id/chapters", get(catalog::get_chapters))
        .route("/api/tags", get(catalog::list_tags))
        .route("/api/page/:chapter_id/:page_index", get(pages::page_image))
        .route("/api/cover/:title_id", get(pages::cover_image))
        // -- Alias (rancangan awal) --
        .route("/api/catalog", get(catalog::browse_titles))
        .route("/api/manga/:id", get(catalog::get_title))
        .route("/api/manga/:id/chapters", get(catalog::get_chapters))
        .route("/api/chapters/:id", get(catalog::get_chapter_meta))
        .route("/api/chapters/:id/pages", get(pages::get_chapter_pages))
        // -- Lokal (butuh auth; saat ini 501) --
        .route("/api/bookmarks", get(bookmarks::list_bookmarks))
        .route("/api/bookmarks", post(bookmarks::create_bookmark))
        .route("/api/bookmarks/:manga_id", delete(bookmarks::delete_bookmark))
        .route("/api/history", get(history::list_history))
        .route("/api/history/progress", post(history::update_progress))
        // -- Translate otomatis (MT) — lihat docs/API_CONTRACT.md §10 --
        // Nonaktif bila MT_ENABLED=false (501). Semua endpoint di sini
        // server-side; browser tidak pernah memegang kunci MT.
        .route("/api/translate/metadata", post(translation::translate_metadata))
        .route("/api/translate/page", post(translation::translate_page))
        .route(
            "/api/translate/page/status",
            get(translation::page_translation_status),
        )
}
