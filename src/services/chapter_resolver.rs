//! ChapterResolver — INTI perbaikan global (bukan per judul).
//!
//! Masalah yang terbukti (dari riset Putri): feed bahasa pilihan untuk
//! Solo Leveling (en) = 24 chapter, 100% `externalUrl`, 0 hosted; feed
//! semua bahasa = 62 chapter dengan varian hosted (ka/pt-br/ms/hi/he).
//! `externalUrl` berarti chapter itu hanya tautan resmi — TIDAK BISA
//! dibaca via @Home.
//!
//! Algoritme (diterapkan ke SEMUA judul, di server, bukan di UI):
//! 1. Ambil feed bahasa pilihan dulu (paginasi limit=100).
//! 2. Bila ada nomor chapter yang hasilnya hanya `externalUrl`, ambil feed
//!    SEMUA bahasa untuk manga itu (satu panggilan tambahan, di-cache).
//! 3. Kelompokkan per (volume, chapter) — chapter adalah string desimal,
//!    bisa null (oneshot).
//! 4. Skor tiap varian, pilih satu per nomor chapter:
//!      hosted (externalUrl == null && pages > 0) : +100
//!      bahasa pilihan user                          : +10
//!      bahasa dekat: id +8, ms +7, en +6, pt-br +5, lain +1
//!      tie-breaker: publishAt terbaru.
//! 5. Bila TIDAK ADA varian hosted di bahasa apa pun: kembalikan entri
//!    `external_only=true, pages=0`. Reader menampilkan panel penjelasan
//!    DI DALAM situs, Prev/Next tetap aktif, keluar ke situs resmi HANYA
//!    bila user sengaja menekan tombolnya.
//!    JANGAN `window.open` otomatis. JANGAN iframe situs penerbit
//!    (biasanya diblokir X-Frame-Options/CSP).
//! 6. Bila bahasa yang disajikan != yang diminta, isi `banner` — contoh:
//!    "Chapter ini ditampilkan dalam Bahasa Melayu karena versi Indonesia
//!    hanya tautan resmi."
//!
//! Hasil resolver ini memperbaiki Solo Leveling (en: 16 chapter hosted
//! setelah fallback; id: 0 -> 25 chapter hosted) dan judul lain dengan
//! pola sama, tanpa daftar putih per judul.

use std::collections::HashMap;

use crate::errors::ApiError;
use crate::models::manga::ChapterItem;
use crate::services::mangadex::{MangaDexChapter, MangaDexClient};

/// Satu varian chapter dari feed (satu bahasa).
#[derive(Debug, Clone)]
pub struct ChapterVariant {
    pub id: String,
    pub volume: Option<String>,
    pub chapter: Option<String>,
    pub title: String,
    pub language: String,
    pub pages: u32,
    pub external_url: Option<String>,
    pub publish_at: String,
}

impl ChapterVariant {
    pub fn is_hosted(&self) -> bool {
        self.external_url.is_none() && self.pages > 0
    }
}

impl From<&MangaDexChapter> for ChapterVariant {
    fn from(ch: &MangaDexChapter) -> Self {
        let attr = ch.attributes.clone().unwrap_or_else(|| {
            crate::services::mangadex::ChapterAttributes {
                volume: None,
                chapter: None,
                title: None,
                translated_language: String::new(),
                external_url: None,
                pages: 0,
                publish_at: String::new(),
            }
        });
        Self {
            id: ch.id.clone(),
            volume: attr.volume,
            chapter: attr.chapter,
            title: attr.title.unwrap_or_default(),
            language: attr.translated_language,
            pages: attr.pages,
            external_url: attr.external_url,
            publish_at: attr.publish_at,
        }
    }
}

/// Urutan kedekatan bahasa bila bahasa pilihan tidak tersedia hosted.
/// Ini konfigurasi, bukan hardcode per judul.
fn language_proximity_score(lang: &str, preferred: &[String]) -> i32 {
    if preferred.iter().any(|p| p == lang) {
        return 10;
    }
    match lang {
        "id" => 8,
        "ms" => 7,
        "en" => 6,
        "pt-br" => 5,
        _ => 1,
    }
}

fn language_display_name(lang: &str) -> &'static str {
    match lang {
        "id" => "Bahasa Indonesia",
        "en" => "Bahasa Inggris",
        "ms" => "Bahasa Melayu",
        "pt-br" => "Bahasa Portugis (Brasil)",
        "pt" => "Bahasa Portugis",
        "ja" => "Bahasa Jepang",
        "ko" => "Bahasa Korea",
        "zh" => "Bahasa Mandarin",
        "ka" => "Bahasa Georgia",
        "hi" => "Bahasa Hindi",
        "he" => "Bahasa Ibrani",
        "es" => "Bahasa Spanyol",
        "fr" => "Bahasa Prancis",
        "de" => "Bahasa Jerman",
        "ru" => "Bahasa Rusia",
        "th" => "Bahasa Thailand",
        "vi" => "Bahasa Vietnam",
        _ => "bahasa lain",
    }
}

fn chapter_sort_key(chapter: &Option<String>) -> (u8, f64) {
    match chapter {
        Some(raw) => raw
            .trim()
            .parse::<f64>()
            .map(|n| (0u8, n))
            .unwrap_or((1u8, f64::MAX)), // tidak bisa diparse -> akhir
        None => (2u8, f64::MAX), // oneshot (null) -> paling akhir
    }
}

pub struct ChapterResolver<'a> {
    client: &'a MangaDexClient,
}

impl<'a> ChapterResolver<'a> {
    pub fn new(client: &'a MangaDexClient) -> Self {
        Self { client }
    }

    /// Ambil seluruh feed (paginasi sampai habis). `languages` kosong =
    /// semua bahasa.
    async fn fetch_all_feed(
        &self,
        manga_id: &str,
        languages: &[String],
    ) -> Result<Vec<ChapterVariant>, ApiError> {
        let mut out = Vec::new();
        let mut offset = 0u32;
        loop {
            let page = self
                .client
                .get_manga_feed(manga_id, languages, offset)
                .await?;
            let fetched = page.data.len() as u32;
            out.extend(page.data.iter().map(ChapterVariant::from));
            offset += fetched;
            // Berhenti bila halaman terakhir parsial atau total tercapai.
            if fetched == 0 || offset >= page.total as u32 || fetched < 100 {
                break;
            }
        }
        Ok(out)
    }

    /// Resolve daftar chapter untuk satu manga.
    /// `preferred` = bahasa pilihan user sesuai urutan, mis. ["id", "en"].
    pub async fn resolve(
        &self,
        manga_id: &str,
        preferred: &[String],
    ) -> Result<Vec<ChapterItem>, ApiError> {
        let preferred_feed = self.fetch_all_feed(manga_id, preferred).await?;

        // Nomor chapter yang di feed pilihan HANYA external -> perlu fallback.
        let needs_fallback = {
            let mut by_number: HashMap<String, bool> = HashMap::new();
            for v in &preferred_feed {
                let key = chapter_key(v);
                let hosted = by_number.entry(key).or_insert(false);
                if v.is_hosted() {
                    *hosted = true;
                }
            }
            by_number.values().any(|hosted| !*hosted)
        };

        let mut variants = preferred_feed;
        if needs_fallback {
            // Satu panggilan tambahan per manga (di-cache handler 12 mnt).
            let all_lang_feed = self.fetch_all_feed(manga_id, &[]).await?;
            variants.extend(all_lang_feed);
        }

        // Kelompokkan per (volume, chapter), pilih skor tertinggi.
        let mut best: HashMap<String, ChapterVariant> = HashMap::new();
        let mut best_score: HashMap<String, i32> = HashMap::new();
        for variant in variants {
            let key = chapter_key(&variant);
            let mut score = language_proximity_score(&variant.language, preferred);
            if variant.is_hosted() {
                score += 100;
            }
            let replace = match best.get(&key) {
                None => true,
                Some(current) => {
                    let current_score = best_score.get(&key).copied().unwrap_or(0);
                    score > current_score
                        || (score == current_score
                            && variant.publish_at > current.publish_at)
                }
            };
            if replace {
                best_score.insert(key.clone(), score);
                best.insert(key, variant);
            }
        }

        // Urutkan: nomor chapter numerik menaik, oneshot di akhir.
        let mut resolved: Vec<ChapterVariant> = best.into_values().collect();
        resolved.sort_by(|a, b| {
            chapter_sort_key(&a.chapter)
                .partial_cmp(&chapter_sort_key(&b.chapter))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.volume.cmp(&b.volume))
        });

        let requested = preferred.first().cloned().unwrap_or_else(|| "en".to_string());
        Ok(resolved
            .into_iter()
            .map(|v| to_chapter_item(v, &requested))
            .collect())
    }
}

/// Kunci dedupe: (volume, chapter). Oneshot (chapter null) memakai id
/// sebagai pembeda supaya dua oneshot tidak saling menimpa.
fn chapter_key(v: &ChapterVariant) -> String {
    match &v.chapter {
        Some(number) => format!(
            "{}|{}",
            v.volume.clone().unwrap_or_default(),
            number.trim()
        ),
        None => format!("oneshot|{}", v.id),
    }
}

fn to_chapter_item(v: ChapterVariant, requested: &str) -> ChapterItem {
    let hosted = v.is_hosted();
    let mismatch = v.language != requested;
    let banner = if !hosted {
        Some(
            "Chapter ini hanya tersedia sebagai tautan resmi penerbit, \
             jadi tidak bisa dibaca di dalam situs. Kamu tetap bisa lanjut \
             ke chapter berikutnya."
                .to_string(),
        )
    } else if mismatch {
        Some(format!(
            "Chapter ini ditampilkan dalam {} karena versi {} hanya tautan resmi.",
            language_display_name(&v.language),
            language_display_name(requested),
        ))
    } else {
        None
    };

    ChapterItem {
        id: v.id,
        number: v.chapter.unwrap_or_default(),
        title: v.title,
        language: v.language,
        external_only: !hosted,
        language_requested: Some(requested.to_string()),
        language_mismatch: mismatch,
        banner,
        external_url: v.external_url,
        pages: if hosted { v.pages } else { 0 },
        // Resolver sengaja tidak tahu MT (desain §1): `translationAvailable`
        // + `translation` diisi controller dari state MT (lihat
        // `enrich_chapter_translation` di controllers/catalog.rs).
        translation_available: false,
        translation: None,
    }
}
