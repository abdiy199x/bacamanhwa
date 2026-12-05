//! Catalog — normalisasi respons MangaDex -> bentuk API kita
//! (`TitleSummary` / `TitleDetail`). Satu tempat untuk semua pemetaan
//! field, supaya handler tetap tipis.
//!
//! Keputusan pemetaan:
//! - Judul: bahasa pertama yang tersedia dari urutan preferensi
//!   (id, en, lalu judul asli / bahasa apa pun yang ada). MangaDex
//!   mengembalikan `title` sebagai map { lang: teks }.
//! - Origin: `originalLanguage` ko->kr, zh->cn, ja->jp. Judul dengan
//!   bahasa asal lain TIDAK masuk katalog (platform ini KR/CN/JP saja).
//! - Cover: URL PROXY `/api/cover/{mangaId}` — bukan URL CDN langsung
//!   (kontrak frontend QA-04). Filename cover diambil dari relationship
//!   `cover_art`; ukuran thumb (.256/.512) dipilih di proxy, bukan di sini.
//! - Rating: null sampai `/statistics/manga` di-wire (TODO di bawah).
//! - Genre: nama tag (grup "genre") dalam bahasa Inggris dulu; bila ada
//!   nama Indonesia di map tag, pakai itu (TODO: cache tag 24 jam).

use crate::models::manga::{Origin, PublicationStatus, TitleDetail, TitleSummary};
use crate::services::mangadex::{MangaDexManga, Relationship};

/// Nama file cover dari relationship `cover_art`, bila ada.
pub fn cover_filename(manga: &MangaDexManga) -> Option<String> {
    manga
        .relationships
        .iter()
        .find(|r| r.rel_type == "cover_art")
        .and_then(|r| r.attributes.as_ref())
        .and_then(|attrs| attrs.get("fileName"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Nama orang dari relationship (`author` / `artist`).
fn people_names(manga: &MangaDexManga, rel_type: &str) -> Vec<String> {
    manga
        .relationships
        .iter()
        .filter(|r| r.rel_type == rel_type)
        .filter_map(|r| r.attributes.as_ref())
        .filter_map(|attrs| attrs.get("name"))
        .filter_map(|v| v.as_str())
        .map(|s| s.to_string())
        .collect()
}

/// Judul + bahasa sumbernya, urutan preferensi sama dengan `pick_title`.
/// `pick_title` saja kehilangan bahasa — wiring translate (§2.6 desain)
/// butuh bahasa sumber untuk memanggil MT dan mengisi flag.
/// Bahasa "" berarti judul fallback "Tanpa judul" (jangan diterjemahkan).
pub fn title_with_lang(
    titles: &std::collections::HashMap<String, String>,
    alt_titles: &[std::collections::HashMap<String, String>],
    preferred: &[&str],
) -> (String, String) {
    for lang in preferred {
        if let Some(t) = titles.get(*lang) {
            return (t.clone(), (*lang).to_string());
        }
    }
    if let Some((lang, t)) = titles.iter().next() {
        return (t.clone(), lang.clone());
    }
    for alt in alt_titles {
        for lang in preferred {
            if let Some(t) = alt.get(*lang) {
                return (t.clone(), (*lang).to_string());
            }
        }
    }
    ("Tanpa judul".to_string(), String::new())
}

fn pick_title(
    titles: &std::collections::HashMap<String, String>,
    alt_titles: &[std::collections::HashMap<String, String>],
    preferred: &[&str],
) -> String {
    title_with_lang(titles, alt_titles, preferred).0
}

/// Sinopsis + bahasa sumbernya, urutan sama dengan `pick_description`
/// (id → en → bahasa apa pun). None bila tidak ada sinopsis / kosong.
pub fn description_with_lang(
    descriptions: &std::collections::HashMap<String, String>,
) -> Option<(String, String)> {
    descriptions
        .get("id")
        .map(|t| ("id".to_string(), t.clone()))
        .or_else(|| descriptions.get("en").map(|t| ("en".to_string(), t.clone())))
        .or_else(|| {
            descriptions
                .iter()
                .next()
                .map(|(lang, t)| (lang.clone(), t.clone()))
        })
        .filter(|(_, s)| !s.trim().is_empty())
}

fn pick_description(
    descriptions: &std::collections::HashMap<String, String>,
) -> Option<String> {
    description_with_lang(descriptions).map(|(_, text)| text)
}

fn genres(manga: &MangaDexManga) -> Vec<String> {
    let Some(attrs) = manga.attributes.as_ref() else {
        return Vec::new();
    };
    attrs
        .tags
        .iter()
        .filter_map(|tag| tag.attributes.as_ref())
        .filter(|a| a.group == "genre")
        .filter_map(|a| {
            a.name
                .get("en")
                .or_else(|| a.name.values().next())
                .cloned()
        })
        .collect()
}

/// Normalisasi satu manga. Mengembalikan None bila bahasa asalnya di luar
/// KR/CN/JP (judul itu tidak masuk katalog platform ini).
pub fn to_title_summary(manga: &MangaDexManga) -> Option<TitleSummary> {
    let attrs = manga.attributes.as_ref()?;
    let origin = Origin::from_mangadex_language(&attrs.original_language)?;
    Some(TitleSummary {
        id: manga.id.clone(),
        title: pick_title(&attrs.title, &attrs.alt_titles, &["id", "en"]),
        cover_url: format!("/api/cover/{}", manga.id),
        origin,
        status: PublicationStatus::from_mangadex(&attrs.status),
        // TODO: rating dari GET /statistics/manga?manga[]=... (bayesian).
        // Endpoint itu TIDAK dipakai di skeleton — jangan mengarang angka.
        rating: None,
        // TODO: latestChapter dari feed chapter (mahal per item katalog).
        // Opsi: isi dari job RefreshCatalog (per jam, judul populer saja).
        latest_chapter: None,
        genres: genres(manga),
        description: pick_description(&attrs.description),
    })
}

pub fn to_title_detail(manga: &MangaDexManga) -> Option<TitleDetail> {
    let summary = to_title_summary(manga)?;
    let attrs = manga.attributes.as_ref()?;
    Some(TitleDetail {
        summary,
        authors: people_names(manga, "author"),
        artists: people_names(manga, "artist"),
        year: attrs.year,
        // Kredit wajib (Acceptable Use): tautan kembali ke MangaDex.
        mangadex_url: format!("https://mangadex.org/title/{}", manga.id),
        // Diisi controller detail (auto-wiring translate §2.6):
        // `title_translated` + `translation` default = teks asli.
        title_translated: None,
        translation: crate::models::manga::DetailTranslationInfo::default(),
    })
}

/// Helper untuk handler cover proxy: bangun URL CDN cover dari filename.
/// Dipakai HANYA di server (proxy stream-through); tidak pernah dikirim
/// mentah ke klien sebagai coverUrl.
pub fn cover_cdn_url(manga_id: &str, filename: &str, small: bool) -> String {
    let suffix = if small { ".256.jpg" } else { ".512.jpg" };
    format!("https://uploads.mangadex.org/covers/{manga_id}/{filename}{suffix}")
}

/// Cari relationship cover_art mentah (untuk handler yang butuh filename).
pub fn find_cover_relationship<'a>(manga: &'a MangaDexManga) -> Option<&'a Relationship> {
    manga
        .relationships
        .iter()
        .find(|r| r.rel_type == "cover_art")
}
