/**
 * ContinueReading — strip "Lanjutkan Membaca".
 * Memakai CoverCard yang SAMA dengan katalog (ISO 9241-125 konsistensi):
 * satu badge, satu judul, rating/status di meta + label progres.
 * `alt` cover terisi via CoverCard (bukan alt="" seperti v5).
 */
import type { ContinueReadingEntry, Title } from "../types/mangadex";
import { CoverCard } from "./CoverCard";

function entryToTitle(e: ContinueReadingEntry): Title {
  return {
    id: e.titleId,
    title: e.title,
    coverUrl: e.coverUrl,
    origin: e.origin,
    status: e.status,
    rating: e.rating,
    latestChapter: null,
    genres: [],
  };
}

export function ContinueReading({
  history,
  onOpen,
  onResume,
}: {
  history: ContinueReadingEntry[];
  onOpen: (t: Title) => void;
  /** Lanjut ke chapter+halaman yang tersimpan. */
  onResume: (entry: ContinueReadingEntry) => void;
}) {
  if (history.length === 0) return null;

  return (
    <section className="section" aria-label="Lanjutkan Membaca">
      <h2 className="section-title">Lanjutkan Membaca</h2>
      <div
        style={{
          display: "flex",
          gap: 16,
          overflowX: "auto",
          paddingBottom: 8,
        }}
      >
        {history.map((entry) => (
          <div key={entry.titleId} style={{ width: 148, flexShrink: 0, minWidth: 0 }}>
            <CoverCard
              title={entryToTitle(entry)}
              onOpen={onOpen}
              progressLabel={`Ch. ${entry.chapterNumber} · Hal. ${entry.page}/${entry.totalPages}`}
            />
            <button
              type="button"
              className="chip"
              style={{ marginTop: 8, width: "100%", justifyContent: "center" }}
              onClick={() => onResume(entry)}
            >
              Lanjutkan · Hal. {entry.page}
            </button>
          </div>
        ))}
      </div>
    </section>
  );
}
