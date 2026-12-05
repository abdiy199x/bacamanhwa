//! Controllers — handler HTTP (tipis). Logika bisnis ada di services;
//! handler hanya: parse query/path -> cek cache (+ single-flight) ->
//! panggil service -> bentuk respons.

pub mod bookmarks;
pub mod catalog;
pub mod history;
pub mod pages;
pub mod translation;
