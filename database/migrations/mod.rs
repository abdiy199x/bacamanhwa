//! Registry migrasi database Baca Manhua.
//!
//! Semua migrasi tinggal di `database/migrations/` dan ikut terkompilasi ke
//! binary (konvensi Laravel Rust). Dijalankan dengan `laravel migrate` saat
//! deploy; rollback dengan `laravel migrate:rollback`.
//!
//! Setiap migrasi mengimplementasikan [`Migration`] dengan SQL `up` dan
//! `down`. SQL ditulis untuk **PostgreSQL 13+** (production). SQLite hanya
//! untuk dev — lihat `database/README.md` untuk daftar perbedaan dialek.
//!
//! Urutan di [`MIGRATIONS`] adalah urutan eksekusi dan TIDAK BOLEH diubah:
//! migrasi baru selalu ditambahkan di akhir dengan nomor versi baru.

pub mod m2026_12_05_000001_create_users;
pub mod m2026_12_05_000002_create_sessions;
pub mod m2026_12_05_000003_create_bookmarks;
pub mod m2026_12_05_000004_create_collections;
pub mod m2026_12_05_000005_create_reading_progress;
pub mod m2026_12_05_000006_create_reading_history;
pub mod m2026_12_05_000007_create_manga_metadata_cache;
pub mod m2026_12_05_000008_create_chapter_metadata_cache;
pub mod m2026_12_05_000009_create_translation_cache;

/// Kontrak satu migrasi: SQL naik (`up`) dan SQL turun (`down`).
///
/// `down` harus mengembalikan database ke keadaan sebelum `up` dijalankan.
/// Untuk tabel, itu berarti `DROP TABLE` (dalam urutan terbalik jika satu
/// migrasi membuat lebih dari satu tabel).
pub trait Migration {
    /// Versi migrasi, format `YYYY_MM_DD_NNNNNN` (unik, menaik).
    fn version(&self) -> &'static str;

    /// Nama pendek migrasi, mis. `create_users`.
    fn name(&self) -> &'static str;

    /// SQL yang dijalankan `laravel migrate`.
    fn up_sql(&self) -> &'static str;

    /// SQL yang dijalankan `laravel migrate:rollback`.
    fn down_sql(&self) -> &'static str;
}

/// Daftar migrasi dalam urutan eksekusi. JANGAN ubah urutan yang sudah ada.
pub const MIGRATIONS: &[&dyn Migration] = &[
    &m2026_12_05_000001_create_users::CreateUsers,
    &m2026_12_05_000002_create_sessions::CreateSessions,
    &m2026_12_05_000003_create_bookmarks::CreateBookmarks,
    &m2026_12_05_000004_create_collections::CreateCollections,
    &m2026_12_05_000005_create_reading_progress::CreateReadingProgress,
    &m2026_12_05_000006_create_reading_history::CreateReadingHistory,
    &m2026_12_05_000007_create_manga_metadata_cache::CreateMangaMetadataCache,
    &m2026_12_05_000008_create_chapter_metadata_cache::CreateChapterMetadataCache,
    &m2026_12_05_000009_create_translation_cache::CreateTranslationCache,
];
