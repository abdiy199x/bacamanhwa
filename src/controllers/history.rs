//! Controller history — GET /api/history, POST /api/history/progress.
//!
//! STATUS: 501 Not Implemented sampai auth sesi Laravel Rust selesai
//! (alasan sama seperti bookmarks — lihat controllers/bookmarks.rs).
//! `language_served` pada body progres dipakai untuk metrik fallback
//! bahasa; JANGAN percaya nilainya mentah-mentah untuk keputusan server
//! lain sebelum ada validasi (TODO: cocokkan dengan hasil resolver).

use axum::{extract::State, Json};

use crate::errors::{ApiError, ApiResult};
use crate::models::reading_history::UpdateProgressRequest;
use crate::state::AppState;

fn not_ready() -> ApiError {
    ApiError::NotImplemented(
        "reading history butuh auth sesi Laravel Rust — belum di-port (lihat controllers/history.rs)"
            .into(),
    )
}

pub async fn list_history(State(_state): State<AppState>) -> ApiResult<Json<Vec<String>>> {
    Err(not_ready())
}

pub async fn update_progress(
    State(_state): State<AppState>,
    Json(_req): Json<UpdateProgressRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    Err(not_ready())
}
