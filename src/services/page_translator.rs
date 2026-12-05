//! Adapter translate halaman — TranslateGemma 4B self-hosted (utama) +
//! Gemini free tier (cadangan/pilot).
//!
//! Keputusan provider (user, 2026-12-05 — "paling bagus", berdasarkan
//! riset Putri):
//! - Utama: **TranslateGemma 4B self-hosted via Ollama** — kualitas open
//!   terbaik untuk EN→ID, $0/karakter, batasnya hanya server.
//!   TranslateGemma adalah model *teks*, bukan OCR: pipeline halaman
//!   adalah dua langkah — (1) OCR sidecar mendeteksi kotak teks +
//!   teks sumber, (2) TranslateGemma menerjemahkan tiap teks.
//!   Sidecar OCR dikonfigurasi lewat `MT_OCR_API_URL` (kontrak JSON di
//!   bawah). Bila sidecar belum ada, adapter ini mengembalikan
//!   `NotImplemented` dan controller beralih ke cadangan (Gemini).
//! - Cadangan: **Gemini 2.5 Flash (free tier)** — multimodal, jadi OCR +
//!   translate dalam satu panggilan. Dipakai untuk pilot dan sebagai
//!   fallback bila worker TranslateGemma/OCR belum ada.
//!
//! Mode default: **overlay JSON** (kotak 0–1000 + terjemahan). Mode
//! `image` (inpaint + lettering) TIDAK didukung kedua adapter ini —
//! controller mengembalikan 501 bila diminta (sesuai desain §3.5).
//! Jangan mengarang gambar hasil translate.
//!
//! Privasi: byte halaman dikirim ke Ollama/OCR sidecar milik sendiri
//! (utama) atau ke Gemini (cadangan). Free tier Gemini boleh dipakai
//! Google untuk training — jangan kirim halaman berlisensi sensitif
//! lewat free tier tanpa persetujuan user (lihat desain §4.3).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::errors::ApiError;

/// Satu kotak teks hasil OCR+MT, koordinat relatif 0–1000 terhadap
/// lebar/tinggi gambar asli (tidak bergantung ukuran piksel).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBox {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub source_text: String,
    pub translated_text: String,
    /// Skor OCR/MT provider; `null` bila provider tidak memberi skor —
    /// jangan mengarang angka.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

/// Hasil translate satu halaman (mode overlay).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatedPage {
    #[serde(default)]
    pub boxes: Vec<TextBox>,
    /// Kotak yang terdeteksi tapi gagal diterjemahkan (mis. hanya SFX).
    #[serde(default)]
    pub untranslated_boxes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_language: Option<String>,
    pub provider: String,
}

impl TranslatedPage {
    fn empty(provider: &str) -> Self {
        Self {
            boxes: Vec::new(),
            untranslated_boxes: 0,
            detected_language: None,
            provider: provider.to_string(),
        }
    }
}

pub type PageFuture<'a> =
    Pin<Box<dyn Future<Output = Result<TranslatedPage, ApiError>> + Send + 'a>>;

/// Kontrak adapter translate halaman. `translate_page` mengembalikan
/// future yang di-box (trait ini harus object-safe untuk
/// `Arc<dyn PageTranslator>` — tanpa crate `async-trait`).
pub trait PageTranslator: Send + Sync {
    fn name(&self) -> &'static str;

    /// Kedua adapter tahap ini hanya mendukung overlay.
    fn supports_image_mode(&self) -> bool {
        false
    }

    fn translate_page<'a>(
        &'a self,
        image_bytes: &'a [u8],
        source_lang: &'a str,
        target_lang: &'a str,
    ) -> PageFuture<'a>;
}

// ---------------------------------------------------------------------------
// TranslateGemma 4B via Ollama + OCR sidecar
// ---------------------------------------------------------------------------

/// Kotak hasil OCR sidecar (kontrak JSON `POST {MT_OCR_API_URL}/ocr`).
#[derive(Debug, Clone, Deserialize)]
struct OcrBox {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    text: String,
    #[serde(default)]
    confidence: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct OcrResponse {
    #[serde(default)]
    boxes: Vec<OcrBox>,
    #[serde(default)]
    detected_language: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaGenerateResponse {
    #[serde(default)]
    response: String,
}

pub struct TranslateGemmaPageTranslator {
    http: Client,
    ollama_base_url: String,
    model: String,
    ocr_api_url: Option<String>,
    ocr_api_key: Option<String>,
}

impl TranslateGemmaPageTranslator {
    pub fn new(config: &Config) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(35))
            .build()
            .expect("reqwest client TranslateGemma gagal dibangun");
        Self {
            http,
            ollama_base_url: config.mt_ollama_base_url.trim_end_matches('/').to_string(),
            model: config.mt_ollama_model.clone(),
            ocr_api_url: config.mt_ocr_api_url.clone(),
            ocr_api_key: config.mt_ocr_api_key.clone(),
        }
    }

    /// Langkah 1: OCR sidecar. Kontrak request:
    /// `POST {MT_OCR_API_URL}/ocr`
    /// `{"image_base64": "...", "source_lang": "en"}`
    /// Kontrak respons:
    /// `{"boxes": [{"x","y","width","height","text","confidence"}],
    ///   "detected_language": "en"}`
    /// Sidecar yang cocok: service OCR manga (mis. mode API
    /// manga-image-translator) atau service OCR apa pun yang memenuhi
    /// kontrak ini. Bila `MT_OCR_API_URL` kosong, kembalikan
    /// `NotImplemented` supaya controller fallback ke Gemini.
    async fn ocr_boxes(
        &self,
        image_bytes: &[u8],
        source_lang: &str,
    ) -> Result<OcrResponse, ApiError> {
        let url = self.ocr_api_url.clone().ok_or_else(|| {
            ApiError::NotImplemented(
                "OCR sidecar belum dikonfigurasi (MT_OCR_API_URL kosong) — jalur TranslateGemma tidak bisa jalan, fallback ke Gemini"
                    .into(),
            )
        })?;
        let mut req = self.http.post(format!("{url}/ocr")).json(
            &serde_json::json!({
                "image_base64": BASE64.encode(image_bytes),
                "source_lang": source_lang,
            }),
        );
        if let Some(key) = &self.ocr_api_key {
            req = req.header("Authorization", format!("Bearer {key}"));
        }
        let resp = req.send().await.map_err(|err| {
            tracing::warn!("OCR sidecar tidak terjangkau: {err}");
            ApiError::UpstreamUnavailable
        })?;
        match resp.status() {
            StatusCode::OK => resp.json::<OcrResponse>().await.map_err(|err| {
                tracing::warn!("respons OCR sidecar tidak valid: {err}");
                ApiError::UpstreamUnavailable
            }),
            status => {
                tracing::warn!("OCR sidecar mengembalikan status {status}");
                Err(ApiError::UpstreamUnavailable)
            }
        }
    }

    /// Langkah 2: terjemahkan satu teks lewat Ollama + TranslateGemma.
    /// Prompt meminta HANYA terjemahan, tanpa penjelasan — output
    /// dibersihkan dari baris kosong / tanda kutip pembungkus.
    async fn ollama_translate(
        &self,
        text: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String, ApiError> {
        let prompt = format!(
            "Translate the following {source_lang} comic dialogue text to {target_lang}. \
             Return ONLY the translation, no explanation, no quotation marks.\n\n{text}"
        );
        let resp = self
            .http
            .post(format!("{}/api/generate", self.ollama_base_url))
            .json(&serde_json::json!({
                "model": self.model,
                "prompt": prompt,
                "stream": false,
                "options": { "temperature": 0.1 },
            }))
            .send()
            .await
            .map_err(|err| {
                tracing::warn!("Ollama (TranslateGemma) tidak terjangkau: {err}");
                ApiError::UpstreamUnavailable
            })?;
        if !resp.status().is_success() {
            tracing::warn!("Ollama mengembalikan status {}", resp.status());
            return Err(ApiError::UpstreamUnavailable);
        }
        let parsed: OllamaGenerateResponse = resp.json().await.map_err(|err| {
            tracing::warn!("respons Ollama tidak valid: {err}");
            ApiError::UpstreamUnavailable
        })?;
        let cleaned = parsed
            .response
            .trim()
            .trim_matches('"')
            .trim()
            .to_string();
        if cleaned.is_empty() {
            return Err(ApiError::UpstreamUnavailable);
        }
        Ok(cleaned)
    }
}

impl PageTranslator for TranslateGemmaPageTranslator {
    fn name(&self) -> &'static str {
        "translate_gemma"
    }

    fn translate_page<'a>(
        &'a self,
        image_bytes: &'a [u8],
        source_lang: &'a str,
        target_lang: &'a str,
    ) -> PageFuture<'a> {
        Box::pin(async move {
            let ocr = self.ocr_boxes(image_bytes, source_lang).await?;
            if ocr.boxes.is_empty() {
                return Ok(TranslatedPage::empty("translate_gemma"));
            }
            let mut boxes = Vec::with_capacity(ocr.boxes.len());
            let mut untranslated = 0u32;
            for b in ocr.boxes {
                if b.text.trim().is_empty() {
                    continue;
                }
                match tokio::time::timeout(
                    Duration::from_secs(15),
                    self.ollama_translate(&b.text, source_lang, target_lang),
                )
                .await
                {
                    Ok(Ok(translated)) => boxes.push(TextBox {
                        x: b.x,
                        y: b.y,
                        width: b.width,
                        height: b.height,
                        source_text: b.text,
                        translated_text: translated,
                        confidence: b.confidence,
                    }),
                    _ => {
                        // Satu kotak gagal: jangan gagalkan seluruh halaman.
                        // Teks asli tetap tampil, dihitung di untranslated_boxes.
                        untranslated += 1;
                        boxes.push(TextBox {
                            x: b.x,
                            y: b.y,
                            width: b.width,
                            height: b.height,
                            source_text: b.text.clone(),
                            translated_text: b.text,
                            confidence: b.confidence,
                        });
                    }
                }
            }
            Ok(TranslatedPage {
                boxes,
                untranslated_boxes: untranslated,
                detected_language: ocr.detected_language,
                provider: "translate_gemma".to_string(),
            })
        })
    }
}

// ---------------------------------------------------------------------------
// Gemini 2.5 Flash (multimodal: OCR + translate satu panggilan)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct GeminiResponse {
    #[serde(default)]
    candidates: Vec<GeminiCandidate>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    #[serde(default)]
    content: Option<GeminiContent>,
}

#[derive(Debug, Deserialize)]
struct GeminiContent {
    #[serde(default)]
    parts: Vec<GeminiPart>,
}

#[derive(Debug, Deserialize)]
struct GeminiPart {
    #[serde(default)]
    text: Option<String>,
}

/// Satu kotak dari JSON yang diminta ke Gemini.
#[derive(Debug, Deserialize)]
struct GeminiBox {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    #[serde(rename = "sourceText", default)]
    source_text: String,
    #[serde(rename = "translatedText", default)]
    translated_text: String,
    #[serde(default)]
    confidence: Option<f32>,
}

pub struct GeminiPageTranslator {
    http: Client,
    api_key: Option<String>,
    model: String,
}

impl GeminiPageTranslator {
    pub fn new(config: &Config) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(35))
            .build()
            .expect("reqwest client Gemini gagal dibangun");
        Self {
            http,
            api_key: config.mt_gemini_api_key.clone(),
            model: config.mt_gemini_model.clone(),
        }
    }

    /// Tebak MIME dari magic bytes (JPEG / PNG / WebP). Default JPEG.
    fn mime_type(image_bytes: &[u8]) -> &'static str {
        if image_bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            "image/png"
        } else if image_bytes.starts_with(b"RIFF")
            && image_bytes.len() > 11
            && &image_bytes[8..12] == b"WEBP"
        {
            "image/webp"
        } else {
            "image/jpeg"
        }
    }
}

impl PageTranslator for GeminiPageTranslator {
    fn name(&self) -> &'static str {
        "gemini"
    }

    fn translate_page<'a>(
        &'a self,
        image_bytes: &'a [u8],
        source_lang: &'a str,
        target_lang: &'a str,
    ) -> PageFuture<'a> {
        Box::pin(async move {
            let key = self.api_key.clone().ok_or_else(|| {
                ApiError::NotImplemented(
                    "MT_GEMINI_API_KEY belum dikonfigurasi — jalur Gemini tidak bisa jalan"
                        .into(),
                )
            })?;
            let prompt = format!(
                "This is one comic page. Find every speech bubble, caption and text on the art. \
                 For each text box, return its bounding box as integers 0-1000 relative to the image size \
                 (x, y, width, height), the original {source_lang} text (sourceText), and the {target_lang} \
                 translation (translatedText). Do NOT translate sound effects (BOOM, SLASH, etc.) — omit them. \
                 Reply with ONLY a JSON array, no markdown, no explanation. \
                 Example: [{{\"x\": 120, \"y\": 80, \"width\": 300, \"height\": 90, \
                 \"sourceText\": \"Let's go!\", \"translatedText\": \"Ayo pergi!\"}}]. \
                 If there is no translatable text, reply with []."
            );
            let resp = self
                .http
                .post(format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                    self.model
                ))
                .header("x-goog-api-key", key)
                .json(&serde_json::json!({
                    "contents": [{
                        "parts": [
                            { "inline_data": {
                                "mime_type": Self::mime_type(image_bytes),
                                "data": BASE64.encode(image_bytes),
                            }},
                            { "text": prompt },
                        ]
                    }],
                    "generationConfig": { "temperature": 0.1 },
                }))
                .send()
                .await
                .map_err(|err| {
                    tracing::warn!("Gemini tidak terjangkau: {err}");
                    ApiError::UpstreamUnavailable
                })?;
            match resp.status() {
                StatusCode::OK => {}
                StatusCode::TOO_MANY_REQUESTS => {
                    return Err(ApiError::UpstreamRateLimited(60));
                }
                status => {
                    tracing::warn!("Gemini mengembalikan status {status}");
                    return Err(ApiError::UpstreamUnavailable);
                }
            }
            let parsed: GeminiResponse = resp.json().await.map_err(|err| {
                tracing::warn!("respons Gemini tidak valid: {err}");
                ApiError::UpstreamUnavailable
            })?;
            let raw_text = parsed
                .candidates
                .into_iter()
                .find_map(|c| {
                    c.content?.parts
                        .into_iter()
                        .find_map(|p| p.text)
                })
                .unwrap_or_default();
            // Bersihkan pagar markdown ```json ... ``` bila ada.
            let json_text = raw_text
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();
            let gemini_boxes: Vec<GeminiBox> = serde_json::from_str(json_text).map_err(|err| {
                tracing::warn!("JSON kotak Gemini tidak bisa diparse: {err}");
                ApiError::UpstreamUnavailable
            })?;
            let boxes: Vec<TextBox> = gemini_boxes
                .into_iter()
                .filter(|b| !b.source_text.trim().is_empty())
                .map(|b| TextBox {
                    x: b.x.min(1000),
                    y: b.y.min(1000),
                    width: b.width.min(1000),
                    height: b.height.min(1000),
                    source_text: b.source_text,
                    translated_text: b.translated_text,
                    confidence: b.confidence,
                })
                .collect();
            Ok(TranslatedPage {
                boxes,
                untranslated_boxes: 0,
                detected_language: None,
                provider: "gemini".to_string(),
            })
        })
    }
}

// -- Pemilihan adapter dari config -------------------------------------------

/// Adapter utama halaman (dari `MT_PAGE_PROVIDER`, default translate_gemma).
pub fn primary_page_translator(config: &Config) -> Arc<dyn PageTranslator> {
    match config.mt_page_provider.as_str() {
        "gemini" => Arc::new(GeminiPageTranslator::new(config)),
        _ => Arc::new(TranslateGemmaPageTranslator::new(config)),
    }
}

/// Adapter cadangan halaman (dari `MT_PAGE_FALLBACK`, default gemini).
/// `None` bila cadangannya sama dengan utama.
pub fn fallback_page_translator(config: &Config) -> Option<Arc<dyn PageTranslator>> {
    if config.mt_page_fallback == config.mt_page_provider {
        return None;
    }
    match config.mt_page_fallback.as_str() {
        "gemini" => Some(Arc::new(GeminiPageTranslator::new(config))),
        "translate_gemma" => Some(Arc::new(TranslateGemmaPageTranslator::new(config))),
        _ => None,
    }
}

// --- Tes unit (tanpa network) ------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_type_dari_magic_bytes() {
        assert_eq!(
            GeminiPageTranslator::mime_type(&[0x89, 0x50, 0x4E, 0x47, 0x0D]),
            "image/png"
        );
        assert_eq!(
            GeminiPageTranslator::mime_type(&[0xFF, 0xD8, 0xFF, 0xE0]),
            "image/jpeg"
        );
    }

    #[test]
    fn gemini_box_json_diparse() {
        let raw = r#"[{"x":120,"y":80,"width":300,"height":90,"sourceText":"Let's go!","translatedText":"Ayo pergi!"}]"#;
        let boxes: Vec<GeminiBox> = serde_json::from_str(raw).expect("JSON valid");
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].translated_text, "Ayo pergi!");
    }
}
