-- ============================================================================
-- Cleanup / retensi database Baca Manhua
-- ============================================================================
-- Dijalankan oleh job scheduler (Laravel Rust) SETIAP HARI pukul 03:00 WIB,
-- saat trafik rendah. Semua statement idempotent dan aman dijalankan ulang.
-- JANGAN jalankan file ini manual di production tanpa koordinasi — pakai job
-- `CleanupReadingHistory` / `CleanupExpiredCache` / `CleanupSessions`
-- di `src/jobs/` (lihat catatan penjadwalan di `database/README.md`).
--
-- Yang TIDAK PERNAH dihapus oleh job ini:
--   * users, bookmarks, collections, collection_items
--   * reading_progress (progres baca dipertahankan selama akun ada)
-- ============================================================================

-- 1) Riwayat baca: retensi 90 hari.
--    Hapus penunjuk "terakhir dibaca" yang sudah > 90 hari tidak disentuh.
--    Satu baris per (user, manga); progres per chapter tetap aman di
--    reading_progress.
DELETE FROM reading_history
WHERE updated_at < now() - INTERVAL '90 days';

-- 2) Cache metadata manga yang kedaluwarsa (TTL normal 1-6 jam).
--    Aman dihapus kapan saja: data bisa diambil ulang dari MangaDex.
DELETE FROM manga_metadata_cache
WHERE expires_at < now();

-- 3) Cache metadata chapter yang kedaluwarsa (TTL normal 10-15 menit).
DELETE FROM chapter_metadata_cache
WHERE expires_at < now();

-- 4) Sesi yang sudah > 30 hari tidak aktif.
--    `last_activity` adalah Unix timestamp (detik), konvensi tabel sessions
--    Laravel. 30 hari = 30 * 24 * 3600 detik.
DELETE FROM sessions
WHERE last_activity < extract(epoch FROM now())::bigint - 2592000;
