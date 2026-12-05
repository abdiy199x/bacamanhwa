//! Migrasi `2026_12_05_000004_create_collections` — tabel `collections`
//! dan `collection_items`.
//!
//! Koleksi buatan pengguna (mis. "Favorit", "Mau Dibaca", "Dungeon").
//! Satu koleksi berisi banyak manga; satu manga boleh ada di banyak
//! koleksi. `position` mengatur urutan manual di dalam koleksi.
//!
//! Seperti bookmark, `collection_items` hanya menyimpan `manga_id`
//! (UUID MangaDex) — bukan metadata judul. `note` adalah catatan bebas
//! pengguna, bukan konten berhak cipta.

use super::Migration;

/// Migrasi `2026_12_05_000004_create_collections`.
pub struct CreateCollections;

impl Migration for CreateCollections {
    fn version(&self) -> &'static str {
        "2026_12_05_000004"
    }

    fn name(&self) -> &'static str {
        "create_collections"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE collections (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    description TEXT NULL,
    is_public BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT collections_user_name_unique UNIQUE (user_id, name)
);

CREATE INDEX collections_user_id_idx ON collections (user_id);

CREATE TABLE collection_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    collection_id UUID NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    manga_id TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    note TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT collection_items_collection_manga_unique UNIQUE (collection_id, manga_id),
    CONSTRAINT collection_items_manga_id_check CHECK (char_length(manga_id) = 36),
    CONSTRAINT collection_items_position_check CHECK (position >= 0)
);

CREATE INDEX collection_items_collection_position_idx ON collection_items (collection_id, position);
CREATE INDEX collection_items_manga_id_idx ON collection_items (manga_id);
"#
    }

    fn down_sql(&self) -> &'static str {
        r#"
DROP TABLE IF EXISTS collection_items;
DROP TABLE IF EXISTS collections;
"#
    }
}
