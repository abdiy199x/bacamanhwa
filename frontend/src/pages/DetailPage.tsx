/**
 * DetailPage — detail judul: cover, meta, bookmark, daftar chapter.
 *
 * - Cover memakai CoverImage (skeleton → cover / error + retry),
 *   alt = judul (bukan alt="").
 * - Bahasa chapter & kualitas gambar bisa diubah user (terkendali pengguna,
 *   ISO 9241-110); pilihan tersimpan di localStorage.
 * - Bila chapter bahasa yang diminta tidak tersedia, tampilkan
 *   LanguageFallbackBanner (QA-06) — jangan diam-diam ganti bahasa.
 */
import { useEffect, useState } from "react";
import { CoverImage } from "../components/CoverImage";
import { LanguageFallbackBanner } from "../components/LanguageFallbackBanner";
import { EmptyState } from "../components/SearchBar";
import { SynopsisTranslation } from "../components/SynopsisTranslation";
import { ApiError, getChapters, getPageTranslationStatus, getTitle } from "../lib/api";
import {
  getChapterLanguage,
  getImageQuality,
  setChapterLanguage,
  setImageQuality,
} from "../lib/storage";
import { useBookmarks } from "../hooks/useLibrary";
import { ORIGIN_LABEL, STATUS_LABEL, type Chapter, type Title } from "../types/mangadex";

const CHAPTER_LANGS = [
  { value: "id", label: "Indonesia" },
  { value: "en", label: "Inggris" },
  { value: "pt-br", label: "Portugis (Brasil)" },
] as const;

export function DetailPage({
  titleId,
  onRead,
  onBack,
}: {
  titleId: string;
  /** Mulai baca chapter (chapter, bahasa aktual, judul yang sudah dimuat). */
  onRead: (chapter: Chapter, language: string, title: Title) => void;
  onBack: () => void;
}) {
  const [title, setTitle] = useState<Title | null>(null);
  const [chapters, setChapters] = useState<Chapter[]>([]);
  const [actualLang, setActualLang] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [lang, setLang] = useState(getChapterLanguage());
  const [quality, setQuality] = useState(getImageQuality());
  const { toggle, saved } = useBookmarks();
  /** Chapter yang halaman pertamanya sudah ada di cache translate. */
  const [mtAvailable, setMtAvailable] = useState<Record<string, boolean>>({});
  /** true bila server menjawab 501 (MT mati) — hentikan pengecekan. */
  const [mtDisabled, setMtDisabled] = useState(false);

  useEffect(() => {
    setLoading(true);
    setError(null);
    setMtAvailable({});
    getTitle(titleId)
      .then((t) => {
        setTitle(t);
        return getChapters(titleId, lang);
      })
      .then((list) => {
        setChapters(list);
        // Bahasa aktual = bahasa chapter pertama yang tersedia.
        setActualLang(list.length > 0 ? list[0].language : lang);
      })
      .catch(() => setError("Detail gagal dimuat. Periksa koneksi lalu coba lagi."))
      .finally(() => setLoading(false));
  }, [titleId, lang]);

  // Badge "Terjemahan tersedia" per chapter (GET /api/translate/page/status,
  // halaman pertama saja — tanpa memanggil provider MT). Dibatasi: hanya
  // chapter non-`id` yang hosted, maks 50 chapter, 5 request paralel.
  // Satu jawaban 501 (MT mati) menghentikan semua pengecekan.
  useEffect(() => {
    if (chapters.length === 0 || mtDisabled) return;
    let cancelled = false;
    const targets = chapters
      .filter((c) => c.language !== "id" && !c.externalOnly)
      .slice(0, 50);
    if (targets.length === 0) return;
    void (async () => {
      for (let i = 0; i < targets.length; i += 5) {
        if (cancelled) return;
        const chunk = targets.slice(i, i + 5);
        const results = await Promise.allSettled(
          chunk.map((c) => getPageTranslationStatus(c.id, 0, quality)),
        );
        if (cancelled) return;
        const next: Record<string, boolean> = {};
        let disabled = false;
        results.forEach((r, idx) => {
          if (r.status === "fulfilled") {
            if (r.value.cached) next[chunk[idx].id] = true;
          } else if (r.reason instanceof ApiError && r.reason.status === 501) {
            disabled = true;
          }
        });
        if (disabled) {
          setMtDisabled(true);
          return;
        }
        if (Object.keys(next).length > 0) {
          setMtAvailable((prev) => ({ ...prev, ...next }));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [chapters, quality, mtDisabled]);

  if (loading) {
    return (
      <div className="page">
        <div className="section">
          <div className="skeleton-box" style={{ width: 180 }} aria-hidden="true" />
        </div>
      </div>
    );
  }

  if (error || !title) {
    return (
      <div className="page">
        <div className="section">
          <EmptyState
            title="Detail gagal dimuat"
            message={error ?? "Judul tidak ditemukan."}
            action={
              <button type="button" className="chip" onClick={onBack}>
                Kembali ke Beranda
              </button>
            }
          />
        </div>
      </div>
    );
  }

  const bookmarked = saved(title.id);

  return (
    <div className="page">
      <button type="button" className="chip" style={{ marginTop: 16 }} onClick={onBack}>
        ← Kembali
      </button>

      <section className="section" aria-label={`Detail ${title.title}`}>
        <div style={{ display: "flex", gap: 16, alignItems: "flex-start" }}>
          <div style={{ width: 148, flexShrink: 0 }}>
            <div className="cover-box" style={{ aspectRatio: "3 / 4", minHeight: 148 }}>
              <CoverImage src={title.coverUrl} alt={title.title} eager />
              <span className="origin-badge" aria-hidden="true">
                {ORIGIN_LABEL[title.origin]}
              </span>
            </div>
          </div>
          <div style={{ minWidth: 0 }}>
            <h1 style={{ fontSize: 20, margin: "0 0 8px", lineHeight: 1.3 }}>{title.title}</h1>
            <p style={{ fontSize: 13, color: "var(--dim)", margin: "0 0 8px" }}>
              {STATUS_LABEL[title.status]}
              {title.latestChapter !== null ? ` · Ch. ${title.latestChapter}` : ""}
              {title.rating !== null ? ` · ★ ${title.rating.toFixed(1)}` : ""}
            </p>
            {title.description && (
              <SynopsisTranslation mangaId={title.id} originalText={title.description} />
            )}
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <button
                type="button"
                className="chip"
                aria-pressed={bookmarked}
                onClick={() =>
                  toggle({
                    titleId: title.id,
                    title: title.title,
                    coverUrl: title.coverUrl,
                    origin: title.origin,
                    status: title.status,
                    rating: title.rating,
                    latestChapter: title.latestChapter,
                    savedAt: Date.now(),
                  })
                }
              >
                {bookmarked ? "★ Tersimpan di Koleksi" : "☆ Simpan ke Koleksi"}
              </button>
              {chapters.length > 0 && (
                <button
                  type="button"
                  className="chip chip--active"
                  onClick={() => onRead(chapters[chapters.length - 1], actualLang ?? lang, title)}
                >
                  Baca dari Awal
                </button>
              )}
            </div>
          </div>
        </div>
      </section>

      <section className="section" aria-label="Pengaturan baca">
        <h2 className="section-title">Pengaturan Baca</h2>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
          <label htmlFor="chapter-lang" style={{ fontSize: 13 }}>
            Bahasa chapter
          </label>
          <select
            id="chapter-lang"
            className="chip"
            value={lang}
            onChange={(e) => {
              setLang(e.target.value);
              setChapterLanguage(e.target.value);
            }}
          >
            {CHAPTER_LANGS.map((l) => (
              <option key={l.value} value={l.value}>
                {l.label}
              </option>
            ))}
          </select>
          <button
            type="button"
            className="chip"
            aria-pressed={quality === "saver"}
            onClick={() => {
              const next = quality === "saver" ? "full" : "saver";
              setQuality(next);
              setImageQuality(next);
            }}
          >
            {quality === "saver" ? "Hemat Data: Aktif" : "Kualitas Penuh"}
          </button>
        </div>
        {actualLang && (
          <div style={{ marginTop: 16 }}>
            <LanguageFallbackBanner
              requestedLang={lang}
              actualLang={actualLang}
              actualLangLabel={CHAPTER_LANGS.find((l) => l.value === actualLang)?.label ?? actualLang}
            />
          </div>
        )}
      </section>

      <section className="section" aria-label="Daftar chapter">
        <h2 className="section-title">Chapter ({chapters.length})</h2>
        {chapters.length === 0 ? (
          <EmptyState
            title="Belum ada chapter"
            message="Chapter bahasa yang dipilih belum tersedia untuk judul ini. Coba bahasa lain."
          />
        ) : (
          <ul style={{ listStyle: "none", margin: 0, padding: 0 }}>
            {chapters.map((ch) => (
              <li key={ch.id} style={{ borderTop: "1px solid var(--border)" }}>
                <button
                  type="button"
                  onClick={() => onRead(ch, actualLang ?? lang, title)}
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    gap: 8,
                    width: "100%",
                    minHeight: 44,
                    padding: "8px 0",
                    background: "none",
                    border: 0,
                    color: "inherit",
                    font: "inherit",
                    fontSize: 14,
                    textAlign: "left",
                    cursor: "pointer",
                  }}
                >
                  <span>
                    Ch. {ch.number}
                    {ch.title ? ` — ${ch.title}` : ""}
                  </span>
                  <span style={{ color: "var(--dim)", fontSize: 12, flexShrink: 0 }}>
                    {ch.externalOnly ? "Tautan luar" : ch.language.toUpperCase()}
                    {mtAvailable[ch.id] ? (
                      <span className="mt-badge"> · Terjemahan tersedia</span>
                    ) : null}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
