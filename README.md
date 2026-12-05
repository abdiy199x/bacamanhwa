# Baca Manhua

Website baca **manhwa · manhua · manga** — semua genre, asal Korea /
China / Jepang — dengan sumber data legal **MangaDex API v5**.
Reader tetap di dalam situs; tidak ada lompatan otomatis ke situs luar.

> **Status: skeleton production, BELUM launch dan BELUM di-push ke
> GitHub.** Repo ini disusun 2026-12-05 oleh tim: Putri (Research),
> Aldi (Backend), Itam (Frontend), Dona (Database), Awi (Security),
> Nasa (QA Engineer).
>
> **Gate yang mengikat: tidak ada commit ke
> https://github.com/abdiy199x/bacamanhwa sebelum Nasa PASS QA di HP
> nyata (4G).** "Build lulus" bukan PASS. Lihat
> `docs/PRODUCTION_READINESS.md` — proyek ini belum production-ready,
> dan dokumen itu yang menentukan boleh tidaknya launch.

## Stack

- **Backend:** Laravel Rust beta 1 Des 2026 (`laravel-rust =0.1.0`, pin
  exact, opsional) di atas **Axum + Tokio**, single binary, Rust 1.99+.
  Skeleton ini **Axum-first** karena Laravel Rust 0.x masih bisa
  breaking change sebelum 1.0 (stabil diharapkan awal 2027). Fallback:
  plain Rust Axum/Loco — logika terisolasi di `src/services/`.
- **Database:** PostgreSQL production, SQLite dev. Migrasi Rust
  berversi (`database/migrations/`, `laravel migrate`).
- **Frontend:** Vite + React (`frontend/`), satu `CoverCard`, token
  visual tunggal, ISO 9241 / WCAG 2.2 AA.
- **Sumber data:** hanya MangaDex API v5, dipanggil **dari server
  saja** (browser tidak pernah fetch ke MangaDex — tanpa CORS).
  Tanpa API key. Non-komersial, tanpa iklan/berbayar.

## Menjalankan (dev)

```sh
# Syarat: Rust 1.99+ (rust-toolchain.toml), Node.js 22, Git, PostgreSQL 16 (atau SQLite untuk dev).
cp .env.example .env   # isi APP_USER_AGENT (kontak maintainer asli) + DATABASE_URL
cargo generate-lockfile   # TODO: belum pernah dijalankan — commit Cargo.lock
cargo run                 # -> http://127.0.0.1:8000, GET /api/health
cd frontend && npm ci && npm run dev   # dev frontend (proxy /api -> localhost:8080)

# Atau dengan Docker (belum pernah di-build di VM ini — uji dulu):
docker compose up --build
```

## Struktur

```
Cargo.toml / rust-toolchain.toml   # pin versi; laravel-rust opsional
Dockerfile / docker-compose.yml
.env.example / .gitignore
README.md / CONTRIBUTING.md
.github/workflows/ci.yml          # fmt, clippy, build, test, gitleaks
src/                              # backend (Aldi)
  main.rs  config.rs  state.rs  errors.rs
  rate_limiter.rs                 # token bucket 4/dtk + 35/mnt at-home
  cache/                          # TTL + single-flight
  routes/  controllers/  models/
  services/                       # mangadex.rs (SATU-SATUNYA pemanggil MangaDex)
                                  # chapter_resolver.rs (hosted-first + fallback)
                                  # catalog.rs
  jobs/                           # refresh katalog, cleanup cache
database/                         # (Dona)
  migrations/                     # Rust 000001–000008 + 0001 cache_entries
  seeds/dev_seed.rs
  maintenance/cleanup.sql         # riwayat >90 hari, cache kedaluwarsa
frontend/                         # (Itam) Vite + React
  src/{components,pages,hooks,lib,styles,types}
docs/
  ARCHITECTURE.md                 # lapisan, aliran data, ADR
  API_CONTRACT.md                 # kontrak endpoint (Aldi)
  SECURITY.md                     # baseline keamanan (Awi)
  PRODUCTION_GAPS.md              # kekurangan backend (Aldi)
  PRODUCTION_READINESS.md         # checklist jujur siap vs belum
  DEPLOY.md                       # cara deploy + runbook insiden
```

## Aturan MangaDex yang dipegang kode ini

| Aturan | Implementasi |
|---|---|
| Global ~5 req/detik | Token bucket **4 req/detik** |
| At-home 40/menit | Token bucket **35/menit** |
| `baseUrl` at-home sementara (~15 mnt) | Cache at-home **maks 10 menit** |
| User-Agent deskriptif wajib (kosong → 400) | `APP_USER_AGENT` dari env; startup gagal bila placeholder di production |
| 429 → backoff, persisten → 403 ban | Retry maks 3x + `Retry-After`, backoff + jitter, circuit breaker 60 dtk |
| Non-komersial, kredit wajib | Tanpa iklan/berbayar; kredit MangaDex + scanlation group di setiap halaman baca; takedown 24–48 jam |
| Jangan re-host gambar | Gambar **tidak disimpan**; `/api/page` & `/api/cover` hanya stream-through progresif, satu halaman per request |

## ChapterResolver — ringkas

Per nomor chapter: pilih varian **hosted** dulu
(`externalUrl == null && pages > 0`), bahasa pilihan diutamakan; bila
hanya ada `externalUrl`, ambil feed semua bahasa dan pilih hosted
terdekat. Bila tidak ada hosted sama sekali → panel penjelasan di dalam
situs, Prev/Next tetap jalan, keluar ke situs resmi hanya bila pengguna
sengaja menekan tombolnya. Detail: `src/services/chapter_resolver.rs`,
kontrak: `docs/API_CONTRACT.md`.

## Kontribusi

Baca `CONTRIBUTING.md` dulu — satu PR satu perubahan, CI harus hijau,
perubahan kontrak API wajib memperbarui `docs/API_CONTRACT.md` di PR
yang sama, dan merge ke `main` hanya setelah Nasa PASS QA.
