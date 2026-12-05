//! Migrasi `2026_12_05_000001_create_users` — tabel `users`.
//!
//! Pengguna lokal Baca Manhua. TIDAK ada kredensial MangaDex di sini:
//! pembaca memakai API publik MangaDex tanpa login, jadi yang disimpan
//! hanyalah akun lokal aplikasi (nama, email, hash password bcrypt).
//!
//! Kolom `preferred_language` adalah bahasa baca default pengguna dan
//! menjadi `language_requested` awal yang dikirim ke ChapterResolver
//! (`services/chapter_resolver.rs`). Nilai: `id`, `en`, `ms`, dsb.

use super::Migration;

/// Migrasi `2026_12_05_000001_create_users`.
pub struct CreateUsers;

impl Migration for CreateUsers {
    fn version(&self) -> &'static str {
        "2026_12_05_000001"
    }

    fn name(&self) -> &'static str {
        "create_users"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL,
    password_hash TEXT NOT NULL,
    email_verified_at TIMESTAMPTZ NULL,
    remember_token VARCHAR(100) NULL,
    preferred_language VARCHAR(10) NOT NULL DEFAULT 'id',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_unique UNIQUE (email),
    CONSTRAINT users_preferred_language_check
        CHECK (char_length(preferred_language) >= 2 AND char_length(preferred_language) <= 10)
);

CREATE INDEX users_created_at_idx ON users (created_at);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS users;"
    }
}
