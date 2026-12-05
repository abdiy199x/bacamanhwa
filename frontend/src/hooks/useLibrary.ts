/**
 * useBookmarks + useContinueReading — state lokal (localStorage).
 * Dipakai Koleksi dan strip "Lanjutkan Membaca"; keduanya me-render
 * CoverCard yang SAMA dengan Beranda (ISO 9241-125 konsistensi).
 */
import { useCallback, useState } from "react";
import {
  getBookmarks,
  getHistory,
  isBookmarked,
  removeHistory,
  toggleBookmark,
} from "../lib/storage";
import type { Bookmark, ContinueReadingEntry } from "../types/mangadex";

export function useBookmarks() {
  const [bookmarks, setBookmarks] = useState<Bookmark[]>(() => getBookmarks());
  const toggle = useCallback((b: Bookmark) => setBookmarks(toggleBookmark(b)), []);
  const saved = useCallback((titleId: string) => isBookmarked(titleId), [bookmarks]);
  return { bookmarks, toggle, saved };
}

export function useContinueReading() {
  const [history, setHistory] = useState<ContinueReadingEntry[]>(() => getHistory());
  const refresh = useCallback(() => setHistory(getHistory()), []);
  const remove = useCallback((titleId: string) => {
    removeHistory(titleId);
    setHistory(getHistory());
  }, []);
  return { history, refresh, remove };
}
