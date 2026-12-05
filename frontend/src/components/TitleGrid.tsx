/**
 * TitleGrid — SATU definisi grid katalog (spec §4.2).
 * Dipakai Beranda, Koleksi, hasil pencarian, dan skeleton.
 * JANGAN menulis grid-cols manual di view — pakai komponen ini.
 *
 * - 2 kolom < 420px · 3 kolom >= 420px · 4 kolom sm · 6 kolom lg
 * - gap 16px (kelipatan 8), items-start
 * - Skeleton: 6 buah di mobile (bukan 12) — sesuai grid 2 kolom.
 */
import type { ReactNode } from "react";
import type { Title } from "../types/mangadex";
import { CoverCard } from "./CoverCard";

export function TitleGrid({
  titles,
  onOpen,
  label,
}: {
  titles: Title[];
  onOpen: (t: Title) => void;
  label?: string;
}) {
  return (
    <div className="title-grid" role="list" aria-label={label ?? "Daftar judul"}>
      {titles.map((t) => (
        <div key={t.id} role="listitem" style={{ minWidth: 0 }}>
          <CoverCard title={t} onOpen={onOpen} />
        </div>
      ))}
    </div>
  );
}

export function TitleGridSkeleton({ count = 6 }: { count?: number }) {
  return (
    <div className="title-grid" aria-hidden="true">
      {Array.from({ length: count }, (_, i) => (
        <div key={i} style={{ minWidth: 0 }}>
          <div className="skeleton-box" />
          <div
            style={{
              height: 13,
              marginTop: 8,
              borderRadius: 4,
              background: "var(--surface2)",
            }}
          />
          <div
            style={{
              height: 12,
              width: "70%",
              marginTop: 4,
              borderRadius: 4,
              background: "var(--surface2)",
            }}
          />
        </div>
      ))}
    </div>
  );
}

export function SectionHeading({ children }: { children: ReactNode }) {
  return <h2 className="section-title">{children}</h2>;
}
