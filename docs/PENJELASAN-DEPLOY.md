# Penjelasan deploy Azure (untuk demo)

## Ringkasan (1 halaman)

- **Apa:** file dan alur untuk menjalankan Pemira di Azure: image dibangun di GitHub, aplikasi jalan di vm-dmz lewat Docker Compose, dan database jalan di vm-data langsung di Ubuntu (tanpa Docker).
- **Kenapa dipisah:** database adalah bagian paling berharga. Ia di VM terpisah, tanpa IP publik, dan hanya satu alamat (vm-dmz) yang boleh masuk. Kalau proxy atau aplikasi dibobol, penyerang tetap harus melewati aturan jaringan dan aturan database.
- **Bagian penting untuk demo:**
  - **Dua VM, dua zona:** vm-dmz menerima internet; vm-data tidak punya IP publik.
  - **Image dari GHCR, bukan build di VM:** versi yang diuji sama dengan versi yang jalan.
  - **Dua role database:** `pemira_migrate` pemilik tabel; `pemira_app` hanya hak minimal.
  - **Jaringan Docker:** frontend dan proxy tidak punya jalur keluar; hanya backend yang boleh bicara ke database.
  - **Cookie Secure ditunda:** `COOKIE_SECURE=false` sampai HTTPS aktif. Ini keputusan sadar, bukan kelalaian.

---

## Alur data

```mermaid
flowchart LR
  B[Browser] -->|HTTP :80| P[proxy<br/>Nginx]
  P -->|/| F[frontend<br/>Next.js]
  P -->|/api/| BE[backend<br/>Rust]
  BE -->|SQL, pemira_app<br/>5432| DB[(PostgreSQL<br/>vm-data)]
  MG[migrate<br/>sekali] -->|SQL, pemira_migrate<br/>5432| DB
```

Langkah satu permintaan login:
1. Browser membuka `http://40.83.91.116/`. Port 80 di vm-dmz diteruskan ke container `proxy`.
2. Nginx (`deploy/nginx/default.conf`) mengirim `/` ke `frontend` dan `/api/` ke `backend`.
3. Backend memeriksa password dan kode TOTP, lalu membaca tabel `users` lewat role `pemira_app`.
4. Database menjawab lewat port 5432 ke 10.10.2.4. Hanya IP 10.10.1.4 (vm-dmz) yang diizinkan `pg_hba`.
5. Backend mengembalikan cookie sesi (HttpOnly, SameSite=Strict). Saat HTTPS aktif, ditambah Secure.

---

## Penjelasan per file

| File | Fungsi | Dijalankan di |
|---|---|---|
| `deploy/vm-data/setup-postgres.sh` | Memasang PostgreSQL 16, mengatur listen, pg_hba, role, dan database. Aman dijalankan ulang | vm-data, sekali (dan ulang bila perlu) |
| `deploy/vm-dmz/setup-docker.sh` | Memasang Docker Engine dan plugin compose dari repo resmi Docker, lalu menambahkan user ke grup docker | vm-dmz, sekali |
| `docker-compose.prod.yml` | Mendefinisikan empat service (proxy, frontend, backend, migrate), tiga jaringan, dan batas log | vm-dmz |
| `.env.prod.example` | Contoh isi `.env.prod`. Semua nilai palsu. File asli hanya ada di VM | Disalin ke vm-dmz |
| `.github/workflows/ghcr.yml` | Membangun dan mengirim image backend dan frontend ke GHCR setiap push ke main | GitHub Actions |
| `deploy/nginx/default.conf` | Aturan proxy: `/health`, `/api/`, `/`, dan header keamanan | Dibaca container proxy |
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
Frontend hanya perlu menjawab proxy. Backend perlu keluar ke vm-data. Jaringan `web` bersifat `internal: true` (tanpa jalur keluar), sedangkan `egress` tidak. Lihat `docker-compose.prod.yml:103-110` (definisi jaringan) dan `docker-compose.prod.yml:83-84` (backend ikut `egress`).

**5. Kenapa cookie belum Secure?**
Cookie Secure hanya dikirim lewat HTTPS. Sekarang aplikasi masih lewat http, jadi browser akan menolak cookie dan login gagal. Nilainya diatur lewat `.env.prod`. Lihat `docker-compose.prod.yml:69` (wajib diisi) dan `backend/src/config.rs:59` (aturan nilai `true` atau `false`).

**6. Kenapa migrasi tidak jalan sendiri saat `up`?**
Migrasi mengubah struktur database. Harus dijalankan sadar, sekali, dan urutannya dikontrol. Service `migrate` ada di profile `migrasi`, jadi `up -d` tidak menyentuhnya. Lihat `docker-compose.prod.yml:89`.

---

## Asumsi yang diambil

- **Jaringan Docker:** tiga jaringan (`edge`, `web`, `egress`). Tujuannya memisahkan jalur keluar. Kalau tim WAF butuh jaringan lain, ubah di sini.
- **`APP_ENV` tidak diteruskan ke container.** Backend tidak membacanya (tidak ada di `backend/src/config.rs`). Env yang diteruskan hanya yang dibaca backend.
- **`DB_HOST` dan `DB_NAME` punya nilai default** (`10.10.2.4` dan `pemira`), sesuai kesepakatan infrastruktur.
- **Sandi database harus URL-safe** (huruf, angka, `-`, `_`). Karakter lain merusak `DATABASE_URL`. Skrip vm-data menolak sandi yang tidak sesuai.
- **Port 443 sudah dipetakan** di compose, tapi belum ada listener TLS. HTTPS adalah langkah lanjutan.
- **Seed mencetak sandi demo ke layar.** Ini sengaja tidak diubah di kode aplikasi (bukan bagian deploy). Panduan minta dijalankan sekali dan outputnya tidak disimpan. Tim Backend perlu tahu.

---

## Yang belum dikerjakan (bagian orang lain atau langkah manusia)

- Membuat dan mengatur NSG (snet-dmz ke 5432 vm-data, SSH dari IP kelompok).
- Memasang WAF (ModSecurity + OWASP CRS) di slot proxy.
- Menjalankan skrip di kedua VM, mengisi `.env.prod`, dan menjalankan migrate + seed.
- Mengatur paket GHCR jadi public, atau login dengan token.
- Mengaktifkan HTTPS dan mengubah `COOKIE_SECURE` jadi `true`.
- Tes nyala ulang otomatis setelah VM mati dan hidup lagi (belum diuji di Azure).
