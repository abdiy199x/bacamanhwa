# Skema Database — Baca Manhua

> **Dona (Database) — 5 Desember 2026**
> PostgreSQL 13+ untuk production. SQLite hanya untuk dev.
> Migrasi: file Rust di `database/migrations/`, dijalankan dengan
> `laravel migrate` saat deploy (konvensi Laravel Rust — migrasi ikut
> terkompilasi ke binary). Seed dev: `database/seeds/dev_seed.rs`.
> Rancangan backend yang dirujuk: `backend-design-laravel-rust.md` §5–§7.

---

## 1. Gambaran

```
users  ──< sessions
  │  ──< bookmarks            (user_id, manga_id) UNIQUE
  │  ──< collections ──< collection_items
  │  ──< reading_progress     (user_id, manga_id, chapter_id) UNIQUE
  │  ──< reading_history      (user_id, manga_id) UNIQUE — retensi 90 hari
  │
  └── (cache, tanpa FK ke users)
       manga_metadata_cache    PK manga_id (UUID MangaDex)
       chapter_metadata_cache  PK chapter_id (UUID MangaDex)
```

**Prinsip yang tidak boleh dilanggar:**

1. **Di database hanya ada ID, angka, dan teks metadata.** Yang disimpan:
   ID MangaDex (`manga_id`, `chapter_id`), nomor chapter, posisi halaman,
   bahasa, dan status. TIDAK PERNAH: byte gambar, daftar nama file halaman,
   `baseUrl`/token at-home, atau salinan konten chapter.
2. **Satu-satunya sumber konten adalah MangaDex API** (`api.mangadex.org`).
   Database kita hanya penunjuk + progres baca pengguna.
3. **Hapus itu fitur, bukan bug.** Cache boleh hilang kapan saja; riwayat
   dibatasi 90 hari; sesi mati dibersihkan. Yang dipertahankan selama akun
   ada: `users`, `bookmarks`, `collections`, `reading_progress`.

---

## 2. Tabel

### 2.1 `users` — akun lokal aplikasi

| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | UUID PK, `gen_random_uuid()` | ID internal |
| `name` | VARCHAR(255) | Nama tampil |
| `email` | VARCHAR(255) UNIQUE | Login |
| `password_hash` | TEXT | Hash bcrypt (hashing di blocking thread pool Tokio) |
| `email_verified_at` | TIMESTAMPTZ NULL | Verifikasi email |
| `remember_token` | VARCHAR(100) NULL | "Ingat saya" |
| `preferred_language` | VARCHAR(10), default `'id'` | Bahasa baca default → jadi `language_requested` awal untuk ChapterResolver |
| `created_at` / `updated_at` | TIMESTAMPTZ | Dikelola aplikasi (konvensi Laravel) |

Tidak ada kredensial MangaDex di sini: pembaca memakai API publik MangaDex
tanpa login. OAuth MangaDex hanya bila suatu hari butuh fitur follow —
bukan kebutuhan reader saat ini.

### 2.2 `sessions` — sesi login (konvensi Laravel)

| Kolom | Tipe | Keterangan |
|---|---|---|
| `id` | VARCHAR(255) PK | ID sesi (string) |
| `user_id` | UUID NULL → `users(id)` ON DELETE CASCADE | NULL untuk sesi tamu |
| `ip_address` | VARCHAR(45) NULL | IPv4/IPv6 |
| `user_agent` | TEXT NULL | |
| `payload` | TEXT | Data sesi terenkripsi aplikasi |
| `last_activity` | INTEGER | Unix timestamp (detik) |
| `created_at` | TIMESTAMPTZ | |

Cookie: `HttpOnly, Secure, SameSite=Lax`. Sesi yang `last_activity`-nya
> 30 hari dihapus job cleanup. `payload` BUKAN token MangaDex.

### 2.3 `bookmarks` — "ikuti judul ini"

Satu baris per (pengguna, manga): `UNIQUE (user_id, manga_id)`.
Hanya `manga_id` (UUID MangaDex, 36 karakter, dicek `CHECK`) yang disimpan;
judul/cover dibaca dari `manga_metadata_cache` atau MangaDex langsung.

Indeks: `(user_id, created_at DESC)` — daftar bookmark terbaru dulu;
`(manga_id)` — "berapa pengguna mem-bookmark judul ini".

### 2.4 `collections` + `collection_items` — koleksi buatan pengguna

`collections`: `UNIQUE (user_id, name)` — nama koleksi unik per pengguna
(mis. "Favorit", "Mau Dibaca"). `is_public` default `FALSE`.

`collection_items`: `UNIQUE (collection_id, manga_id)` — satu manga muncul
sekali per koleksi. `position` (≥ 0) mengatur urutan manual; `note` adalah
catatan bebas pengguna. Hapus koleksi → item ikut terhapus
(`ON DELETE CASCADE`). Seperti bookmark: hanya `manga_id`, tanpa metadata.

### 2.5 `reading_progress` — posisi baca per chapter ★

Satu baris per (pengguna, manga, chapter): `UNIQUE (user_id, manga_id, chapter_id)`.
Dipakai endpoint `POST /api/history/progress`.

| Kolom | Tipe | Keterangan |
|---|---|---|
| `manga_id` / `chapter_id` | TEXT | UUID MangaDex (36 karakter) |
| `chapter_number` | TEXT NULL | Nomor chapter string MangaDex: `"12"`, `"12.5"`, atau `NULL` (oneshot) |
| `chapter_number_num` | NUMERIC GENERATED | Versi numerik untuk sorting; `NULL` bila nomor bukan desimal |
| `page_index` | INTEGER ≥ 0, default 0 | Halaman saat ini, **0-based** (halaman pertama = 0, terakhir = `page_count - 1`) |
| `page_count` | INTEGER NULL | Jumlah halaman; `NULL` bila belum diketahui (chapter eksternal) |
| `language_requested` | VARCHAR(10) | Bahasa yang diminta pengguna |
| `language_served` | VARCHAR(10) | Bahasa chapter yang akhirnya ditampilkan |
| `is_external` | BOOLEAN | `TRUE` bila chapter hanya tautan resmi penerbit |
| `external_url` | TEXT NULL | URL resmi penerbit (hanya bila `is_external`) |

**Kontrak dengan ChapterResolver** (`services/chapter_resolver.rs`): resolver
mengembalikan `Chapter { id, number, title, language_requested,
language_served, is_external, external_url, pages }`. Tabel ini menyimpan
hasil itu apa adanya. **Banner fallback di reader muncul bila dan hanya bila
`language_served <> language_requested`** — contoh: diminta `id`, dilayani
`en` karena versi `id` hanya `externalUrl`.

**Semantik UPSERT** — tulis progres dengan:

```sql
INSERT INTO reading_progress
    (user_id, manga_id, chapter_id, chapter_number, page_index, page_count,
     language_requested, language_served, is_external, external_url)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
ON CONFLICT (user_id, manga_id, chapter_id)
DO UPDATE SET
    page_index         = EXCLUDED.page_index,
    page_count         = EXCLUDED.page_count,
    language_requested = EXCLUDED.language_requested,
    language_served    = EXCLUDED.language_served,
    is_external        = EXCLUDED.is_external,
    external_url       = EXCLUDED.external_url,
    updated_at         = now()
WHERE EXCLUDED.page_index >= reading_progress.page_index;
```

Klausa `WHERE` mencegah regresi: laporan halaman yang lebih awal tidak
menimpa posisi yang sudah lebih jauh. "Baca ulang dari awal" harus lewat
endpoint reset eksplisit, bukan lewat laporan progres biasa.

Constraint menjaga integritas: `page_index >= 0`, `page_count > 0` bila ada,
dan `page_index < page_count` bila `page_count` diketahui.

### 2.6 `reading_history` — "terakhir dibaca" per judul (retensi 90 hari)

SATU baris per (pengguna, manga): `UNIQUE (user_id, manga_id)`. Selalu
menunjuk chapter terakhir yang dibuka untuk manga itu — sumber daftar
"Lanjutkan Membaca". Detail per chapter tinggal di `reading_progress`.

Ditulis dengan UPSERT yang sama polanya:

```sql
INSERT INTO reading_history
    (user_id, manga_id, chapter_id, chapter_number, page_index, language_served, is_external)
VALUES ($1, $2, $3, $4, $5, $6, $7)
ON CONFLICT (user_id, manga_id)
DO UPDATE SET
    chapter_id = EXCLUDED.chapter_id, chapter_number = EXCLUDED.chapter_number,
    page_index = EXCLUDED.page_index, language_served = EXCLUDED.language_served,
    is_external = EXCLUDED.is_external, read_at = now(), updated_at = now();
```

**Retensi:** baris dengan `updated_at` > 90 hari dihapus job cleanup harian.
Ini bukan penghapusan progres — `reading_progress` tetap utuh selama akun
ada. Yang dihapus hanya penunjuk "terakhir dibaca" yang lama tak disentuh.

### 2.7 `manga_metadata_cache` — cache metadata judul

Fallback bila Redis mati (Redis tetap cache utama). PK = `manga_id`.
Kolom: `title`, `original_language` (`ko`/`zh`/`ja`), `status`
(`ongoing`/`completed`/`hiatus`/`cancelled`), `cover_filename`, `payload`
JSONB, `fetched_at`, `expires_at`.

`payload` berisi data ternormalisasi: judul alternatif, tag, ID author/artist.
**Hanya nama file cover yang disimpan** — URL dibangun saat dibaca:
`https://uploads.mangadex.org/covers/{manga_id}/{cover_filename}`
(pakai varian `.256.jpg` untuk thumbnail). TTL detail manga: 1–6 jam.
Refresh dengan `INSERT ... ON CONFLICT (manga_id) DO UPDATE`.

### 2.8 `chapter_metadata_cache` — cache metadata chapter

PK = `chapter_id`. Dipakai ChapterResolver untuk dedupe per
`(volume, chapter)` dan skor fallback bahasa tanpa memanggil MangaDex
berulang kali. Kolom: `manga_id`, `volume`, `chapter_number`,
`chapter_number_num` (generated, untuk sorting), `title`, `language`,
`pages`, `external_url`, `is_external` (generated: `external_url IS NOT NULL`),
`published_at`, `fetched_at`, `expires_at`. TTL feed chapter: 10–15 menit.

**Sengaja TIDAK ada FK** `manga_id` → `manga_metadata_cache`: kedua tabel
ini cache dengan masa hidup independen — baris chapter boleh bertahan meski
cache manga-nya sudah dihapus. Konsistensi dijaga aplikasi, bukan FK.

---

## 3. Yang TIDAK BOLEH disimpan (dan kenapa)

| Dilarang | Alasan |
|---|---|
| Byte gambar / halaman chapter | Re-hosting — melanggar Acceptable Use MangaDex (non-komersial) dan hak cipta |
| Nama file halaman (`data[]`/`dataSaver[]` at-home) | Bagian dari respons at-home; hanya hidup 10 menit di Redis |
| `baseUrl` / token at-home | Sementara (~15 menit), geo-optimized; jangan di-cache/hardcode |
| URL halaman lengkap | Dibangun on-demand dari respons at-home saat reader dibuka |
| Kredensial / token MangaDex pengguna | Reader memakai API publik tanpa login |
| Konten chapter (teks/narasi) | Bukan milik kita; hanya MangaDex + grup scanlation yang menyajikan |

Aturan praktis: **kalau datanya berasal dari MangaDex dan bisa diambil ulang
lewat API, simpan ID-nya saja.** Kalau datanya adalah milik pengguna
(bookmark, progres, koleksi), simpan — itu memang data kita.

---

## 4. Indeks — ringkas

| Tabel | Indeks | Melayani query |
|---|---|---|
| `users` | `email` (UNIQUE), `created_at` | Login, daftar admin |
| `sessions` | `user_id`, `last_activity` | Sesi per pengguna, cleanup |
| `bookmarks` | `(user_id, manga_id)` UNIQUE, `(user_id, created_at DESC)`, `manga_id` | Daftar bookmark, hitung pengikut judul |
| `collections` | `(user_id, name)` UNIQUE, `user_id` | Koleksi pengguna |
| `collection_items` | `(collection_id, manga_id)` UNIQUE, `(collection_id, position)`, `manga_id` | Isi koleksi terurut |
| `reading_progress` | `(user_id, manga_id, chapter_id)` UNIQUE, `(user_id, manga_id, updated_at DESC)`, `(user_id, updated_at DESC)`, `(manga_id, chapter_id)`, `(manga_id, chapter_number_num)` | Lanjutkan membaca, riwayat per judul, urutan chapter |
| `reading_history` | `(user_id, manga_id)` UNIQUE, `(user_id, updated_at DESC)`, `manga_id`, `read_at` | Lanjutkan Membaca, cleanup 90 hari |
| `manga_metadata_cache` | `expires_at`, `status`, `original_language` | Cleanup, filter katalog dari cache |
| `chapter_metadata_cache` | `(manga_id, chapter_number_num)`, `(manga_id, language)`, `expires_at` | Daftar chapter, feed per bahasa, cleanup |

Semua foreign key memakai `ON DELETE CASCADE`: hapus pengguna → seluruh
data miliknya ikut terhapus (akun dihapus = data dihapus).

---

## 5. Migrasi — cara menjalankan

```bash
laravel migrate            # naik: menjalankan up() semua migrasi berurutan
laravel migrate:rollback   # turun: menjalankan down() migrasi terakhir
```

- Nomor versi `YYYY_MM_DD_NNNNNN` — unik dan menaik. Migrasi baru SELALU
  ditambah di akhir `MIGRATIONS` di `database/migrations/mod.rs`; JANGAN
  mengubah urutan atau mengedit migrasi yang sudah jalan di production.
  Perubahan skema = migrasi baru.
- Setiap migrasi punya `up_sql()` dan `down_sql()`. `down` mengembalikan
  keadaan sebelum `up` (untuk tabel: `DROP TABLE`; untuk
  `create_collections`: hapus `collection_items` dulu, baru `collections`).
- Migrasi forward-only di Laravel Rust, tapi `down` tetap disediakan
  sebagai syarat rollback darurat dan untuk pengujian.
- `updated_at` dikelola aplikasi (bukan trigger database) — konvensi Laravel.

## 6. Retensi & cleanup jobs

File SQL: `database/maintenance/cleanup.sql`. Dijalankan job scheduler
**setiap hari 03:00 WIB** (trafik rendah). Job yang direncanakan di
`src/jobs/` (menyesuaikan pola `RefreshCatalog` / `CleanupCache` di
rancangan backend §7):

| Job | Yang dilakukan | Jadwal |
|---|---|---|
| `CleanupReadingHistory` | `DELETE FROM reading_history WHERE updated_at < now() - INTERVAL '90 days'` | Harian 03:00 WIB |
| `CleanupExpiredCache` | Hapus `manga_metadata_cache` + `chapter_metadata_cache` yang `expires_at < now()` | Harian 03:00 WIB (boleh juga per jam) |
| `CleanupSessions` | Hapus `sessions` yang `last_activity` > 30 hari | Harian 03:00 WIB |

Semua statement idempotent — aman dijalankan ulang. **Tidak pernah dihapus
otomatis:** `users`, `bookmarks`, `collections`, `collection_items`,
`reading_progress`. Penghapusan akun pengguna adalah operasi manual/
permintaan pengguna (GDPR-style: hapus pengguna → CASCADE menghapus
semua datanya).

Catatan: jangan taruh panggilan `/at-home/server` di job massal — at-home
hanya on-demand saat pengguna membuka reader (risiko rate limit).

## 7. PostgreSQL vs SQLite (dev)

SQL migrasi ditulis untuk **PostgreSQL 13+** (`gen_random_uuid()` bawaan).
Untuk SQLite dev, ada 3 perbedaan yang harus ditangani runner migrasi
Laravel Rust (atau diganti manual saat dev):

| PostgreSQL | SQLite dev |
|---|---|
| `UUID PRIMARY KEY DEFAULT gen_random_uuid()` | `TEXT PRIMARY KEY` — UUID dibuat di aplikasi |
| `TIMESTAMPTZ` | `DATETIME` / TEXT ISO-8601 |
| `JSONB` | `JSON` (TEXT) |
| Operator regex `~`, cast `::numeric`, kolom generated | Didukung sebagian — kolom `chapter_number_num` / `is_external` boleh dihitung di aplikasi saat dev |

Perilaku aplikasi harus sama di kedua dialek: ID tetap string UUID,
timestamp tetap UTC, `payload` tetap JSON.

## 8. Seed dev

`database/seeds/dev_seed.rs` — HANYA dev, jangan di production.

```bash
DEV_SEED_PASSWORD_HASH='$2b$12$...' cargo run --bin seed-dev
```

Isi: 1 pengguna demo (`demo@bacamanhua.dev`, bahasa `id`), 2 bookmark,
1 koleksi + 2 item, cache metadata 2 manga fiktif + 2 chapter fiktif,
2 baris progres (satu normal `id → id`, satu **fallback `id → en**
untuk menguji banner bahasa), 1 baris riwayat. Semua ID sintetis dan
judul dikarang — tidak ada konten berhak cipta. Seed idempotent
(`ON CONFLICT DO NOTHING`, PK tetap) — aman dijalankan ulang.
Hash password TIDAK ditulis di file; diambil dari env.

## 9. Yang masih terbuka (untuk Aldi / Nasa)

1. **Validasi live di PostgreSQL.** Tidak ada server PostgreSQL di
   lingkungan kerja ini — SQL ditulis hati-hati dan dicek sintaksnya
   lewat transpile SQLite, tapi `laravel migrate` + `rollback` terhadap
   PostgreSQL 13+ asli HARUS dijalankan Nasa sebelum merge (QA gate).
2. **API migrasi Laravel Rust masih beta.** Struktur file mengikuti
   konvensi yang didokumentasikan (migrasi Rust, `laravel migrate`),
   tapi nama trait/runner seeder yang sebenarnya perlu dicocokkan Aldi
   dengan versi Laravel Rust yang di-pin di `Cargo.lock` — bila API-nya
   berbeda, sesuaikan `mod.rs` + `dev_seed.rs` (SQL-nya tidak berubah).
3. **Runner seeder belum ada.** `dev_seed.rs` menyiapkan SQL + membaca
   env hash, tapi belum ada binary/command yang mengeksekusinya —
   perlu disambungkan ke CLI Laravel Rust (`laravel db:seed` atau
   sejenis) oleh Aldi.
4. **Retensi `reading_progress`.** Saat ini dipertahankan selamanya.
   Bila suatu hari diputuskan dibatasi (mis. progres manga yang tidak
   di-bookmark > 1 tahun), itu migrasi + job baru — bukan perubahan
   diam-diam pada job yang ada.
5. **Job cleanup belum ditulis** (`src/jobs/CleanupReadingHistory`,
   `CleanupExpiredCache`, `CleanupSessions`) — SQL-nya sudah ada di
   `database/maintenance/cleanup.sql`, tinggal dibungkus job +
   didaftarkan ke scheduler (harian 03:00 WIB).
6. **Keputusan: `page_index` saat chapter selesai.** Konvensi saat ini:
   halaman terakhir = `page_count - 1`. Bila frontend butuh status
   "selesai" eksplisit, tambahkan kolom `completed_at` lewat migrasi
   baru — jangan ubah arti `page_index`.
