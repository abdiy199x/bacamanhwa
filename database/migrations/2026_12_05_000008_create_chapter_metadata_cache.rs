//! Migrasi `2026_12_05_000008_create_chapter_metadata_cache` — tabel
//! `chapter_metadata_cache`.
//!
//! Cache metadata chapter dari `GET /chapter/{id}` dan feed chapter
//! (`GET /manga/{id}/feed`). Satu baris per chapter. Dipakai ChapterResolver
//! untuk dedupe per `(volume, chapter)` dan skor fallback bahasa tanpa
//! memanggil MangaDex berulang kali.
//!
//! Yang disimpan: ID chapter + manga, volume, nomor chapter (string
//! desimal MangaDex — bisa `null` untuk oneshot), judul, bahasa,
//! jumlah halaman (`pages`), `external_url`, dan `published_at`.
//! Yang TIDAK PERNAH disimpan di sini: daftar nama file halaman,
//! `baseUrl` / token at-home, atau byte gambar. Data at-home
//! (`GET /at-home/server/{id}`) hanya tinggal di Redis dengan TTL
//! 10 menit dan TIDAK PERNAH masuk database — `baseUrl` bersifat
//! sementara (~15 menit) dan geo-optimized.
//!
//! `is_external` adalah kolom generated: `TRUE` bila `external_url`
//! tidak null, yaitu chapter yang hanya tautan resmi penerbit dan
//! tidak bisa dibaca di dalam situs.
//!
//! Sengaja TIDAK ada foreign key `manga_id` → `manga_metadata_cache`:
//! kedua tabel ini cache yang masa hidupnya independen — baris chapter
//! boleh bertahan meski cache manga-nya sudah dihapus, dan sebaliknya.
//! Konsistensi dijaga di lapisan aplikasi, bukan oleh FK.

use super::Migration;

/// Migrasi `2026_12_05_000008_create_chapter_metadata_cache`.
pub struct CreateChapterMetadataCache;

impl Migration for CreateChapterMetadataCache {
    fn version(&self) -> &'static str {
        "2026_12_05_000008"
    }

    fn name(&self) -> &'static str {
        "create_chapter_metadata_cache"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE chapter_metadata_cache (
    chapter_id TEXT PRIMARY KEY,
    manga_id TEXT NOT NULL,
    volume TEXT NULL,
    chapter_number TEXT NULL,
    chapter_number_num NUMERIC GENERATED ALWAYS AS (
        CASE WHEN chapter_number ~ '^[0-9]+(\.[0-9]+)?$'
             THEN chapter_number::numeric ELSE NULL END
    ) STORED,
    title TEXT NULL,
    language VARCHAR(10) NOT NULL,
    pages INTEGER NOT NULL DEFAULT 0,
    external_url TEXT NULL,
    is_external BOOLEAN GENERATED ALWAYS AS (external_url IS NOT NULL) STORED,
    published_at TIMESTAMPTZ NULL,
    fetched_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT chapter_metadata_cache_chapter_id_check CHECK (char_length(chapter_id) = 36),
    CONSTRAINT chapter_metadata_cache_manga_id_check CHECK (char_length(manga_id) = 36),
    CONSTRAINT chapter_metadata_cache_pages_check CHECK (pages >= 0)
);

CREATE INDEX chapter_metadata_cache_manga_chapter_num_idx ON chapter_metadata_cache (manga_id, chapter_number_num);
CREATE INDEX chapter_metadata_cache_manga_language_idx ON chapter_metadata_cache (manga_id, language);
CREATE INDEX chapter_metadata_cache_expires_at_idx ON chapter_metadata_cache (expires_at);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS chapter_metadata_cache;"
    }
}
