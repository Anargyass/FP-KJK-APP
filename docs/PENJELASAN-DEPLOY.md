# Penjelasan deploy Azure (untuk demo)

## Ringkasan (1 halaman)

- **Apa:** file dan alur untuk menjalankan Pemira di Azure: image dibangun di GitHub, aplikasi jalan di vm-dmz lewat Docker Compose, dan database jalan di vm-data langsung di Ubuntu (tanpa Docker).
- **Kenapa dipisah:** database adalah bagian paling berharga. Ia di VM terpisah, tanpa IP publik, dan hanya satu alamat (vm-dmz) yang boleh masuk. Kalau proxy atau aplikasi dibobol, penyerang tetap harus melewati aturan jaringan dan aturan database.
- **Bagian penting untuk demo:**
  - **Dua VM, dua zona:** vm-dmz menerima internet; vm-data tidak punya IP publik.
  - **Image dari GHCR, bukan build di VM:** versi yang diuji sama dengan versi yang jalan.
  - **Dua role database:** `pemira_migrate` pemilik tabel; `pemira_app` hanya hak minimal.
  - **Jaringan Docker:** frontend dan proxy tidak punya jalur keluar; hanya backend yang boleh bicara ke database.
  - **HTTPS + WAF di depan:** proxy memakai ModSecurity + OWASP CRS, sertifikat Let's Encrypt, dan cookie `Secure` (`COOKIE_SECURE=true`).
  - **Koneksi DB terenkripsi:** vm-data hanya menerima koneksi TLS (`hostssl`) dari vm-dmz. Detail pengamanan server ada di `docs/HARDENING.md`.

---

## Alur data

```mermaid
flowchart LR
  B[Browser] -->|HTTPS :443| P[proxy<br/>Nginx + WAF]
  P -->|/| F[frontend<br/>Next.js]
  P -->|/api/| BE[backend<br/>Rust]
  BE -->|SQL + TLS, pemira_app<br/>5432| DB[(PostgreSQL<br/>vm-data)]
  MG[migrate<br/>sekali] -->|SQL + TLS, pemira_migrate<br/>5432| DB
```

Langkah satu permintaan login:
1. Browser membuka `https://pemira-k3.eastasia.cloudapp.azure.com/`. Port 443 di vm-dmz diteruskan ke container `proxy`. Akses lewat `http://` dialihkan ke `https://`.
2. Nginx + WAF (`deploy/nginx/waf/default.conf`) memeriksa permintaan dengan aturan OWASP CRS dan membatasi percobaan login, lalu mengirim `/` ke `frontend` dan `/api/` ke `backend`.
3. Backend memeriksa password dan kode TOTP, lalu membaca tabel `users` lewat role `pemira_app`.
4. Database menjawab lewat port 5432 ke 10.10.2.4, dengan koneksi TLS. Hanya IP 10.10.1.4 (vm-dmz) yang diizinkan `pg_hba` (`hostssl`).
5. Backend mengembalikan cookie sesi (HttpOnly, SameSite=Strict, Secure).

---

## Penjelasan per file

| File | Fungsi | Dijalankan di |
|---|---|---|
| `deploy/vm-data/setup-postgres.sh` | Memasang PostgreSQL 16, mengatur listen, pg_hba, role, dan database. Aman dijalankan ulang | vm-data, sekali (dan ulang bila perlu) |
| `deploy/vm-dmz/setup-docker.sh` | Memasang Docker Engine dan plugin compose dari repo resmi Docker, lalu menambahkan user ke grup docker | vm-dmz, sekali |
| `docker-compose.prod.yml` | Mendefinisikan empat service (proxy, frontend, backend, migrate), tiga jaringan, dan batas log | vm-dmz |
| `.env.prod.example` | Contoh isi `.env.prod`. Semua nilai palsu. File asli hanya ada di VM | Disalin ke vm-dmz |
| `.github/workflows/ghcr.yml` | Membangun dan mengirim image backend dan frontend ke GHCR setiap push ke main | GitHub Actions |
| `deploy/nginx/waf/` | Konfigurasi proxy produksi: HTTPS, WAF, rate limit login, log, `/health`, `/api/`, `/`, dan header keamanan | Dibaca container proxy |
| `deploy/nginx/default.conf` | Konfigurasi proxy untuk jalan lokal (tanpa HTTPS) | Docker Compose lokal |
| `docs/DEPLOY-AZURE.md` | Panduan langkah demi langkah | Dibaca manusia |

---

## Kartu belajar (tanya-jawab demo)

**1. Kenapa database tidak di dalam Docker?**
Supaya database berada di VM sendiri dengan aturan jaringan sendiri (NSG dan pg_hba). Kalau aplikasi di container salah konfigurasi, database tetap utuh. Lihat `deploy/vm-data/setup-postgres.sh:77` (aturan pg_hba: hanya 10.10.1.4).

**2. Kenapa ada dua role database?**
`pemira_migrate` memiliki tabel dan hanya dipakai saat migrasi. `pemira_app` dipakai aplikasi dan hanya boleh yang perlu. Kalau aplikasi diretas, penyerang tidak bisa mengubah struktur tabel. Lihat `deploy/vm-data/setup-postgres.sh:107-111` (dua role) dan `backend/migrations/0003_grant.sql:19` (`ballots` hanya INSERT).

**3. Kenapa suara tidak bisa dilacak ke pemilih?**
Tabel `ballots` hanya berisi `id` dan `kandidat_id`. Tidak ada `user_id`. Lihat `backend/migrations/0001_skema.sql:1` (komentar tentang relasi yang sengaja tidak dibuat) dan `backend/migrations/0001_skema.sql:38` (definisi tabel).

**4. Kenapa frontend tidak bisa keluar internet, tapi backend bisa?**
Frontend hanya perlu menjawab proxy. Backend perlu keluar ke vm-data. Jaringan `web` bersifat `internal: true` (tanpa jalur keluar), sedangkan `egress` tidak. Lihat `docker-compose.prod.yml:122-129` (definisi jaringan) dan `docker-compose.prod.yml:103-104` (backend ikut `egress`).

**5. Kenapa cookie sekarang Secure, dan kenapa dulu belum?**
Cookie Secure hanya dikirim lewat HTTPS. Selama aplikasi masih lewat http, nilainya `false` supaya login tetap jalan. Setelah HTTPS aktif, nilainya diubah ke `true`, jadi cookie sesi tidak pernah lewat jalur tanpa enkripsi. Nilainya diatur lewat `.env.prod`. Lihat `docker-compose.prod.yml:89` (wajib diisi) dan `backend/src/config.rs:59` (aturan nilai `true` atau `false`).

**6. Kenapa migrasi tidak jalan sendiri saat `up`?**
Migrasi mengubah struktur database. Harus dijalankan sadar, sekali, dan urutannya dikontrol. Service `migrate` ada di profile `migrasi`, jadi `up -d` tidak menyentuhnya. Lihat `docker-compose.prod.yml:109`.

---

## Asumsi yang diambil

- **Jaringan Docker:** tiga jaringan (`edge`, `web`, `egress`). Tujuannya memisahkan jalur keluar. Kalau tim WAF butuh jaringan lain, ubah di sini.
- **`APP_ENV` tidak diteruskan ke container.** Backend tidak membacanya (tidak ada di `backend/src/config.rs`). Env yang diteruskan hanya yang dibaca backend.
- **`DB_HOST` dan `DB_NAME` punya nilai default** (`10.10.2.4` dan `pemira`), sesuai kesepakatan infrastruktur.
- **Sandi database harus URL-safe** (huruf, angka, `-`, `_`). Karakter lain merusak `DATABASE_URL`. Skrip vm-data menolak sandi yang tidak sesuai.
- **Seed mencetak sandi demo ke layar.** Ini sengaja tidak diubah di kode aplikasi (bukan bagian deploy). Panduan minta dijalankan sekali dan outputnya tidak disimpan. Tim Backend perlu tahu.

---

## Status pekerjaan (per 2026-12-14)

Sudah selesai:
- NSG kedua subnet, skrip di kedua VM, `.env.prod`, migrate + seed.
- Image dari GHCR dengan versi terkunci (`TAG=sha-…`).
- WAF (ModSecurity + OWASP CRS) dan HTTPS (Let's Encrypt), `COOKIE_SECURE=true`.
- Aplikasi kembali sehat setelah VM dimatikan dan dihidupkan ulang.
- Hardening server: lihat `docs/HARDENING.md`.

Belum dikerjakan:
- Header HSTS (menunggu PR `fix/waf-hsts`).
- Pembatasan lalu lintas keluar vm-data (menunggu agen log Azure dipasang).
- Logging terpusat dan alert (Log Analytics).
- Pengerasan container (read-only, batas memori).
