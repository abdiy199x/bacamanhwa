//! Migrasi `2026_12_05_000002_create_sessions` — tabel `sessions`.
//!
//! Sesi login berbasis cookie (konvensi Laravel: `id` string, `payload`
//! terenkripsi, `last_activity` berupa Unix timestamp). Cookie:
//! `HttpOnly, Secure, SameSite=Lax` (lihat rancangan backend §7).
//!
//! `payload` berisi data sesi Laravel yang sudah dienkripsi aplikasi —
//! BUKAN token MangaDex, BUKAN kredensial. Baris sesi yang sudah lama
//! tidak aktif dibersihkan oleh job cleanup (lihat
//! `database/maintenance/cleanup.sql`).

use super::Migration;

/// Migrasi `2026_12_05_000002_create_sessions`.
pub struct CreateSessions;

impl Migration for CreateSessions {
    fn version(&self) -> &'static str {
        "2026_12_05_000002"
    }

    fn name(&self) -> &'static str {
        "create_sessions"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE sessions (
    id VARCHAR(255) PRIMARY KEY,
    user_id UUID NULL REFERENCES users(id) ON DELETE CASCADE,
    ip_address VARCHAR(45) NULL,
    user_agent TEXT NULL,
    payload TEXT NOT NULL,
    last_activity INTEGER NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX sessions_user_id_idx ON sessions (user_id);
CREATE INDEX sessions_last_activity_idx ON sessions (last_activity);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS sessions;"
    }
}
