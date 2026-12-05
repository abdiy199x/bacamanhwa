# Production Readiness — Baca Manhua (jujur)

> Ditulis koordinator restrukturisasi, 2026-12-05, dari laporan Aldi
> (Backend), Dona (Database), Awi (Security), Itam (Frontend), dan
> temuan QA Nasa. **Proyek ini BELUM production-ready.** Dokumen ini
> yang menentukan boleh tidaknya launch — bukan rasa optimis.

Repo: https://github.com/abdiy199x/bacamanhwa — **belum ada push.**
Gate: Nasa harus PASS QA di HP nyata (4G) sebelum commit pertama.

## ✅ Siap (desain + skeleton tertulis)

| Area | Bukti |
|---|---|
| Arsitektur berlapis | `docs/ARCHITECTURE.md` — routes/controllers/services/models/cache/jobs terpisah; satu pemanggil MangaDex; satu `CoverCard` |
| Backend skeleton | `src/` lengkap (Aldi): ChapterResolver hosted-first, token bucket 4/dtk + 35/mnt, circuit breaker, cache TTL, API contract |
| Skema DB berversi | 8 migrasi Rust Dona (users, sessions, bookmarks, collections, reading_progress/history, metadata cache) + seed + cleanup; validasi sintaks lulus |
| Security baseline | `docs/SECURITY.md` (Awi): secret via env, cookie HttpOnly/Secure/SameSite + CSRF + ownership, CSP ketat, takedown 24–48 jam, pin dependensi |
| Frontend v6 | Struktur bersih (Itam): satu `CoverCard`, grid responsif 2 kolom <420px, kontras putih-di-aksen 5,25:1, target ≥44px, typecheck + build Vite lolos |
| CI | `.github/workflows/ci.yml`: fmt, clippy, build, test, typecheck, gitleaks, migrations check |
| Legal dasar | MangaDex API legal, atribusi + kredit grup, non-komersial, tanpa iklan/berbayar |

## ⚠️ Sebagian (ada desain, belum terbukti jalan)

| Area | Keadaan |
|---|---|
| `cargo build` pertama | **Belum pernah jalan** — cargo tidak tersedia di VM ini. Wajib di mesin dev/CI, lalu commit `Cargo.lock` |
| Migrasi di Postgres asli | Validasi hanya transpile ke SQLite; `laravel migrate` + rollback di Postgres 13+ belum dijalankan |
| Laravel Rust | Beta 0.x (1 Des 2026), pin exact `=0.1.0` tapi patch exact belum dicatat; build default Axum-first sebagai pengaman |
| Auth sesi | Desain ada (Awi/Dona); bookmarks/history masih 501 sampai auth selesai |
| Kontrak API §9 | Konflik alias vs kanonik, proxy vs CDN langsung, field `banner` — belum dikunci QA |
| Dockerfile / compose | Ditulis, **belum pernah di-build** |
| Test otomatis | `cargo test` 0 test; unit resolver/token bucket + integration test belum ditulis |

## ❌ Belum ada sama sekali (blocker launch)

| Area | Dampak bila launch tanpa ini |
|---|---|
| **Nasa PASS QA (HP nyata, 4G)** | **Gate utama.** v6 belum diverifikasi visual di HP nyata; audit sandbox sebelumnya lolos palsu (56 fetch gagal) |
| Hosting + domain + TLS | Tidak ada tempat tayang |
| PostgreSQL production + backup teruji | Data pengguna bisa hilang; backup yang belum di-restore = tidak ada backup |
| Monitoring/logging/alerting | Buta saat insiden (429 massal, at-home mati, egress membengkak) |
| Redis / cache multi-instance | Tidak bisa skala ke 2 instance dengan hit-rate wajar |
| Scheduler/queue terdaftar | Job refresh katalog + cleanup belum berjalan otomatis |
| Load test | Kapasitas tidak diketahui; klaim vendor (18x) bukan SLA |
| Secret-scan di CI | Ada di `ci.yml` (gitleaks) tapi belum pernah jalan di repo GitHub |
| Runbook + kontak takedown asli | Masih placeholder; insiden akan ditangani sambil menebak |
| Rate-limit API internal + header `X-RateLimit-Remaining` | TODO di kode |

## Urutan yang disarankan sebelum launch

1. `cargo build` + `Cargo.lock` + bandingkan dengan scaffold resmi
   `laravel new --rust`.
2. Migrasi + rollback di Postgres 13+ (staging).
3. Auth sesi → aktifkan bookmarks/history (hapus 501).
4. Kunci kontrak API §9 + wire tombol situs resmi `externalUrl`.
5. Tulis test otomatis (resolver, token bucket, integration).
6. **Nasa PASS QA di HP nyata (4G)** → commit pertama ke GitHub.
7. Pilih hosting → deploy staging → smoke test 3 judul acuan →
   monitoring + backup → baru production.
