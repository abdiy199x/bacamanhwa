//! Bentuk respons API publik — diselaraskan dengan kontrak frontend
//! (`frontend/src/types/mangadex.ts` + `frontend/src/lib/api.ts`).
//! Field memakai camelCase di JSON (serde rename) agar cocok dengan TS.
//!
//! Tambahan dari backend yang TIDAK ADA di tipe TS saat ini (additive,
//! aman diabaikan klien lama — tapi Itam sebaiknya menambahkannya):
//! - `Chapter.languageRequested` / `languageServed` / `banner`:
//!   penjelasan fallback bahasa (QA-06).
//! - `Title.rating`: MangaDex tidak mengembalikan rating di `/manga`;
//!   diisi dari `/statistics/manga` bila sudah di-wire (saat ini null).

use serde::{Deserialize, Serialize};

/// Asal judul. MangaDex memakai `originalLanguage`: ko -> kr (manhwa),
/// zh -> cn (manhua), ja -> jp (manga). Satu badge per kartu di UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Kr,
    Cn,
    Jp,
}

impl Origin {
    pub fn from_mangadex_language(lang: &str) -> Option<Self> {
        match lang {
            "ko" => Some(Origin::Kr),
            "zh" => Some(Origin::Cn),
            "ja" => Some(Origin::Jp),
            _ => None, // bahasa asal lain (mis. en) — difilter di katalog
        }
    }

    /// Nilai `originalLanguage[]` untuk query MangaDex.
    pub fn mangadex_language(self) -> &'static str {
        match self {
            Origin::Kr => "ko",
            Origin::Cn => "zh",
            Origin::Jp => "ja",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PublicationStatus {
    Ongoing,
    Completed,
    Hiatus,
    Cancelled,
}

impl PublicationStatus {
    pub fn from_mangadex(status: &str) -> Self {
        match status {
            "completed" => PublicationStatus::Completed,
            "hiatus" => PublicationStatus::Hiatus,
            "cancelled" => PublicationStatus::Cancelled,
            _ => PublicationStatus::Ongoing, // "ongoing" + nilai tak dikenal
        }
    }
}

/// Kartu judul di katalog / hasil pencarian. Sama dengan `Title` di TS.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleSummary {
    pub id: String,
    pub title: String,
    /// SELALU lewat proxy server (`/api/cover/{id}`), bukan CDN langsung
    /// (kontrak frontend QA-04). Lihat `controllers/pages.rs`.
    pub cover_url: String,
    pub origin: Origin,
    pub status: PublicationStatus,
    /// Rating 0-10; null sampai `/statistics/manga` di-wire (TODO).
    pub rating: Option<f32>,
    /// Chapter terbaru (angka desimal sebagai string); null bila belum
    /// dihitung dari feed (TODO — mahal untuk daftar katalog).
    pub latest_chapter: Option<String>,
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Detail satu judul (GET /api/titles/{id}).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleDetail {
    #[serde(flatten)]
    pub summary: TitleSummary,
    pub authors: Vec<String>,
    pub artists: Vec<String>,
    /// Tahun terbit pertama, bila ada.
    pub year: Option<u16>,
    /// Kredit wajib (Acceptable Use MangaDex): tampilkan di halaman detail.
    pub mangadex_url: String,
}

/// Satu chapter hasil ChapterResolver. Sama dengan `Chapter` di TS, plus
/// field banner/fallback (additive — lihat header file ini).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterItem {
    pub id: String,
    /// Nomor chapter sebagai string desimal ("138", "12.5"); "" bila
    /// oneshot (chapter == null di MangaDex).
    pub number: String,
    pub title: String,
    /// Bahasa chapter yang DIKEMBALIKAN (served). Bila berbeda dari yang
    /// diminta, `banner` menjelaskan alasannya.
    pub language: String,
    /// true bila chapter ini HANYA tautan resmi (externalUrl) di semua
    /// bahasa — tidak bisa dibaca di dalam situs.
    pub external_only: bool,
    /// Bahasa yang diminta user (query `lang=`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language_requested: Option<String>,
    /// true bila `language` != bahasa yang diminta.
    #[serde(default)]
    pub language_mismatch: bool,
    /// Pesan banner (Indonesia) bila ada fallback bahasa / external-only.
    /// Frontend menampilkannya di reader; JANGAN auto-redirect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    /// URL resmi penerbit — HANYA untuk tombol eksplisit "Buka di Situs
    /// Resmi". Frontend TIDAK BOLEH window.open otomatis dari field ini.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_url: Option<String>,
    /// Jumlah halaman hosted; 0 bila external-only.
    pub pages: u32,
}

/// Respons daftar chapter: sudah ter-dedupe per nomor chapter.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterListResponse {
    pub manga_id: String,
    pub language_requested: String,
    pub chapters: Vec<ChapterItem>,
    /// Persentase chapter yang hosted (metrik kualitas katalog).
    pub hosted_percentage: f32,
}

/// Halaman reader — daftar URL halaman SATU chapter (endpoint alias
/// `/api/chapters/{id}/pages`). Frontend kanonik memakai `/api/page/...`
/// per halaman (progresif); endpoint ini dipertahankan sebagai alias
/// rancangan awal (lihat docs/API_CONTRACT.md §9).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterPagesResponse {
    pub chapter_id: String,
    /// "saver" (default, Hemat Data) atau "full".
    pub quality: String,
    /// URL halaman — lewat proxy `/api/page/{chapterId}/{index}` agar
    /// klien tidak pernah fetch CDN langsung (QA-04). Bukan URL
    /// mangadex.network mentah.
    pub pages: Vec<String>,
    pub total_pages: usize,
}
