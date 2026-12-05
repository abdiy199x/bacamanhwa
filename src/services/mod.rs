//! Services — logika bisnis. `mangadex.rs` adalah SATU-SATUNYA file yang
//! boleh memanggil api.mangadex.org; semua handler lewat service ini.
//! `translation.rs` (DeepL + Google) dan `page_translator.rs`
//! (TranslateGemma + Gemini) adalah SATU-SATUNYA file yang boleh
//! memanggil provider MT / LLM — jangan panggil provider dari controller.

pub mod catalog;
pub mod chapter_resolver;
pub mod mangadex;
pub mod page_translator;
pub mod translation;
