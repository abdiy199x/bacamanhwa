//! Seed development — `database/seeds/dev_seed.rs`.
//!
//! HANYA untuk dev (SQLite / Postgres lokal). JANGAN pernah dijalankan di
//! production.
//!
//! Data 100% fiktif: ID MangaDex di bawah ini adalah UUID sintetis yang
//! TIDAK menunjuk judul/chapter nyata, dan judulnya dikarang
//! ("Manga Contoh A/B (fiksi)"). Tidak ada konten berhak cipta di sini.
//!
//! Cara pakai:
//! 1. Buat hash bcrypt untuk password demo, mis. lewat aplikasi:
//!    `DEV_SEED_PASSWORD_HASH='$2b$12$...' cargo run --bin seed-dev`
//!    (hash JANGAN ditulis di file ini / di-commit).
//! 2. Jalankan seeder setelah `laravel migrate`.
//!
//! Seed ini idempotent (semua PK dibuat tetap + `ON CONFLICT DO NOTHING`)
//! sehingga aman dijalankan berulang kali.

use std::env;

/// Hash bcrypt password akun demo, diambil dari environment.
/// Sengaja TIDAK ada nilai default: seed harus gagal dengan pesan jelas
/// daripada menulis hash palsu ke database.
fn demo_password_hash() -> String {
    env::var("DEV_SEED_PASSWORD_HASH").expect(
        "DEV_SEED_PASSWORD_HASH belum di-set. Buat hash bcrypt untuk password demo \
         (mis. \"demo1234\") lewat aplikasi, lalu jalankan seeder dengan env tersebut.",
    )
}

/// SQL seed. Placeholder `{password_hash}` diganti di [`seed_sql`] setelah
/// hash di-escape untuk literal SQL (tanda `'` digandakan).
const SEED_SQL_TEMPLATE: &str = r#"
-- Akun demo (ID tetap supaya seed bisa dijalankan ulang).
INSERT INTO users (id, name, email, password_hash, preferred_language)
VALUES ('a0000000-0000-4000-8000-000000000001', 'Pengguna Demo', 'demo@bacamanhua.dev', '{password_hash}', 'id')
ON CONFLICT (email) DO NOTHING;

-- Dua bookmark untuk manga fiktif.
INSERT INTO bookmarks (id, user_id, manga_id)
VALUES
    ('b0000000-0000-4000-8000-000000000001', 'a0000000-0000-4000-8000-000000000001', '11111111-1111-4111-8111-111111111111'),
    ('b0000000-0000-4000-8000-000000000002', 'a0000000-0000-4000-8000-000000000001', '22222222-2222-4222-8222-222222222222')
ON CONFLICT (user_id, manga_id) DO NOTHING;

-- Satu koleksi contoh beserta isinya.
INSERT INTO collections (id, user_id, name, description, is_public)
VALUES ('c0000000-0000-4000-8000-000000000001', 'a0000000-0000-4000-8000-000000000001', 'Koleksi Contoh', 'Koleksi contoh untuk dev — bukan data nyata.', FALSE)
ON CONFLICT (user_id, name) DO NOTHING;

INSERT INTO collection_items (id, collection_id, manga_id, position)
VALUES
    ('c0000000-0000-4000-8000-000000000011', 'c0000000-0000-4000-8000-000000000001', '11111111-1111-4111-8111-111111111111', 0),
    ('c0000000-0000-4000-8000-000000000012', 'c0000000-0000-4000-8000-000000000001', '22222222-2222-4222-8222-222222222222', 1)
ON CONFLICT (collection_id, manga_id) DO NOTHING;

-- Cache metadata untuk manga fiktif (judul dikarang, payload minimal).
INSERT INTO manga_metadata_cache (manga_id, title, original_language, status, cover_filename, payload, expires_at)
VALUES
    ('11111111-1111-4111-8111-111111111111', 'Manga Contoh A (fiksi)', 'ko', 'ongoing', NULL, '{"title": "Manga Contoh A (fiksi)", "tags": ["action", "fantasy"]}', now() + INTERVAL '6 hours'),
    ('22222222-2222-4222-8222-222222222222', 'Manga Contoh B (fiksi)', 'zh', 'completed', NULL, '{"title": "Manga Contoh B (fiksi)", "tags": ["drama"]}', now() + INTERVAL '6 hours')
ON CONFLICT (manga_id) DO NOTHING;

-- Cache metadata chapter fiktif: satu hosted (id), satu hanya-external (en).
INSERT INTO chapter_metadata_cache (chapter_id, manga_id, volume, chapter_number, title, language, pages, external_url, published_at, expires_at)
VALUES
    ('33333333-3333-4333-8333-333333333333', '11111111-1111-4111-8111-111111111111', '1', '1', 'Chapter Contoh 1', 'id', 12, NULL, now() - INTERVAL '1 day', now() + INTERVAL '15 minutes'),
    ('44444444-4444-4444-8444-444444444444', '11111111-1111-4111-8111-111111111111', '1', '2', 'Chapter Contoh 2', 'en', 0, 'https://example.com/penerbit-resmi/contoh-2', now() - INTERVAL '1 day', now() + INTERVAL '15 minutes')
ON CONFLICT (chapter_id) DO NOTHING;

-- Progres baca: (1) normal id -> id; (2) contoh FALLBACK id -> en,
-- supaya banner "ditampilkan dalam bahasa Inggris ..." bisa diuji di dev.
INSERT INTO reading_progress (id, user_id, manga_id, chapter_id, chapter_number, page_index, page_count, language_requested, language_served, is_external, external_url)
VALUES
    ('d0000000-0000-4000-8000-000000000001', 'a0000000-0000-4000-8000-000000000001', '11111111-1111-4111-8111-111111111111', '33333333-3333-4333-8333-333333333333', '1', 3, 12, 'id', 'id', FALSE, NULL),
    ('d0000000-0000-4000-8000-000000000002', 'a0000000-0000-4000-8000-000000000001', '11111111-1111-4111-8111-111111111111', '44444444-4444-4444-8444-444444444444', '2', 0, NULL, 'id', 'en', TRUE, 'https://example.com/penerbit-resmi/contoh-2')
ON CONFLICT (user_id, manga_id, chapter_id) DO NOTHING;

-- Riwayat "terakhir dibaca" untuk manga fiktif pertama.
INSERT INTO reading_history (id, user_id, manga_id, chapter_id, chapter_number, page_index, language_served, is_external)
VALUES ('d0000000-0000-4000-8000-000000000011', 'a0000000-0000-4000-8000-000000000001', '11111111-1111-4111-8111-111111111111', '33333333-3333-4333-8333-333333333333', '1', 3, 'id', FALSE)
ON CONFLICT (user_id, manga_id) DO NOTHING;
"#;

/// Menghasilkan SQL seed lengkap dengan hash password demo.
///
/// Catatan: fungsi ini hanya menyiapkan SQL. Eksekusi ke database dilakukan
/// oleh runner seeder Laravel Rust (belum ada saat dokumen ini ditulis —
/// lihat "Yang masih terbuka" di `database/README.md`).
pub fn seed_sql() -> String {
    let hash = demo_password_hash();
    // Escape untuk literal SQL: gandakan tanda petik tunggal.
    let escaped = hash.replace('\'', "''");
    SEED_SQL_TEMPLATE.replace("{password_hash}", &escaped)
}
