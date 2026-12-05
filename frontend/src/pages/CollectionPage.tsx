/**
 * CollectionPage — Koleksi (bookmark).
 *
 * PENTING (spec §4.1): kartu bookmark DULU ditulis tangan terpisah di
 * LibraryView — sekarang memakai CoverCard yang SAMA dengan Beranda.
 * Satu gaya kartu = satu perilaku badge/judul/error di semua tempat.
 */
import { SectionHeading, TitleGrid } from "../components/TitleGrid";
import { EmptyState } from "../components/SearchBar";
import { useBookmarks } from "../hooks/useLibrary";
import type { Title } from "../types/mangadex";

export function CollectionPage({ onOpenTitle }: { onOpenTitle: (t: Title) => void }) {
  const { bookmarks } = useBookmarks();

  const titles: Title[] = bookmarks.map((b) => ({
    id: b.titleId,
    title: b.title,
    coverUrl: b.coverUrl,
    origin: b.origin,
    status: b.status,
    rating: b.rating,
    latestChapter: b.latestChapter,
    genres: [],
  }));

  return (
    <div className="page">
      <section className="section" aria-label="Koleksi saya">
        <SectionHeading>Koleksi Saya</SectionHeading>
        {titles.length === 0 ? (
          <EmptyState
            title="Koleksi masih kosong"
            message="Ketuk ikon bookmark di halaman detail judul untuk menyimpan ke koleksi."
          />
        ) : (
          <>
            <p aria-live="polite" style={{ fontSize: 13, color: "var(--dim)", margin: "0 0 16px" }}>
              {titles.length} judul tersimpan
            </p>
            <TitleGrid titles={titles} onOpen={onOpenTitle} label="Koleksi saya" />
          </>
        )}
      </section>
    </div>
  );
}
