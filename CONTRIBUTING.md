# Contributing — Baca Manhua

> Repo: https://github.com/abdiy199x/bacamanhwa (public, branch `main`).
> **Aturan pertama: tidak ada commit/merge ke `main` sebelum Nasa PASS
> QA di HP nyata (4G).** "Build lulus" bukan PASS. Pelanggaran aturan
> ini adalah alasan yang sah untuk revert.

## 1. Alur kerja

1. Buat branch dari `main`: `feat/<nama-singkat>`, `fix/<nama-singkat>`,
   atau `docs/<nama-singkat>`. Jangan commit langsung ke `main`.
2. Satu PR = satu perubahan. Jelaskan **apa** yang berubah dan
   **mengapa** (tautkan ke dokumen/issue bila ada).
3. PR wajib lolos CI (`.github/workflows/ci.yml`): `cargo fmt --check`,
   `cargo clippy`, `cargo build`, `cargo test`, typecheck + build
   frontend, dan secret-scan (gitleaks). PR yang gagal CI tidak
   di-review.
4. Review: minimal 1 pemilik lapisan terkait (Backend Aldi, Database
   Dona, Security Awi, Frontend Itam). Perubahan kontrak API wajib
   memperbarui `docs/API_CONTRACT.md` di PR yang sama.
5. QA: Nasa menguji di HP nyata (4G) sesuai rencana §6 di
   `qa-gate-github-commit-v6.md`. Satu P0 FAIL = PR ditolak, kembali
   ke penulis. Baru setelah PASS, merge (squash) ke `main`.

## 2. Aturan kode

- **Rust:** `cargo fmt` + `cargo clippy -D warnings`. Jangan mengarang
  macro/ORM Laravel Rust — bandingkan dengan scaffold resmi
  `laravel new --rust` bila ragu.
- **Frontend:** satu `CoverCard` untuk semua kartu, token visual hanya
  dari `frontend/src/styles/theme.css`, target sentuh ≥44px, kontras
  teks ≥4,5:1. Verifikasi visual di 360/390/430px sebelum PR.
- **Database:** migrasi baru, forward-only, dengan `up` + `down`.
  Jangan edit migrasi yang sudah ter-deploy. Jangan simpan gambar,
  `baseUrl`/token at-home, atau URL halaman lengkap.
- **MangaDex:** hanya lewat `src/services/mangadex.rs`, dari server
  saja. Hormati rate limit (4/dtk, 35/mnt at-home) dan TTL cache.
  Jangan scraping, jangan re-host gambar, jangan iframe situs penerbit.
- **Secret:** tidak ada secret di kode, `.env`, chat, atau screenshot.
  Gunakan `.env.example` (placeholder `CHANGE_ME_…`) sebagai contoh.
  Bila secret bocor: revoke → rotasi → cabut sesi → bersihkan histori
  git (`filter-repo`/BFG).

## 3. Aturan konten & legal

- Non-komersial: tanpa iklan, tanpa akses berbayar/paywall.
- Atribusi MangaDex + kredit scanlation group di **setiap halaman baca**,
  plus bahasa yang benar-benar ditampilkan bila berbeda dari yang diminta.
- Takedown: verifikasi ≤24 jam, hapus + purge cache ≤48 jam, tampilkan
  status penghapusan, jangan pulihkan tanpa izin tertulis.

## 4. Menulis dokumentasi

- Keputusan arsitektur baru → catat di `docs/ARCHITECTURE.md` §4 (tabel
  ADR) dengan alasan dan risikonya.
- Kekurangan yang ditemukan → tambahkan ke
  `docs/PRODUCTION_READINESS.md` / `docs/PRODUCTION_GAPS.md`, jangan
  hapus tanpa alasan.
- Bila ada konflik kontrak antar lapisan, catat di
  `docs/API_CONTRACT.md` §9 sampai dikunci QA.

## 5. Rilis

- Rilis ditandai tag `vX.Y.Z` di `main` setelah QA PASS.
- Sebelum rilis: `cargo build --release` + migrasi (`laravel migrate`)
  di staging, lalu smoke test 3 judul acuan (Solo Leveling, Tensei
  Shitara Slime, satu judul full-hosted).
- Bila rilis bermasalah: rollback binary ke tag sebelumnya, lalu
  rollback migrasi (`migrate:rollback`) — jangan edit data manual di
  production tanpa dicatat.
