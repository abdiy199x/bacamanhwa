/**
 * MachineTranslationBanner — label wajib untuk hasil terjemahan mesin.
 *
 * Aturan (docs/API_CONTRACT.md §10, riset Putri):
 * - Hasil MT SELALU berlabel jelas + provider + bahasa sumber.
 * - TIDAK PERNAH diklaim sebagai terjemahan resmi grup scanlation.
 * - Pakai class .lang-banner yang sama dengan LanguageFallbackBanner
 *   (satu gaya banner, kontras AA).
 */

/** Nama tampil provider MT — backend mengirim kode kecil ("deepl"). */
export function providerLabel(provider: string | undefined): string {
  switch ((provider ?? "").toLowerCase()) {
    case "deepl":
      return "DeepL";
    case "google":
      return "Google";
    case "translate_gemma":
    case "translate-gemma":
      return "TranslateGemma";
    case "gemini":
      return "Gemini";
    default:
      return provider ?? "mesin";
  }
}

export function MachineTranslationBanner({
  provider,
  sourceLanguage,
}: {
  provider?: string;
  sourceLanguage?: string;
}) {
  return (
    <div className="lang-banner" role="status">
      <span aria-hidden="true">ℹ</span>
      <span>
        Halaman ini diterjemahkan otomatis (mesin)
        {provider ? ` oleh ${providerLabel(provider)}` : ""}
        {sourceLanguage ? ` dari bahasa ${sourceLanguage.toUpperCase()}` : ""} — bisa
        mengandung kesalahan. Bukan terjemahan resmi grup scanlation.
      </span>
    </div>
  );
}
