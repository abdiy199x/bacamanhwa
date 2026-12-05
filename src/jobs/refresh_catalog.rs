//! Job RefreshCatalog — warm katalog populer (per jam).
//! Memanaskan cache katalog + detail judul populer supaya request pertama
//! user tidak selalu kena upstream. Hanya memakai endpoint `/manga`
//! (bucket global 4/dtk); TIDAK menyentuh at-home.

use crate::config::TTL_CATALOG;
use crate::controllers::catalog::{BrowseQuery, BrowseResult};
use crate::services::mangadex::ListMangaParams;
use crate::state::AppState;

/// Jalankan sekali (dipanggil scheduler). Mengisi cache katalog untuk
/// tiap origin (kr/cn/jp) halaman pertama, 16 judul.
pub async fn run(state: &AppState) {
    for origin in ["kr", "cn", "jp"] {
        let params = ListMangaParams {
            title_query: None,
            original_languages: vec![match origin {
                "kr" => "ko".to_string(),
                "cn" => "zh".to_string(),
                _ => "ja".to_string(),
            }],
            included_tag_ids: vec![],
            status: None,
            sort: "followed".to_string(),
            limit: 16,
            offset: 0,
        };
        match state.mangadex.list_manga(&params).await {
            Ok(resp) => {
                let titles: Vec<crate::models::manga::TitleSummary> = resp
                    .data
                    .iter()
                    .filter_map(crate::services::catalog::to_title_summary)
                    .collect();
                let result = BrowseResult {
                    titles,
                    total: resp.total,
                };
                let key = format!("catalog:{origin}:::followed::0:16");
                state.cache.set_json(&key, &result, TTL_CATALOG).await;
                tracing::info!("RefreshCatalog: {origin} dihangatkan ({} judul)", result.titles.len());
            }
            Err(err) => {
                tracing::warn!("RefreshCatalog gagal untuk {origin}: {err}");
                // Gagal warm tidak fatal — request user tetap bisa jalan
                // (cache miss -> upstream). Jangan retry agresif di job.
            }
        }
    }
}

// Catatan: kunci cache di atas harus SAMA dengan yang dibangun
// `fetch_browse` di controllers/catalog.rs untuk query yang setara
// (origin, genre="", status="", sort=followed, q="", offset=0, limit=16).
// Bila format kunci berubah, ubah di kedua tempat — TODO: pindahkan
// pembangunan kunci ke satu fungsi bersama di cache/mod.rs.
#[allow(dead_code)]
fn _query_reference(_: BrowseQuery) {}
