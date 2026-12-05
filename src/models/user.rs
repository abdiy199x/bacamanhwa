//! User lokal — auth/session bawaan Laravel Rust (TODO, lihat bawah).
//! User HANYA lokal; jangan simpan kredensial MangaDex pengguna.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String, // UUID
    pub name: String,
    pub email: String,
    /// Hash password (bcrypt/argon2 di blocking thread pool Tokio).
    /// TIDAK PERNAH diserialisasi ke respons API.
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub created_at: String, // ISO 8601
}

// TODO (Aldi + Awi): port ke #[model] User Laravel Rust + session cookie
// HttpOnly, Secure, SameSite=Lax (lihat .env.example SESSION_*).
// Sampai auth selesai, endpoint bookmarks/history mengembalikan 501
// (lihat controllers/bookmarks.rs) — JANGAN pakai header X-User-Id
// palsu sebagai auth di production.
