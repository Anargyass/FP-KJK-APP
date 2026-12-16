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
  6. **Cek**: `https://pemira-k3.eastasia.cloudapp.azure.com/health` dan halaman login.
- **Bagian yang harus diingat:**
  - Database **tidak** ada di vm-dmz. Ia di vm-data, dan hanya vm-dmz (10.10.1.4) yang boleh masuk, wajib lewat TLS (`hostssl`).
  - HTTPS **sudah** aktif (WAF + Let's Encrypt), jadi `COOKIE_SECURE=true`.
  - Kedua VM mati pukul 01.00 WIB. Semua layanan sudah diatur menyala sendiri saat boot.

```mermaid
flowchart LR
  G[Push ke main] --> A[GitHub Actions] --> R[(GHCR)]
  R -->|docker compose pull| D
  subgraph dmz["vm-dmz 40.83.91.116 / 10.10.1.4"]
    P[proxy WAF :80/:443] --> F[frontend]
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
sudo mkdir -p /opt/pemira/deploy/nginx/waf
sudo chown -R <user>:<user> /opt/pemira
```
Dari laptop, salin compose, konfigurasi WAF, dan contoh `.env.prod`:
```
scp docker-compose.prod.yml <user>@40.83.91.116:/opt/pemira/
scp deploy/nginx/waf/default.conf deploy/nginx/waf/logging.conf deploy/nginx/waf/rate-limit.conf <user>@40.83.91.116:/opt/pemira/deploy/nginx/waf/
scp .env.prod.example <user>@40.83.91.116:/opt/pemira/.env.prod
```
`deploy/db`, `backend/`, dan `frontend/` **tidak** perlu ada di vm-dmz. Sertifikat HTTPS (Let's Encrypt) ada di `/etc/letsencrypt` vm-dmz dan dipasang ke container `proxy` secara read-only; sertifikat tidak pernah masuk repo.

### 4.3 Isi `.env.prod`

Buka `/opt/pemira/.env.prod` di vm-dmz, lalu ganti:

| Variabel | Isi |
|---|---|
| `DB_APP_PASSWORD` | Sandi `pemira_app` dari langkah 1 |
| `DB_MIGRATE_PASSWORD` | Sandi `pemira_migrate` dari langkah 1 |
| `TOTP_ENC_KEY` | Hasil `openssl rand -base64 32` (buat baru, jangan pakai contoh) |
| `COOKIE_SECURE` | `true` (HTTPS sudah aktif) |
| `TAG` | `sha-xxxxxxx` untuk versi terkunci (dipakai di produksi), atau `latest` |

Setelah diisi, cek bahwa file ini **tidak** masuk git. File ini hanya di VM, dengan izin `600` (`chmod 600 .env.prod`).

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
https://pemira-k3.eastasia.cloudapp.azure.com/health
```
Harus menampilkan `{"db":"ok","status":"ok"}`. Karena koneksi backend ke vm-data wajib TLS (`hostssl`), hasil `"db":"ok"` juga membuktikan koneksi database terenkripsi berjalan.

Lalu buka `https://pemira-k3.eastasia.cloudapp.azure.com/` di browser dan pastikan halaman login tampil. Akses lewat `http://` harus dialihkan ke `https://` (kode 308).

Cek koneksi vm-dmz ke vm-data (dari vm-dmz):
```
timeout 3 bash -c '</dev/tcp/10.10.2.4/5432' && echo "port 5432 terbuka" || echo "port 5432 TIDAK terbuka"
```
Kalau "terbuka" tapi aplikasi tetap gagal, masalahnya di sandi, role, atau pg_hba (bukan jaringan).

---

## Cara update versi

1. Push perubahan ke `main`, lalu tunggu workflow `ghcr` hijau. Catat 7 karakter awal commit merge-nya.
2. Kabari pemegang VM sebelum me-restart container.
3. Di vm-dmz, cadangkan `.env.prod` lalu ganti `TAG` ke versi baru:
   ```
   cd /opt/pemira
   cp -p .env.prod .env.prod.bak-tag
   sed -i 's/^TAG=.*/TAG=sha-xxxxxxx/' .env.prod
   docker compose -f docker-compose.prod.yml --env-file .env.prod pull
   docker compose -f docker-compose.prod.yml --env-file .env.prod up -d
   ```
4. Kalau ada migrasi baru, jalankan `migrate` (langkah 5, tanpa `seed`).
5. Cek `/health`. Setelah stabil, hapus `.env.prod.bak-tag`.

---

## Cara rollback

Rollback memakai `TAG` di `.env.prod`:

1. Ganti `TAG` menjadi tag versi sebelumnya, misalnya `TAG=sha-1a2b3c4` (atau pulihkan `.env.prod.bak-tag`).
2. Jalankan `pull` lalu `up -d` seperti di atas.
3. Naikkan lagi ke versi baru setelah masalahnya diperbaiki.

### Update yang membawa migrasi `0006` (fitur reset voting)

1. Di vm-data, cadangkan dulu: `sudo -u postgres pg_dump -Fc pemira > /var/backups/pemira/pemira-sebelum-0006.dump`.
2. Ganti `TAG`, jalankan `migrate` (tanpa `seed`), lalu `up -d` seperti di atas.
3. Supaya tombol muncul, tambahkan `IZINKAN_RESET=true` di `.env.prod` dan pastikan `docker-compose.prod.yml` di server sudah memuat baris `IZINKAN_RESET` (salin dari repo). Lalu `up -d` lagi.
4. Cek: masuk sebagai panitia, tutup voting, tombol "Reset voting" muncul. Log backend menulis `fitur reset voting` dengan `izinkan_reset=true` saat start.
5. Rollback ke versi sebelum `0006` aman: versi lama tidak memakai tabel dan fungsi baru.

**Perhatian:** rollback hanya mengembalikan kode. Kalau versi baru sudah menjalankan migrasi yang tidak kompatibel, versi lama bisa gagal. Cek catatan rilis sebelum rollback.

---

## WAF dan HTTPS (sudah aktif)

Keduanya dipegang anggota WAF dan sudah berjalan di produksi.

| Bagian | Isi |
|---|---|
| Image `proxy` | `owasp/modsecurity-crs` (Nginx + ModSecurity + OWASP CRS), dikunci dengan digest `@sha256:…` |
| Konfigurasi | `deploy/nginx/waf/`: `default.conf` (server, TLS, header), `logging.conf`, `rate-limit.conf` |
| Port | `80` hanya mengalihkan ke HTTPS (308) dan melayani `/health`; `443` melayani aplikasi |
| Sertifikat | Let's Encrypt di `/etc/letsencrypt` vm-dmz, dipasang read-only ke container |
| TLS | 1.2 dan 1.3; browser modern otomatis memakai pertukaran kunci tahan kuantum `X25519MLKEM768` |
| Rate limit | 10 permintaan/menit per IP untuk `/api/auth/login` dan `/api/auth/mfa`, kelebihan dijawab 429 |
| Cookie | `COOKIE_SECURE=true` |

Header HSTS juga aktif (`Strict-Transport-Security: max-age=31536000`, PR #7): browser yang pernah membuka situs ini akan selalu memakai HTTPS selama 1 tahun, walau pengguna mengetik `http://`. Sengaja tanpa `includeSubDomains` dan `preload`, karena domain `cloudapp.azure.com` milik Azure, bukan milik kita.

Mengubah konfigurasi WAF: edit file di `deploy/nginx/waf/` lewat PR, salin ke `/opt/pemira/deploy/nginx/waf/`, lalu `up -d` ulang atau muat ulang `proxy`.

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
| `no pg_hba.conf entry ... SSL off` | Koneksi ke DB tidak memakai TLS, padahal vm-data hanya menerima `hostssl` | Pastikan koneksi memakai TLS; lihat `docs/HARDENING.md` |
| Login selalu gagal | Dibuka lewat `http://` atau IP, padahal cookie `Secure` | Buka lewat `https://pemira-k3.eastasia.cloudapp.azure.com` |
| Login dijawab 429 | Terlalu banyak percobaan (batas Nginx per IP atau batas aplikasi per username) | Tunggu sekitar 1 menit |
| Port 5432 tidak terbuka dari vm-dmz | NSG Azure belum mengizinkan snet-dmz | Minta teman kelompok yang pegang NSG |
| Halaman 502 Bad Gateway | frontend atau backend belum jalan | `docker compose ... ps` lalu `logs` |

Perintah log: `docker compose -f docker-compose.prod.yml --env-file .env.prod logs --tail 100 <service>`.
