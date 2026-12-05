/**
 * CoverImage — gambar cover dengan 3 state yang JELAS (spec §4.1/§4.4):
 *   skeleton (selalu di belakang gambar sampai onLoad) → cover
 *   ATAU error: "Gambar gagal dimuat" + tombol "Muat ulang" (44 px).
 *
 * Yang DIHAPUS dari v5 (akar cacat P0):
 * - span fallback judul di dalam cover (judul ganda + kotak gelap diam).
 * - return null saat onError (gambar hilang total, kotak ambruk).
 *
 * Gambar dimuat lazy + lewat proxy server (bukan CDN langsung, QA-04).
 * `alt` SELALU berisi judul — jangan pernah alt="" (WCAG, spec §4.3).
 */
import { useState } from "react";

interface CoverImageProps {
  src: string;
  alt: string;
  /** true = gambar penting di atas lipatan (Hero); selain itu lazy. */
  eager?: boolean;
  /** Dilaporkan ke CoverCard: selama error, judul bawah disembunyikan. */
  onErrorChange?: (isError: boolean) => void;
}

export function CoverImage({ src, alt, eager = false, onErrorChange }: CoverImageProps) {
  const [state, setState] = useState<"loading" | "loaded" | "error">("loading");
  const [retryKey, setRetryKey] = useState(0);

  const setErrorState = (isError: boolean) => {
    setState(isError ? "error" : "loading");
    onErrorChange?.(isError);
  };

  if (state === "error") {
    return (
      <div className="cover-error" role="group" aria-label={`Gambar ${alt} gagal dimuat`}>
        <span className="cover-error-title">{alt}</span>
        <span className="cover-error-msg">Gambar gagal dimuat</span>
        <button
          type="button"
          className="cover-retry"
          onClick={(e) => {
            e.stopPropagation(); // retry tidak ikut membuka detail
            setRetryKey((k) => k + 1);
            setState("loading");
            onErrorChange?.(false);
          }}
        >
          Muat ulang
        </button>
      </div>
    );
  }

  return (
    <>
      {/* Skeleton: latar --surface2 dari .cover-box selalu ada di belakang. */}
      <img
        key={`${src}#${retryKey}`}
        src={src}
        alt={alt}
        loading={eager ? "eager" : "lazy"}
        decoding="async"
        style={{ opacity: state === "loaded" ? 1 : 0, transition: "opacity 200ms ease" }}
        onLoad={() => setState("loaded")}
        onError={() => setErrorState(true)}
      />
    </>
  );
}
