# Kontrak API — Baca Manhua Backend

> Sumber kebenaran kontrak JSON untuk frontend. Bila kode (`src/routes/api.rs`)
> dan dokumen ini berbeda, **kode yang menang** — perbaiki dokumen ini di
> commit yang sama dengan perubahan kode. Kontrak ini diselaraskan dengan
> `frontend/src/lib/api.ts` + `frontend/src/types/mangadex.ts` (Itam).

Base URL: sama-origin dengan web (tidak ada host API terpisah).
Semua respons JSON kecuali `/api/page/*` dan `/api/cover/*` (gambar).
Semua panggilan MangaDex dilakukan **server-only** — klien tidak pernah
fetch ke `api.mangadex.org` / `uploads.mangadex.org`.

## 1. Konvensi umum

- Query `limit` default **16** (kontrak frontend: muat awal 16, `PAGE_SIZE` 16),
  maks 100; `offset + limit ≤ 10000` (batas MangaDex).
- Bahasa: kode ISO kecil (`id`, `en`, `ms`, `pt-br`, …). Default `lang=id`
  (config `DEFAULT_LANGUAGES=id,en`).
- Nomor chapter adalah **string desimal** (`"138"`, `"12.5"`, `""` bila oneshot).
- Indeks halaman **1-based** di history; `pageIndex` di URL `/api/page` adalah
  **0-based** (sesuai array `data[]` MangaDex) — hati-hati, ini dua konvensi
  yang berbeda dan sengaja didokumentasikan di sini.
- Kualitas gambar: `saver` (default — Hemat Data) atau `full`.

### Bentuk error (semua endpoint)

```json
{ "error": { "code": "NOT_FOUND", "message": "…", "retry_after_seconds": 5 } }
```

| HTTP | `code` | Arti |
|---|---|---|
| 400 | `VALIDATION_ERROR` | Query/body tidak valid (mis. `q` kosong, `limit` di luar batas) |
| 401 | `UNAUTHORIZED` | Butuh login (bila auth aktif) |
| 404 | `NOT_FOUND` | Judul/chapter/halaman tidak ada di MangaDex |
| 501 | `NOT_IMPLEMENTED` | Endpoint ada tapi fiturnya belum di-port (bookmarks/history — auth) |
| 502 | `UPSTREAM_UNAVAILABLE` | MangaDex 5xx / tidak terjangkau / respons tidak valid |
| 503 | `UPSTREAM_RATE_LIMITED` | MangaDex 429 atau circuit breaker terbuka; `retry_after_seconds` + header `Retry-After` |

### Header rate-limit (respons API)

| Header | Arti |
|---|---|
| `Retry-After` | Hanya saat 503 — detik yang disarankan untuk menunggu |
| `X-RateLimit-Remaining` | **TODO — belum diimplementasikan.** Header ini dibaca dari MangaDex di server, belum diteruskan ke klien. Jangan andalkan sebelum ada. |

Rate limit internal API per IP: `RATE_LIMIT_API_PER_MINUTE` (default 60,
lihat `.env.example`) — **TODO: middleware-nya belum ditulis** (lihat
`docs/PRODUCTION_GAPS.md`).

## 2. Health

### `GET /api/health`

```json
{ "status": "ok", "service": "baca-manhua", "version": "0.1.0" }
```

## 3. Katalog & pencarian (kanonik frontend)

### `GET /api/titles?origin=&genre=&status=&sort=&offset=&limit=`

| Param | Nilai |
|---|---|
| `origin` | `kr` \| `cn` \| `jp` \| `all` (default `all`) |
| `genre` | **UUID tag MangaDex** (lihat `GET /api/tags`). Bukan nama tag — resolve nama→UUID masih TODO |
| `status` | `ongoing` \| `completed` \| `hiatus` \| `cancelled` |
| `sort` | `latest` (default, `order[latestUploadedChapter]=desc`) \| `rating` (`order[rating]=desc`) \| `followed` (`order[followedCount]=desc`) |
| `offset`, `limit` | default 0 / 16 |

Respons:

```json
{
  "titles": [
    {
      "id": "uuid-manga",
      "title": "Solo Leveling",
      "coverUrl": "/api/cover/uuid-manga",
      "origin": "kr",
      "status": "ongoing",
      "rating": null,
      "latestChapter": null,
      "genres": ["Action", "Fantasy"],
      "description": "…"
    }
  ],
  "total": 1234
}
```

Catatan:

- `coverUrl` **selalu** `/api/cover/{id}` (proxy server, QA-04) — bukan CDN.
- `rating: null` sampai `GET /statistics/manga` di-wire (TODO — jangan
  mengarang angka rating).
- `latestChapter: null` sampai diisi job `RefreshCatalog` / feed (TODO).
- `total` adalah total MangaDex untuk filter itu (bukan jumlah halaman ini).

### `GET /api/search?q=&offset=&limit=`

Sama dengan `/api/titles` + `q` wajib (tidak kosong). Mencari di semua
origin KR/CN/JP, urutan `latest`.

### `GET /api/titles/{id}`

Detail satu judul: bentuk `Title` + `authors`, `artists`, `year`,
`mangadexUrl` (kredit wajib ke MangaDex). 404 bila id tidak ada atau judul
di luar KR/CN/JP.

Auto-wiring translate (§2.6 desain — `GET /api/titles/{id}` saja,
sinopsis di katalog TIDAK diterjemahkan):
- `title` selalu teks asli (id → en → bahasa apa pun); terjemahan
  judul (bila ada) ada di `titleTranslated` (null bila judul asli
  sudah `id` atau MT mati/gagal).
- `description` diganti di tempat oleh teks MT bila sinopsis tidak ada
  versi `id` dan MT berhasil; bila MT gagal/anggaran habis, sinopsis
  asli tetap tampil (detail TIDAK 500 karena MT).
- Objek `translation`: `{ "machineTranslated", "provider"?,
  "sourceLanguage"?, "targetLanguage": "id", "fieldsTranslated":
  ["title"|"description"], "translationFailed", "note"? }`.
  `machineTranslated: false` + `fieldsTranslated: []` berarti semua
  teks yang tampil adalah teks asli. Bila MT mati (`MT_ENABLED=false`),
  objek berisi nilai default dan tidak ada panggilan provider.

### `GET /api/tags`

```json
[{ "id": "uuid-tag", "name": "Action", "group": "genre" }]
```

Cache server 24 jam. `group`: `genre` | `theme` | `format` | `content`.

## 4. Chapter (ChapterResolver)

### `GET /api/titles/{id}/chapters?lang=id`

Respons:

```json
{
  "mangaId": "uuid-manga",
  "languageRequested": "id",
  "hostedPercentage": 64.0,
  "chapters": [
    {
      "id": "uuid-chapter",
      "number": "110",
      "title": "…",
      "language": "ms",
      "externalOnly": false,
      "languageRequested": "id",
      "languageMismatch": true,
      "banner": "Chapter ini ditampilkan dalam Bahasa Melayu karena versi Bahasa Indonesia hanya tautan resmi.",
      "externalUrl": null,
      "pages": 12,
      "translationAvailable": true,
      "translation": { "machineTranslated": false, "sourceLanguage": "ms", "targetLanguage": "id", "note": "Terjemahan mesin tersedia per halaman lewat tombol Terjemahkan." }
    },
    {
      "id": "uuid-chapter-2",
      "number": "111",
      "title": "…",
      "language": "en",
      "externalOnly": true,
      "languageRequested": "id",
      "languageMismatch": true,
      "banner": "Chapter ini hanya tersedia sebagai tautan resmi penerbit, jadi tidak bisa dibaca di dalam situs. Kamu tetap bisa lanjut ke chapter berikutnya.",
      "externalUrl": "https://contoh-penerbit.example/…",
      "pages": 0
    }
  ]
}
```

Aturan resolver (implementasi: `src/services/chapter_resolver.rs`):

1. Feed bahasa pilihan dulu (`translatedLanguage[]=id,en`, paginasi 100).
2. Nomor chapter yang hanya `externalUrl` → ambil feed **semua bahasa**.
3. Dedupe per `(volume, chapter)`; skor: hosted (`externalUrl == null &&
   pages > 0`) +100, bahasa pilihan +10, id +8, ms +7, en +6, pt-br +5,
   lain +1; tie-break `publishAt` terbaru.
4. Tidak ada varian hosted → `externalOnly: true, pages: 0` + `banner`.
   Reader menampilkan panel penjelasan **di dalam situs**; Prev/Next tetap
   aktif; `externalUrl` hanya dipakai tombol eksplisit "Buka di Situs
   Resmi". **Tidak ada `window.open` otomatis, tidak ada iframe penerbit.**
5. `language != languageRequested` → `languageMismatch: true` + `banner`
   (Indonesia).

> ⚠️ Field `languageRequested`, `languageMismatch`, `banner`,
> `externalUrl`, `pages` adalah **tambahan backend** yang belum ada di
> `frontend/src/types/mangadex.ts` (`Chapter`). Field ini additive (klien
> lama mengabaikannya). Catatan dari pengecekan frontend 2026-12-05:
> frontend SUDAH menampilkan banner fallback sendiri
> (`LanguageFallbackBanner`, dibangun dari `language` yang dikembalikan
> vs `lang` yang diminta) dan panel external-only di `ReaderPage` — jadi
> `banner` backend bersifat pelengkap, bukan keharusan. Yang BELUM di-wire
> frontend: tombol eksplisit "Buka di Situs Resmi" dari `externalUrl`
> (saat ini panel external-only hanya punya tombol kembali) — TODO Itam
> bila tombol itu diputuskan tampil.
>
> `translationAvailable` (desain §1.2): true bila MT aktif + chapter
> hosted + bahasa bukan `id`; false bila `language == "id"`, chapter
> external-only, atau MT mati. Artinya tombol "Terjemahkan halaman ini"
> boleh tampil — BUKAN berarti terjemahan sudah di-cache (status cache
> per halaman dijawab `GET /api/translate/page/status`).
> `translation.machineTranslated` di daftar chapter selalu false
> (chapter belum diterjemahkan; translate berjalan on-demand per
> halaman). Field ini juga additive — TODO Itam: tambah ke tipe TS.

### `GET /api/chapters/{id}` (alias rancangan awal)

Metadata satu chapter (bentuk `Chapter` yang sama, tanpa fallback
antar-bahasa — fallback hanya bermakna per manga).

## 5. Halaman reader (proxy, progresif)

### `GET /api/page/{chapterId}/{pageIndex}?quality=saver|full`

- Mengembalikan **bytes gambar** (`Content-Type` dari upstream,
  `Cache-Control: public, max-age=600`).
- `pageIndex` 0-based; `quality=saver` default (Hemat Data).
- Server mengambil `/at-home/server/{chapterId}` (di-cache **maks 10 menit**,
  bucket at-home 35/mnt), lalu me-stream **satu** halaman dari CDN MangaDex.
  Tidak ada prefetch semua halaman; tidak ada penyimpanan byte.
- 404 bila `pageIndex` di luar jumlah halaman; 502/503 bila at-home gagal.

### `GET /api/chapters/{id}/pages?quality=saver|full` (alias rancangan awal)

Mengembalikan daftar URL halaman **lewat proxy** (bukan URL CDN mentah):

```json
{
  "chapterId": "uuid-chapter",
  "quality": "saver",
  "pages": ["/api/page/uuid-chapter/0?quality=saver", "…"],
  "totalPages": 12
}
```

Frontend kanonik memakai `/api/page` per halaman; endpoint ini dipertahankan
sebagai alias + debugging.

### `GET /api/cover/{titleId}?quality=saver|full`

Stream-through cover: `saver` → thumb `.256.jpg`, `full` → `.512.jpg`.
`Cache-Control: public, max-age=600`. 404 bila cover tidak ada.

## 6. Bookmark & history (lokal — 501 sampai auth selesai)

| Endpoint | Status |
|---|---|
| `GET /api/bookmarks` | 501 `NOT_IMPLEMENTED` |
| `POST /api/bookmarks` `{ "mangaId": "…" }` | 501 |
| `DELETE /api/bookmarks/{mangaId}` | 501 |
| `GET /api/history` | 501 |
| `POST /api/history/progress` `{ "mangaId", "chapterId", "chapterNumber", "pageIndex", "languageServed" }` | 501 |

Alasan: endpoint ini terikat user; tanpa sesi terverifikasi, menerima
`user_id` dari klien berarti siapa pun bisa mengubah data orang lain.
Diaktifkan setelah auth sesi Laravel Rust di-port
(`src/controllers/bookmarks.rs`, `src/controllers/history.rs`).
Skema DB sudah ada (`database/migrations/0001_create_core_tables.sql`).

## 7. Caching & rate limit (server)

| Data | TTL | Kunci cache |
|---|---|---|
| Katalog (`/api/titles`, `/api/search`) | 20 mnt (15–30) | `catalog:{origin}:{genre}:{status}:{sort}:{q}:{offset}:{limit}` |
| Detail manga | 3 jam (1–6) | `manga:{id}` |
| Tag | 24 jam | `tags:all` |
| Feed chapter (hasil resolver) | 12 mnt (10–15) | `chapters:{mangaId}:{langs}` |
| At-home server | **10 mnt (MAKS)** | `athome:{chapterId}` |
| Terjemahan metadata (MT) | 30 hari | `mt:{provider}:{src}:{tgt}:{sha256}` |
| Overlay halaman translate | 30 hari | `page-mt:{provider}:{chapter}:{page}:{quality}:{src}:{tgt}:{mode}:{imageHash}` |
| Status halaman translate | 30 hari | `page-mt-status:{provider}:{chapter}:{page}:{quality}:{src}:{tgt}:{mode}` |

- Upstream MangaDex: global **4 req/detik**, at-home **35/menit**
  (di bawah batas MangaDex ~5/dtk, 40/mnt). Token bucket, di-share.
- 429 → hormati `Retry-After`, backoff eksponensial + jitter, maks 3x;
  circuit breaker 60 dtk setelah 3x 429 berturut-turut.
- Single-flight per kunci cache: request bersamaan untuk data yang sama
  diserialisasi, lalu kena cache hit.
- `baseUrl` at-home **tidak pernah** di-cache > 10 menit atau di-hardcode;
  gambar **tidak pernah** disimpan ke disk/server.

## 8. Upstream MangaDex yang dipakai (terverifikasi)

| Kita | Upstream |
|---|---|
| `GET /api/titles`, `/api/search` | `GET /manga?title=&originalLanguage[]=&includes[]=cover_art,author,artist&order[…]` |
| `GET /api/titles/{id}` | `GET /manga/{id}` |
| `GET /api/tags` | `GET /manga/tag` |
| `GET /api/titles/{id}/chapters` | `GET /manga/{id}/feed?translatedLanguage[]=&limit=100&offset=` (+ semua bahasa bila fallback) |
| `GET /api/chapters/{id}` | `GET /chapter/{id}` |
| `/api/page`, `/api/cover` | `GET /at-home/server/{id}` → `{baseUrl}/{data\|data-saver}/{hash}/{file}`; cover `uploads.mangadex.org/covers/{mangaId}/{file}.256/.512.jpg` |

Yang **tidak** dipakai: endpoint tulis MangaDex (POST /manga, upload,
follow) — tidak dibutuhkan reader.

## 9. Perbedaan kontrak yang masih terbuka (perlu keputusan QA)

| # | Frontend (Itam, sudah di repo) | Rancangan awal (Putri) | Keputusan backend saat ini |
|---|---|---|---|
| 1 | `/api/titles`, `/api/search` | `/api/catalog` | Keduanya jalan (alias). Kanonik = frontend |
| 2 | `/api/titles/{id}` | `/api/manga/{id}` | Keduanya jalan (alias). Kanonik = frontend |
| 3 | `/api/page/{id}/{i}` per halaman (proxy, progresif) | `/api/chapters/{id}/pages` mengembalikan daftar URL at-home mentah | Keduanya jalan; `/pages` mengembalikan URL **proxy** (bukan CDN mentah) demi QA-04 |
| 4 | Cover & halaman **selalu proxy** (`/api/cover`, `/api/page`), klien tidak pernah fetch CDN | Browser `<img>` langsung ke `mangadex.network` | Ikut frontend (proxy stream-through). Trade-off: egress server naik — pantau bandwidth; bila jadi masalah, ubah bersama, jangan diam-diam |
| 5 | `Chapter` tanpa field banner; banner dibangun client-side dari `language` vs `lang` yang diminta (`LanguageFallbackBanner` sudah ada) | Banner fallback bahasa di resolver | Backend mengirim field banner additive sebagai pelengkap; frontend tidak wajib memakainya. Yang belum di-wire: tombol eksplisit situs resmi dari `externalUrl` — TODO Itam |
| 6 | `Title.rating` / `latestChapter` dipakai di UI | — | Backend mengembalikan `null` untuk keduanya (TODO statistics/feed). Frontend harus tahan terhadap `null` |

Keputusan 1–4 perlu dikunci Nasa/QA sebelum production; sampai saat itu
alias dipertahankan supaya tidak ada pihak yang pecah.

## 10. Translate otomatis ke Bahasa Indonesia (MT)

Keputusan user 2026-12-05: provider **paling bagus** (kualitas
diutamakan, bukan harga). Metadata: **DeepL** (utama) + **Google**
(cadangan). Halaman: **TranslateGemma 4B** self-hosted via Ollama
(utama) + **Gemini free tier** (cadangan/pilot). Detail + biaya jujur:
lihat `translation-design-aldi-2026-12-05.md` dan riset Putri.

- Fitur mati bila `MT_ENABLED=false` (default): ketiga endpoint di
  bawah mengembalikan `501 NOT_IMPLEMENTED`.
- Semua panggilan MT server-side; browser tidak pernah memegang kunci MT.
- Bahasa target saat ini hanya `id`. Chapter `id` asli tidak pernah
  diterjemahkan. Hasil MT selalu berlabel `machineTranslated: true` +
  `provider` + `sourceLanguage` + catatan "Bukan terjemahan resmi grup
  scanlation".
- Pre-translate dilarang: tidak ada job yang menerjemahkan chapter di
  latar belakang. Byte halaman asli hanya di memori, tidak disimpan.
- Kode error baru: `TRANSLATION_QUOTA_EXCEEDED` (429),
  `TRANSLATION_BUDGET_EXCEEDED` (429), `TRANSLATION_NOT_NEEDED` (409).
  Bentuk error sama seperti §1 (`{ "error": { "code", "message",
  "retry_after_seconds"? } }`).

### `POST /api/translate/metadata`

Terjemahkan judul/sinopsis satu judul (eksplisit). Request:
`{ "mangaId", "fields": ["title", "description"], "targetLang": "id" }`.
Respons 200: `{ "mangaId", "targetLang", "translations": { "title"?:
{ "text", "sourceLanguage", "machineTranslated", "provider"? },
"description"?: {...} }, "note" }`. Field yang sudah `id` asli
dikembalikan apa adanya dengan `machineTranslated: false`. Bila MT
gagal total → `502 UPSTREAM_UNAVAILABLE` (endpoint eksplisit; alur
katalog/detail memakai teks asli + flag gagal, bukan 502).
Kuota metadata PER PEMINTA (temuan review Awi, 2026-12-05):
`MT_METADATA_CHARS_PER_DAY_PER_SUBJECT` karakter/hari per IP hash
(default 20.000); bila habis → `429 TRANSLATION_BUDGET_EXCEEDED`.
IP untuk kuota diambil dari koneksi TCP langsung, bukan dari header
`X-Forwarded-For` — kecuali `TRUSTED_PROXY=true` (lihat
docs/SECURITY.md §12.5).

### `POST /api/translate/page`

Terjemahkan SATU halaman, on-demand. Request:
`{ "mangaId", "chapterId", "pageIndex" (0-based), "targetLang": "id",
"quality": "saver"|"full" (default saver), "mode": "overlay"|"image"
(default overlay) }`. Validasi resolver: chapter `id` asli → `409
TRANSLATION_NOT_NEEDED`; external-only → `404 NOT_FOUND`; `pageIndex`
di luar jumlah halaman → `404 NOT_FOUND`. Kuota: 10 halaman/hari
anonim (per IP hash), 30/hari user login (aktif setelah auth; sampai
saat itu semua anonim). Cache HIT tidak mengurangi kuota. Mode `image`
saat ini → `501 NOT_IMPLEMENTED` (adapter hanya mendukung overlay).

Respons 200 (mode overlay):
`{ "mangaId", "chapterId", "pageIndex", "quality", "sourceLanguage",
"targetLanguage", "machineTranslated": true, "provider",
"cached": false, "boxes": [{ "x", "y", "width", "height",
"sourceText", "translatedText", "confidence"? }], "untranslatedBoxes",
"note" }`. Koordinat kotak relatif 0–1000 terhadap gambar asli.

Urutan cek cache (diperbaiki 2026-12-05, penyimpangan #3): cache dicek
SEBELUM byte halaman diambil — kunci memakai hash konten chapter dari
at-home (`AtHomeChapter.hash`), bukan SHA-256 byte halaman. Cache HIT
tidak mengambil byte, tidak mengurangi kuota, dan tidak memanggil
provider. Kuota dicek setelah cache dan sebelum ambil byte.

### `GET /api/translate/page/status?chapterId=&pageIndex=&quality=saver`

Tanpa memanggil provider MT: apakah halaman ini sudah ada di cache?
Respons: `{ "chapterId", "pageIndex", "cached", "targetLang": "id",
"mode": "overlay" }`. Dipakai reader untuk badge "Terjemahan tersedia".
