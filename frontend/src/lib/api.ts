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
import type {
  Chapter,
  ImageQuality,
  MetadataTranslationResponse,
  PageTranslation,
  PageTranslationStatus,
  Title,
} from "../types/mangadex";

export const INITIAL_LOAD_COUNT = 16;
export const PAGE_SIZE = 16;

/** Error HTTP API — membawa status + kode `{ error: { code, message } }`. */
export class ApiError extends Error {
  readonly status: number;
  readonly code: string | null;
  constructor(status: number, code: string | null, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

async function toApiError(res: Response): Promise<ApiError> {
  let code: string | null = null;
  let message = `Permintaan gagal (${res.status})`;
  try {
    const data: unknown = await res.json();
    if (data && typeof data === "object" && "error" in data) {
      const e = (data as { error?: { code?: unknown; message?: unknown } }).error;
      if (e) {
        if (typeof e.code === "string") code = e.code;
        if (typeof e.message === "string" && e.message.length > 0) message = e.message;
      }
    }
  } catch {
    /* Badan error bukan JSON — pakai pesan default di atas. */
  }
  return new ApiError(res.status, code, message);
}

async function fetchJson<T>(url: string): Promise<T> {
  const res = await fetch(url, { headers: { Accept: "application/json" } });
  if (!res.ok) throw await toApiError(res);
  return (await res.json()) as T;
}

async function postJson<T>(url: string, body: unknown): Promise<T> {
  const res = await fetch(url, {
    method: "POST",
    headers: { Accept: "application/json", "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw await toApiError(res);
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

// --- Terjemahan mesin (MT) — lihat docs/API_CONTRACT.md §10. -------------
// Semua panggilan MT server-side; browser tidak pernah memegang kunci MT.
// Chapter `id` asli tidak pernah diterjemahkan (backend: 409); chapter
// external-only tidak bisa diterjemahkan (backend: 404).

/**
 * Terjemahkan judul/sinopsis satu judul (eksplisit).
 * Field yang sudah `id` asli dikembalikan apa adanya dengan
 * `machineTranslated: false`. 501 bila MT mati di server; 502 bila MT
 * gagal total — pemanggil harus menampilkan teks asli (jangan 500).
 */
export function translateMetadata(
  mangaId: string,
  fields: Array<"title" | "description">,
): Promise<MetadataTranslationResponse> {
  return postJson<MetadataTranslationResponse>("/api/translate/metadata", {
    mangaId,
    fields,
    targetLang: "id",
  });
}

export interface TranslatePageParams {
  mangaId: string;
  chapterId: string;
  /** 0-based — sama seperti pageImageUrl. */
  pageIndex: number;
  quality: ImageQuality;
}

/**
 * Terjemahkan SATU halaman, on-demand (mode overlay — koordinat relatif
 * 0–1000). Kuota: 10 halaman/hari anonim, 30/hari user login; cache HIT
 * tidak mengurangi kuota. 409 = chapter sudah `id` asli; 404 = chapter
 * external-only / halaman tidak ada; 429 = kuota habis; 501 = MT mati
 * atau mode image (belum didukung adapter).
 */
export function translatePage(params: TranslatePageParams): Promise<PageTranslation> {
  return postJson<PageTranslation>("/api/translate/page", {
    mangaId: params.mangaId,
    chapterId: params.chapterId,
    pageIndex: params.pageIndex,
    targetLang: "id",
    quality: params.quality,
    mode: "overlay",
  });
}

/**
 * Apakah halaman ini sudah ada di cache translate? Tanpa memanggil
 * provider MT — dipakai reader untuk badge "Terjemahan tersedia".
 * Bila MT mati, backend mengembalikan `cached: false` (bukan error).
 */
export function getPageTranslationStatus(
  chapterId: string,
  pageIndex: number,
  quality: ImageQuality,
): Promise<PageTranslationStatus> {
  const q = new URLSearchParams({
    chapterId,
    pageIndex: String(pageIndex),
    quality,
  });
  return fetchJson<PageTranslationStatus>(`/api/translate/page/status?${q.toString()}`);
}

/** Pesan error MT yang jujur dan bisa ditindaklanjuti user. */
export function translateErrorMessage(err: unknown): string {
  if (err instanceof ApiError) {
    switch (err.status) {
      case 409:
        return "Chapter ini sudah berbahasa Indonesia — tidak perlu diterjemahkan.";
      case 404:
        return "Halaman ini tidak bisa diterjemahkan (tidak ditemukan atau hanya tautan luar).";
      case 429:
        return "Kuota terjemahan hari ini habis. Coba lagi besok.";
      case 501:
        return "Terjemahan mesin belum aktif di server.";
      case 502:
        return "Layanan terjemahan tidak merespons. Periksa koneksi lalu coba lagi.";
      default:
        return err.message;
    }
  }
  return "Terjemahan gagal. Periksa koneksi lalu coba lagi.";
}
