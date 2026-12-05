/**
 * Tipe domain Baca Manhua.
 * Sumber data: MangaDex API (legal) — lewat proxy server sendiri,
 * TIDAK pernah fetch langsung ke uploads.mangadex.org dari klien
 * (lihat lib/api.ts; regresi QA-04).
 */

export type Origin = "kr" | "cn" | "jp";

/** Label badge asal — SATU badge per kartu, teks (bukan warna saja). */
export const ORIGIN_LABEL: Record<Origin, string> = {
  kr: "Manhwa · KR",
  cn: "Manhua · CN",
  jp: "Manga · JP",
};

export type PublicationStatus = "ongoing" | "completed" | "hiatus" | "cancelled";

export const STATUS_LABEL: Record<PublicationStatus, string> = {
  ongoing: "Berlanjut",
  completed: "Tamat",
  hiatus: "Hiatus",
  cancelled: "Dibatalkan",
};

export interface Title {
  id: string;
  title: string;
  /** URL cover — SELALU lewat proxy server (/api/cover/...), bukan CDN langsung. */
  coverUrl: string;
  origin: Origin;
  status: PublicationStatus;
  /** Rating 0–10; tampil di baris meta, BUKAN sebagai badge di cover. */
  rating: number | null;
  latestChapter: number | null;
  genres: string[];
  description?: string;
}

export interface Chapter {
  id: string;
  number: string;
  title: string;
  /** Bahasa chapter yang tersedia; fallback dijelaskan banner (QA-06). */
  language: string;
  /** true bila chapter ini hanya tersedia sebagai tautan eksternal. */
  externalOnly: boolean;
}

export type ImageQuality = "saver" | "full";

/** Hemat Data (saver) adalah DEFAULT — jangan ubah tanpa persetujuan user. */
export const DEFAULT_IMAGE_QUALITY: ImageQuality = "saver";

export interface ContinueReadingEntry {
  titleId: string;
  title: string;
  coverUrl: string;
  origin: Origin;
  status: PublicationStatus;
  rating: number | null;
  chapterId: string;
  chapterNumber: string;
  /** Nomor halaman terakhir yang dibaca (1-based). */
  page: number;
  totalPages: number;
  updatedAt: number; // epoch ms
}

export interface Bookmark {
  titleId: string;
  title: string;
  coverUrl: string;
  origin: Origin;
  status: PublicationStatus;
  rating: number | null;
  latestChapter: number | null;
  savedAt: number; // epoch ms
}
