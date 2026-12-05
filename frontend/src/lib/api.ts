/**
 * lib/api.ts — Akses data MangaDex LEWAT PROXY SERVER SENDIRI.
 *
 * Aturan yang tidak boleh dilanggar (QA-01–QA-04, QA-06):
 * - Klien TIDAK PERNAH fetch langsung ke api.mangadex.org atau
 *   uploads.mangadex.org. Semua lewat `/api/*` (server mem-proxy).
 * - Gambar cover & halaman SELALU lewat proxy (`/api/cover`, `/api/page`).
 *   Tidak ada fallback diam-diam ke CDN langsung (QA-04).
 * - Muat awal home: 16 judul (bukan 24/39) — regresi QA-02.
 * - Reader: halaman dimuat progresif / on-demand, bukan semua halaman
 *   full+saver di-proxy di awal (QA-01).
 */
import type { Chapter, ImageQuality, Title } from "../types/mangadex";

export const INITIAL_LOAD_COUNT = 16;
export const PAGE_SIZE = 16;

async function fetchJson<T>(url: string): Promise<T> {
  const res = await fetch(url, { headers: { Accept: "application/json" } });
  if (!res.ok) throw new Error(`Permintaan gagal (${res.status})`);
  return (await res.json()) as T;
}

export interface BrowseParams {
  origin?: string; // "kr" | "cn" | "jp" | "all"
  genre?: string;
  status?: string;
  sort?: "followed" | "latest" | "rating";
  offset?: number;
  limit?: number;
}

export interface BrowseResult {
  titles: Title[];
  total: number;
}

export function browseTitles(params: BrowseParams): Promise<BrowseResult> {
  const q = new URLSearchParams();
  if (params.origin && params.origin !== "all") q.set("origin", params.origin);
  if (params.genre) q.set("genre", params.genre);
  if (params.status) q.set("status", params.status);
  if (params.sort) q.set("sort", params.sort);
  q.set("offset", String(params.offset ?? 0));
  q.set("limit", String(params.limit ?? INITIAL_LOAD_COUNT));
  return fetchJson<BrowseResult>(`/api/titles?${q.toString()}`);
}

export function searchTitles(query: string, offset = 0): Promise<BrowseResult> {
  const q = new URLSearchParams({ q: query, offset: String(offset), limit: String(PAGE_SIZE) });
  return fetchJson<BrowseResult>(`/api/search?${q.toString()}`);
}

export function getTitle(id: string): Promise<Title> {
  return fetchJson<Title>(`/api/titles/${encodeURIComponent(id)}`);
}

export function getChapters(titleId: string, language: string): Promise<Chapter[]> {
  const q = new URLSearchParams({ lang: language });
  return fetchJson<Chapter[]>(`/api/titles/${encodeURIComponent(titleId)}/chapters?${q.toString()}`);
}

/**
 * URL halaman reader — SELALU lewat proxy, kualitas mengikuti pilihan user.
 * Default: saver (Hemat Data). Dipanggil per halaman saat dibutuhkan
 * (progresif), bukan sekaligus untuk seluruh chapter.
 */
export function pageImageUrl(chapterId: string, pageIndex: number, quality: ImageQuality): string {
  return `/api/page/${encodeURIComponent(chapterId)}/${pageIndex}?quality=${quality}`;
}

/** URL cover lewat proxy (dipakai CoverImage; bukan fetch langsung CDN). */
export function coverImageUrl(titleId: string, quality: ImageQuality): string {
  return `/api/cover/${encodeURIComponent(titleId)}?quality=${quality}`;
}
