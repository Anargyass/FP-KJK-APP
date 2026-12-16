# Pemira: e-Voting Kampus (Triple S)

Aplikasi e-voting pemilu BEM untuk tugas **Secure Service Stack** di Azure.
Pemilih login, memilih **sekali**, lalu mendapat kode tanda terima. Hasil hanya bisa dilihat pengawas setelah voting ditutup.

- Backend: Rust (Axum + sqlx + PostgreSQL)
- Frontend: Next.js + TypeScript
- Jalan lokal: Docker Compose
- Produksi (Azure): **https://pemira-k3.eastasia.cloudapp.azure.com** (dua VM, WAF + HTTPS). Langkahnya di [docs/DEPLOY-AZURE.md](docs/DEPLOY-AZURE.md).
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
├─ docker-compose.yml      ← layanan dan jaringan lokal (dmz, data)
├─ docker-compose.prod.yml ← layanan produksi di vm-dmz (proxy WAF, frontend, backend, migrate)
├─ .env.example           ← contoh pengaturan lokal (nilai palsu)
├─ .env.prod.example      ← contoh pengaturan produksi (nilai palsu)
├─ backend/               ← aplikasi Rust (tim aplikasi)
├─ frontend/              ← aplikasi Next.js (tim aplikasi)
└─ deploy/
   ├─ nginx/default.conf  ← proxy lokal: rute / dan /api/, security headers
   ├─ nginx/waf/          ← proxy produksi: ModSecurity + OWASP CRS, HTTPS, rate limit login
   ├─ db/                 ← skrip init lokal: 00-roles.sh (role migrasi dan aplikasi)
   ├─ vm-data/            ← skrip pasang PostgreSQL di vm-data
   ├─ vm-dmz/             ← skrip pasang Docker di vm-dmz
   ├─ azure/              ← panduan pembuatan infrastruktur Azure
   └─ hardening/          ← skrip hardening SSH & aturan auditd untuk vm-dmz dan vm-data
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
| Azure: VNet, NSG, VM | Anggota kelompok | Selesai. Panduan di `deploy/azure/PANDUAN-AZURE.md` |
| WAF: Nginx + ModSecurity + OWASP CRS, HTTPS | Anggota kelompok | Aktif, termasuk HSTS. Konfigurasi di `deploy/nginx/waf/` |
| VM database, zona data, grant final | Anggota kelompok | Selesai. Skrip di `deploy/vm-data/` |
| Hardening host dan auditd | Anggota kelompok | Selesai. Skrip di `deploy/hardening/`, panduan di `docs/HARDENING.md` |
| Log Analytics dan alert | Anggota kelompok | Aktif: workspace `law-pemira`, 10 alert rule, workbook `wb-pemira-cctv`, dashboard lokal di `soc-dashboard/`. Laporan di `docs/LAPORAN-LOG-ALERT.md` |

## Akun demo

Seed membuat 12 akun dan 3 pasangan kandidat. **Password tidak disimpan di repo**: setiap seed membuat password acak baru dan mencetaknya sekali di terminal.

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

## Laporan keamanan

Audit menyeluruh terakhir: **16 Desember 2026**, pada versi produksi `sha-55c2cde`. Kesimpulan: tidak ada celah berat. Pengujian dilakukan langsung ke server produksi dan lewat 55 tes otomatis backend.

### Yang sudah diuji dan lolos

| Lapisan | Kontrol | Bukti |
|---|---|---|
| Jaringan | Hanya port 22, 80, 443 terbuka. Database hanya mendengar di jaringan internal `10.10.2.4` dan hanya menerima `hostssl` dari `10.10.1.4` | `ss -ltnp` dan `pg_hba.conf` di vm-data |
| HTTPS | TLS 1.2 dan 1.3 saja (TLS 1.1 ditolak), HSTS 1 tahun, sertifikat berlaku sampai 13 Mar 2027 | `curl -I`, uji TLS 1.1 |
| WAF | Percobaan XSS dan SQL injection diblokir (403) oleh ModSecurity + OWASP CRS | `curl` dengan payload uji |
| Header | CSP, `X-Frame-Options: DENY`, `nosniff`, `Referrer-Policy`, `X-Robots-Tag` | `curl -I` |
| Login | Password argon2id, pesan gagal seragam (tidak membocorkan username), batas percobaan per username + IP dan per akun | `backend/tests/auth.rs` |
| MFA | TOTP wajib untuk panitia dan pengawas, kode sekali pakai, secret terenkripsi AES-256, batas tebakan per sesi dan per akun | `backend/tests/admin.rs`, `backend/tests/skema.rs` |
| Sesi | Cookie `HttpOnly`, `Secure`, `SameSite=Strict`. Token baru setelah MFA. Database hanya menyimpan hash token | `backend/tests/auth.rs` |
| Surat suara | Tabel `ballots` hanya bisa ditambah (INSERT), tanpa kolom pemilih dan waktu. Akun aplikasi tidak bisa membacanya, membuat tabel, atau menghapus tabel | [docs/database/](docs/database/README.md) dan bukti screenshot |
| NSG vm-dmz | Masuk hanya port 80 dan 443 dari Internet, port 22 hanya dari daftar IP anggota kelompok. Sisanya ditolak `DenyAllInBound` | Screenshot *Inbound security rules* di portal Azure, 17 Des 2026 |
| NSG vm-data | Masuk hanya port 5432 dan 22 dari subnet dmz `10.10.1.0/24`. Aturan `Deny-VNet-Lain` (prioritas 4000) menimpa izin bawaan antar-VNet, jadi port lain tertutup walau dari dalam VNet. Tidak ada aturan dari Internet | Screenshot *Inbound security rules* di portal Azure, 17 Des 2026 |
| Host | SSH hanya dengan kunci, root tidak bisa login, X11 mati, fail2ban, auditd, update keamanan otomatis (0 tertunda) | `sshd -T`, `apt list --upgradable` |
| Ekspor | Perlindungan CSV injection, satu ekspor per menit per panitia | `backend/src/routes/panitia.rs` (`sel_csv_aman`), `backend/tests/admin.rs` |
| Pemantauan | Log aplikasi, WAF, database, dan syslog masuk Log Analytics dengan 10 alert | [docs/LAPORAN-LOG-ALERT.md](docs/LAPORAN-LOG-ALERT.md) |
| Dependensi | `pnpm audit`: 0 kerentanan | `corepack pnpm audit` |

### Temuan yang sudah diperbaiki (16 Des 2026)

| Temuan | Risiko | Perbaikan |
|---|---|---|
| Batas login hanya per username | Orang iseng bisa sengaja salah password berulang untuk mengunci akun pemilih tertentu | Batas 5 kali per menit dihitung per **username + IP**. Ditambah batas total 20 kali per menit per username dari semua IP |
| Batas login Nginx 10 per menit per IP tanpa toleransi lonjakan | Pemilih di WiFi kampus berbagi satu IP, sebagian bisa ditolak (429) | 30 per menit per IP dengan toleransi lonjakan 20 permintaan. Batas ketat dipindah ke backend |
| Tebakan MFA bisa dikalikan dengan login ulang | Penyerang yang tahu password bisa mencoba sekitar 25 kode per menit | Batas 10 tebakan per 15 menit per akun, tidak ikut baru saat login ulang |
| Versi Nginx terlihat di port 80 | Penyerang tahu versi persis untuk mencari celah | `server_tokens off` untuk semua blok server |

### Risiko yang diterima atau ditunda

| Risiko | Status |
|---|---|
| Fitur reset voting aktif di produksi (`IZINKAN_RESET=true`) | Sengaja untuk simulasi. **Wajib dimatikan** dan hak `EXECUTE` fungsi reset dicabut sebelum pemilihan sungguhan |
| Kerahasiaan suara dari orang dalam: admin server yang mencocokkan waktu log `suara_masuk` dengan urutan baris di database secara teori bisa menebak pilihan | Keterbatasan desain. Akses ke kedua sumber dibatasi ke admin. Mitigasi lanjutan: acak urutan penyimpanan suara atau tunda pencatatan log |
| CSP masih mengizinkan `unsafe-inline` untuk script | Dibutuhkan Next.js. Risiko rendah karena tidak ada input pengguna yang dirender sebagai HTML |
| Peringatan portal Azure pada `Deny-VNet-Lain`: aturan ini menolak lalu lintas dari `AzureLoadBalancer` dan antar-VNet | Diterima. Tidak ada load balancer dan vm-data tidak punya IP publik. Pengiriman log (keluar) tidak terpengaruh, terbukti heartbeat dan log vm-data tetap masuk Log Analytics |
| Daftar IP SSH di NSG vm-dmz bisa usang bila IP anggota berganti | Perbarui saat ada anggota yang tidak bisa SSH. Hapus IP yang sudah tidak dipakai |
| `cargo audit` untuk dependensi backend | Belum diperiksa di audit ini |

## Dokumentasi

| File | Isi |
|---|---|
| [docs/PANDUAN-PENGGUNA.md](docs/PANDUAN-PENGGUNA.md) | Cara pakai untuk pemilih, panitia, pengawas, dengan gambar |
| [docs/ARSITEKTUR.md](docs/ARSITEKTUR.md) | Diagram sistem, fungsi Docker, database, lapisan keamanan |
| [docs/RANCANGAN.md](docs/RANCANGAN.md) | Rancangan awal sistem dan keputusan desain |
| [docs/KONTRAK-API.md](docs/KONTRAK-API.md) | Daftar endpoint, format request/response, kode error, log |
| [docs/PENJELASAN-BE.md](docs/PENJELASAN-BE.md) | Penjelasan kode backend |
| [docs/PENJELASAN-FE.md](docs/PENJELASAN-FE.md) | Penjelasan kode frontend |
| [docs/DEPLOY-AZURE.md](docs/DEPLOY-AZURE.md) | Langkah deploy ke Azure, update versi, rollback, troubleshooting |
| [docs/PENJELASAN-DEPLOY.md](docs/PENJELASAN-DEPLOY.md) | Penjelasan deploy untuk demo, kartu tanya-jawab, status pekerjaan |
| [deploy/azure/PANDUAN-AZURE.md](deploy/azure/PANDUAN-AZURE.md) | Panduan membuat VNet, NSG, dan VM di Azure |
| [docs/HARDENING.md](docs/HARDENING.md) | Hardening SSH, auditd, firewall, fail2ban, backup, TLS database, bukti uji |
| [tools/totp.mjs](tools/totp.mjs) | Pembuat kode MFA untuk demo |
| [Keamanan Database](docs/database/README.md) | Instalasi PostgreSQL, hardening, matriks hak akses, verifikasi permission, dan bukti pengujian Data Grab |

## Catatan teknis

- Rust dibuild di dalam Docker karena laptop Windows belum memiliki linker MSVC. Jangan memasang toolchain baru hanya untuk ini.

## Kontribusi

- Kerjakan di branch sendiri (mis. `be/...`, `fe/...`, `devops/...`). Jangan commit ke `main`.
- Jangan commit `.env` atau rahasia apa pun.
