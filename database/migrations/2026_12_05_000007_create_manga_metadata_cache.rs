//! Migrasi `2026_12_05_000007_create_manga_metadata_cache` — tabel
//! `manga_metadata_cache`.
//!
//! Cache metadata judul dari `GET /manga/{id}` (fallback bila Redis mati;
//! Redis tetap cache utama). Satu baris per manga.
//!
//! Yang disimpan: ID MangaDex, judul, bahasa asli, status, nama file
//! cover, dan `payload` JSONB berisi data ternormalisasi (judul alternatif,
//! tag, ID author/artist). Yang TIDAK PERNAH disimpan di sini:
//! byte gambar, URL halaman chapter, `baseUrl` at-home, atau kredensial.
//! URL cover dibangun saat dibaca dari `cover_filename`:
//! `https://uploads.mangadex.org/covers/{manga_id}/{cover_filename}`.
//!
//! TTL: detail manga 1–6 jam (lihat rancangan backend §6). Baris yang
//! `expires_at`-nya lewat dihapus job cleanup; cache basi juga boleh
//! ditimpa langsung oleh `INSERT ... ON CONFLICT (manga_id) DO UPDATE`.

use super::Migration;

/// Migrasi `2026_12_05_000007_create_manga_metadata_cache`.
pub struct CreateMangaMetadataCache;

impl Migration for CreateMangaMetadataCache {
    fn version(&self) -> &'static str {
        "2026_12_05_000007"
    }

    fn name(&self) -> &'static str {
        "create_manga_metadata_cache"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE manga_metadata_cache (
    manga_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    original_language VARCHAR(10) NULL,
    status VARCHAR(20) NULL,
    cover_filename TEXT NULL,
    payload JSONB NOT NULL,
    fetched_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT manga_metadata_cache_manga_id_check CHECK (char_length(manga_id) = 36),
    CONSTRAINT manga_metadata_cache_status_check
        CHECK (status IS NULL OR status IN ('ongoing', 'completed', 'hiatus', 'cancelled'))
);

CREATE INDEX manga_metadata_cache_expires_at_idx ON manga_metadata_cache (expires_at);
CREATE INDEX manga_metadata_cache_status_idx ON manga_metadata_cache (status);
CREATE INDEX manga_metadata_cache_original_language_idx ON manga_metadata_cache (original_language);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS manga_metadata_cache;"
    }
}
