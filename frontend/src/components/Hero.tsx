/**
 * Hero — carousel judul unggulan.
 *
 * Spec §4.4: dot carousel (6x6 px) BUKAN lagi satu-satunya target.
 * Navigasi utama = tombol Prev/Next 44x44. Dot hanya indikator
 * (aria-hidden, bukan tombol).
 */
import { useEffect, useState } from "react";
import { ORIGIN_LABEL, type Title } from "../types/mangadex";
import { CoverImage } from "./CoverImage";

export function Hero({ titles, onOpen }: { titles: Title[]; onOpen: (t: Title) => void }) {
  const [index, setIndex] = useState(0);
  const [paused, setPaused] = useState(false);
  const current = titles[index];
  const count = titles.length;

  useEffect(() => {
    if (count <= 1 || paused) return;
    const t = window.setInterval(() => setIndex((i) => (i + 1) % count), 6000);
    return () => window.clearInterval(t);
  }, [count, paused]);

  if (!current) return null;

  const prev = () => setIndex((i) => (i - 1 + count) % count);
  const next = () => setIndex((i) => (i + 1) % count);

  return (
    <section
      aria-roledescription="carousel"
      aria-label="Judul unggulan"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      style={{
        position: "relative",
        borderRadius: 12,
        overflow: "hidden",
        background: "var(--surface)",
      }}
    >
      <div
        style={{ display: "flex", gap: 16, padding: 16, alignItems: "flex-start" }}
        onClick={() => onOpen(current)}
      >
        <div style={{ width: 120, flexShrink: 0 }}>
          <div className="cover-box" style={{ aspectRatio: "3 / 4", minHeight: 148 }}>
            <CoverImage src={current.coverUrl} alt={current.title} eager />
          </div>
        </div>
        <div style={{ minWidth: 0 }}>
          <p style={{ fontSize: 12, color: "var(--dim)", margin: "0 0 8px" }}>
            {ORIGIN_LABEL[current.origin]}
          </p>
          <h2 style={{ fontSize: 20, margin: "0 0 8px", lineHeight: 1.3 }}>{current.title}</h2>
          {current.description && (
            <p
              style={{
                fontSize: 13,
                color: "var(--dim)",
                margin: 0,
                display: "-webkit-box",
                WebkitLineClamp: 3,
                WebkitBoxOrient: "vertical",
                overflow: "hidden",
              }}
            >
              {current.description}
            </p>
          )}
        </div>
      </div>

      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 16px 16px",
        }}
      >
        <button type="button" className="hero-nav-btn" onClick={prev} aria-label="Judul unggulan sebelumnya">
          ‹
        </button>
        {/* Dot HANYA indikator — bukan tombol, bukan satu-satunya target. */}
        <div aria-hidden="true" style={{ display: "flex", gap: 8 }}>
          {titles.map((t, i) => (
            <span key={t.id} className="hero-dot" aria-current={i === index ? "true" : undefined} />
          ))}
        </div>
        <button type="button" className="hero-nav-btn" onClick={next} aria-label="Judul unggulan berikutnya">
          ›
        </button>
      </div>
      <p className="visually-hidden" aria-live="polite">
        {`Judul unggulan ${index + 1} dari ${count}: ${current.title}`}
      </p>
    </section>
  );
}
