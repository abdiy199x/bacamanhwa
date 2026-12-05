//! CacheEntry — fallback cache di DB bila Redis mati.
//! Cache utama: Redis (TODO) -> in-memory (src/cache/mod.rs) -> tabel ini.
//! Payload JSON; `expires_at` di-index agar cleanup job cepat.
//! JANGAN simpan at-home `baseUrl` di sini lebih dari 10 menit (TTL sama
//! seperti cache lain — lihat src/config.rs TTL_AT_HOME).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    /// Key, mis. `catalog:kr:latest:0:16`, `athome:{chapter_id}`.
    pub key: String,
    pub payload: serde_json::Value,
    pub expires_at: String, // ISO 8601
}
