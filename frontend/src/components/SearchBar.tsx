/**
 * SearchBar + ResultStatus + EmptyState + LoadMoreButton.
 *
 * - Input & tombol Cari: 44px (spec §4.4). Input 16px agar iOS tidak auto-zoom.
 * - Status hasil diumumkan via aria-live="polite" (ISO 9241-110 deskriptif;
 *   WCAG 2.2 AA status message): "Memuat…" / "24 judul dimuat" / 0 hasil.
 * - 0 hasil menampilkan pesan jelas, bukan halaman kosong (toleran kesalahan).
 */
import type { FormEvent } from "react";

export function SearchBar({
  query,
  onQueryChange,
  onSubmit,
}: {
  query: string;
  onQueryChange: (q: string) => void;
  onSubmit: () => void;
}) {
  return (
    <form
      role="search"
      aria-label="Cari judul"
      style={{ display: "flex", gap: 8 }}
      onSubmit={(e: FormEvent) => {
        e.preventDefault();
        onSubmit();
      }}
    >
      <label htmlFor="search-input" className="visually-hidden">
        Cari manhwa, manhua, atau manga
      </label>
      <input
        id="search-input"
        className="search-input"
        type="search"
        value={query}
        onChange={(e) => onQueryChange(e.target.value)}
        placeholder="Cari judul, mis. Solo Leveling"
        autoComplete="off"
      />
      <button type="submit" className="search-button">
        Cari
      </button>
    </form>
  );
}

/** Status hasil filter/pencarian — satu-satunya sumber aria-live. */
export function ResultStatus({ text }: { text: string }) {
  return (
    <p aria-live="polite" style={{ fontSize: 13, color: "var(--dim)", margin: "8px 0 0" }}>
      {text}
    </p>
  );
}

export function EmptyState({ title, message, action }: { title: string; message: string; action?: React.ReactNode }) {
  return (
    <div style={{ textAlign: "center", padding: "32px 16px" }} role="status">
      <p style={{ fontWeight: 600, margin: "0 0 8px" }}>{title}</p>
      <p style={{ color: "var(--dim)", fontSize: 13, margin: "0 0 16px" }}>{message}</p>
      {action}
    </div>
  );
}

export function LoadMoreButton({
  onClick,
  loading,
  disabled,
}: {
  onClick: () => void;
  loading: boolean;
  disabled: boolean;
}) {
  if (disabled) return null;
  return (
    <div style={{ display: "flex", justifyContent: "center", marginTop: 24 }}>
      <button
        type="button"
        className="chip"
        onClick={onClick}
        disabled={loading}
        aria-busy={loading}
      >
        {loading ? "Memuat…" : "Muat Lebih Banyak"}
      </button>
    </div>
  );
}
