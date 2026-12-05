/**
 * CoverCard — SATU-SATUNYA gaya kartu judul di seluruh aplikasi.
 * Dipakai di: Beranda (katalog), Koleksi (bookmark), Lanjutkan Membaca,
 * dan Detail-terkait. JANGAN menulis kartu tangan kedua di view mana pun
 * (cacat v5: kartu bookmark ditulis tangan terpisah).
 *
 * Aturan kartu (spec §4.1, terverifikasi v6):
 * - Root <button>: min-w-0 w-full overflow-hidden (grid item tidak menabrak).
 * - Cover 3:4 dijamin ganda: class aspect-ratio + inline style + min-h 148px.
 * - TEPAT SATU badge: badge asal kanan-atas, >= 12px bold.
 *   Rating & status PINDAH ke baris meta ("Berlanjut · Ch. 200").
 * - SATU judul per kartu: line-clamp-2 + min-h 2.6em + break-words.
 *   Selama gambar error, judul bawah DISEMBUNYIKAN (judul sudah tampil
 *   di dalam state error cover) — tidak ada judul ganda.
 * - Meta: satu baris, truncate, 12px, --dim (5,80:1 / 4,94:1).
 */
import { useState } from "react";
import { ORIGIN_LABEL, STATUS_LABEL, type Title } from "../types/mangadex";
import { CoverImage } from "./CoverImage";

export interface CoverCardProps {
  title: Title;
  /** Dipanggil saat kartu diketuk — navigasi ke Detail. */
  onOpen: (title: Title) => void;
  /** Progress baca, mis. "Ch. 12 · Hal. 5/20" — hanya untuk Lanjutkan Membaca. */
  progressLabel?: string;
}

function formatMeta(t: Title, progressLabel?: string): string {
  const parts: string[] = [STATUS_LABEL[t.status]];
  if (t.latestChapter !== null) parts.push(`Ch. ${t.latestChapter}`);
  if (t.rating !== null) parts.push(`★ ${t.rating.toFixed(1)}`);
  if (progressLabel) parts.push(progressLabel);
  return parts.join(" · ");
}

export function CoverCard({ title, onOpen, progressLabel }: CoverCardProps) {
  // Naik saat CoverImage masuk state error — judul bawah disembunyikan
  // karena judul sudah tampil di dalam state error cover (satu judul/kartu).
  const [imageError, setImageError] = useState(false);

  return (
    <button type="button" className="cover-card" onClick={() => onOpen(title)} aria-label={`${title.title}, ${ORIGIN_LABEL[title.origin]}`}>
      <span className="cover-box" style={{ aspectRatio: "3 / 4", minHeight: 148 }}>
        <CoverImage src={title.coverUrl} alt={title.title} onErrorChange={setImageError} />
        {/* SATU badge per kartu — asal, kanan-atas, 12px bold. */}
        <span className="origin-badge" aria-hidden="true">
          {ORIGIN_LABEL[title.origin]}
        </span>
      </span>
      {!imageError && (
        <>
          <p className="card-title">{title.title}</p>
          <p className="card-meta">{formatMeta(title, progressLabel)}</p>
        </>
      )}
    </button>
  );
}
