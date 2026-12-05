# Keamanan — Baseline Production Baca Manhua

> **Status:** Baseline keamanan (Awi, Security) — 2026-12-05.
> **Ruang lingkup:** Repo production `repo-production/` — target **Laravel Rust
> (beta, rilis 1 Desember 2026, di atas Axum + Tokio)**, sumber data **MangaDex
> API v5** (`https://api.mangadex.org`), data lokal hanya akun + bookmark +
> riwayat baca.
> **Aturan pengikat:** Dokumen ini bagian dari gate QA. **Jangan commit ke
> GitHub sebelum Nasa (QA) PASS** — lihat gate di repo utama. Dokumen ini
> bukan bukti lolos QA.
>
> **Jangan pernah** memasukkan secret, token, password, atau kunci apa pun
> ke repo ini, ke frontend, ke chat, atau ke screenshot.

---

## 0. Prinsip

1. **Secret hanya via env / Secure Vault, tidak pernah di repo atau frontend.**
   Semua yang ada di `git` dianggap publik — repo ini public
   (`https://github.com/abdiy199x/bacamanhwa`).
2. **Least privilege:** tiap komponen hanya boleh mengakses data dan API
   yang dibutuhkannya. Tidak ada endpoint tulis MangaDex, tidak ada login
   MangaDex pengguna.
3. **Jangan percaya konten eksternal:** semua data MangaDex (judul,
   deskripsi, nama grup, tag, URL) adalah input tidak tepercaya — selalu
   di-escape / divalidasi sebelum dirender.
4. **Non-komersial, legal dulu:** tanpa iklan, tanpa akses berbayar, tanpa
   scraping, tanpa re-hosting gambar. Pelanggaran aturan MangaDex =
   risiko diblokirnya IP/akun dan risiko hukum — diperlakukan sebagai
   insiden keamanan (§7).
5. **Fail closed:** bila konfigurasi keamanan tidak lengkap (mis. `APP_KEY`
   masih `CHANGE_ME`, `APP_DEBUG=true` di production, cookie tidak
   `Secure`), aplikasi **menolak start / menolak login**, bukan jalan
   dengan mode tidak aman.

---

## 1. Secret & konfigurasi

### 1.1 Yang wajib

| Aturan | Detail |
|---|---|
| Sumber secret | Hanya environment variable di server/hosting **atau** Secure Vault. Tidak ada secret di kode, `.env`, dokumen, issue, atau chat. |
| File contoh | `.env.example` berisi **placeholder saja** (`CHANGE_ME_…`), tanpa nilai asli. Boleh di-commit. |
| File nyata | `.env`, `.env.*` (kecuali `.env.example`) **di-ignore git** — lihat `.gitignore`. |
| Per environment | `APP_KEY`, `SESSION_SECRET`, `CSRF_SECRET` **berbeda** untuk local / staging / production, masing-masing acak ≥32 karakter, dibuat di Vault/server, bukan di laptop lalu disalin lewat chat. |
| Rotasi | Rotasi terjadwal tiap kali ada pergantian maintainer / kebocoran yang dicurigai / minimal tiap 6 bulan. Catat tanggal rotasi terakhir di runbook internal (bukan di repo publik). |
| Larangan keras | Jangan commit `.env`, `*.pem`, `*.key`, `credentials*.json`, `service-account*.json`, `*secret*`, `*.token`, `id_rsa*` / `id_ed25519*`. Jangan hardcode secret di `Cargo.toml`, `config/`, seed, migrasi, test fixture, atau frontend. |

### 1.2 Pemeriksaan sebelum commit / deploy (wajib)

```bash
git status
git diff --stat
git diff --cached --name-only
# Pastikan TIDAK ada: .env, *.pem, *.key, credentials*, *secret*, target/, node_modules/
grep -r -i -E "CHANGE_ME|password\s*=\s*['\"][^'\"]|api[_-]?key\s*=\s*['\"][^'\"]|BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY" \
  --exclude-dir=target --exclude-dir=node_modules --exclude=.env.example . || true
# Perintah di atas hanya penyaring kasar — lolos grep BUKAN bukti bersih.
# Bila ragu, jangan commit; tanya Awi / parent.
```

### 1.3 Log

- **Jangan pernah** log: password, token, cookie sesi/CSRF, isi header
  `Authorization`, `DATABASE_URL` / `REDIS_URL` lengkap, `APP_KEY`,
  alamat email + password dalam satu baris, atau isi body login.
- Log hanya: level, timestamp, route, status, durasi, `user_id` (bukan
  email), dan ID MangaDex. Redact query string yang mengandung token.
- `APP_DEBUG=false` di production — stack trace / pesan error detail
  tidak boleh bocor ke pengguna.
- **Khusus translate (MT):** jangan pernah log URL yang mengandung API
  key, body request ke provider MT (berisi `auth_key` DeepL), byte
  halaman komik, atau teks sumber/hasil terjemahan. API key Google
  dikirim lewat header `x-goog-api-key`, BUKAN query string `?key=...`
  — Display error reqwest menyertakan URL lengkap, sehingga key di
  query string bocor ke log saat request gagal (temuan review Awi,
  2026-12-05 — sudah diperbaiki; jangan kembalikan ke query string).
  Log MT hanya: provider, bahasa sumber/target, jumlah karakter,
  status, dan durasi — tanpa isi teks.

---

## 2. Autentikasi, sesi & otorisasi

### 2.1 Sesi & cookie (wajib)

- Auth/session bawaan Laravel Rust; user lokal saja.
- Password di-hash (**bcrypt**, di blocking thread pool Tokio — jangan
  hash di async task utama), tidak pernah disimpan plaintext, tidak
  pernah dikirim kembali ke client, tidak pernah dilog.
- Cookie sesi:
  - `HttpOnly` — tidak bisa dibaca JavaScript (mitigasi pencurian via XSS).
  - `Secure` — hanya lewat HTTPS (wajib di production; bila `Secure`
    tidak aktif, sesi tidak dibuat).
  - `SameSite=Lax` — mitigasi CSRF lintas situs; pertimbangkan `Strict`
    bila tidak ada alur lintas situs yang sah.
  - `Path=/`, masa berlaku ≤120 menit idle, nama cookie spesifik
    aplikasi (`baca_manhua_session`, bukan nama default framework).
- Logout = hapus sesi server-side + hapus cookie. Ganti password =
  cabut semua sesi aktif user itu.
- Login dibatasi rate limit: **5 percobaan/menit/IP** (§6), dengan
  penundaan/backoff, tanpa membocorkan apakah email terdaftar atau tidak
  ("email atau password salah" — pesan yang sama untuk keduanya).
- **Jangan simpan kredensial MangaDex pengguna.** Reader ini tidak memakai
  login MangaDex / OAuth MangaDex / endpoint tulis MangaDex. Bila suatu
  hari dibutuhkan, itu keputusan baru — bukan lewat `.env` diam-diam.

### 2.2 CSRF (wajib)

- Token CSRF per sesi, wajib di **semua** `POST / PUT / PATCH / DELETE`
  (bookmark, hapus bookmark, simpan progres baca, ubah profil/password).
- Validasi server-side: token tidak cocok / tidak ada → `403`, tanpa
  menjalankan aksi.
- Token tidak boleh di-`GET`, tidak boleh di URL, tidak boleh di-cache
  bersama halaman publik, dan tidak boleh dibagikan lintas pengguna.
- `Origin` / `Referer` diperiksa sebagai lapis kedua untuk aksi sensitif
  (ganti password, hapus akun).

### 2.3 Ownership — bookmark & riwayat (IDOR)

Ini ancaman utama aplikasi ini (lihat §8, T-01). Aturan yang mengikat:

- Setiap `bookmark` / `reading_history` selalu terikat `user_id` dari
  **sesi server**, bukan dari body/URL request.
- Pola wajib di tiap handler (pseudocode — terapkan di `src/routes/api.rs`
  / model, bukan hanya di UI):

```rust
// JANGAN: Bookmark::find(id) lalu kembalikan.
// WAJIB: filter berdasarkan user sesi.
let user_id = session.user_id(); // dari cookie server-side, bukan dari client
let bookmark = Bookmark::find_by_id_and_user(id, user_id)?; // None -> 404
// Hapus/ubah: hapus HANYA bila row milik user_id itu; bila tidak ada -> 404
// (pakai 404, bukan 403, agar tidak membocorkan keberadaan ID orang lain).
```

- `GET /api/bookmarks`, `GET /api/history` hanya mengembalikan milik
  user login. Tanpa login → `401`.
- `manga_id` / `chapter_id` / `chapter_number` / `page_index` dari client
  divalidasi: format UUID/angka yang sah, `page_index >= 0`, `chapter_id`
  benar-benar ada di MangaDex (atau ditolak). Jangan percaya angka dari
  client untuk menghitung hak akses.
- Tidak ada endpoint "lihat bookmark user lain", tidak ada parameter
  `user_id` dari client yang dipercaya.
- Uji wajib (Nasa/QA + Aldi): user A tidak bisa membaca/menghapus
  bookmark atau progres user B dengan menebak ID — harus `404`.

---

## 3. Output, CSP & konten MangaDex

### 3.1 Content Security Policy (ketat) — contoh yang harus diterapkan

CSP diatur di server (header di tiap respons), bukan hanya di meta tag.
Contoh baseline — sesuaikan domain persis saat deploy, lalu uji bahwa
reader tetap jalan:

```http
Content-Security-Policy:
  default-src 'self';
  script-src 'self';
  style-src 'self' 'unsafe-inline';
  img-src 'self' https://uploads.mangadex.org https://*.mangadex.network data:;
  connect-src 'self' https://api.mangadex.org;
  font-src 'self';
  object-src 'none';
  base-uri 'self';
  form-action 'self';
  frame-ancestors 'none';
  upgrade-insecure-requests
```

Catatan:

- **Tidak ada** `script-src 'unsafe-inline'` / `'unsafe-eval'` di production.
  Inline script yang dibutuhkan harus dipindah ke file atau memakai nonce.
- `img-src` hanya mengizinkan `uploads.mangadex.org` (cover) dan
  `*.mangadex.network` (halaman chapter via at-home) — tidak ada domain
  gambar lain tanpa persetujuan keamanan.
- `frame-ancestors 'none'` + `X-Frame-Options: DENY`: situs ini tidak
  boleh di-frame, dan kita **tidak me-frame situs penerbit** (biasanya
  juga diblokir `X-Frame-Options`/CSP mereka).
- Bila CSP memblokir sesuatu yang sah di production, perbaiki sumbernya
  — jangan longgarkan CSP diam-diam.

### 3.2 Header keamanan lain (wajib)

```http
Strict-Transport-Security: max-age=31536000; includeSubDomains; preload
X-Content-Type-Options: nosniff
Referrer-Policy: strict-origin-when-cross-origin
Permissions-Policy: camera=(), microphone=(), geolocation=()
X-Frame-Options: DENY
```

TLS wajib di production (HSTS hanya aktif bila TLS sudah benar).

### 3.3 Escaping & validasi konten MangaDex

- Semua teks dari MangaDex — judul, deskripsi, nama author/artist,
  nama scanlation group, nama tag — adalah **teks, bukan HTML**.
  Render dengan escaping otomatis framework / templating (Inertia/React:
  jangan pakai `dangerouslySetInnerHTML` / `v-html` untuk konten ini).
- URL dari MangaDex divalidasi allowlist sebelum dipakai:
  - Cover: hanya `https://uploads.mangadex.org/covers/{mangaId}/{fileName}`
    (+ varian `.256.jpg` / `.512.jpg`).
  - Halaman chapter: hanya URL yang dibangun dari `baseUrl` hasil
    `GET /at-home/server/{id}` + hash + nama file dari respons itu.
  - `externalUrl` chapter **tidak pernah** di-fetch server-side, tidak
    pernah di-embed, dan hanya dibuka bila pengguna sengaja menekan
    tombol "Buka di Situs Resmi Penerbit" (tanpa `window.open` otomatis).
- Jangan simpan byte gambar chapter/cover ke server sendiri (lihat §4).

### 3.4 Yang dilarang (tanpa pengecualian)

- ❌ Scraping situs resmi / agregator (Kuaikan, Tencent, Bilibili,
  WebNovel, dsb.) — mereka tidak memberi API publik untuk re-host.
- ❌ Re-hosting / proxy massal gambar chapter atau cover ke server
  sendiri. Gambar ditampilkan langsung dari MangaDex (`mangadex.network`
  / `uploads.mangadex.org`); `baseUrl` at-home bersifat sementara
  (~15 menit) dan geo-optimized — **jangan di-cache / hardcode** lebih
  dari TTL 10 menit.
- ❌ Iframe situs penerbit.
- ❌ Endpoint tulis MangaDex (`POST /manga`, upload, follow).
- ❌ Menyimpan salinan konten yang sudah dihapus MangaDex / grup
  scanlation — hapus dari cache dan tampilkan status, jangan simpan.

---

## 4. Legal / kepatuhan MangaDex

### 4.1 Atribusi (wajib di setiap halaman baca)

- Setiap halaman reader menampilkan, dengan jelas dan tidak bisa
  disembunyikan oleh CSS/JS:
  1. **"Konten oleh MangaDex"** + tautan ke halaman manga/chapter di
     MangaDex;
  2. **Kredit scanlation group** yang menerjemahkan chapter itu
     (nama grup dari data MangaDex);
  3. Bahasa chapter yang benar-benar ditampilkan (`language_served`),
     bila berbeda dari bahasa yang diminta — mis. *"Chapter ini
     ditampilkan dalam Bahasa Melayu karena versi Indonesia hanya
     tautan resmi."*
- Atribusi juga ada di halaman detail manga dan di footer/keterangan
  situs, beserta pernyataan non-komersial (§4.2).

### 4.2 Non-komersial

- **Tanpa iklan, tanpa akses berbayar, tanpa paywall, tanpa fitur
  premium berbayar** di aplikasi/situs yang memakai MangaDex API.
  Ini syarat Acceptable Use MangaDex — pelanggaran = IP/akun diblokir
  dan risiko hukum.
- Jangan menambahkan pelacak iklan, afiliasi berbayar, atau donasi
  yang memberi akses konten. Bila model pendanaan berubah, hentikan
  dulu pemakaian MangaDex API dan minta persetujuan keamanan + legal.

### 4.3 Takedown — proses 24–48 jam (wajib didokumentasikan & dijalankan)

| Langkah | Tenggat | Tindakan |
|---|---|---|
| 1. Terima permintaan | — | Permintaan hapus dari MangaDex / pemegang hak / scanlation group dicatat (tanggal-jam, judul, chapter, sumber, kontak pengirim). Saluran pengaduan wajib tercantum di situs — isi alamat kontak yang sebenarnya saat deploy, jangan placeholder. |
| 2. Verifikasi | ≤24 jam | Periksa apakah judul/chapter memang ada di MangaDex dan apakah permintaan sah. Bila ragu, eskalasi ke parent/owner, jangan abaikan. |
| 3. Hapus & purge cache | ≤48 jam sejak permintaan diterima | Hapus dari katalog/detail/feed, hapus `cache_entries` terkait, dan pastikan at-home `baseUrl` tidak dipakai lagi. Jangan simpan salinan. |
| 4. Tampilkan status | ≤48 jam | Halaman yang dihapus menampilkan status "konten dihapus atas permintaan pemegang hak / MangaDex", bukan error kosong atau redirect diam-diam. |
| 5. Catat & laporkan | ≤48 jam | Balas pengirim bahwa konten sudah dihapus; simpan catatan (bukan di repo publik) untuk audit. |
| 6. Jangan pulihkan | — | Jangan mengembalikan konten yang sudah di-takedown tanpa izin tertulis dari pihak yang meminta. |

Bila ada permintaan takedown yang mendesak / ancaman hukum: hentikan
penayangan judul itu segera (lebih cepat dari 48 jam) dan eskalasi.

---

## 5. Dependensi — pinning & fallback Laravel Rust

### 5.1 Fakta risiko (jangan disembunyikan)

- **Laravel Rust masih beta 0.x, rilis 1 Desember 2026.** Dokumentasi
  resmi memperingatkan: *"releases before 1.0 may include breaking
  changes to APIs and configuration"* — target stabil setelah 6–8 minggu
  feedback, sekitar awal 2027.
- Klaim performa vendor (mis. "18x") adalah benchmark internal vendor —
  **bukan SLA**, jangan dipakai untuk perencanaan kapasitas.
- Syarat build: Rust 1.99+, Node.js, Git.

### 5.2 Pinning (wajib)

- `Cargo.toml`: pin **exact** — mis. `laravel-rust = "=0.1.x"` dengan
  versi patch yang persis sama dengan rilis 1 Des 2026 yang dipakai saat
  scaffolding — **tanpa** `*`, `>=`, `~`, atau rentang longgar.
  **Versi patch yang sebenarnya harus diisi dari `Cargo.lock` /
  release notes resmi saat scaffolding dan dicatat di `README.md` —
  jangan mengarang nomor patch di dokumen ini.**
- `Cargo.lock` **wajib di-commit** dan tidak boleh di-regenerate diam-diam.
  Setiap perubahan dependensi = PR terpisah + `cargo audit` + uji Nasa.
- Dependensi frontend (`package.json` / lockfile) diperlakukan sama:
  versi exact + lockfile di-commit.
- Jangan memakai API Laravel Rust yang ditandai tidak stabil /
  eksperimental tanpa lapis abstraksi (lihat §5.3).

### 5.3 Fallback — bila Laravel Rust rusak / breaking change

| Pemicu | Tindakan |
|---|---|
| Build gagal setelah update Laravel Rust, atau API yang dipakai berubah sebelum 1.0 | **Bekukan versi** di `Cargo.lock` terakhir yang lolos QA. Jangan paksa upgrade. |
| Bug blocker di framework yang tidak ada workaround | Pindah ke **plain Rust Axum (+ Tokio)** atau **Loco** — keduanya sudah matang dan Axum adalah fondasi Laravel Rust, sehingga `services/mangadex.rs`, `chapter_resolver.rs`, dan `rate_limiter.rs` bisa dipakai ulang dengan sedikit perubahan. |
| Jadwal stabil (awal 2027) molor | Tetap di versi beta yang sudah lolos QA; jadwalkan evaluasi upgrade ulang tiap 2 minggu, bukan upgrade otomatis. |

Agar fallback ini nyata (bukan sekadar tulisan):

- Lapisan abstraksi: logika MangaDex, chapter resolver, rate limiter,
  dan cache **tidak boleh** memanggil API framework secara langsung —
  mereka hidup di `services/` dan hanya memakai `reqwest` / Tokio /
  tipe data sendiri.
- Kontrak API internal (`GET /api/catalog`, `/api/manga/{id}`,
  `/api/chapters/{id}/pages`, bookmark/history) dibekukan — frontend
  tidak berubah saat backend diganti framework.
- Jangan menunda keputusan fallback sampai production down: bila dua
  kali berturut-turut build/uji gagal karena framework, parent
  memutuskan fallback dalam 1×24 jam.

### 5.4 Audit dependensi

- `cargo audit` + `cargo deny` (bila tersedia) di CI pada tiap PR dan
  minimal mingguan di `main`.
- Dependensi dengan CVE kritis / tidak ter-maintain → ganti atau pin
  versi aman; jangan menunda dengan alasan "nanti".
- Jangan menambah dependensi baru tanpa alasan tertulis di PR
  (apa, kenapa, alternatif yang dipertimbangkan).

---

## 6. Rate limit, abuse & ketersediaan

### 6.1 Batas MangaDex (keras — pelanggaran = IP ban)

- Global: **~5 req/detik per IP** → internal **4 req/detik** (dua bucket
  terpisah: global + at-home).
- At-home `GET /at-home/server/{id}`: **40/menit** (dokumen lain menyebut
  60/menit — pakai **35/menit** sebagai batas aman internal).
- `429` → baca `X-RateLimit-Retry-After`, exponential backoff + jitter,
  masukkan ke queue untuk retry; circuit breaker: setelah N `429`
  berturut-turut, tahan 60 detik. Jangan retry tanpa batas.
- `User-Agent` deskriptif wajib; UA kosong → HTTP 400.
- CORS MangaDex tidak aktif — panggil MangaDex **dari server, bukan
  dari browser**.
- TTL cache: katalog 15–30 mnt, detail 1–6 jam, tag 24 jam, feed chapter
  10–15 mnt, at-home **10 mnt (maks <15 mnt)**. Single-flight untuk
  request bersamaan ke manga/chapter yang sama.

### 6.2 Batas API internal (anti-abuse)

- API internal: **60 req/menit per IP / per user** (sesuaikan setelah
  load test; catat angka akhir di runbook).
- Login: 5/menit/IP (§2.1). Aksi tulis (bookmark/progres): dibatasi
  wajar per user, bukan tanpa batas.
- Respons rate-limit: `429` + header `Retry-After`, tanpa membocorkan
  detail internal.
- Validasi ukuran: `limit` maks 100, `offset + limit ≤ 10000`
  (batas MangaDex); tolak `limit`/`offset` negatif atau bukan angka
  dengan `400`.
- Jangan jadikan angka vendor sebagai SLA — lakukan load test sendiri
  sebelum klaim kapasitas.

---

## 7. Insiden — bila secret bocor

**Anggap semua yang pernah masuk git publik sebagai sudah bocor.**
Jangan hanya menghapus file lalu menganggap selesai — histori git
tetap menyimpan secret itu.

### 7.1 Langkah darurat (urut, jangan ditunda)

1. **Cabut / revoke secret itu di sumbernya** (database, Redis,
   Vault, hosting) — ini langkah pertama, bukan menghapus file.
2. **Rotasi:** buat secret baru, ganti di Vault/environment server,
   restart aplikasi. Semua sesi pengguna dicabut (paksa login ulang)
   bila `APP_KEY` / `SESSION_SECRET` yang bocor.
3. **Bersihkan repo:** hapus file dari working tree DAN histori
   (`git filter-repo` / BFG — koordinasikan dengan owner repo, karena
   ini rewrite histori `main`). Bila tidak yakin, **jangan push dulu**;
   minta parent/owner memutuskan.
4. **Periksa penyalahgunaan:** cek log login, perubahan data, dan
   akses database/Redis yang tidak wajar sejak tanggal secret itu
   pertama kali masuk repo.
5. **Laporkan:** beri tahu owner (`https://github.com/abdiy199x/bacamanhwa`)
   dan tim (Putri/Aldi/Itam/Dona/Awi/Nasa) — apa yang bocor, kapan,
   apa yang sudah dirotasi, dan apa yang masih diperiksa.
6. **Perbaiki penyebab:** tambahkan pola secret itu ke `.gitignore` /
   pre-commit hook / CI secret-scan, dan catat di runbook.

### 7.2 Yang TIDAK boleh dilakukan saat insiden

- Jangan hanya `git rm` lalu commit "hapus secret" — histori masih ada.
- Jangan memutar secret baru dengan nilai yang sama / mirip.
- Jangan menyembunyikan kebocoran dari owner.
- Jangan memakai secret yang sama di environment lain ("kan cuma dev").

### 7.3 Prosedur insiden — API key MT bocor (DeepL / Google / Gemini / OCR)

Key MT (DeepL berbayar, Google, Gemini, OCR sidecar) adalah **uang +
akses pihak ketiga**: siapa pun yang memegangnya bisa menerjemahkan
atas tagihan kita dan — untuk free tier — mengirim konten atas nama
kita. Tangani seperti kebocoran secret lain (§7.1), ditambah langkah
khusus MT di bawah. Tenggat: mulai dalam 1 jam sejak kebocoran
diketahui; kunci dicabut maksimal 24 jam.

| Langkah | Tindakan |
|---|---|
| 1. Matikan dulu | Set `MT_ENABLED=false` di production + restart. Ini menghentikan semua pemakaian key dalam hitungan menit, sebelum rotasi selesai. Endpoint translate kembali 501 — itu disengaja. |
| 2. Cabut di provider | DeepL: buka DeepL account → API Keys → hapus key yang bocor (jangan hanya disable bila provider menyediakan revoke). Google: Google Cloud Console → Credentials → hapus API key, lalu periksa "API key restrictions" key penggantinya. Gemini: Google AI Studio → hapus key. OCR sidecar: cabut/rotasi key sidecar di servernya. **Jangan** membuat key baru sebelum key lama dicabut. |
| 3. Rotasi | Buat key baru (DeepL berbayar — jangan buat key Free sebagai pengganti; lihat §12.1), simpan HANYA di Vault/env server, isi ke environment, restart, lalu set `MT_ENABLED=true` kembali hanya setelah langkah 4–5 selesai. |
| 4. Periksa penyalahgunaan | Cek dashboard pemakaian provider sejak tanggal key pertama kali bocor: lonjakan karakter/halaman, bahasa/target aneh, jam akses di luar jam normal. Bandingkan dengan `translation_usage_daily` + log server (provider, jumlah karakter, status — tanpa isi teks). Bila ada pemakaian mencurigakan, catat jumlahnya untuk klaim/tagihan dan laporkan ke owner. Bila key Free DeepL yang bocor, anggap teks yang diterjemahkan selama periode itu sudah diserahkan ke DeepL (ketentuan free tier). |
| 5. Bersihkan jejak key | Cari key di semua tempat: repo + histori git (bila pernah masuk git → rewrite histori seperti §7.1 langkah 3), log server (hapus/rotasi file log yang mengandung key — ingat: key Google DULU dikirim via query string, jadi log lama bisa mengandung `?key=...`; cari pola itu), screenshot/chat/issue, dan `.env` di laptop. |
| 6. Periksa data yang ikut terkirim | Bila key Gemini yang bocor: halaman komik yang dikirim lewat key itu selama periode bocor sudah berada di tangan pihak ketiga + Google — tidak bisa ditarik kembali; catat judul/chapter yang terdampak dari log (ID saja, bukan isi). Bila key DeepL berbayar yang bocor: teks metadata yang dikirim selama periode itu tercatat di DeepL — tidak bisa ditarik; catat judul yang terdampak. |
| 7. Laporkan | Beri tahu owner + tim: key apa, sejak kapan bocor, pemakaian mencurigakan (jumlah), apa yang sudah dicabut/dirotasi, dan apa yang masih diperiksa. Jangan menyembunyikan kebocoran dari owner. |
| 8. Perbaiki penyebab | Tambahkan pola key itu ke secret-scan CI (gitleaks/trufflehog), pastikan `.env.example` tetap placeholder, dan catat tanggal rotasi di runbook internal (bukan repo publik). Bila kebocoran berasal dari log (key di URL), verifikasi ulang bahwa semua key MT dikirim lewat header, bukan query string. |

**Yang TIDAK boleh dilakukan saat insiden key MT:**

- Jangan hanya mengganti key di `.env` tanpa mencabut key lama di provider — key lama tetap bisa dipakai.
- Jangan menyalakan kembali `MT_ENABLED=true` sebelum key baru terpasang dan langkah 4 selesai.
- Jangan mengganti key berbayar DeepL dengan key Free "sementara" — itu melanggar §12.1 dan menyerahkan teks ke training.
- Jangan menghapus log sebagai "pembersihan" sebelum langkah 4 selesai — log adalah bukti pemakaian.

---

## 8. Threat model — ringkasan

| ID | Ancaman | Dampak | Mitigasi (di dokumen ini) |
|---|---|---|---|
| T-01 | **IDOR** — user menebak ID bookmark/history user lain | Kebocoran data baca orang lain; hapus data orang lain | §2.3: selalu filter `user_id` dari sesi; 404 bila bukan miliknya; uji QA wajib |
| T-02 | **XSS via konten MangaDex** — judul/deskripsi/nama grup berisi HTML/JS | Eksekusi script di browser korban; pencurian sesi | §3.3: escape semua konten; CSP ketat; cookie `HttpOnly` |
| T-03 | **CSRF** — situs lain memicu aksi bookmark/hapus/progres | Aksi tanpa izin pengguna | §2.2: token CSRF per sesi + `SameSite=Lax` + cek Origin |
| T-04 | **Pencurian sesi** — cookie dicuri via XSS / jaringan | Pembajakan akun | §2.1: `HttpOnly` + `Secure` + HTTPS + masa berlaku pendek + cabut sesi saat ganti password |
| T-05 | **Secret bocor ke repo publik** | Akses DB/Redis/sesi oleh siapa saja | §1 + §7: env/Vault saja, `.gitignore`, cek pre-commit, prosedur rotasi + rewrite histori |
| T-06 | **Rate-limit / IP ban MangaDex** — terlalu banyak request, at-home di-cache terlalu lama | Reader gagal massal; IP diblokir (`403`) | §6.1: bucket 4 req/dtk + 35/mnt, cache TTL, backoff, circuit breaker, UA deskriptif |
| T-07 | **SSRF / URL jahat** — URL dari client dipakai server untuk fetch | Server dipakai menyerang internal / pihak ketiga | §3.3: allowlist URL MangaDex saja; `externalUrl` tidak di-fetch server |
| T-08 | **Supply chain** — dependensi Laravel Rust beta / crate berbahaya | Breaking change; CVE; kode jahat | §5: pin exact + `Cargo.lock` di-commit, `cargo audit`, fallback Axum/Loco |
| T-09 | **Pelanggaran non-komersial / takedown** — iklan, paywall, konten yang harus dihapus tetap tayang | Blokir MangaDex; risiko hukum | §4: tanpa iklan/bayar, atribusi tiap halaman baca, takedown 24–48 jam |
| T-10 | **Brute force login / credential stuffing** | Akun diambil alih | §2.1 + §6.2: rate limit login, pesan error generik, hash bcrypt |
| T-11 | **Kebocoran lewat log / error** — stack trace, secret di log | Secret / struktur internal bocor | §1.3: `APP_DEBUG=false`, redact log, tanpa secret di pesan error |
| T-12 | **Re-hosting / scraping** — gambar disimpan / situs lain di-scrape | Pelanggaran Acceptable Use; beban server; risiko hukum | §3.4: tanpa re-host, tanpa scraping, tanpa iframe penerbit |
| T-13 | **Kunci MT bocor via log / URL** — API key di query string ikut tercetak di log error | Tagihan MT dipakai orang lain; konten dikirim atas nama kita | §1.3 + §12.1: key hanya lewat header; prosedur bocor §7.3 |
| T-14 | **Abuse kuota / anggaran MT** — satu IP menghabiskan anggaran harian DeepL | Biaya membengkak; denial untuk semua pengguna | §12.5: kuota per peminta (halaman + metadata), anggaran harian global, IP dari koneksi TCP |
| T-15 | **Free tier training-data** — teks/halaman dikirim ke DeepL Free / Gemini free tanpa sadar | Konten (termasuk karya berhak cipta) dipakai vendor untuk training | §12.1: DeepL Free dilarang di production (fail closed); Gemini wajib opt-in eksplisit |
| T-16 | **Takedown tidak diterapkan ke hasil translate** — chapter dihapus tapi terjemahannya tetap tayang | Pelanggaran takedown; risiko hukum | §12.3: hasil translate ikut dihapus 24–48 jam bersama chapter sumber |

---

## 9. Checklist keamanan — sebelum production & sebelum commit GitHub

### 9.1 Pre-commit (tiap PR)

- [ ] `git status` + `git diff --stat` diperiksa — tidak ada `.env`, secret, `node_modules/`, `target/`, artefak biner.
- [ ] `.env.example` hanya berisi placeholder; tidak ada nilai asli.
- [ ] `Cargo.lock` + lockfile frontend di-commit; tidak ada dependensi floating (`*` / `>=`).
- [ ] Tidak ada `dangerouslySetInnerHTML` / `v-html` untuk konten MangaDex; tidak ada URL fetch di luar allowlist §3.3.
- [ ] Ownership bookmark/history diuji (user A tidak bisa akses data user B).
- [ ] `cargo audit` bersih atau temuan sudah ditindaklanjuti.
- [ ] **Translate (bila PR menyentuh MT):** tidak ada API key di query string / log / respons; `MT_DEEPL_API_URL` bukan Free API; label MT (`MT_NOTE`) tampil di setiap hasil translate; kuota per peminta + anggaran harian masih ada; `MT_IP_HASH_PEPPER` tidak kosong di production.

### 9.2 Pre-production (sekali, sebelum DNS/hosting dialihkan)

- [ ] `APP_ENV=production`, `APP_DEBUG=false`, `APP_KEY`/`SESSION_SECRET`/`CSRF_SECRET` production sudah diisi dari Vault (bukan `CHANGE_ME`).
- [ ] TLS aktif + HSTS; cookie `Secure` + `HttpOnly` + `SameSite=Lax` terverifikasi di browser.
- [ ] CSP + header §3.1–§3.2 terverifikasi di respons nyata (bukan hanya di kode).
- [ ] CSRF diuji di semua aksi tulis; login rate-limit diuji.
- [ ] Rate limit MangaDex (4 req/dtk, 35 at-home/mnt) + backoff + circuit breaker diuji; load test 1 user (katalog → detail → 1 chapter) dihitung panggilan upstream-nya.
- [ ] Atribusi MangaDex + scanlation group tampil di tiap halaman baca; halaman takedown/status sudah ada.
- [ ] Saluran pengaduan takedown tercantum di situs dengan kontak yang sebenarnya; proses 24–48 jam sudah bisa dijalankan (§4.3).
- [ ] **Translate:** `MT_ENABLED` hanya true bila key provider utama sudah di Vault (bukan placeholder); `MT_DEEPL_API_URL` endpoint berbayar; `MT_GEMINI_FREE_TIER_OK` hanya true bila owner menyetujui; `MT_IP_HASH_PEPPER` terisi; `TRUSTED_PROXY` hanya true bila benar-benar di belakang proxy tepercaya; label MT + atribusi tampil di hasil translate; takedown ikut menghapus cache translate (§12.3).
- [ ] Backup DB + prosedur restore diuji; secret rotasi terakhir dicatat di runbook internal.
- [ ] **Nasa PASS (QA di HP nyata, 4G)** — tanpa ini, jangan commit ke GitHub dan jangan alihkan production.

---

## 10. Melaporkan kerentanan

- Jangan laporkan kerentanan lewat issue publik / media sosial.
- Hubungi owner repo / maintainer lewat saluran privat yang tercantum
  di repo saat deploy (isi kontak yang sebenarnya — jangan placeholder).
- Sertakan: langkah reproduksi, dampak, dan bila ada, perbaikan yang
  diusulkan. Jangan sertakan secret atau data pengguna lain dalam laporan.
- Kerentanan kritis (bocor secret, bypass auth, IDOR) ditangani sebagai
  insiden — lihat §7.

---

## 11. Yang masih terbuka (per 2026-12-05)

- [ ] Versi patch exact Laravel Rust (rilis 1 Des 2026) belum dicatat di
      `Cargo.toml`/`README.md` — isi dari release notes resmi saat
      scaffolding, jangan mengarang (lihat §5.2).
- [ ] Kontak takedown & kontak pelaporan kerentanan yang sebenarnya
      belum diisi — masih placeholder di `.env.example` / §4.3 / §10.
- [ ] Angka akhir rate limit API internal & ambang circuit breaker
      (`N` 429 berturut-turut) belum ditetapkan dari load test.
- [ ] Nasa belum PASS QA di HP nyata — gate GitHub masih tertutup.
- [ ] Belum ada secret-scan otomatis di CI (mis. gitleaks / trufflehog)
      — tambahkan sebelum commit pertama ke GitHub.
- [ ] Belum ada runbook internal (non-publik) berisi tanggal rotasi
      secret, backup/restore, dan kontak darurat.
- [ ] Translate: cache + penghitung kuota/anggaran masih in-memory
      (bukan Postgres) — hubungkan migrasi 000009 via sqlx (Dona/Aldi)
      sebelum mengklaim kuota persisten; `cargo build` pertama untuk
      kode translate belum pernah jalan (tidak ada toolchain di VM);
      wiring otomatis translate ke detail/katalog + frontend tombol
      translate (Itam) belum dibuat.

---

*Dokumen ini milik tim Baca Manhua — Awi (Security). Perubahan pada
aturan di atas harus disetujui Security dan dicatat di PR, bukan
diubah diam-diam di kode.*

---

## 12. Translate otomatis (MT) — aturan keamanan

> **Status:** Ditambahkan Awi (Security), 2026-12-05, setelah review
> implementasi Aldi (`src/services/translation.rs`,
> `src/services/page_translator.rs`, `src/controllers/translation.rs`).
> Provider (keputusan user: paling bagus, bukan paling murah):
> metadata DeepL (utama, berbayar) + Google (cadangan); halaman
> TranslateGemma 4B self-hosted via Ollama (utama) + Gemini free tier
> (cadangan/pilot). Aturan di bawah ini mengikat seperti bagian lain
> dokumen ini — pelanggaran diperlakukan sebagai insiden (§7).

### 12.1 API key MT — penyimpanan & larangan free tier

| Aturan | Detail |
|---|---|
| Penyimpanan | API key MT (DeepL, Google, Gemini, OCR sidecar) HANYA di env / Secure Vault. Tidak pernah di repo, frontend, log, screenshot, chat, atau issue. `.env.example` hanya placeholder `CHANGE_ME_…`. |
| DeepL Free DILARANG di production | Endpoint Free (`api-free.deepl.com`) dilarang keras di production: teks layanan gratis boleh dipakai DeepL untuk training + disimpan permanen. Default `MT_DEEPL_API_URL` adalah endpoint berbayar (`api.deepl.com`); startup production MENOLAK config yang masih mengarah ke Free API (`Config::validate`). Jangan pernah "sementara" memakai key Free di production. |
| Gemini free tier WAJIB opt-in | Halaman komik yang dikirim ke Gemini free tier boleh dipakai Google untuk training (+ dibaca reviewer manusia). Karena itu jalur Gemini HANYA boleh aktif di production bila owner menyetujui eksplisit via `MT_GEMINI_FREE_TIER_OK=true`; tanpa itu startup production menolak. Jangan kirim halaman berlisensi sensitif lewat free tier tanpa persetujuan itu. |
| Pengiriman key | Key dikirim HANYA lewat header (`x-goog-api-key` untuk Google/Gemini, `Authorization: Bearer` untuk OCR sidecar, field form `auth_key` untuk DeepL — body form tidak pernah dilog). JANGAN kirim key lewat query string: Display error reqwest menyertakan URL lengkap sehingga key bocor ke log (temuan review 2026-12-05 — sudah diperbaiki). |
| Rotasi | Rotasi tiap 6 bulan / tiap pergantian maintainer / segera bila dicurigai bocor. Prosedur bocor: §7.3. |
| Fail closed | `MT_ENABLED=true` tanpa key provider utama → startup gagal (`Config::validate`). Tanpa key, fitur mati (501), bukan jalan dengan key placeholder. |

### 12.2 Aliran data ke pihak ketiga — apa yang keluar dari server

| Tujuan | Yang dikirim | Risiko & pengendali |
|---|---|---|
| DeepL (berbayar) | Judul + sinopsis (teks metadata) | Teks disimpan DeepL sesuai ketentuan berbayar; JANGAN kirim teks bila key Free (dilarang §12.1). |
| Google Translation (cadangan) | Judul + sinopsis, hanya bila DeepL gagal | Sama seperti DeepL; key lewat header, bukan query string. |
| Ollama / TranslateGemma (self-hosted) | Teks dialog hasil OCR (bukan gambar) | Tetap di server sendiri — jalur paling privat. Pastikan Ollama hanya listen di `127.0.0.1` / jaringan internal, JANGAN expose ke internet tanpa auth. |
| OCR sidecar | Byte halaman (base64) + bahasa sumber | Sidecar milik sendiri / tepercaya; key lewat header `Authorization`. Bila sidecar pihak ketiga, perlakukan seperti Gemini (butuh persetujuan owner). |
| Gemini free tier (cadangan halaman) | Byte halaman + prompt | **Paling berisiko:** halaman komik (karya berhak cipta) keluar ke Google dan boleh dipakai training. Hanya aktif bila opt-in §12.1, dan JANGAN jadikan jalur utama. |

**Yang TIDAK PERNAH keluar dari server:** API key MT, IP pengguna
(hanya hash ber-pepper, §12.5), cookie sesi, `DATABASE_URL`,
byte halaman ke sembarang pihak selain provider di tabel atas.

### 12.3 Byte halaman & hasil translate — penyimpanan

- Byte halaman asli hanya di memori selama proses translate, lalu
  dibuang. **Tidak pernah** ditulis ke disk/database/log. Batas ukuran
  15 MB per halaman (`MAX_PAGE_BYTES`) supaya satu halaman raksasa
  tidak menghabiskan memori worker.
- Hasil translate halaman disimpan sebagai **overlay JSON** (kotak +
  teks terjemahan), bukan gambar baru. Mode `image` belum didukung
  (501) — jangan mengarang gambar hasil translate.
- Cache translate: metadata + overlay maks 30 hari
  (`MT_TRANSLATION_CACHE_TTL_DAYS`), gambar hasil translate maks
  7 hari (`MT_TRANSLATED_IMAGE_TTL_DAYS`), lalu dihapus otomatis
  (job cleanup 03:00 WIB). Sampai Postgres (sqlx) terhubung, cache
  masih in-memory per instance dan hilang saat restart — jangan
  mengklaim persistensi Postgres sudah jalan.
- Bila chapter sumber di-takedown, **hasil translate-nya ikut
  dihapus** dalam tenggat yang sama (24–48 jam, §4.3): hapus entri
  `translation_cache` + `translation_page_cache` terkait dan pastikan
  tidak ada lagi yang menyajikan hasil translate chapter itu.

### 12.4 Label MT — kejujuran ke pembaca (wajib)

- Setiap hasil MT wajib menampilkan label yang terlihat:
  **"Diterjemahkan otomatis (mesin). Bukan terjemahan resmi grup
  scanlation."** (`MT_NOTE`, dikirim di setiap respons translate).
- Jangan pernah menampilkan hasil MT seolah-olah terjemahan grup
  scanlation tertentu, dan jangan menghapus kredit MangaDex / grup
  asal dari halaman hasil translate (§4.1 tetap berlaku).
- Sediakan jalan kembali ke teks asli / bahasa sumber (toggle
  Asli–Terjemahan di reader, tanggung jawab Itam/frontend).

### 12.5 Kuota, anggaran & IP — anti-abuse

- **IP untuk kuota diambil dari koneksi TCP langsung**
  (`ConnectInfo`), BUKAN dari header — kecuali `TRUSTED_PROXY=true`
  (hanya bila di belakang reverse proxy tepercaya yang menghapus /
  menulis ulang `X-Forwarded-For`). Header itu bisa dipalsukan siapa
  saja; mempercayainya begitu saja (perilaku lama) membuat penyerang
  bisa ganti-ganti IP dan mengakali kuota (temuan review Awi,
  2026-12-05 — sudah diperbaiki).
- **IP hanya disimpan sebagai hash SHA-256 BER-PEPPER**
  (`MT_IP_HASH_PEPPER`, acak ≥32 karakter dari Vault, wajib di
  production bila MT aktif). Hash SHA-256 polos dari IP mudah
  di-brute-force (ruang IPv4 kecil) — tanpa pepper, "hash" itu sama
  saja dengan IP mentah. Jangan pernah log / kembalikan subject key
  ke klien.
- **Batas per peminta (fail closed):** halaman 10/hari anonim,
  30/hari user login; metadata 20.000 karakter/hari per peminta
  (`MT_METADATA_CHARS_PER_DAY_PER_SUBJECT`). Tanpa batas metadata
  per peminta (perilaku lama), satu IP anonim bisa menghabiskan
  seluruh anggaran harian DeepL (temuan review Awi, 2026-12-05 —
  sudah diperbaiki).
- **Anggaran harian global** `MT_DAILY_CHAR_BUDGET` (default 2 juta
  karakter) dicek SEBELUM provider dipanggil; bila habis → 429 +
  `Retry-After` sampai tengah malam WIB. Tanpa billing aktif, sistem
  TIDAK PERNAH menagih otomatis — bila jatah habis, berhenti dengan
  jujur.
- Cache HIT tidak mengurangi kuota. Kuota masih in-memory (hilang
  saat restart, tidak persisten antar-instance) sampai tabel
  `translation_usage_daily` terhubung via sqlx — jangan mengklaim
  kuota sudah persisten.

### 12.6 Temuan review Awi atas implementasi Aldi (2026-12-05)

Semua temuan di bawah sudah diperbaiki di working copy (lihat
riwayat file); dicatat di sini supaya tidak terulang.

| ID | Temuan | Tingkat | Perbaikan |
|---|---|---|---|
| AWI-MT-01 | API key Google dikirim sebagai query string `?key=...` — Display error reqwest menyertakan URL lengkap, key bocor ke log saat request gagal | HIGH | Key dikirim lewat header `x-goog-api-key` (`src/services/translation.rs`); aturan larangan query string ditambahkan ke §1.3 |
| AWI-MT-02 | Default `MT_DEEPL_API_URL` adalah Free API (`api-free.deepl.com`) — teks boleh dipakai training; default yang berbahaya | HIGH | Default diganti ke endpoint berbayar di `config.rs` + `.env.example`; `Config::validate` menolak Free API di production |
| AWI-MT-03 | Hash IP kuota tanpa pepper (SHA-256 polos dari IP) — mudah di-brute-force, sama saja dengan IP mentah | MEDIUM | Hash ber-pepper `MT_IP_HASH_PEPPER` (wajib di production); `subject_key_for_ip` jadi method instance |
| AWI-MT-04 | `X-Forwarded-For` dipercaya tanpa syarat untuk kuota — bisa dipalsukan untuk mengakali kuota + menghabiskan anggaran DeepL | MEDIUM | IP dari `ConnectInfo` (koneksi TCP); header hanya bila `TRUSTED_PROXY=true`; `main.rs` memakai `into_make_service_with_connect_info` |
| AWI-MT-05 | Endpoint metadata tanpa batas per peminta — satu IP bisa menghabiskan seluruh anggaran harian DeepL | MEDIUM | Batas `MT_METADATA_CHARS_PER_DAY_PER_SUBJECT` (default 20.000/hari/peminta), 429 bila habis |
| AWI-MT-06 | Fallback otomatis ke Gemini free tier mengirim halaman komik ke Google (boleh dipakai training) tanpa persetujuan eksplisit | MEDIUM | Opt-in `MT_GEMINI_FREE_TIER_OK` (default false); production menolak start tanpa itu bila jalur Gemini dipakai |
| AWI-MT-07 | Cache + penghitung kuota/anggaran masih in-memory (bukan Postgres) — hilang saat restart, tidak persisten antar-instance | LOW (diketahui) | Didokumentasikan jujur di §12.3/§12.5; TODO: hubungkan migrasi 000009 via sqlx (Dona/Aldi). Bukan dibiarkan seolah-olah sudah persisten |
| AWI-MT-08 | `POST /api/translate/page` mengambil byte halaman dulu baru cek cache (desain menulis cek cache dulu) | LOW | Perilaku user sama (HIT tetap tanpa kuota/provider); dicatat sebagai penyimpangan, bukan diperbaiki diam-diam |

**Yang diperiksa dan dinyatakan BERSIH (tidak ada temuan):**

- DeepL: `auth_key` dikirim sebagai field form; body tidak pernah
  dilog (komentar + kode sudah benar).
- Gemini & OCR sidecar: key sudah lewat header (`x-goog-api-key`,
  `Authorization: Bearer`).
- Error ke klien: `ApiError::Internal` mengembalikan pesan umum
  ("kesalahan internal") — detail teknis hanya di log server
  (`errors.rs`). Pesan validasi tidak mengandung secret.
- `translate_metadata` / `translate_page`: chapter `id` asli tidak
  pernah diterjemahkan (409), external-only ditolak (404),
  `targetLang` hanya `id`, `pageIndex` divalidasi terhadap jumlah
  halaman, ukuran halaman dibatasi 15 MB.
- Secret scan: tidak ada API key / token asli di kode translate
  maupun `.env.example` (hanya placeholder `CHANGE_ME_…`).
- `cargo build` / `cargo test` BELUM bisa dijalankan (tidak ada
  toolchain Rust di VM) — perbaikan di atas diverifikasi dengan
  pengecekan keseimbangan kurung + referensi silang simbol, BUKAN
  dengan kompilasi. Jangan klaim kode ini compile sebelum
  `cargo build` dijalankan.

