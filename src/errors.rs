//! Error API yang konsisten — bentuk respons error di semua endpoint:
//! `{ "error": { "code": "...", "message": "...", "retry_after_seconds": N? } }`
//! Pesan ke klien berbahasa Indonesia, singkat, tanpa membocorkan detail
//! internal (URL upstream, stack trace, secret). Detail teknis masuk log.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("validasi gagal: {0}")]
    Validation(String),

    #[error("tidak ditemukan: {0}")]
    NotFound(String),

    #[error("butuh login")]
    Unauthorized,

    #[error("fitur belum tersedia: {0}")]
    NotImplemented(String),

    /// MangaDex mengembalikan 429 (atau circuit breaker terbuka).
    /// `retry_after_seconds` diteruskan ke klien supaya bisa menunggu.
    #[error("MangaDex membatasi request, coba lagi dalam {0} detik")]
    UpstreamRateLimited(u64),

    /// MangaDex 5xx / tidak terjangkau / respons tidak valid.
    #[error("layanan MangaDex sedang bermasalah")]
    UpstreamUnavailable,

    /// Kuota translate halaman hari ini habis (per IP / per user).
    /// `retry_after_seconds` = detik sampai tengah malam WIB berikutnya.
    #[error("kuota terjemahan hari ini habis, coba lagi dalam {0} detik")]
    TranslationQuotaExceeded(u64),

    /// Anggaran karakter MT hari ini habis.
    #[error("anggaran terjemahan hari ini habis, coba lagi dalam {0} detik")]
    TranslationBudgetExceeded(u64),

    /// Chapter sudah berbahasa target — tidak perlu diterjemahkan.
    #[error("tidak perlu diterjemahkan: {0}")]
    TranslationNotNeeded(String),

    #[error("kesalahan internal")]
    Internal(#[from] anyhow::Error),
}

// anyhow belum ditambahkan sebagai dependensi — lihat catatan di bawah.
impl ApiError {
    pub fn internal_msg(msg: impl Into<String>) -> Self {
        Self::Internal(anyhow::Error::msg(msg.into()))
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after_seconds: Option<u64>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, retry_after) = match &self {
            ApiError::Validation(_) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR", None),
            ApiError::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND", None),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", None),
            ApiError::NotImplemented(_) => {
                (StatusCode::NOT_IMPLEMENTED, "NOT_IMPLEMENTED", None)
            }
            ApiError::UpstreamRateLimited(secs) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "UPSTREAM_RATE_LIMITED",
                Some(*secs),
            ),
            ApiError::TranslationQuotaExceeded(secs) => (
                StatusCode::TOO_MANY_REQUESTS,
                "TRANSLATION_QUOTA_EXCEEDED",
                Some(*secs),
            ),
            ApiError::TranslationBudgetExceeded(secs) => (
                StatusCode::TOO_MANY_REQUESTS,
                "TRANSLATION_BUDGET_EXCEEDED",
                Some(*secs),
            ),
            ApiError::TranslationNotNeeded(_) => (
                StatusCode::CONFLICT,
                "TRANSLATION_NOT_NEEDED",
                None,
            ),
            ApiError::UpstreamUnavailable => {
                (StatusCode::BAD_GATEWAY, "UPSTREAM_UNAVAILABLE", None)
            }
            ApiError::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                None,
            ),
        };

        // Log detail internal di server; klien hanya menerima pesan umum.
        if matches!(self, ApiError::Internal(_) | ApiError::UpstreamUnavailable) {
            tracing::error!("api error: {self:?}");
        }

        let body = ErrorBody {
            error: ErrorDetail {
                code,
                message: self.to_string(),
                retry_after_seconds: retry_after,
            },
        };
        let mut response = (status, Json(body)).into_response();
        if let Some(secs) = retry_after {
            response.headers_mut().insert(
                "Retry-After",
                secs.to_string().parse().expect("angka valid"),
            );
        }
        response
    }
}

/// Alias hasil yang dipakai semua handler.
pub type ApiResult<T> = Result<T, ApiError>;
