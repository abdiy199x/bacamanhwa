-- Baca Manhua — cache_entries (fallback cache DB) — REFERENSI SQL
-- ==========================================================================
-- KANONIK: migrasi database adalah file Rust di database/migrations/
-- (Dona): 000001 users, 000002 sessions, 000003 bookmarks,
-- 000004 collections, 000005 reading_progress, 000006 reading_history,
-- 000007 manga_metadata_cache, 000008 chapter_metadata_cache.
-- JANGAN menjalankan file ini berdampingan tanpa koordinasi dengan Dona —
-- tabel users/bookmarks/reading_history SUDAH ada di migrasi Rust tersebut.
--
-- File ini hanya mendefinisikan SATU tabel tambahan milik backend:
-- `cache_entries` — fallback cache generik bila Redis mati. Bila Dona
-- memutuskan manga/chapter_metadata_cache sudah mencakup kebutuhan ini,
-- hapus file ini dan pakai tabel tersebut (TTL at-home tetap maks 10 mnt).
-- PostgreSQL production; SQLite dev memakai SQL yang sama sejauh didukung.
-- ==========================================================================

-- Fallback cache bila Redis mati. JANGAN simpan at-home baseUrl di sini
-- lebih dari 10 menit (aplikasi yang menegakkan TTL, bukan DB).
CREATE TABLE IF NOT EXISTS cache_entries (
    key TEXT PRIMARY KEY,
    payload JSONB NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cache_expires ON cache_entries(expires_at);
