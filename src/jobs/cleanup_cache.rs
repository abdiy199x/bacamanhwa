//! Job CleanupCache — hapus entri cache in-memory yang kedaluwarsa.
//! Dijalankan berkala (mis. tiap 10 menit). Penting untuk at-home:
//! entri `athome:*` yang kedaluwarsa harus hilang supaya tidak ada yang
//! memakai baseUrl basi.
//!
//! Entri translate (`mt:*`, `page-mt:*`, `page-mt-status:*`) ikut
//! terhapus di sini karena memakai MemoryCache yang sama dengan TTL
//! 30 hari — `remove_expired()` tidak membedakan jenis kunci.
//!
//! TODO: bila Redis / tabel cache_entries dipakai, bersihkan juga di sana
//! (Redis: biarkan expiry otomatis; DB: DELETE WHERE expires_at < now()).
//! TODO (translate, butuh sqlx): hapus baris `translation_cache` /
//! `translation_page_cache` yang `expires_at`-nya lewat, file gambar
//! hasil translate yang `translated_image_expires_at`-nya lewat (7 hari),
//! dan `translation_usage_daily` yang lebih dari 90 hari. Sampai sqlx
//! di-wire, tidak ada baris DB translate yang bisa menumpuk karena
//! `TranslationService` belum menulis ke Postgres sama sekali.

use crate::state::AppState;

pub async fn run(state: &AppState) {
    let removed = state.cache.remove_expired().await;
    if removed > 0 {
        tracing::info!("CleanupCache: {removed} entri kedaluwarsa dihapus");
    }
}
