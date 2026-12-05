//! Migrasi `2026_12_05_000009_create_translation_cache` — tiga tabel
//! translate otomatis ke Bahasa Indonesia (desain Aldi §5).
//!
//! - `translation_cache`: teks metadata (judul/sinopsis/judul chapter)
//!   hasil DeepL (utama) / Google (cadangan). Satu baris per
//!   (provider, bahasa sumber, bahasa target, hash teks). TTL 30 hari.
//! - `translation_page_cache`: hasil overlay halaman (JSON kotak teks)
//!   hasil TranslateGemma (utama) / Gemini (cadangan). Satu baris per
//!   (provider, chapter, halaman, kualitas, bahasa, mode, hash gambar).
//!   Byte gambar hasil translate (mode `image`) TIDAK masuk Postgres —
//!   hanya path cache internal + `expires_at` (maks 7 hari).
//! - `translation_usage_daily`: penghitung harian (tanggal WIB) untuk
//!   anggaran karakter + kuota halaman. `subject_key` untuk IP disimpan
//!   sebagai hash SHA-256, bukan IP mentah.
//!
//! BELUM TERHUBUNG ke kode aplikasi: belum ada sqlx di skeleton ini,
//! jadi `TranslationService` saat ini memakai cache + penghitung
//! in-memory (lihat src/services/translation.rs). Migrasi ini menyiapkan
//! skema Postgres-nya supaya tinggal di-wire saat sqlx ditambahkan
//! (TODO Dona/DB) — jangan klaim persistensi sudah jalan sebelum itu.
//!
//! Sengaja TIDAK ada foreign key antar tabel cache ini (pola yang sama
//! seperti 000007/000008): masa hidup cache independen, konsistensi
//! dijaga di lapisan aplikasi.

use super::Migration;

/// Migrasi `2026_12_05_000009_create_translation_cache`.
pub struct CreateTranslationCache;

impl Migration for CreateTranslationCache {
    fn version(&self) -> &'static str {
        "2026_12_05_000009"
    }

    fn name(&self) -> &'static str {
        "create_translation_cache"
    }

    fn up_sql(&self) -> &'static str {
        r#"
CREATE TABLE translation_cache (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    provider VARCHAR(20) NOT NULL,
    source_lang VARCHAR(10) NOT NULL,
    target_lang VARCHAR(10) NOT NULL,
    source_hash CHAR(64) NOT NULL,
    source_text TEXT NOT NULL,
    translated_text TEXT NOT NULL,
    char_count INTEGER NOT NULL DEFAULT 0,
    kind VARCHAR(20) NOT NULL DEFAULT 'metadata',
    manga_id TEXT NULL,
    use_count INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT translation_cache_provider_check
        CHECK (provider IN ('deepl', 'google')),
    CONSTRAINT translation_cache_target_check
        CHECK (target_lang = 'id'),
    CONSTRAINT translation_cache_source_hash_check
        CHECK (char_length(source_hash) = 64),
    CONSTRAINT translation_cache_char_count_check
        CHECK (char_count >= 0)
);

CREATE UNIQUE INDEX translation_cache_unique_idx
    ON translation_cache (provider, source_lang, target_lang, source_hash);
CREATE INDEX translation_cache_expires_at_idx ON translation_cache (expires_at);
CREATE INDEX translation_cache_manga_id_idx ON translation_cache (manga_id);
CREATE INDEX translation_cache_last_used_at_idx ON translation_cache (last_used_at);

CREATE TABLE translation_page_cache (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    provider VARCHAR(20) NOT NULL,
    chapter_id TEXT NOT NULL,
    manga_id TEXT NOT NULL,
    page_index INTEGER NOT NULL,
    quality VARCHAR(10) NOT NULL DEFAULT 'saver',
    source_lang VARCHAR(10) NOT NULL,
    target_lang VARCHAR(10) NOT NULL,
    mode VARCHAR(10) NOT NULL DEFAULT 'overlay',
    image_hash CHAR(64) NOT NULL,
    boxes JSONB NOT NULL DEFAULT '[]'::jsonb,
    untranslated_boxes INTEGER NOT NULL DEFAULT 0,
    translated_image_path TEXT NULL,
    translated_image_expires_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT translation_page_cache_provider_check
        CHECK (provider IN ('translate_gemma', 'gemini')),
    CONSTRAINT translation_page_cache_chapter_id_check
        CHECK (char_length(chapter_id) = 36),
    CONSTRAINT translation_page_cache_manga_id_check
        CHECK (char_length(manga_id) = 36),
    CONSTRAINT translation_page_cache_page_index_check
        CHECK (page_index >= 0),
    CONSTRAINT translation_page_cache_quality_check
        CHECK (quality IN ('saver', 'full')),
    CONSTRAINT translation_page_cache_mode_check
        CHECK (mode IN ('overlay', 'image')),
    CONSTRAINT translation_page_cache_target_check
        CHECK (target_lang = 'id')
);

CREATE UNIQUE INDEX translation_page_cache_unique_idx
    ON translation_page_cache
    (provider, chapter_id, page_index, quality, source_lang, target_lang, mode, image_hash);
CREATE INDEX translation_page_cache_manga_id_idx ON translation_page_cache (manga_id);
CREATE INDEX translation_page_cache_expires_at_idx ON translation_page_cache (expires_at);
CREATE INDEX translation_page_cache_image_expires_at_idx
    ON translation_page_cache (translated_image_expires_at)
    WHERE mode = 'image';

CREATE TABLE translation_usage_daily (
    usage_date DATE NOT NULL,
    subject_type VARCHAR(10) NOT NULL,
    subject_key TEXT NOT NULL,
    pages_translated INTEGER NOT NULL DEFAULT 0,
    chars_translated BIGINT NOT NULL DEFAULT 0,
    provider VARCHAR(20) NOT NULL DEFAULT 'deepl',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (usage_date, subject_type, subject_key, provider)
);
"#
    }

    fn down_sql(&self) -> &'static str {
        "DROP TABLE IF EXISTS translation_usage_daily; \
         DROP TABLE IF EXISTS translation_page_cache; \
         DROP TABLE IF EXISTS translation_cache;"
    }
}
