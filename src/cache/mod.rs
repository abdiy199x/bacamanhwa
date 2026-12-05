//! Cache — in-memory (proses ini) + TTL per jenis data.
//!
//! TTL (lihat juga `src/config.rs`):
//! | Data            | TTL           | Alasan                                |
//! |-----------------|---------------|---------------------------------------|
//! | Katalog         | 20 mnt        | 15-30 mnt; berubah cukup sering       |
//! | Detail manga    | 3 jam         | 1-6 jam; relatif stabil               |
//! | Tag             | 24 jam        | Tag MangaDex stabil (UUID)            |
//! | Feed chapter    | 12 mnt        | 10-15 mnt; chapter baru bisa muncul   |
//! | At-home server  | **10 mnt MAKS** | `baseUrl` sementara (~15 mnt) & geo- |
//! |                 |               | optimized — JANGAN cache lebih lama   |
//!
//! Redis adalah cache utama di production (lihat TODO di bawah); cache
//! in-memory ini adalah fallback yang selalu tersedia dan cukup untuk
//! single-instance. Bila Redis mati, tabel `cache_entries` (DB) adalah
//! fallback kedua — lihat `src/models/cache_entry.rs`.
//!
//! Single-flight: `KeyedMutex` — sebelum memanggil upstream, handler
//! mengunci mutex per cache key; request kedua untuk key yang sama menunggu,
//! lalu membaca hasil dari cache. Ini mencegah stampede saat katalog
//! populer kedaluwarsa bersamaan.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};

use serde::{de::DeserializeOwned, Serialize};

#[derive(Debug)]
struct Entry {
    payload: serde_json::Value,
    expires_at: Instant,
}

/// Cache in-memory dengan TTL. Payload disimpan sebagai JSON agar satu
/// struktur bisa dipakai semua jenis data.
#[derive(Debug)]
pub struct MemoryCache {
    entries: RwLock<HashMap<String, Entry>>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
        }
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let entries = self.entries.read().await;
        let entry = entries.get(key)?;
        if Instant::now() >= entry.expires_at {
            return None; // kedaluwarsa — dibersihkan oleh cleanup job
        }
        serde_json::from_value(entry.payload.clone()).ok()
    }

    pub async fn set_json<T: Serialize>(
        &self,
        key: &str,
        value: &T,
        ttl: Duration,
    ) {
        let payload = match serde_json::to_value(value) {
            Ok(v) => v,
            Err(err) => {
                tracing::error!("gagal serialisasi cache key={key}: {err}");
                return;
            }
        };
        let mut entries = self.entries.write().await;
        entries.insert(
            key.to_string(),
            Entry {
                payload,
                expires_at: Instant::now() + ttl,
            },
        );
    }

    /// Hapus entri kedaluwarsa. Dipanggil job `cleanup_cache`.
    pub async fn remove_expired(&self) -> usize {
        let mut entries = self.entries.write().await;
        let before = entries.len();
        entries.retain(|_, e| Instant::now() < e.expires_at);
        before - entries.len()
    }

    /// Hapus satu key (mis. setelah takedown / konten dihapus MangaDex).
    pub async fn invalidate(&self, key: &str) {
        self.entries.write().await.remove(key);
    }
}

/// Mutex per key untuk single-flight. `get()` mengembalikan Arc Mutex yang
/// sama untuk key yang sama; pemanggil mengunci Arc itu selama panggilan
/// upstream, lalu melepasnya setelah hasil masuk cache.
#[derive(Debug)]
pub struct KeyedMutex {
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl KeyedMutex {
    pub fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
        }
    }

    pub async fn get(&self, key: &str) -> Arc<Mutex<()>> {
        let mut locks = self.locks.lock().await;
        locks
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}

// TODO (production): implementasi `RedisCache` dengan TTL yang sama dan
// trait `Cache` bersama, agar beberapa instance berbagi cache + single-
// flight (gunakan SET NX + expiry Redis). Sampai saat itu, jalankan SATU
// instance saja atau terima cache hit-rate lebih rendah per instance.
// JANGAN menaikkan TTL at-home di atas 10 menit di implementasi mana pun.
