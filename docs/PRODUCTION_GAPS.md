# Yang Masih Kurang untuk Production — Baca Manhua Backend

> Ditulis Aldi (Backend), 2026-12-05. Daftar ini jujur dan belum lengkap
> bila ada temuan QA nanti — tambahkan di sini, jangan hapus tanpa alasan.

## 1. Verifikasi build (paling mendesak)

- [ ] **`cargo build` pertama belum pernah jalan** — cargo tidak tersedia
      di VM ini. Jalankan di mesin dev/CI dengan **Rust 1.99+**,
      lalu commit `Cargo.lock` (pin exact semua dependensi).
- [ ] Bandingkan struktur `src/` skeleton ini dengan scaffold resmi
      `laravel new baca-manhua --rust` (route `src/routes/web.rs` /
      `api.rs`, model `#[model]`, config). Bila scaffold berbeda,
      scaffold yang menang — sesuaikan skeleton, jangan sebaliknya.
- [ ] Aktifkan feature `laravel` (`laravel-rust =0.1.0`) hanya setelah
      API-nya dikonfirmasi; sampai saat itu build default Axum-first.
- [ ] Uji live terhadap MangaDex API dengan 3 judul acuan: Solo Leveling,
      Tensei Shitara Slime, dan satu judul yang semua chapternya hosted.
      Hitung panggilan upstream per alur katalog → detail → 1 chapter;
      pastikan di bawah bucket (4/dtk, 35/mnt at-home).

## 2. Auth & data lokal (bookmarks/history 501)

- [ ] Port auth/session Laravel Rust (cookie HttpOnly, Secure,
      SameSite=Lax; password di-hash di blocking thread pool).
- [ ] Port model ke `#[model]` / ORM Laravel Rust: User, Bookmark,
      ReadingHistory, CacheEntry — skema SQL kanonik SUDAH ada sebagai
      migrasi Rust (Dona, `database/migrations/` 000001–000008); backend
      tinggal memakai tabel itu, jangan membuat migrasi tandingan.
      File `0001_create_core_tables.sql` hanya berisi tabel tambahan
      `cache_entries` + penjelasan ini.
- [ ] Jalankan migrasi di deploy (`laravel migrate`); migrasi forward-only.
- [ ] Aktifkan endpoint `/api/bookmarks` + `/api/history/*` setelah auth
      selesai — jangan aktifkan dengan `user_id` dari klien.
- [ ] Wire rating (`GET /statistics/manga`) dan `latestChapter` — saat ini
      `null` di respons katalog/detail.

## 3. Cache / queue / scheduler

- [ ] Redis sebagai cache utama (multi-instance) + trait `Cache` bersama;
      saat ini hanya in-memory per proses. Jangan jalankan multi-instance
      sebelum ini selesai (atau terima hit-rate rendah).
- [ ] Daftarkan job `RefreshCatalog` (per jam) + `CleanupCache`
      (tiap 10 menit) ke scheduler Laravel Rust.
- [ ] Single-flight lintas instance (Redis `SET NX`) — saat ini hanya
      per proses (`KeyedMutex`).
- [ ] Middleware rate limit API internal per IP (`RATE_LIMIT_API_PER_MINUTE`)
      + header `X-RateLimit-Remaining` — keduanya TODO di kode.

## 4. Frontend / kontrak

- [ ] Kunci keputusan kontrak §9 di `docs/API_CONTRACT.md` (alias vs
      kanonik, proxy gambar vs CDN langsung, field banner di tipe `Chapter`).
- [ ] Port halaman Inertia: `/`, `/manga/{id}`, reader
      (`src/routes/web.rs` masih placeholder).
- [ ] Kredit MangaDex + scanlation group di halaman detail/reader;
      panel external-only + banner fallback bahasa di reader (QA-06).
- [ ] `genre` saat ini hanya menerima UUID tag — putuskan apakah frontend
      mengirim nama (perlu resolve nama→UUID via cache tag).

## 5. Deployment & operasi (belum ada sama sekali)

- [ ] Pilih hosting + reverse proxy (TLS wajib di production, terminasi
      di proxy), `APP_URL` asli, `APP_USER_AGENT` dengan kontak maintainer
      asli, `APP_KEY` / `SESSION_SECRET` dari Vault (bukan `.env.example`).
- [ ] CI: `cargo build` + `cargo test` + `cargo clippy`; cache build
      (cold build Rust ~3 menit menurut klaim vendor — ukur sendiri);
      deploy blue/green; binary tunggal.
- [ ] Database PostgreSQL production (backup + restore teruji); SQLite
      hanya dev.
- [ ] Monitoring & alerting: log terstruktur, metrik `% hosted` per
      katalog, hit-rate cache, jumlah 429 / circuit breaker terbuka,
      latensi at-home, egress proxy gambar (`/api/page`, `/api/cover`).
      Saat ini hanya log `tracing` ke stderr — belum ada dashboard,
      belum ada alert.
- [ ] Runbook insiden: MangaDex 429 massal / 403 (IP diblokir), node
      at-home mati (gambar 404), konten dihapus / takedown (hapus cache,
      tampilkan status, jangan simpan salinan).
- [ ] Proses takedown + penghapusan konten yang diminta MangaDex / grup
      scanlation (Acceptable Use: non-komersial, tanpa iklan/berbayar).

## 6. Risiko yang diterima sementara

- **Laravel Rust beta** — breaking change sebelum 1.0 bisa memaksa
  perubahan kode; jadwalkan peninjauan ulang awal 2027.
- **Proxy gambar** menaikkan egress server (keputusan frontend QA-04);
  pantau biaya/bandwidth bulan pertama.
- **Klaim 18x vendor** bukan SLA — load test sendiri sebelum janji
  kapasitas apa pun.
- **Tidak ada test otomatis** di skeleton ini (unit test resolver,
  token bucket, dan integration test terhadap MangaDex mock/live
  belum ditulis — TODO sebelum QA gate).
