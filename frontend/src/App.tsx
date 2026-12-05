/**
 * App.tsx — routing sederhana berbasis state (tanpa router eksternal).
 * Rute: home | collection | detail | reader.
 *
 * Nav bawah/persistent: semua tombol min-h 44px (spec §4.4).
 * Navigasi Beranda/Koleksi konsisten (ISO 9241-110 mudah dipelajari).
 */
import { useState } from "react";
import { HomePage } from "./pages/HomePage";
import { CollectionPage } from "./pages/CollectionPage";
import { DetailPage } from "./pages/DetailPage";
import { ReaderPage } from "./pages/ReaderPage";
import type { Chapter, ContinueReadingEntry, Title } from "./types/mangadex";

type Route =
  | { name: "home" }
  | { name: "collection" }
  | { name: "detail"; titleId: string }
  | { name: "reader"; title: Title; chapter: Chapter; language: string };

export default function App() {
  const [route, setRoute] = useState<Route>({ name: "home" });

  const openTitle = (t: Title) => setRoute({ name: "detail", titleId: t.id });
  const resume = (e: ContinueReadingEntry) =>
    setRoute({
      name: "reader",
      title: {
        id: e.titleId,
        title: e.title,
        coverUrl: e.coverUrl,
        origin: e.origin,
        status: e.status,
        rating: e.rating,
        latestChapter: null,
        genres: [],
      },
      chapter: { id: e.chapterId, number: e.chapterNumber, title: "", language: "id", externalOnly: false },
      language: "id",
    });

  return (
    <div>
      <header
        style={{
          position: "sticky",
          top: 0,
          zIndex: 10,
          background: "var(--bg)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <div
          className="page"
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            justifyContent: "space-between",
            paddingTop: 8,
            paddingBottom: 8,
          }}
        >
          <button
            type="button"
            onClick={() => setRoute({ name: "home" })}
            style={{
              background: "none",
              border: 0,
              color: "inherit",
              font: "inherit",
              fontSize: 18,
              fontWeight: 700,
              minHeight: 44,
              cursor: "pointer",
            }}
            aria-label="Baca Manhua — ke Beranda"
          >
            Baca Manhua
          </button>
          <nav aria-label="Navigasi utama" style={{ display: "flex", gap: 8 }}>
            <button
              type="button"
              className="chip"
              aria-current={route.name === "home" ? "page" : undefined}
              onClick={() => setRoute({ name: "home" })}
            >
              Beranda
            </button>
            <button
              type="button"
              className="chip"
              aria-current={route.name === "collection" ? "page" : undefined}
              onClick={() => setRoute({ name: "collection" })}
            >
              Koleksi
            </button>
          </nav>
        </div>
      </header>

      <main>
        {route.name === "home" && <HomePage onOpenTitle={openTitle} onResume={resume} />}
        {route.name === "collection" && <CollectionPage onOpenTitle={openTitle} />}
        {route.name === "detail" && (
          <DetailPage
            titleId={route.titleId}
            onBack={() => setRoute({ name: "home" })}
            onRead={(chapter, language, title) =>
              setRoute({ name: "reader", title, chapter, language })
            }
          />
        )}
        {route.name === "reader" && (
          <ReaderPage
            title={route.title}
            chapter={route.chapter}
            language={route.language}
            onBack={() => setRoute({ name: "detail", titleId: route.title.id })}
          />
        )}
      </main>

      <footer className="page" style={{ paddingTop: 16, paddingBottom: 32 }}>
        <p style={{ fontSize: 12, color: "var(--dim)", lineHeight: 1.6 }}>
          Baca Manhua — data judul dari MangaDex API (legal). Cover &amp; halaman dimuat lewat
          proxy server sendiri. Bukan situs komersial, tanpa iklan. Konten milik pemegang hak
          dan grup scanlation masing-masing; permintaan takedown diproses 24–48 jam.
        </p>
      </footer>
    </div>
  );
}
