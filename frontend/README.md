# Frontend — Baca Manhua

Reader manhwa / manhua / manga via **MangaDex API (legal)**, satu gaya kartu
(`CoverCard`) di semua view, mengikuti spesifikasi perbaikan v6
(`../fix-overlap-iso-2026-12-05.md`) dan gate QA v6
(`../qa-gate-github-commit-v6.md`).

> **Status: BELUM lolos QA.** Build v6 (preview) menunggu verifikasi Nasa di HP
> nyata (§6 gate). Jangan push ke GitHub sebelum Nasa PASS.
> Repo GitHub (sudah dikonfirmasi, JANGAN push sebelum PASS):
> https://github.com/abdiy199x/bacamanhwa

## Menjalankan

```bash
npm install
npm run dev        # http://localhost:5173 — /api/* di-proxy ke backend :8080
npm run typecheck  # tsc --noEmit
npm run build      # tsc + vite build
```

Backend yang diharapkan: Laravel Rust (lihat `../backend-design-laravel-rust.md`)
menyediakan `/api/titles`, `/api/search`, `/api/titles/:id/chapters`,
`/api/cover/:id`, `/api/page/:chapterId/:index`, `/api/chapters/:id/pages`.
**Klien tidak pernah memanggil `api.mangadex.org` / `uploads.mangadex.org`
langsung** — semua lewat proxy server (QA-04).

## Struktur

```
src/
  main.tsx                 Entry point (StrictMode + theme.css)
  App.tsx                  Routing state: home | collection | detail | reader
  styles/theme.css         SATU-SATUNYA sumber token visual (warna, grid, kartu)
  types/mangadex.ts        Tipe domain + label badge/status
  lib/
    api.ts                 Semua akses data — HANYA lewat /api/* (proxy)
    storage.ts             Bookmark, riwayat, preferensi (localStorage)
  hooks/
    useTitles.ts           Katalog: muat awal 16, "Muat Lebih Banyak" +16, dedup
    useSearch.ts           Pencarian (debounce 300 ms) + teks status aria-live
    useLibrary.ts          Bookmark + Lanjutkan Membaca
  components/
    CoverCard.tsx          SATU gaya kartu — Beranda, Koleksi, Lanjutkan Membaca
    CoverImage.tsx         Skeleton → cover / error + "Muat ulang" (retry-key)
    TitleGrid.tsx          SATU definisi grid + skeleton (6 di mobile)
    SearchBar.tsx          Search 44px + ResultStatus (aria-live) + EmptyState
    FilterBar.tsx          Tab asal, chip genre, status, urutan (44px)
    Hero.tsx               Carousel: Prev/Next 44×44; dot HANYA indikator
    ContinueReading.tsx    Strip Lanjutkan Membaca (pakai CoverCard)
    LanguageFallbackBanner.tsx  Banner fallback bahasa chapter (QA-06)
  pages/
    HomePage.tsx           Hero → Lanjutkan Membaca → Cari/Filter → Grid
    CollectionPage.tsx     Koleksi — memakai CoverCard (bukan kartu tangan)
    DetailPage.tsx         Detail + bookmark + chapter + pengaturan baca
    ReaderPage.tsx         Reader progresif, Prev/Next ≥44px, simpan progres
```

### Aturan yang tidak boleh dilanggar

1. **Jangan menulis kartu kedua.** Semua judul dirender `CoverCard`.
   Kartu bookmark tangan (cacat v5) sudah dihapus.
2. **Jangan menulis grid manual di view.** Pakai `TitleGrid` / `.title-grid`.
3. **Jangan fetch CDN langsung.** Semua gambar lewat proxy (`lib/api.ts`).
4. **Jangan ubah angka ini tanpa QA:** muat awal 16 judul, skeleton 6,
   aksen `#cf2a18`, target sentuh 44px.

## Aturan kartu — CoverCard (spec §4.1)

| Aturan | Implementasi |
|---|---|
| Root `<button>` | `min-w-0 w-full overflow-hidden` (grid item tidak menabrak kolom) |
| Cover 3:4 | class `aspect-[3/4]` + inline `style aspectRatio` + `min-h 148px` (tiga lapis cadangan) |
| Skeleton | `bg --surface2` selalu di belakang gambar sampai `onLoad` |
| Judul ganda | span fallback judul di cover **dihapus**; saat error, judul bawah disembunyikan (judul sudah ada di state error) |
| Error gambar | judul max 2 baris + "Gambar gagal dimuat" + tombol "Muat ulang" 44px (retry-key) |
| Badge | **TEPAT SATU** per kartu — asal, kanan-atas, 12px bold, latar `--accent` |
| Rating/status | pindah ke baris meta: "Berlanjut · Ch. 200 · ★ 8.5" |
| Judul | `line-clamp-2` + `min-h 2.6em` + `break-words`, 13px (14px ≥ sm) |
| Meta | satu baris, `truncate`, 12px, `--dim` |
| Alt | selalu berisi judul — tidak pernah `alt=""` |

## Grid responsif (spec §4.2)

```
2 kolom < 420px · 3 kolom ≥ 420px · 4 kolom sm (640px) · 6 kolom lg (1024px)
gap 16px · items-start · skeleton 6 di mobile · muat awal 16 judul
```

Jarak hanya kelipatan 8px (8/16/24/32). Radius: kartu 12px, pill 999px.

## Aksesibilitas — angka terverifikasi (WCAG 2.2 AA)

Dihitung ulang 2026-12-05 dengan kalkulator luminance WCAG:

| Pasangan | Rasio | Ambang | Hasil |
|---|---|---|---|
| Putih di `--accent` `#cf2a18` | **5,25:1** | ≥ 4,5:1 | ✅ lolos (sebelumnya `#e8402f` = 4,03:1 ✗) |
| `--dim` `#8e8b96` di bg `#0d0d12` | **5,80:1** | ≥ 4,5:1 | ✅ |
| `--dim` di surface2 `#1e1e28` | **4,94:1** | ≥ 4,5:1 | ✅ |
| Teks utama `#f5f3f0` di bg | **17,5:1** | ≥ 4,5:1 | ✅ |

Lainnya:

- **Target sentuh ≥ 44×44px** (permintaan user; WCAG 2.2 AA sendiri min 24×24):
  nav, chip genre, input + tombol Cari, Hero Prev/Next 44×44, tombol
  "Muat ulang", Prev/Next reader. Dot Hero 6px hanya indikator, bukan target.
- **`:focus-visible`** global: outline 2px `--accent2`, offset 2px
  (`theme.css`). Jangan nonaktifkan outline tanpa pengganti.
- **aria-live="polite"** pada status hasil filter/pencarian
  ("Memuat…" / "24 judul dimuat" / 0 hasil) dan status Hero.
- **Alt text** terisi di katalog, history, dan koleksi.
- **Tidak hanya warna:** badge/status memakai label teks.

## Prinsip ISO yang diterapkan

| Acuan | Yang diterapkan di kode ini |
|---|---|
| ISO 9241-210 (human-centred design) | Umpan balik user (screenshot tumpang tindih) ditutup lewat §4.1–§4.4; bukti uji pengguna nyata dicatat di laporan Nasa (§6) — belum dilakukan |
| ISO 9241-110 — kesesuaian tugas | Filter asal/genre/status, urutan, Lanjutkan Membaca |
| ISO 9241-110 — deskriptif | Gambar gagal menjelaskan diri ("Gambar gagal dimuat" + retry); status hasil via aria-live |
| ISO 9241-110 — terkendali pengguna | Filter, bahasa chapter, kualitas Hemat Data/Penuh bisa diubah & tersimpan |
| ISO 9241-110 — sesuai ekspektasi | Kartu berperilaku seperti aplikasi komik umum; tap kartu → detail judul itu |
| ISO 9241-110 — toleran kesalahan | Retry gambar per kartu, "Coba Lagi" daftar, 0 hasil = pesan jelas |
| ISO 9241-110 — personalisasi | Bahasa chapter & kualitas gambar tersimpan; ukuran font/kepadatan = backlog (bukan P0) |
| ISO 9241-110 — mudah dipelajari | Nav Beranda/Koleksi konsisten |
| ISO 9241-125 (presentasi visual) | Hierarki judul > badge; satu badge + satu judul per kartu |
| ISO 9241-151 (antarmuka web) | Stabilitas layout: tinggi cadangan 3:4, tanpa layout shift saat gambar masuk |
| WCAG 2.2 AA | Lihat tabel kontras di atas; target 44px; fokus terlihat; alt terisi |
| ISO/IEC 25010 | Efektivitas (judul bisa dibedakan/dipilih), perlindungan dari kesalahan (retry + state error), efisiensi (muat awal 16, reader progresif) |

Catatan: ISO/IEC 40500 adalah adopsi WCAG 2.0; target uji di sini WCAG 2.2 AA
— kriteria yang dirujuk (kontras 4,5:1, target, fokus, alt) berlaku di keduanya.

## Cara verifikasi (untuk Nasa — HP nyata, bukan audit sandbox)

Perangkat: HP user / sekelas, aplikasi Muse + browser mobile, **jaringan 4G**.

1. **Lebar 360 / 390 / 430 px:** grid 2 kolom (< 420px), tidak ada kartu
   menimpa kartu lain, tidak ada judul ganda, tidak ada badge menimpa teks,
   `scrollWidth == clientWidth` (tanpa overflow horizontal).
2. **Slow 4G + gambar diblokir:** tiap kartu tetap kotak 3:4 — skeleton lalu
   cover ATAU error + retry; tidak ada baris ambruk, kotak gelap diam, atau
   ikon gambar rusak.
3. **"Muat Lebih Banyak" 3×:** tidak ada baris duplikat/menumpuk.
4. **Kontras:** putih-di-aksen ≥ 4,5:1 (catat angka akhir), dim-di-surface2
   ≥ 4,5:1.
5. **Target & fokus:** semua target interaktif Beranda ≥ 44×44px kecuali
   tautan teks; focus ring terlihat saat navigasi keyboard/tab.
6. **Regresi QA-01–QA-04:** reader progresif; muat awal 16 judul (bukan 24);
   tidak ada fallback diam-diam ke `uploads.mangadex.org`; banner fallback
   bahasa tampil bila chapter EN external-only (QA-06).

Foto **seluruh halaman** (bukan hanya atasnya) dan screenshot tiap layar saat
scroll — audit v4 kecolongan karena hanya memotret Hero + Lanjutkan Membaca.

## Backlog (bukan P0)

- Pilihan ukuran font / kepadatan grid (ISO 9241-110 personalisasi).
- QA-05 (P1): "Martial God Regent" tidak ketemu via pencarian.
- Laravel Rust masih beta (1 Des 2026); target stabil awal 2027 — risiko,
  bukan klaim production-ready.
