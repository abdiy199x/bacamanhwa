//! Job CleanupCache — hapus entri cache in-memory yang kedaluwarsa.
//! Dijalankan berkala (mis. tiap 10 menit). Penting untuk at-home:
//! entri `athome:*` yang kedaluwarsa harus hilang supaya tidak ada yang
//! memakai baseUrl basi.
//!
//! TODO: bila Redis / tabel cache_entries dipakai, bersihkan juga di sana
//! (Redis: biarkan expiry otomatis; DB: DELETE WHERE expires_at < now()).

use crate::state::AppState;

pub async fn run(state: &AppState) {
    let removed = state.cache.remove_expired().await;
    if removed > 0 {
        tracing::info!("CleanupCache: {removed} entri kedaluwarsa dihapus");
    }
}
