/**
 * SynopsisTranslation — sinopsis halaman detail dengan terjemahan mesin.
 *
 * Alur (docs/API_CONTRACT.md §10):
 * - Saat halaman detail dibuka, minta POST /api/translate/metadata
 *   (field description saja). Hasil di-cache server 30 hari, jadi
 *   kunjungan ulang tidak memanggil provider MT lagi.
 * - Bila respons `machineTranslated: true` → tampilkan sinopsis
 *   terjemahan sebagai default, dengan label jelas + toggle
 *   "Lihat teks asli" (terkendali pengguna, ISO 9241-110).
 * - Bila `machineTranslated: false` → sinopsis sudah `id` asli:
 *   tampilkan apa adanya, tanpa label MT dan tanpa toggle.
 * - Bila endpoint 501 (MT mati) / 502 (MT gagal) / error lain →
 *   tampilkan teks asli saja. Detail tetap jalan tanpa MT.
 */
import { useEffect, useState } from "react";
import { translateMetadata } from "../lib/api";
import type { FieldTranslation } from "../types/mangadex";
import { providerLabel } from "./MachineTranslationBanner";

export function SynopsisTranslation({
  mangaId,
  originalText,
}: {
  mangaId: string;
  originalText: string;
}) {
  const [translation, setTranslation] = useState<FieldTranslation | null>(null);
  const [showOriginal, setShowOriginal] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setTranslation(null);
    setShowOriginal(false);
    translateMetadata(mangaId, ["description"])
      .then((res) => {
        if (cancelled) return;
        const d = res.translations.description;
        if (d && d.machineTranslated) setTranslation(d);
        // machineTranslated false = sudah `id` asli: tampilkan aslinya.
      })
      .catch(() => {
        // MT mati/gagal: tetap tampilkan teks asli (tanpa label MT).
        if (!cancelled) setTranslation(null);
      });
    return () => {
      cancelled = true;
    };
  }, [mangaId]);

  const showingTranslation = translation !== null && !showOriginal;

  return (
    <div aria-live="polite" style={{ margin: "0 0 16px" }}>
      <p style={{ fontSize: 13, lineHeight: 1.6, margin: 0 }}>
        {showingTranslation && translation ? translation.text : originalText}
      </p>
      {translation && (
        <div style={{ marginTop: 8 }}>
          <p className="mt-note" style={{ margin: "0 0 8px" }}>
            {showingTranslation
              ? `Sinopsis diterjemahkan otomatis (${providerLabel(translation.provider)}) — bisa mengandung kesalahan.`
              : "Teks asli sinopsis."}
          </p>
          <button
            type="button"
            className="chip"
            aria-pressed={showOriginal}
            onClick={() => setShowOriginal((v) => !v)}
          >
            {showOriginal ? "Lihat terjemahan mesin" : "Lihat teks asli"}
          </button>
        </div>
      )}
    </div>
  );
}
