/**
 * lib/storage.ts — Bookmark & Lanjutkan Membaca (localStorage).
 * Data lokal saja; tidak ada data user yang dikirim ke server.
 * Kunci berversi agar migrasi skema tidak merusak data lama.
 */
import type { Bookmark, ContinueReadingEntry, ImageQuality } from "../types/mangadex";

const KEYS = {
  bookmarks: "bacamanwhua.bookmarks.v1",
  history: "bacamanwhua.history.v1",
  quality: "bacamanwhua.imageQuality.v1",
  language: "bacamanwhua.chapterLang.v1",
} as const;

function read<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

function write(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* Storage penuh / privat: abaikan diam-diam, jangan crash halaman. */
  }
}

/* --- Bookmark --- */
export function getBookmarks(): Bookmark[] {
  return read<Bookmark[]>(KEYS.bookmarks, []);
}
export function isBookmarked(titleId: string): boolean {
  return getBookmarks().some((b) => b.titleId === titleId);
}
export function toggleBookmark(b: Bookmark): Bookmark[] {
  const list = getBookmarks();
  const next = list.some((x) => x.titleId === b.titleId)
    ? list.filter((x) => x.titleId !== b.titleId)
    : [...list, b];
  write(KEYS.bookmarks, next);
  return next;
}

/* --- Lanjutkan Membaca --- */
export function getHistory(): ContinueReadingEntry[] {
  return read<ContinueReadingEntry[]>(KEYS.history, []).sort((a, b) => b.updatedAt - a.updatedAt);
}
export function saveProgress(entry: ContinueReadingEntry): void {
  const list = getHistory().filter((x) => x.titleId !== entry.titleId);
  write(KEYS.history, [entry, ...list].slice(0, 20));
}
export function removeHistory(titleId: string): void {
  write(
    KEYS.history,
    getHistory().filter((x) => x.titleId !== titleId),
  );
}

/* --- Preferensi --- */
export function getImageQuality(): ImageQuality {
  return read<ImageQuality>(KEYS.quality, "saver"); // Hemat Data = default
}
export function setImageQuality(q: ImageQuality): void {
  write(KEYS.quality, q);
}
export function getChapterLanguage(): string {
  return read<string>(KEYS.language, "id");
}
export function setChapterLanguage(lang: string): void {
  write(KEYS.language, lang);
}
