//! Web routes — halaman Inertia (React/Vue/Svelte).
//!
//! STATUS: placeholder. Frontend Inertia (Itam) belum di-port ke Laravel
//! Rust di repo ini; route web mengembalikan halaman penjelasan sementara
//! supaya server tetap bisa dicek tanpa frontend. JANGAN jadikan halaman
//! ini sebagai UI production.
//!
//! TODO (Itam + Aldi): ganti handler di bawah dengan halaman Inertia
//! Laravel Rust: `/` (katalog), `/manga/{id}` (detail),
//! `/manga/{id}/chapter/{chapterId}` (reader). Kontrak JSON yang dipakai
//! halaman-halaman itu adalah /api/* (lihat routes/api.rs).

use axum::{response::Html, routing::get, Router};

use crate::state::AppState;

fn placeholder(title: &str, body: &str) -> Html<String> {
    Html(format!(
        "<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\">\
         <title>{title} — Baca Manhua</title></head><body>\
         <h1>{title}</h1><p>{body}</p>\
         <p>Halaman Inertia belum di-port. Data tersedia lewat \
         <a href=\"/api/health\">/api/health</a> dan endpoint di \
         <code>docs/API_CONTRACT.md</code>.</p></body></html>"
    ))
}

async fn home() -> Html<String> {
    placeholder(
        "Baca Manhua",
        "Katalog manhwa / manhua / manga via MangaDex API.",
    )
}

async fn manga_detail() -> Html<String> {
    placeholder("Detail judul", "Halaman detail Inertia — TODO.")
}

async fn reader() -> Html<String> {
    placeholder("Reader", "Halaman reader Inertia — TODO.")
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(home))
        .route("/manga/:id", get(manga_detail))
        .route("/manga/:id/chapter/:chapter_id", get(reader))
}
