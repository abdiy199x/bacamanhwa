/**
 * useTitles — daftar katalog Beranda (filter asal/genre/status + urutan).
 * Muat awal: 16 judul (INITIAL_LOAD_COUNT, regresi QA-02).
 * "Muat Lebih Banyak" menambah 16 per klik; tidak ada duplikat
 * (dedup by id) — kriteria §4.5 poin 3.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { browseTitles, INITIAL_LOAD_COUNT, PAGE_SIZE, type BrowseParams } from "../lib/api";
import type { Title } from "../types/mangadex";

export interface TitlesState {
  titles: Title[];
  total: number;
  loading: boolean;
  loadingMore: boolean;
  error: string | null;
  hasMore: boolean;
  loadMore: () => void;
  retry: () => void;
}

export function useTitles(params: Omit<BrowseParams, "offset" | "limit">): TitlesState {
  const [titles, setTitles] = useState<Title[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const paramsRef = useRef(params);
  paramsRef.current = params;

  const load = useCallback(async (offset: number, append: boolean) => {
    if (append) setLoadingMore(true);
    else setLoading(true);
    setError(null);
    try {
      const res = await browseTitles({
        ...paramsRef.current,
        offset,
        limit: append ? PAGE_SIZE : INITIAL_LOAD_COUNT,
      });
      setTotal(res.total);
      setTitles((prev) => {
        const merged = append ? [...prev, ...res.titles] : res.titles;
        // Dedup by id — "Muat Lebih Banyak" 3x tidak boleh duplikat.
        return [...new Map(merged.map((t) => [t.id, t])).values()];
      });
    } catch {
      setError("Daftar gagal dimuat. Periksa koneksi lalu coba lagi.");
    } finally {
      setLoading(false);
      setLoadingMore(false);
    }
  }, []);

  useEffect(() => {
    void load(0, false);
  }, [params.origin, params.genre, params.status, params.sort, load]);

  const loadMore = useCallback(() => {
    void load(titles.length, true);
  }, [titles.length, load]);

  return {
    titles,
    total,
    loading,
    loadingMore,
    error,
    hasMore: titles.length < total,
    loadMore,
    retry: () => void load(0, false),
  };
}
