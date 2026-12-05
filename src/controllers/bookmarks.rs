//! Controller bookmarks — POST/DELETE/GET /api/bookmarks.
//!
//! STATUS: 501 Not Implemented sampai auth sesi Laravel Rust selesai.
//! Alasan: bookmark terikat user; tanpa sesi yang terverifikasi, endpoint
//! ini tidak boleh menerima `user_id` dari klien (itu memungkinkan
//! pengubahan bookmark orang lain).
//!
//! TODO (Aldi + Awi, sebelum endpoint ini diaktifkan):
//! 1. Port `#[model] Bookmark` + migrasi (sudah ada SQL-nya di
//!    database/migrations/0001_create_core_tables.sql).
//! 2. Ambil user dari session cookie HttpOnly/Secure/SameSite=Lax
//!    (extractor auth Laravel Rust), bukan dari body/header.
//! 3. Terapkan UNIQUE(user_id, manga_id); POST idempotent.

use axum::{extract::State, Json};
use serde::Serialize;

use crate::errors::{ApiError, ApiResult};
use crate::models::bookmark::CreateBookmarkRequest;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkStatus {
    pub bookmarked: bool,
}

fn not_ready() -> ApiError {
    ApiError::NotImplemented(
        "bookmark butuh auth sesi Laravel Rust — belum di-port (lihat controllers/bookmarks.rs)"
            .into(),
    )
}

pub async fn list_bookmarks(State(_state): State<AppState>) -> ApiResult<Json<Vec<String>>> {
    Err(not_ready())
}

pub async fn create_bookmark(
    State(_state): State<AppState>,
    Json(_req): Json<CreateBookmarkRequest>,
) -> ApiResult<Json<BookmarkStatus>> {
    Err(not_ready())
}

pub async fn delete_bookmark(
    State(_state): State<AppState>,
    axum::extract::Path(_manga_id): axum::extract::Path<String>,
) -> ApiResult<Json<BookmarkStatus>> {
    Err(not_ready())
}
