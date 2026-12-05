//! Migrasi `2026_12_05_000005_create_reading_progress` — tabel
//! `reading_progress`.
//!
//! Posisi baca per chapter, satu baris per (pengguna, manga, chapter).
//! Ini tabel yang dipakai endpoint `POST /api/history/progress` dan
//! menjadi sumber data "Lanjutkan Membaca" per chapter.
//!
//! # Kontrak dengan ChapterResolver (`services/chapter_resolver.rs`)
//!
//! Resolver mengembalikan `Chapter { id, number, title,
//! language_requested, language_served, is_external, external_url, pages }`.
//! Tabel ini menyimpan hasil itu apa adanya:
//!
//! - `language_requested` — bahasa yang diminta pengguna (preferensi
//!   pengguna / parameter `lang`, mis. `id`).
//! - `language_served` — bahasa chapter yang akhirnya ditampilkan setelah
//!   fallback (mis. `en` bila versi `id` hanya `externalUrl`).
//! - Banner fallback di reader muncul bila dan hanya bila
//!   `language_served <> language_requested`.
//! - `is_external` / `external_url` — chapter hanya tautan resmi penerbit
//!   (`pages = 0`); reader menampilkan panel penjelasan, BUKAN membuka
//!   situs penerbit otomatis.
//!
//! # Semantik UPSERT
//!
//! Kunci konflik adalah `UNIQUE (user_id, manga_id, chapter_id)`.
//! Tulis progres dengan `INSERT ... ON CONFLICT ... DO UPDATE` (lihat
//! contoh di `database/README.md`). Klausa `WHERE` pada `DO UPDATE`
//! mencegah regresi: posisi lama yang lebih jauh tidak ditimpa oleh
//! laporan halaman yang lebih awal. Reset eksplisit ("baca ulang dari
//! awal") harus lewat endpoint tersendiri, bukan lewat laporan progres
//! biasa.
//!
//! # Konvensi halaman
//!
//! `page_index` 0-based: halaman pertama = 0, halaman terakhir =
//! `page_count - 1`. `page_count` NULL berarti jumlah halaman belum
//! diketahui (mis. chapter eksternal).

use super::Migration;

/// Migrasi `2026_12_05_000005_create_reading_progress`.
pub struct CreateReadingProgress;

impl Migration for CreateReadingProgress {
    fn version(&self) -> &'static str {
        "2026_12_05_000005"
    }

    fn name(&self) -> &'static str {
        "create_reading_progress"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE reading_progress (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    manga_id TEXT NOT NULL,
    chapter_id TEXT NOT NULL,
    chapter_number TEXT NULL,
    chapter_number_num NUMERIC GENERATED ALWAYS AS (
        CASE WHEN chapter_number ~ '^[0-9]+(\.[0-9]+)?$'
             THEN chapter_number::numeric ELSE NULL END
    ) STORED,
    page_index INTEGER NOT NULL DEFAULT 0,
    page_count INTEGER NULL,
    language_requested VARCHAR(10) NOT NULL,
    language_served VARCHAR(10) NOT NULL,
    is_external BOOLEAN NOT NULL DEFAULT FALSE,
    external_url TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT reading_progress_user_manga_chapter_unique UNIQUE (user_id, manga_id, chapter_id),
    CONSTRAINT reading_progress_manga_id_check CHECK (char_length(manga_id) = 36),
    CONSTRAINT reading_progress_chapter_id_check CHECK (char_length(chapter_id) = 36),
    CONSTRAINT reading_progress_page_index_check CHECK (page_index >= 0),
    CONSTRAINT reading_progress_page_count_check CHECK (page_count IS NULL OR page_count > 0),
    CONSTRAINT reading_progress_page_within_count_check CHECK (page_count IS NULL OR page_index < page_count),
    CONSTRAINT reading_progress_language_check
        CHECK (char_length(language_requested) >= 2 AND char_length(language_served) >= 2)
);

CREATE INDEX reading_progress_user_manga_updated_idx ON reading_progress (user_id, manga_id, updated_at DESC);
CREATE INDEX reading_progress_user_updated_idx ON reading_progress (user_id, updated_at DESC);
CREATE INDEX reading_progress_manga_chapter_idx ON reading_progress (manga_id, chapter_id);
CREATE INDEX reading_progress_manga_chapter_num_idx ON reading_progress (manga_id, chapter_number_num);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS reading_progress;"
    }
}
