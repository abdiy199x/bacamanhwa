//! Migrasi `2026_12_05_000003_create_bookmarks` — tabel `bookmarks`.
//!
//! Bookmark = "ikuti judul ini". Satu baris per (pengguna, manga).
//! `manga_id` adalah UUID MangaDex dari judul tersebut — HANYA ID yang
//! disimpan, bukan judul/cover/gambar. Metadata judul tinggal di
//! `manga_metadata_cache` (atau diambil ulang dari MangaDex bila cache
//! sudah kedaluwarsa).

use super::Migration;

/// Migrasi `2026_12_05_000003_create_bookmarks`.
pub struct CreateBookmarks;

impl Migration for CreateBookmarks {
    fn version(&self) -> &'static str {
        "2026_12_05_000003"
    }

    fn name(&self) -> &'static str {
        "create_bookmarks"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE bookmarks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    manga_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT bookmarks_user_manga_unique UNIQUE (user_id, manga_id),
    CONSTRAINT bookmarks_manga_id_check CHECK (char_length(manga_id) = 36)
);

CREATE INDEX bookmarks_user_id_created_at_idx ON bookmarks (user_id, created_at DESC);
CREATE INDEX bookmarks_manga_id_idx ON bookmarks (manga_id);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS bookmarks;"
    }
}
