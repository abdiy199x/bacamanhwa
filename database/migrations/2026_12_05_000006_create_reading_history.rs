//! Migrasi `2026_12_05_000006_create_reading_history` — tabel
//! `reading_history`.
//!
//! "Terakhir dibaca" per judul: SATU baris per (pengguna, manga) yang
//! selalu menunjuk chapter terakhir yang dibuka pengguna untuk manga itu.
//! Inilah yang dipakai daftar "Lanjutkan Membaca" di beranda.
//!
//! Detail per chapter (posisi halaman tiap chapter) tinggal di
//! `reading_progress`; tabel ini hanya penunjuk terakhir per manga —
//! sesuai rancangan backend §7 (`UNIQUE(user_id, manga_id)`).
//!
//! # Retensi 90 hari
//!
//! Baris yang `updated_at`-nya lebih dari 90 hari dihapus oleh job
//! cleanup harian (lihat `database/maintenance/cleanup.sql`). Ini BUKAN
//! penghapusan progres baca: `reading_progress` dipertahankan selama
//! akun ada. Yang dihapus di sini hanyalah penunjuk "terakhir dibaca"
//! yang sudah lama tidak disentuh, supaya daftar riwayat tidak menumpuk
//! selamanya.

use super::Migration;

/// Migrasi `2026_12_05_000006_create_reading_history`.
pub struct CreateReadingHistory;

impl Migration for CreateReadingHistory {
    fn version(&self) -> &'static str {
        "2026_12_05_000006"
    }

    fn name(&self) -> &'static str {
        "create_reading_history"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE reading_history (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    manga_id TEXT NOT NULL,
    chapter_id TEXT NOT NULL,
    chapter_number TEXT NULL,
    page_index INTEGER NOT NULL DEFAULT 0,
    language_served VARCHAR(10) NOT NULL,
    is_external BOOLEAN NOT NULL DEFAULT FALSE,
    read_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT reading_history_user_manga_unique UNIQUE (user_id, manga_id),
    CONSTRAINT reading_history_manga_id_check CHECK (char_length(manga_id) = 36),
    CONSTRAINT reading_history_chapter_id_check CHECK (char_length(chapter_id) = 36),
    CONSTRAINT reading_history_page_index_check CHECK (page_index >= 0)
);

CREATE INDEX reading_history_user_updated_idx ON reading_history (user_id, updated_at DESC);
CREATE INDEX reading_history_manga_id_idx ON reading_history (manga_id);
CREATE INDEX reading_history_read_at_idx ON reading_history (read_at);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS reading_history;"
    }
}
