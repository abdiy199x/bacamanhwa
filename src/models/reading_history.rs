//! ReadingHistory — progres "lanjut baca", lokal saja.
//! Satu baris per (user, manga): chapter + halaman terakhir.
//! `language_served` dicatat agar QA bisa mengukur seberapa sering
//! fallback bahasa terjadi di pemakaian nyata.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadingHistory {
    pub id: String,
    pub user_id: String,
    pub manga_id: String,
    pub chapter_id: String,
    /// Nomor chapter sebagai string desimal (konsisten dengan ChapterItem).
    pub chapter_number: String,
    /// Indeks halaman terakhir dibaca, 1-based (kontrak frontend).
    pub page_index: u32,
    /// Bahasa chapter yang benar-benar disajikan (bisa != yang diminta).
    pub language_served: String,
    pub updated_at: String,
}

/// Body POST /api/history/progress.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgressRequest {
    pub manga_id: String,
    pub chapter_id: String,
    pub chapter_number: String,
    pub page_index: u32,
    pub language_served: String,
}
