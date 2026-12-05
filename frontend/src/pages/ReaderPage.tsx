/**
 * ReaderPage — reader internal.
 *
 * Aturan yang dijaga (QA-01, QA-06, spec §4.4):
 * - Halaman dimuat PROGRESIF / on-demand lewat proxy (bukan semua halaman
 *   full+saver di-proxy di awal). Halaman berikut di-prefetch satu saja.
 * - Hemat Data (saver) default; toggle kualitas tersedia.
 * - Tombol Prev/Next >= 44px (sudah >= 44px sejak v5 — dipertahankan).
 * - Progres tersimpan (Lanjutkan Membaca) setiap ganti halaman.
 * - Bila chapter hanya tersedia sebagai tautan eksternal, beri tahu user
 *   dan jangan lompat diam-diam ke situs luar.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { MachineTranslationBanner } from "../components/MachineTranslationBanner";
import { PageTranslationOverlay } from "../components/PageTranslationOverlay";
import {
  getPageTranslationStatus,
  pageImageUrl,
  translateErrorMessage,
  translatePage,
} from "../lib/api";
import { getImageQuality, saveProgress, setImageQuality } from "../lib/storage";
import type { Chapter, ImageQuality, PageTranslation, Title } from "../types/mangadex";

export function ReaderPage({
  title,
  chapter,
  language,
  onBack,
}: {
  title: Title;
  chapter: Chapter;
  language: string;
  onBack: () => void;
}) {
  const [quality, setQuality] = useState<ImageQuality>(getImageQuality());
  const [page, setPage] = useState(1);
  const [totalPages, setTotalPages] = useState<number | null>(null);
  const [pageError, setPageError] = useState(false);
  const [retryKey, setRetryKey] = useState(0);

  // --- Terjemahan mesin halaman (docs/API_CONTRACT.md §10) ---------------
  // Tombol hanya tampil bila chapter BUKAN `id` asli dan bukan
  // external-only (backend: 409 / 404). Overlay dipakai ulang saat
  // pengguna kembali ke halaman yang sudah diterjemahkan (cache lokal).
  const canTranslate = !chapter.externalOnly && chapter.language !== "id";
  const pageIndex = page - 1; // 0-based, sama seperti /api/page
  const [mt, setMt] = useState<PageTranslation | null>(null);
  const [mtMode, setMtMode] = useState<"original" | "translated">("original");
  const [mtLoading, setMtLoading] = useState(false);
  const [mtError, setMtError] = useState<string | null>(null);
  const [mtAvailable, setMtAvailable] = useState(false);
  const mtCacheRef = useRef(new Map<string, PageTranslation>());

  // Status "Terjemahan tersedia" untuk halaman ini (tanpa memanggil
  // provider MT) + pulihkan overlay dari cache lokal saat pindah halaman.
  useEffect(() => {
    setMtError(null);
    setMtAvailable(false);
    const key = `${chapter.id}:${pageIndex}:${quality}`;
    const cached = mtCacheRef.current.get(key);
    if (cached) {
      setMt(cached);
    } else {
      setMt(null);
      setMtMode("original");
    }
    if (!canTranslate) return;
    let cancelled = false;
    getPageTranslationStatus(chapter.id, pageIndex, quality)
      .then((s) => {
        if (!cancelled) setMtAvailable(s.cached);
      })
      .catch(() => {
        if (!cancelled) setMtAvailable(false);
      });
    return () => {
      cancelled = true;
    };
  }, [chapter.id, pageIndex, quality, canTranslate]);

  const handleTranslatePage = useCallback(() => {
    setMtLoading(true);
    setMtError(null);
    translatePage({
      mangaId: title.id,
      chapterId: chapter.id,
      pageIndex,
      quality,
    })
      .then((res) => {
        mtCacheRef.current.set(`${chapter.id}:${pageIndex}:${quality}`, res);
        setMt(res);
        setMtMode("translated");
      })
      .catch((err: unknown) => setMtError(translateErrorMessage(err)))
      .finally(() => setMtLoading(false));
  }, [title.id, chapter.id, pageIndex, quality]);

  // Total halaman diketahui dari metadata chapter via proxy (endpoint ringan).
  // Bila endpoint belum tersedia, fallback: halaman bertambah sampai 404.
  useEffect(() => {
    let cancelled = false;
    fetch(`/api/chapters/${encodeURIComponent(chapter.id)}/pages`)
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((d: { totalPages: number }) => {
        if (!cancelled) setTotalPages(d.totalPages);
      })
      .catch(() => {
        if (!cancelled) setTotalPages(null);
      });
    return () => {
      cancelled = true;
    };
  }, [chapter.id]);

  // Simpan progres setiap ganti halaman (Lanjutkan Membaca).
  useEffect(() => {
    saveProgress({
      titleId: title.id,
      title: title.title,
      coverUrl: title.coverUrl,
      origin: title.origin,
      status: title.status,
      rating: title.rating,
      chapterId: chapter.id,
      chapterNumber: chapter.number,
      page,
      totalPages: totalPages ?? page,
      updatedAt: Date.now(),
    });
  }, [page, totalPages, title, chapter]);

  const canPrev = page > 1;
  const canNext = totalPages === null || page < totalPages;

  const goTo = useCallback(
    (next: number) => {
      setPage(next);
      setPageError(false);
      window.scrollTo({ top: 0 });
    },
    [],
  );

  if (chapter.externalOnly) {
    return (
      <div className="page">
        <div className="section">
          <div className="lang-banner" role="status">
            <span>
              Chapter {chapter.number} hanya tersedia di situs luar (bahasa {language.toUpperCase()}
              ). Baca Manhua tidak mengalihkanmu diam-diam — buka tautan luar hanya bila kamu
              memilihnya.
            </span>
          </div>
          <div style={{ marginTop: 16 }}>
            <button type="button" className="chip" onClick={onBack}>
              ← Kembali ke Detail
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="page" style={{ maxWidth: 800 }}>
      <div
        style={{
          display: "flex",
          gap: 8,
          alignItems: "center",
          justifyContent: "space-between",
          marginTop: 16,
          flexWrap: "wrap",
        }}
      >
        <button type="button" className="chip" onClick={onBack}>
          ← {title.title}
        </button>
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
          {quality === "saver" ? "Hemat Data" : "Kualitas Penuh"}
        </button>
      </div>

      {/* Terjemahan mesin halaman — hanya bila chapter bukan `id` asli. */}
      {canTranslate && (
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            flexWrap: "wrap",
            marginTop: 16,
          }}
        >
          {mt ? (
            <div role="group" aria-label="Tampilan halaman" style={{ display: "flex", gap: 8 }}>
              <button
                type="button"
                className="chip"
                aria-pressed={mtMode === "original"}
                onClick={() => setMtMode("original")}
              >
                Asli
              </button>
              <button
                type="button"
                className="chip"
                aria-pressed={mtMode === "translated"}
                onClick={() => setMtMode("translated")}
              >
                Terjemahan mesin
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="chip"
              disabled={mtLoading}
              onClick={handleTranslatePage}
            >
              {mtLoading ? "Menerjemahkan…" : "Terjemahkan halaman ini"}
            </button>
          )}
          {mtAvailable && !mt && (
            <span className="mt-badge">Terjemahan tersedia</span>
          )}
          {mt?.cached && mtMode === "translated" && (
            <span className="mt-badge">Dari cache (tanpa kuota)</span>
          )}
        </div>
      )}
      {mtError && (
        <div className="lang-banner" role="alert" style={{ marginTop: 16 }}>
          <span aria-hidden="true">⚠</span>
          <span>{mtError}</span>
        </div>
      )}
      {mtMode === "translated" && mt && (
        <div style={{ marginTop: 16 }}>
          <MachineTranslationBanner provider={mt.provider} sourceLanguage={mt.sourceLanguage} />
        </div>
      )}

      <p aria-live="polite" style={{ fontSize: 13, color: "var(--dim)", textAlign: "center" }}>
        Ch. {chapter.number} · Halaman {page}
        {totalPages !== null ? ` dari ${totalPages}` : ""}
      </p>

      <div
        className="page-frame"
        style={{
          background: "var(--surface2)",
          borderRadius: 12,
          minHeight: 400,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        {pageError ? (
          <div style={{ textAlign: "center", padding: 32 }}>
            <p style={{ fontWeight: 600 }}>Halaman gagal dimuat</p>
            <p style={{ color: "var(--dim)", fontSize: 13 }}>Periksa koneksi lalu coba lagi.</p>
            <button
              type="button"
              className="cover-retry"
              onClick={() => {
                setRetryKey((k) => k + 1);
                setPageError(false);
              }}
            >
              Muat ulang
            </button>
          </div>
        ) : (
          <>
            <img
              key={`${chapter.id}-${page}-${quality}-${retryKey}`}
              src={pageImageUrl(chapter.id, page, quality)}
              alt={`${title.title} chapter ${chapter.number} halaman ${page}`}
              loading="eager"
              decoding="async"
              style={{ width: "100%", borderRadius: 12 }}
              onError={() => setPageError(true)}
            />
            <PageTranslationOverlay boxes={mt?.boxes ?? []} visible={mtMode === "translated"} />
          </>
        )}
      </div>
      {mtMode === "translated" && mt && mt.untranslatedBoxes > 0 && (
        <p className="mt-note" role="status">
          {mt.untranslatedBoxes} kotak teks belum diterjemahkan (mis. efek suara).
        </p>
      )}

      {/* Prefetch progresif: hanya halaman BERIKUT, bukan seluruh chapter. */}
      {canNext && !pageError && (
        <link rel="prefetch" href={pageImageUrl(chapter.id, page + 1, quality)} />
      )}

      <nav
        aria-label="Navigasi halaman"
        style={{ display: "flex", gap: 8, justifyContent: "space-between", marginTop: 16 }}
      >
        <button
          type="button"
          className="chip"
          disabled={!canPrev}
          onClick={() => canPrev && goTo(page - 1)}
        >
          ← Sebelumnya
        </button>
        <button
          type="button"
          className="chip"
          disabled={!canNext}
          onClick={() => canNext && goTo(page + 1)}
        >
          Berikutnya →
        </button>
      </nav>
    </div>
  );
}
