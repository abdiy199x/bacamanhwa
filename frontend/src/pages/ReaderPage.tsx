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
import { useCallback, useEffect, useState } from "react";
import { pageImageUrl } from "../lib/api";
import { getImageQuality, saveProgress, setImageQuality } from "../lib/storage";
import type { Chapter, ImageQuality, Title } from "../types/mangadex";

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

      <p aria-live="polite" style={{ fontSize: 13, color: "var(--dim)", textAlign: "center" }}>
        Ch. {chapter.number} · Halaman {page}
        {totalPages !== null ? ` dari ${totalPages}` : ""}
      </p>

      <div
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
          <img
            key={`${chapter.id}-${page}-${quality}-${retryKey}`}
            src={pageImageUrl(chapter.id, page, quality)}
            alt={`${title.title} chapter ${chapter.number} halaman ${page}`}
            loading="eager"
            decoding="async"
            style={{ width: "100%", borderRadius: 12 }}
            onError={() => setPageError(true)}
          />
        )}
      </div>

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
