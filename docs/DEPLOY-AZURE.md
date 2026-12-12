# Panduan deploy Pemira ke Azure

## Ringkasan (1 halaman)

- **Apa:** cara menaruh aplikasi Pemira di dua VM Azure yang sudah dibuat teman kelompok.
- **Kenapa:** tugas Triple S minta aplikasi berjalan di Azure dengan lapisan keamanan di sekitarnya.
- **Urutan singkat:**
  1. **vm-data**: pasang PostgreSQL (tanpa Docker) lewat `deploy/vm-data/setup-postgres.sh`.
  2. **GitHub**: push ke `main`. GitHub Actions membangun image dan mengirimnya ke GHCR.
  3. **GHCR**: pastikan paket bisa diambil (public, atau login pakai token).
  4. **vm-dmz**: pasang Docker, salin file, isi `.env.prod`, lalu `pull` dan `up -d`.
  5. **Sekali saja**: `migrate` dan `seed`.
  6. **Cek**: `http://40.83.91.116/health` dan halaman login.
- **Bagian yang harus diingat:**
  - Database **tidak** ada di vm-dmz. Ia di vm-data, dan hanya vm-dmz (10.10.1.4) yang boleh masuk.
  - HTTPS **belum** aktif, jadi `COOKIE_SECURE=false`.
  - Kedua VM mati pukul 01.00 WIB. Semua layanan sudah diatur menyala sendiri saat boot.

```mermaid
flowchart LR
  G[Push ke main] --> A[GitHub Actions] --> R[(GHCR)]
  R -->|docker compose pull| D
  subgraph dmz["vm-dmz 40.83.91.116 / 10.10.1.4"]
    P[proxy :80] --> F[frontend]
    P --> B[backend]
  end
  subgraph data["vm-data 10.10.2.4 (tanpa IP publik)"]
    DB[(PostgreSQL 16<br/>port 5432)]
  end
  B -->|pemira_app, 5432| DB
  M[migrate, sekali] -->|pemira_migrate, 5432| DB
  U[Browser] --> P
```

---

## Sebelum mulai

- Akses SSH ke kedua VM hanya lewat IP kelompok (diatur NSG, dikerjakan teman kelompok).
- Kamu punya **dua sandi** untuk database. Simpan di pengelola sandi. **Jangan** di chat atau di repo.
- Kamu punya **kunci TOTP** (lihat langkah 4.3).

---

## Langkah 1: vm-data (PostgreSQL)

Dijalankan di vm-data. Skrip ini memasang PostgreSQL 16 bawaan Ubuntu, tanpa Docker.

1. Salin skrip ke vm-data. vm-data tidak punya IP publik, jadi lewat vm-dmz sebagai jump host (`-J`):
   ```
   scp -J <user>@40.83.91.116 deploy/vm-data/setup-postgres.sh <user>@10.10.2.4:~/
   ```
   Atau salin dulu ke vm-dmz, lalu dari sana: `scp ~/setup-postgres.sh <user>@10.10.2.4:~/`.
2. Login ke vm-data, lalu jalankan:
   ```
   sudo bash ~/setup-postgres.sh
   ```
3. Skrip meminta dua sandi (tidak tampil di layar):
   - `pemira_migrate`: untuk migrasi dan seed.
   - `pemira_app`: untuk aplikasi.
   Aturan sandi: minimal 16 karakter, hanya huruf, angka, `-` dan `_`.
4. Di akhir, skrip menampilkan listen address, role, aturan `pg_hba`, dan status autostart. Pastikan:
   - `Listen` berisi `localhost,10.10.2.4`
   - `Role` berisi `pemira_app, pemira_migrate`
   - `Autostart` berisi `enabled`

**Jalankan ulang aman.** Sandi akan disamakan dengan yang dimasukkan terakhir.

---

## Langkah 2: push ke main supaya image dibangun

1. Push branch `devops/deploy-azure` lalu merge ke `main` **oleh anggota yang berhak** (agent tidak push atau merge).
2. Setelah `main` berubah, buka tab **Actions** di GitHub, workflow `ghcr`.
3. Tunggu dua job (`backend` dan `frontend`) sampai hijau.
4. Kalau belum jalan, pilih **Run workflow** (workflow_dispatch).

Hasilnya ada dua paket: `fp-kjk-app-backend` dan `fp-kjk-app-frontend`, masing-masing dengan tag `latest` dan `sha-xxxxxxx`.

---

## Langkah 3: paket GHCR bisa diambil dari vm-dmz

Pilih salah satu:

- **A. Public (paling mudah):** buka profil GitHub → **Packages** → pilih paket → **Package settings** → **Change visibility** → **Public**. Setelah itu vm-dmz bisa `pull` tanpa login.
- **B. Private:** buat token (PAT) dengan izin `read:packages`, lalu di vm-dmz:
  ```
  echo "<TOKEN>" | docker login ghcr.io -u <username-github> --password-stdin
  ```
  Token tidak ditulis ke file mana pun. Login tersimpan di `~/.docker/config.json` milik user VM.

---

## Langkah 4: vm-dmz (Docker dan file aplikasi)

### 4.1 Pasang Docker

Di vm-dmz, salin skrip lalu jalankan:
```
scp deploy/vm-dmz/setup-docker.sh <user>@40.83.91.116:~/
sudo bash ~/setup-docker.sh
```
Logout lalu login lagi (supaya grup `docker` berlaku). Cek:
```
docker run --rm hello-world
```

### 4.2 Siapkan folder dan salin file

```
sudo mkdir -p /opt/pemira/deploy/nginx
sudo chown -R <user>:<user> /opt/pemira
```
Dari laptop, salin tiga file:
```
scp docker-compose.prod.yml <user>@40.83.91.116:/opt/pemira/
scp deploy/nginx/default.conf <user>@40.83.91.116:/opt/pemira/deploy/nginx/
scp .env.prod.example <user>@40.83.91.116:/opt/pemira/.env.prod
```
Yang disalin hanya tiga file itu. `deploy/db`, `backend/`, dan `frontend/` **tidak** perlu ada di vm-dmz.

### 4.3 Isi `.env.prod`

Buka `/opt/pemira/.env.prod` di vm-dmz, lalu ganti:

| Variabel | Isi |
|---|---|
| `DB_APP_PASSWORD` | Sandi `pemira_app` dari langkah 1 |
| `DB_MIGRATE_PASSWORD` | Sandi `pemira_migrate` dari langkah 1 |
| `TOTP_ENC_KEY` | Hasil `openssl rand -base64 32` (buat baru, jangan pakai contoh) |
| `COOKIE_SECURE` | Biarkan `false` selama belum HTTPS |
| `TAG` | `latest`, atau `sha-xxxxxxx` untuk versi terkunci |

Setelah diisi, cek bahwa file ini **tidak** masuk git. File ini hanya di VM.

### 4.4 Pull dan nyalakan

```
cd /opt/pemira
docker compose -f docker-compose.prod.yml --env-file .env.prod pull
docker compose -f docker-compose.prod.yml --env-file .env.prod up -d
docker compose -f docker-compose.prod.yml --env-file .env.prod ps
```
`backend` harus berstatus **healthy** setelah sekitar 10-20 detik. Kalau belum, lihat troubleshooting.

---

## Langkah 5: migrasi dan seed (sekali saja)

Jalankan **sekali** setelah database kosong. Urutannya penting: migrate dulu, lalu seed.

```
cd /opt/pemira
docker compose -f docker-compose.prod.yml --env-file .env.prod --profile migrasi run --rm migrate migrate
docker compose -f docker-compose.prod.yml --env-file .env.prod --profile migrasi run --rm migrate seed
```

> **Peringatan:** `seed` mencetak **sandi akun demo** dan URI TOTP ke layar, dan hanya sekali. Catat dengan aman lalu tutup terminalnya. Jangan simpan output ke file atau chat. Untuk demo, akun ini dipakai sekali, lalu sandi diganti lewat aplikasi.

---

## Langkah 6: cek hasil

Dari laptop (atau browser):
```
http://40.83.91.116/health
```
Harus menampilkan `{"db":"ok","status":"ok"}`.

Lalu buka `http://40.83.91.116/` di browser dan pastikan halaman login tampil.

Cek koneksi vm-dmz ke vm-data (dari vm-dmz):
```
timeout 3 bash -c '</dev/tcp/10.10.2.4/5432' && echo "port 5432 terbuka" || echo "port 5432 TIDAK terbuka"
```
Kalau "terbuka" tapi aplikasi tetap gagal, masalahnya di sandi, role, atau pg_hba (bukan jaringan).

---

## Cara update versi

1. Push perubahan ke `main`, lalu tunggu workflow `ghcr` hijau.
2. Di vm-dmz:
   ```
   cd /opt/pemira
   docker compose -f docker-compose.prod.yml --env-file .env.prod pull
   docker compose -f docker-compose.prod.yml --env-file .env.prod up -d
   ```
3. Kalau ada migrasi baru, jalankan `migrate` (langkah 5) **sebelum** `up -d`.

---

## Cara rollback

Rollback memakai `TAG` di `.env.prod`:

1. Ganti `TAG=latest` menjadi tag versi sebelumnya, misalnya `TAG=sha-1a2b3c4`.
2. Jalankan `pull` lalu `up -d` seperti di atas.
3. Kembalikan `TAG=latest` setelah masalah selesai.

**Perhatian:** rollback hanya mengembalikan kode. Kalau versi baru sudah menjalankan migrasi yang tidak kompatibel, versi lama bisa gagal. Cek catatan rilis sebelum rollback.

---

## Cara anggota WAF memasang ModSecurity

Slot WAF ada di `docker-compose.prod.yml` (service `proxy`) dan `deploy/nginx/default.conf`.

1. Anggota WAF membuat image Nginx dengan ModSecurity dan OWASP CRS.
2. Ganti baris `image:` di service `proxy` dengan image tersebut.
3. Aturan WAF disimpan di `deploy/nginx/waf/`, lalu diaktifkan dari blok yang sudah diberi komentar di `default.conf`.
4. Jalankan `up -d` ulang.

Agent tidak memasang WAF. Pemasangannya dilakukan anggota yang memegang WAF.

---

## Langkah lanjutan: HTTPS

HTTPS belum aktif. Saat sudah ada sertifikat (mis. lewat WAF atau domain):

1. Pasang sertifikat dan tambahkan listener `443 ssl` di `default.conf`.
2. Ubah `COOKIE_SECURE=true` di `.env.prod`.
3. Jalankan `up -d` ulang.

Jangan ubah `COOKIE_SECURE=true` sebelum HTTPS aktif. Login akan gagal.

---

## Nyala ulang otomatis

- `docker` dan `postgresql` diaktifkan saat boot.
- Semua container punya `restart: unless-stopped`, jadi naik lagi sendiri setelah VM mati pukul 01.00 WIB.
- Setelah VM dihidupkan, cek dengan `docker compose ... ps` dan `curl http://localhost/health`.

---

## Troubleshooting singkat

| Gejala | Penyebab paling mungkin | Yang dilakukan |
|---|---|---|
| `pull` minta login / `denied` | Paket GHCR masih private | Langkah 3 |
| `backend` unhealthy | Tidak bisa konek ke DB atau sandi salah | `docker compose ... logs backend`, lalu cek tes port 5432 |
| `GAGAL: DB_APP_PASSWORD ...` saat `up` | Variabel kosong di `.env.prod` | Isi variabel |
| `password authentication failed` | Sandi di `.env.prod` tidak sama dengan vm-data | Jalankan ulang `setup-postgres.sh` dengan sandi yang benar |
| `no pg_hba.conf entry` | IP pengirim bukan 10.10.1.4 | Cek IP vm-dmz (`ip -4 addr`) |
| Login selalu gagal lewat http | `COOKIE_SECURE=true` | Ubah ke `false` |
| Port 5432 tidak terbuka dari vm-dmz | NSG Azure belum mengizinkan snet-dmz | Minta teman kelompok yang pegang NSG |
| Halaman 502 Bad Gateway | frontend atau backend belum jalan | `docker compose ... ps` lalu `logs` |

Perintah log: `docker compose -f docker-compose.prod.yml --env-file .env.prod logs --tail 100 <service>`.
