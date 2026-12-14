# Pemira: e-Voting Kampus (Triple S)

Aplikasi e-voting pemilu BEM untuk tugas **Secure Service Stack** di Azure.
Pemilih login, memilih **sekali**, lalu mendapat kode tanda terima. Hasil hanya bisa dilihat pengawas setelah voting ditutup.

- Backend: Rust (Axum + sqlx + PostgreSQL)
- Frontend: Next.js + TypeScript
- Jalan lokal: Docker Compose
- Dokumentasi: lihat [Dokumentasi](#dokumentasi)

## Prasyarat

- Docker Desktop (atau Docker Engine dengan plugin Compose).
- Git.
- Tidak perlu memasang Rust atau Node di laptop. Build dilakukan di dalam Docker.

## Cara menjalankan lokal

1. Salin contoh pengaturan lalu ganti semua nilainya:
   ```
   copy .env.example .env
   ```
2. Isi `TOTP_ENC_KEY` di `.env` dengan hasil `openssl rand -base64 32`.
3. Jalankan layanan utama:
   ```
   docker compose up -d --build
   ```
4. Buat tabel (migrasi), lalu isi akun demo (seed). Jalankan sekali, berurutan:
   ```
   docker compose run --rm migrate migrate
   docker compose run --rm migrate seed
   ```
   Seed mencetak password dan URI MFA **sekali saja**. Catat sebelum menutup terminal.
5. Buka **http://localhost:8080**. Hanya port ini yang dibuka ke laptop.
6. Cek kesehatan: **http://localhost:8080/health**.
7. Hentikan dengan `docker compose down`. Untuk menghapus data database: `docker compose down -v`, lalu ulangi langkah 3 sampai 4.

> Service `migrate` tidak ikut `up` karena memakai profile `migrasi`.

## Struktur folder

```
triple-s/
├─ docker-compose.yml     ← layanan dan jaringan (dmz, data)
├─ .env.example          ← contoh pengaturan (nilai palsu)
├─ backend/              ← aplikasi Rust (tim aplikasi)
├─ frontend/             ← aplikasi Next.js (tim aplikasi)
└─ deploy/
   ├─ nginx/default.conf ← proxy: rute / dan /api/, security headers, slot WAF
   ├─ db/                ← skrip init: 00-roles.sh (role migrasi dan aplikasi)
   └─ hardening/         ← skrip hardening SSH & aturan auditd untuk vm-dmz dan vm-data
```

## Jaringan

| Zona | Isi | Akses |
|---|---|---|
| dmz | proxy, frontend, backend | proxy satu-satunya yang dibuka ke host |
| data | backend, db, migrate | `internal: true`, tanpa akses keluar |

Proxy tidak punya jalur ke database. Backend jadi satu-satunya jembatan ke db.

## Siapa memegang apa

| Bagian | Pemegang | Keterangan |
|---|---|---|
| Aplikasi: backend, frontend, schema DB, seed akun demo | Tim aplikasi (agent) | Dikerjakan di repo ini |
| Docker Compose, `.env.example`, README, kartu belajar | Tim aplikasi (agent) | Lokal |
| Azure: VNet, NSG, VM | Anggota kelompok | Di luar repo ini |
| WAF: Nginx + ModSecurity + OWASP CRS | Anggota kelompok | Slot ada di `deploy/nginx/default.conf` |
| VM database, zona data, grant final | Anggota kelompok | Usulan grant dari aplikasi |
| Hardening host dan auditd | Anggota kelompok | Skrip di `deploy/hardening/`, panduan di `docs/HARDENING.md` |
| Log Analytics dan alert | Anggota kelompok | Aplikasi menulis log JSON ke stdout |

## Akun demo

Seed membuat 12 akun dan 2 pasangan kandidat. **Password tidak disimpan di repo**: setiap seed membuat password acak baru dan mencetaknya sekali di terminal.

| Username | Role | MFA |
|---|---|---|
| `2207001` sampai `2207010` | pemilih | tidak |
| `panitia1` | panitia | ya |
| `pengawas1` | pengawas | ya |

- Status awal pemilihan diatur `SEED_STATUS` di `.env` (`draft` atau `dibuka`).
- **Kode MFA panitia/pengawas.** Pindai URI `otpauth://...` dari output seed dengan Google Authenticator/Authy, atau untuk demo cepat jalankan:
  ```
  node tools/totp.mjs
  ```
  lalu tempel URI atau secret-nya. Skrip mencetak kode 6 digit yang berlaku 30 detik. Satu kode hanya bisa dipakai sekali.

## Dokumentasi

| File | Isi |
|---|---|
| [docs/PANDUAN-PENGGUNA.md](docs/PANDUAN-PENGGUNA.md) | Cara pakai untuk pemilih, panitia, pengawas, dengan gambar |
| [docs/ARSITEKTUR.md](docs/ARSITEKTUR.md) | Diagram sistem, fungsi Docker, database, lapisan keamanan |
| [docs/RANCANGAN.md](docs/RANCANGAN.md) | Rancangan awal sistem dan keputusan desain |
| [docs/KONTRAK-API.md](docs/KONTRAK-API.md) | Daftar endpoint, format request/response, kode error, log |
| [docs/PENJELASAN-BE.md](docs/PENJELASAN-BE.md) | Penjelasan kode backend |
| [docs/PENJELASAN-FE.md](docs/PENJELASAN-FE.md) | Penjelasan kode frontend |
| [docs/HARDENING.md](docs/HARDENING.md) | Hardening SSH, aturan auditd, bukti uji, dan integrasi Log Analytics |
| [tools/totp.mjs](tools/totp.mjs) | Pembuat kode MFA untuk demo |

## Catatan teknis

- Rust dibuild di dalam Docker karena laptop Windows belum memiliki linker MSVC. Jangan memasang toolchain baru hanya untuk ini.

## Kontribusi

- Kerjakan di branch sendiri (mis. `be/...`, `fe/...`, `devops/...`). Jangan commit ke `main`.
- Jangan commit `.env` atau rahasia apa pun.
