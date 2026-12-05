/**
 * HomePage — Beranda.
 * Susunan: Hero → Lanjutkan Membaca → Pencarian → Filter → Grid katalog.
 *
 * Aturan yang dijaga di sini (spec §4):
 * - Muat awal 16 judul (QA-02); skeleton 6 di mobile.
 * - Grid memakai TitleGrid (SATU definisi grid) + CoverCard.
 * - Status hasil diumumkan via aria-live (ResultStatus).
 * - Error daftar katalog: pesan + tombol "Coba Lagi" (toleran kesalahan).
 */
import { useMemo, useState } from "react";
import { Hero } from "../components/Hero";
import { ContinueReading } from "../components/ContinueReading";
import { FilterBar, type FilterState } from "../components/FilterBar";
import { EmptyState, LoadMoreButton, ResultStatus, SearchBar } from "../components/SearchBar";
import { SectionHeading, TitleGrid, TitleGridSkeleton } from "../components/TitleGrid";
import { useContinueReading } from "../hooks/useLibrary";
import { useSearch } from "../hooks/useSearch";
import { useTitles } from "../hooks/useTitles";
import type { ContinueReadingEntry, Title } from "../types/mangadex";

export function HomePage({
  onOpenTitle,
  onResume,
}: {
  onOpenTitle: (t: Title) => void;
  onResume: (e: ContinueReadingEntry) => void;
}) {
  const [filters, setFilters] = useState<FilterState>({
    origin: "all",
    genre: "",
    status: "",
    sort: "followed",
  });
  const { history } = useContinueReading();
  const catalog = useTitles(filters);
  const search = useSearch();

  const searching = search.query.trim().length >= 2;
  const heroTitles = useMemo(() => catalog.titles.slice(0, 5), [catalog.titles]);

  const statusText = catalog.loading
    ? "Memuat…"
    : catalog.error
      ? catalog.error
      : searching
        ? search.statusText
        : `${catalog.total} judul dimuat`;

  return (
    <div className="page">
      <section className="section" aria-label="Unggulan">
        {catalog.loading ? (
          <div className="skeleton-box" style={{ minHeight: 180 }} aria-hidden="true" />
        ) : (
          <Hero titles={heroTitles} onOpen={onOpenTitle} />
        )}
      </section>

      <ContinueReading history={history} onOpen={onOpenTitle} onResume={onResume} />

      <section className="section" aria-label="Pencarian dan filter">
        <SearchBar query={search.query} onQueryChange={search.setQuery} onSubmit={() => {}} />
        <div style={{ marginTop: 16 }}>
          <FilterBar filters={filters} onChange={setFilters} />
        </div>
        <ResultStatus text={statusText} />
      </section>

      <section className="section" aria-label="Jelajahi Komik Asia">
        <SectionHeading>Jelajahi Komik Asia</SectionHeading>

        {catalog.loading ? (
          <TitleGridSkeleton count={6} />
        ) : catalog.error ? (
          <EmptyState
            title="Daftar gagal dimuat"
            message={catalog.error}
            action={
              <button type="button" className="chip" onClick={catalog.retry}>
                Coba Lagi
              </button>
            }
          />
        ) : searching ? (
          search.searching ? (
            <TitleGridSkeleton count={6} />
          ) : search.results.length === 0 ? (
            <EmptyState
              title="Tidak ada hasil"
              message={`Tidak ada judul yang cocok dengan "${search.query.trim()}". Coba kata kunci lain.`}
            />
          ) : (
            <TitleGrid titles={search.results} onOpen={onOpenTitle} label="Hasil pencarian" />
          )
        ) : catalog.titles.length === 0 ? (
          <EmptyState title="Belum ada judul" message="Coba ubah filter atau periksa lagi nanti." />
        ) : (
          <>
            <TitleGrid titles={catalog.titles} onOpen={onOpenTitle} label="Jelajahi Komik Asia" />
            <LoadMoreButton
              onClick={catalog.loadMore}
              loading={catalog.loadingMore}
              disabled={!catalog.hasMore}
            />
          </>
        )}
      </section>
    </div>
  );
}
