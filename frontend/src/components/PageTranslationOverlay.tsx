/**
 * PageTranslationOverlay — lapisan kotak teks terjemahan di atas gambar
 * halaman reader (mode overlay, docs/API_CONTRACT.md §10).
 *
 * - Koordinat backend relatif 0–1000 terhadap gambar asli → persen.
 * - pointer-events: none — overlay tidak boleh menghalangi navigasi
 *   atau ketukan gambar (lihat .mt-overlay di theme.css).
 * - Teks terjemahan tetap dibaca screen reader (bukan aria-hidden):
 *   ini konten, bukan dekorasi.
 */
import type { TranslationBox } from "../types/mangadex";

export function PageTranslationOverlay({
  boxes,
  visible,
}: {
  boxes: TranslationBox[];
  visible: boolean;
}) {
  if (!visible || boxes.length === 0) return null;
  return (
    <div className="mt-overlay" lang="id" aria-label="Terjemahan mesin halaman ini">
      {boxes.map((b, i) => (
        <span
          key={`${b.x}-${b.y}-${i}`}
          className="mt-box"
          style={{
            left: `${b.x / 10}%`,
            top: `${b.y / 10}%`,
            width: `${b.width / 10}%`,
            height: `${b.height / 10}%`,
          }}
        >
          {b.translatedText}
        </span>
      ))}
    </div>
  );
}
