/**
 * LanguageFallbackBanner — banner fallback bahasa chapter (QA-06).
 *
 * Contoh kasus: "Solo Leveling" EN 0 hosted — chapter EN tidak tersedia
 * di MangaDex, fallback ke bahasa lain (mis. pt-br). Banner menjelaskan
 * dengan jujur, bukan diam-diam menampilkan bahasa lain.
 * Reader tetap internal (bukan lompat ke situs luar tanpa penjelasan).
 */
export function LanguageFallbackBanner({
  requestedLang,
  actualLang,
  actualLangLabel,
}: {
  requestedLang: string;
  actualLang: string;
  actualLangLabel: string;
}) {
  if (requestedLang === actualLang) return null;
  return (
    <div className="lang-banner" role="status">
      <span aria-hidden="true">ℹ</span>
      <span>
        Chapter bahasa {requestedLang.toUpperCase()} tidak tersedia untuk judul ini.
        Menampilkan chapter bahasa {actualLangLabel} ({actualLang.toUpperCase()}).
        Kamu bisa mengganti bahasa chapter di pengaturan reader.
      </span>
    </div>
  );
}
