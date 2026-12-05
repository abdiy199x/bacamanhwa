# Arsitektur Baca Manhua — Production Repo

> Status: **skeleton arsitektur, BELUM production.** Dokumen ini menjelaskan
> *mengapa* struktur repo ini dibuat seperti ini, supaya 6 bulan atau 2 tahun
> lagi siapa pun (termasuk pemilik baru) bisa membaca, mengubah, dan
> merawatnya tanpa menebak-nebak. Keputusan yang masih terbuka dicatat
> sebagai TODO, bukan disembunyikan.

Repo: https://github.com/abdiy199x/bacamanhwa (public, branch `main`).
Gate: **tidak ada commit ke GitHub sebelum Nasa PASS QA di HP nyata (4G)**
— lihat `qa-gate-github-commit-v6.md` di `workspace/platform-baca-manhua/`.

## 1. Gambaran besar

```
Pengunjung (HP / desktop)
      │  HTTPS
      ▼
Reverse proxy (TLS terminasi) — belum dipilih, lihat docs/DEPLOY.md
      │
      ▼
Baca Manhua — SATU binary Rust (Laravel Rust beta, Axum + Tokio)
  ├─ Frontend (Vite + React, di-build jadi aset statis, dilayani binary)
  ├─ API internal /api/*  (JSON, dipakai frontend saja)
  └─ PostgreSQL (data pengguna) + cache (in-memory / Redis)
      │
      ▼  server-side ONLY, rate-limited
MangaDex API v5 + CDN MangaDex (api.mangadex.org, uploads.mangadex.org)
```

**Satu prinsip yang mengatur segalanya: browser tidak pernah bicara
langsung ke MangaDex.** MangaDex tidak mengaktifkan CORS, dan dari banyak
ISP Indonesia CDN-nya lambat/tidak terjangkau. Jadi semua panggilan
MangaDex — katalog, detail, chapter, at-home, gambar — lewat server,
di-rate-limit, di-cache, dan gambar di-stream progresif per halaman.
Kalau prinsip ini dilanggar, dua hal rusak sekaligus: kecepatan (bukti
QA-01–QA-04) dan kepatuhan terhadap aturan MangaDex.

## 2. Lapisan (layers) dan tanggung jawabnya

| Lapisan | Lokasi | Tanggung jawab | Dilarang |
|---|---|---|---|
| Routes | `src/routes/` | Memetakan URL → controller, middleware (CSRF, rate limit internal) | Logika bisnis |
| Controllers | `src/controllers/` | Validasi input, panggil service, bentuk respons JSON | Panggil MangaDex langsung |
| Services | `src/services/` | Logika bisnis: `mangadex.rs` (satu-satunya pemanggil MangaDex), `chapter_resolver.rs` (hosted-first + fallback bahasa), `catalog.rs` (normalisasi) | Akses DB mentah |
| Models | `src/models/` | Bentuk data (struct serde), validasi bentuk | SQL di mana-mana |
| Cache / Rate limiter | `src/cache/`, `src/rate_limiter.rs` | TTL, single-flight, token bucket 4/dtk + 35/mnt at-home, circuit breaker | Menyimpan gambar |
| Jobs | `src/jobs/` | Refresh katalog, cleanup cache/riwayat (scheduler) | Dijalankan manual tanpa jadwal |
| Database | `database/migrations/` | Skema berversi (Dona), `laravel migrate` | Menyimpan komik/gambar |
| Frontend | `frontend/src/` | Komponen, halaman, state (Itam) | Fetch langsung ke MangaDex/CDN |

**Kenapa dipisah begini:** supaya perubahan di satu tempat tidak merembet.
Contoh nyata dari proyek ini: saat aturan "hosted-first" berubah, yang
berubah hanya `chapter_resolver.rs` — frontend, DB, dan route tidak ikut
berubah. Saat Laravel Rust beta berubah API-nya, yang berubah hanya
lapisan bootstrap/route — `services/` tetap sama karena logikanya
terisolasi (ini juga yang membuat fallback ke plain Axum/Loco mungkin,
lihat `docs/SECURITY.md` § fallback).

## 3. Aliran data utama

### 3.1 Katalog → detail
`GET /api/titles` → controller → `catalog.rs` → `mangadex.rs`
(1 panggilan, cache 20 mnt) → normalisasi (ko→kr, zh→cn, ja→jp) →
respons. Cover lewat `/api/cover/{id}` (proxy stream-through, 256px di
grid, bukan gambar penuh).

### 3.2 Chapter — ChapterResolver (inti produk)
Per nomor chapter, resolver memilih **varian hosted dulu**
(`externalUrl == null && pages > 0`), bahasa pilihan diutamakan; bila
nomor itu hanya ada sebagai `externalUrl`, ambil feed semua bahasa dan
pilih hosted terdekat (skor: hosted +100, bahasa pilihan +10, id +8,
ms +7, en +6, pt-br +5, lain +1, tie-break `publishAt` terbaru).
Bila tidak ada hosted sama sekali → `externalOnly: true, pages: 0` +
banner penjelasan; reader tetap di dalam situs, Prev/Next jalan, keluar
ke situs resmi hanya bila pengguna sengaja menekan tombolnya.
Detail + skor: `src/services/chapter_resolver.rs`,
kontrak: `docs/API_CONTRACT.md`.

### 3.3 Halaman baca — progresif, bukan bulk
`GET /api/page/{chapter}/{i}` me-stream **satu halaman per request**
(default varian saver/Hemat Data). Server **tidak** mengunduh semua
halaman full + saver di awal — itu penyebab "berat" di v4 (chapter
51 halaman = 102 file sebelum respons kembali). At-home di-cache
maks 10 menit karena `baseUrl`-nya sementara.

### 3.4 Data pengguna — hanya ID, bukan konten
DB menyimpan: `user_id`, `manga_id`/`chapter_id` (UUID MangaDex),
nomor chapter (TEXT + kolom generated NUMERIC untuk sorting),
`page_index`, `language_requested` vs `language_served` (untuk banner
fallback), dan metadata cache (JSONB). **Tidak pernah disimpan:**
byte gambar, nama file halaman, `baseUrl`/token at-home, URL halaman
lengkap, kredensial. Alasannya: Acceptable Use MangaDex + non-komersial
— lihat `database/README.md` §3 dan `docs/SECURITY.md`.

## 4. Keputusan arsitektur dan alasannya (ADR ringkas)

| # | Keputusan | Alasan | Risiko / alternatif |
|---|---|---|---|
| A1 | Laravel Rust beta, **Axum-first** (Laravel opsional) | Laravel Rust 0.x bisa breaking change sebelum 1.0; Axum/Tokio stabil, dan logika terisolasi di `services/` | Pin exact `laravel-rust =0.1.0`; fallback plain Axum/Loco; tinjau ulang awal 2027 |
| A2 | Single binary | Deploy sederhana (satu artefak), cocok untuk hosting kecil–menengah | Skala horizontal butuh Redis + shared cache dulu |
| A3 | PostgreSQL prod, SQLite dev | Postgres: constraint, JSONB, retensi; SQLite: nol setup untuk dev | Jangan jalankan prod di SQLite |
| A4 | Server-side proxy gambar | CDN MangaDex lambat/tidak terjangkau dari sebagian ISP Indonesia; browser tidak bisa fetch langsung (tanpa CORS) | Egress server naik — pantau biaya bulan pertama |
| A5 | Cache TTL bertingkat (katalog 20 mnt, detail 3 jam, at-home 10 mnt maks) | At-home `baseUrl` sementara; katalog berubah cepat, detail jarang | Stale data singkat — dapat diterima untuk katalog |
| A6 | Rate limit 4/dtk + 35/mnt (di bawah batas MangaDex ~5/dtk, 40/mnt) | Hindari 429 massal / 403 ban IP | Circuit breaker 60 dtk setelah 3× 429 |
| A7 | Migrasi berversi, forward-only | Rollback tercatat, deploy berulang dapat diprediksi | Jangan edit migrasi yang sudah ter-deploy; buat migrasi baru |
| A8 | Frontend satu `CoverCard` + token visual tunggal (`theme.css`) | Mencegah bug "3 varian kartu" penyebab tumpang tindih v5; kontras terukur (putih di `#cf2a18` = 5,25:1) | Perubahan visual harus lewat token, bukan inline acak |
| A9 | Non-komersial, atribusi di setiap halaman baca, takedown 24–48 jam | Syarat legal MangaDex; tanpa ini proyek tidak bisa tayang | Bila ada permintaan hapus: hapus + purge cache ≤48 jam |

## 5. Struktur repo

```
.
├── Cargo.toml / Cargo.lock*     # pin exact; laravel-rust opsional
├── rust-toolchain.toml          # Rust 1.99
├── Dockerfile / docker-compose.yml
├── .env.example                 # placeholder saja — TIDAK ADA secret
├── .gitignore
├── README.md / CONTRIBUTING.md
├── .github/workflows/ci.yml
├── src/                         # backend (Aldi)
│   ├── main.rs  config.rs  state.rs  errors.rs
│   ├── rate_limiter.rs  cache/
│   ├── routes/  controllers/  models/
│   ├── services/                # mangadex.rs, chapter_resolver.rs, catalog.rs
│   └── jobs/
├── database/                    # (Dona)
│   ├── migrations/              # Rust 000001–000008 + 0001 cache_entries
│   ├── seeds/dev_seed.rs
│   └── maintenance/cleanup.sql  # riwayat >90 hari, cache kedaluwarsa
├── frontend/                    # (Itam) Vite + React
│   └── src/{components,pages,hooks,lib,styles,types}
└── docs/
    ├── ARCHITECTURE.md          # dokumen ini
    ├── API_CONTRACT.md          # kontrak endpoint (Aldi)
    ├── SECURITY.md              # baseline keamanan (Awi)
    ├── PRODUCTION_GAPS.md       # kekurangan backend (Aldi)
    ├── PRODUCTION_READINESS.md  # checklist jujur siap vs belum (koordinator)
    └── DEPLOY.md                # cara deploy + runbook insiden
```

`*` `Cargo.lock` belum ada — harus dibuat di mesin dev/CI pertama
(`cargo generate-lockfile`) lalu di-commit. Jangan deploy tanpa itu.

## 6. Cara kerja tim (supaya arsitektur tidak rusak lagi)

- **Satu pemilik per lapisan:** Backend Aldi, Database Dona, Security
  Awi, Frontend Itam, QA Nasa, Research Putri. Perubahan lintas lapisan
  (misalnya kontrak API) wajib disinkronkan di `docs/API_CONTRACT.md`
  **sebelum** kode ditulis — konflik §9 di sana adalah contoh nyata
  yang harus dikunci QA.
- **Satu gaya kartu, satu sumber token visual, satu pemanggil MangaDex.**
  Tiga aturan "satu" ini adalah pelajaran dari bug v4/v5; melanggarnya
  berarti mengulang bug yang sama.
- **Tidak ada commit tanpa QA PASS** (Nasa, HP nyata 4G). "Build lulus"
  dari builder bukan PASS. Lihat `CONTRIBUTING.md`.
- **Tidak ada secret di repo, chat, atau screenshot.** Semua lewat env /
  Secure Vault. Bila bocor: revoke → rotasi → cabut sesi → bersihkan
  histori git (`filter-repo`/BFG) — `git rm` saja tidak cukup.

## 7. Yang masih harus diputuskan (TODO arsitektur)

1. Hosting + reverse proxy + domain (TLS wajib) — belum dipilih.
2. Redis vs cache in-memory untuk multi-instance — putuskan sebelum
   menjalankan 2 instance.
3. Auth sesi Laravel Rust (bookmarks/history saat ini 501) — port dari
   desain Awi/Dona.
4. Kunci konflik kontrak API §9 (alias vs kanonik, proxy vs CDN langsung,
   field `banner`).
5. Monitoring/logging/alerting + runbook insiden (lihat
   `docs/PRODUCTION_READINESS.md`).
6. Tinjau ulang Laravel Rust awal 2027 saat stabil (atau fallback Axum).
