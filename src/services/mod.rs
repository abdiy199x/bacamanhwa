//! Services — logika bisnis. `mangadex.rs` adalah SATU-SATUNYA file yang
//! boleh memanggil api.mangadex.org; semua handler lewat service ini.

pub mod catalog;
pub mod chapter_resolver;
pub mod mangadex;
