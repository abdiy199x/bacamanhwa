/**
 * useSearch — pencarian judul (debounce 300 ms).
 * Status hasil diumumkan lewat aria-live di SearchBar/ResultStatus
 * (ISO 9241-110 deskriptif; WCAG 2.2 AA status message).
 * 0 hasil = pesan jelas, bukan halaman kosong.
 */
import { useEffect, useRef, useState } from "react";
import { searchTitles } from "../lib/api";
import type { Title } from "../types/mangadex";

export interface SearchState {
  query: string;
  setQuery: (q: string) => void;
  results: Title[];
  total: number;
  searching: boolean;
  error: string | null;
  /** Teks status untuk aria-live="polite". */
  statusText: string;
}

export function useSearch(): SearchState {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Title[]>([]);
  const [total, setTotal] = useState(0);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    window.clearTimeout(timer.current);
    const q = query.trim();
    if (q.length < 2) {
      setResults([]);
      setTotal(0);
      setSearching(false);
      setError(null);
      return;
    }
    setSearching(true);
    timer.current = window.setTimeout(() => {
      searchTitles(q)
        .then((res) => {
          setResults(res.titles);
          setTotal(res.total);
          setError(null);
        })
        .catch(() => setError("Pencarian gagal. Periksa koneksi lalu coba lagi."))
        .finally(() => setSearching(false));
    }, 300);
    return () => window.clearTimeout(timer.current);
  }, [query]);

  const statusText = error
    ? error
    : searching
      ? "Mencari…"
      : query.trim().length >= 2
        ? total === 0
          ? `Tidak ada hasil untuk "${query.trim()}".`
          : `${total} judul ditemukan untuk "${query.trim()}".`
        : "";

  return { query, setQuery, results, total, searching, error, statusText };
}
