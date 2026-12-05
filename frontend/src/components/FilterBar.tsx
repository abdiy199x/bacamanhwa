/**
 * FilterBar — tab asal + chip genre + chip status + urutan.
 *
 * - Semua chip/pill: min-h 44px (spec §4.4; sebelumnya nav ~36px, chip ~30px).
 * - Chip memakai aria-pressed; tab asal memakai role=tablist + aria-selected.
 * - Perubahan filter mengumumkan status lewat ResultStatus (aria-live)
 *   di view yang memakai FilterBar.
 */
import type { Origin } from "../types/mangadex";

export const ORIGIN_TABS: { value: Origin | "all"; label: string }[] = [
  { value: "all", label: "Semua" },
  { value: "kr", label: "Korea" },
  { value: "cn", label: "China" },
  { value: "jp", label: "Jepang" },
];

export const GENRES = [
  "Action",
  "Adventure",
  "Fantasy",
  "Romance",
  "Drama",
  "Comedy",
  "Horror",
  "Mystery",
  "Sci-fi",
  "Slice of Life",
  "Sports",
  "Supernatural",
  "Thriller",
] as const;

export const STATUS_OPTIONS = [
  { value: "", label: "Semua Status" },
  { value: "ongoing", label: "Berlanjut" },
  { value: "completed", label: "Tamat" },
  { value: "hiatus", label: "Hiatus" },
] as const;

export const SORT_OPTIONS = [
  { value: "followed", label: "Paling Diikuti" },
  { value: "latest", label: "Terbaru" },
  { value: "rating", label: "Rating Tertinggi" },
] as const;

export interface FilterState {
  origin: Origin | "all";
  genre: string;
  status: string;
  sort: "followed" | "latest" | "rating";
}

export function FilterBar({
  filters,
  onChange,
}: {
  filters: FilterState;
  onChange: (next: FilterState) => void;
}) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      {/* Tab asal */}
      <div role="tablist" aria-label="Filter asal" style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        {ORIGIN_TABS.map((tab) => (
          <button
            key={tab.value}
            type="button"
            role="tab"
            aria-selected={filters.origin === tab.value}
            className={`chip${filters.origin === tab.value ? " chip--active" : ""}`}
            onClick={() => onChange({ ...filters, origin: tab.value })}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* Chip genre — scroll horizontal di mobile, tetap 44px */}
      <div
        role="group"
        aria-label="Filter genre"
        style={{ display: "flex", gap: 8, overflowX: "auto", paddingBottom: 8 }}
      >
        <button
          type="button"
          className={`chip${filters.genre === "" ? " chip--active" : ""}`}
          aria-pressed={filters.genre === ""}
          onClick={() => onChange({ ...filters, genre: "" })}
        >
          Semua Genre
        </button>
        {GENRES.map((g) => (
          <button
            key={g}
            type="button"
            className={`chip${filters.genre === g ? " chip--active" : ""}`}
            aria-pressed={filters.genre === g}
            onClick={() => onChange({ ...filters, genre: filters.genre === g ? "" : g })}
          >
            {g}
          </button>
        ))}
      </div>

      {/* Status + urutan */}
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <label className="visually-hidden" htmlFor="filter-status">
          Status
        </label>
        <select
          id="filter-status"
          className="chip"
          value={filters.status}
          onChange={(e) => onChange({ ...filters, status: e.target.value })}
          style={{ appearance: "none" }}
        >
          {STATUS_OPTIONS.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
        <label className="visually-hidden" htmlFor="filter-sort">
          Urutan
        </label>
        <select
          id="filter-sort"
          className="chip"
          value={filters.sort}
          onChange={(e) =>
            onChange({ ...filters, sort: e.target.value as FilterState["sort"] })
          }
          style={{ appearance: "none" }}
        >
          {SORT_OPTIONS.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
