# Deploy — Baca Manhua

> Status: **rencana, belum pernah di-deploy.** Hosting belum dipilih,
> Dockerfile belum pernah di-build di VM ini. Dokumen ini adalah
> checklist deploy, bukan bukti deploy.

## 1. Yang harus diputuskan dulu

| Keputusan | Status | Catatan |
|---|---|---|
| Hosting + reverse proxy | ❌ Belum | TLS wajib di production, terminasi di proxy |
| Domain + `APP_URL` | ❌ Belum | Harus URL asli, bukan `localhost` |
| PostgreSQL production | ❌ Belum | Backup + restore teruji, bukan SQLite |
| Secret (`APP_KEY`, `SESSION_SECRET`, `CSRF_SECRET`, `DATABASE_URL`) | ❌ Belum | Dari Vault/env, acak ≥32 karakter, beda per environment |
| `APP_USER_AGENT` | ❌ Belum | Kontak maintainer asli — MangaDex menolak UA kosong (400) |
| Redis (cache multi-instance) | ❌ Belum | Putuskan sebelum 2 instance; sementara in-memory |

## 2. Urutan deploy (staging dulu, production kemudian)

```sh
# 1. Siapkan secret di Vault / environment host (jangan di .env repo)
# 2. Build + test di CI (lihat .github/workflows/ci.yml)
docker compose build
docker compose up -d db
# 3. Migrasi (forward-only; JANGAN edit migrasi yang sudah ter-deploy)
docker compose run --rm app ./baca-manhua migrate
# atau: laravel migrate
# 4. Smoke test staging — 3 judul acuan:
#    Solo Leveling, Tensei Shitara Slime, satu judul full-hosted.
#    Katalog → detail → 1 chapter, hitung panggilan upstream
#    (harus di bawah 4/dtk global, 35/mnt at-home).
# 5. Bila staging lolos + Nasa PASS QA (HP nyata, 4G):
docker compose up -d app
```

Rollback: kembalikan binary ke tag sebelumnya, lalu
`migrate:rollback`. Jangan edit data production manual tanpa dicatat.

## 3. Operasi harian

- **Backup Postgres:** terjadwal harian, restore diuji berkala
  (backup yang belum pernah di-restore = tidak ada backup).
- **Cleanup:** `database/maintenance/cleanup.sql` tiap hari 03:00 WIB
  (riwayat >90 hari, cache kedaluwarsa, sesi mati >30 hari).
- **Warm katalog:** job `RefreshCatalog` per jam (judul populer).
- **Yang dipantau:** `% hosted` per katalog, hit-rate cache, jumlah
  429 / circuit breaker terbuka, latensi at-home, egress proxy gambar
  (`/api/page`, `/api/cover`), error 5xx. Saat ini hanya log `tracing`
  ke stderr — dashboard + alert **belum ada** (TODO).

## 4. Runbook insiden

| Insiden | Tanda | Tindakan |
|---|---|---|
| MangaDex 429 massal | Lonjakan 429, circuit breaker terbuka | Jangan naikkan rate — tunggu `Retry-After`, cek apakah ada loop; bila persisten, turunkan `MANGADEX_GLOBAL_RPS` sementara |
| 403 / IP diblokir | Semua panggilan MangaDex 403 | Hentikan panggilan upstream, ganti IP/egress bila memungkinkan, hubungi MangaDex; JANGAN coba bypass dengan scraping |
| Node at-home mati (gambar 404) | Halaman reader 404 | Tampilkan state error + tombol "Muat ulang" (sudah ada di frontend); at-home di-cache maks 10 mnt, jangan hardcode `baseUrl` |
| Konten dihapus / takedown | Permintaan dari MangaDex / grup scanlation | Verifikasi ≤24 jam → hapus + purge cache ≤48 jam → tampilkan status penghapusan → balas pengirim; jangan pulihkan tanpa izin tertulis |
| Secret bocor | Secret terlihat di log/repo | Revoke di sumbernya → rotasi → cabut sesi bila kunci sesi bocor → bersihkan histori git (`filter-repo`/BFG) |

## 5. Batasan yang harus dihormati selamanya

- Non-komersial: tanpa iklan, tanpa akses berbayar/paywall.
- Atribusi MangaDex + kredit scanlation group di setiap halaman baca.
- Jangan scraping, jangan re-host gambar, jangan iframe situs penerbit,
  jangan simpan konten yang sudah dihapus.
- Rate limit MangaDex: global ~5/dtk, at-home 40/mnt — kode memakai
  4/dtk + 35/mnt agar ada margin.
