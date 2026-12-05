//! Models — bentuk data domain.
//!
//! CATATAN: model di sini adalah struct serde biasa (domain + bentuk
//! respons API). TODO (Dona + Aldi): setelah scaffold `laravel new --rust`
//! dikonfirmasi, port ke `#[model]` / ORM Laravel Rust beserta migrasi
//! runtime-nya — JANGAN mengarang signature macro sebelum dicek dari
//! scaffold resmi. Skema kanonik SUDAH ada sebagai migrasi Rust (Dona) di
//! `database/migrations/` (000001–000008); jangan membuat migrasi tandingan.

pub mod bookmark;
pub mod cache_entry;
pub mod manga;
pub mod reading_history;
pub mod user;
