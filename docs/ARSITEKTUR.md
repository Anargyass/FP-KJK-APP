# Arsitektur Pemira

Ringkasnya: satu pintu masuk (Nginx), dua aplikasi di zona tengah (Next.js dan Rust), dan database di zona tertutup yang hanya bisa dihubungi backend.

## Gambaran sistem

```mermaid
flowchart LR
    U[Browser pengguna] -->|HTTP :8080| P

    subgraph dmz["Jaringan dmz"]
        P[proxy<br/>Nginx]
        F[frontend<br/>Next.js]
        B[backend<br/>Rust Axum]
    end

    subgraph data["Jaringan data (internal: true, tanpa internet)"]
        D[(db<br/>PostgreSQL 16)]
        M[migrate<br/>sekali jalan]
    end

    P -->|/| F
    P -->|/api/| B
    B -->|SQL, role pemira_app| D
    M -->|SQL, role pemira_migrate| D
```

| Service | Image | Tugas | Jaringan |
|---|---|---|---|
| `proxy` | `nginx:1.27-alpine` | Satu-satunya port yang dibuka ke laptop. Membagi `/` ke frontend dan `/api/` ke backend, menambah security header, membatasi ukuran request | dmz |
| `frontend` | build `./frontend` | Halaman web (login, MFA, surat suara, panitia, hasil) | dmz |
| `backend` | `pemira-backend:local` | API, login, MFA, aturan pemilu, log JSON | dmz + data |
| `db` | `postgres:16-alpine` | Menyimpan akun, sesi, kandidat, suara | data |
| `migrate` | `pemira-backend:local` | Membuat tabel (`migrate`) dan mengisi akun demo (`seed`). Tidak ikut `up` (profile `migrasi`) | data |

Alur satu suara: browser → proxy → backend → cek sesi dan role → simpan suara + tandai `sudah_memilih` dalam satu transaksi → kembalikan kode tanda terima.

## Kenapa Docker

"Jalan di semua laptop" memang salah satu manfaatnya, tapi di proyek ini Docker juga dipakai untuk **memisahkan ruang**.

Analogi gedung:

| Gedung | Di Pemira |
|---|---|
| Satpam di pintu depan | `proxy` (Nginx). Tamu hanya boleh lewat sini |
| Ruang tamu / loket | `frontend` dan `backend` di lorong `dmz` |
| Brankas di ruang belakang | `db` di lorong `data` yang tidak punya pintu ke luar |
| Kunci brankas | Hanya `backend` (dan petugas `migrate`) yang memegang |
| Cetak biru gedung | `docker-compose.yml`: siapa di ruang mana, pintu mana yang ada |

Akibatnya:
- Kalau proxy atau frontend dibobol, penyerang **tidak punya jalur jaringan** ke database.
- Database tidak bisa mengirim data ke internet karena jaringan `data` bersifat `internal: true`.
- Seluruh susunan ini bisa dibangun ulang dengan satu perintah, sama di laptop mana pun dan nanti di VM Azure.

## Database

PostgreSQL 16. Skema ada di `backend/migrations/`.

| Tabel | Isi | Catatan keamanan |
|---|---|---|
| `users` | username, nama, `password_hash`, role (`pemilih`/`panitia`/`pengawas`), `totp_secret_enc` + `totp_nonce`, `sudah_memilih` | Password di-hash Argon2. Secret MFA dienkripsi AES-GCM |
| `sessions` | `id_hash`, user_id, `mfa_ok`, `expires_at` | Yang disimpan hanya hash ID sesi, bukan ID aslinya |
| `candidates` | nomor urut, nama + prodi ketua dan wakil, visi | Diisi lewat seed |
| `ballots` | `id` (uuid) dan `kandidat_id` saja | **Tidak ada user_id dan waktu**, jadi suara tidak bisa dilacak ke pemilih |
| `tanda_terima` | kode tanda terima | Terpisah dari `ballots` |
| `pemilihan` | satu baris: `status` (`draft`/`dibuka`/`ditutup`), `dibuka_at`, `ditutup_at` | Aturan buka/tutup dicek backend |
| `v_hasil` (view) | jumlah suara per kandidat | Hanya dibaca setelah status `ditutup` |

### Tiga role database

| Role | Dipakai untuk | Hak |
|---|---|---|
| superuser | setup awal container | Membuat dua role di bawah (`deploy/db/00-roles.sh`) |
| `pemira_migrate` | `migrate` dan `seed` | Membuat tabel dan mengisi data awal |
| `pemira_app` | backend saat berjalan | Hanya yang perlu (lihat `0003_grant.sql`, diperketat `0004` dan `0005`) |

Hak `pemira_app` sengaja sempit:
- `users`: SELECT kolom yang dipakai saja, dan UPDATE **hanya** kolom `sudah_memilih` (migrasi `0004`).
- `ballots`: **INSERT saja**. Aplikasi tidak bisa membaca, mengubah, atau menghapus suara satu per satu.
- `pemilihan`: SELECT dan UPDATE kolom status/waktu.
- `v_hasil`: SELECT. Hasil hanya dibaca lewat view ini.
- `candidates`: **SELECT saja** (migrasi `0005`). Kandidat diisi lewat seed oleh `pemira_migrate`.
- `sessions`, `tanda_terima`: sesuai kebutuhan fitur.

## Lapisan keamanan

| Lapisan | Yang sudah ada | Di mana |
|---|---|---|
| Jaringan | Zona `dmz` dan `data`, db tanpa akses keluar, hanya proxy yang membuka port | `docker-compose.yml` |
| Proxy | Security header (`nosniff`, `X-Frame-Options: DENY`, Referrer-Policy), batas body 1 MB (8 KB untuk `/api/`) | `deploy/nginx/default.conf` |
| Halaman web | Content-Security-Policy | `frontend/next.config.ts` |
| Login | Password Argon2, pesan gagal sama untuk username salah atau password salah; maksimal 5 percobaan per menit per username (429) | backend |
| MFA | TOTP wajib untuk panitia dan pengawas; 5 kali salah = sesi dihapus; satu kode hanya sekali pakai | backend |
| Sesi | Cookie `HttpOnly`, `SameSite=Strict`, `Secure` (`COOKIE_SECURE=true` di produksi HTTPS); pemilih 15 menit, admin 30 menit setelah MFA | backend + `.env.prod` |
| Hak akses | Cek role di setiap endpoint; hasil hanya tampil setelah ditutup | backend |
| Pemilu | Satu orang satu suara (transaksi + kolom `sudah_memilih`), suara anonim | backend + skema |
| Panitia | Export daftar hadir maksimal 1x per menit (429); aksi panitia wajib `Content-Type: JSON` (415) | backend |
| Database | Role terpisah, hak minimum, `ballots` INSERT-only, wajib TLS (`hostssl`), `CONNECTION LIMIT 20` untuk `pemira_app`, backup `pg_dump` | migrasi + `vm-data` |
| Log | Log JSON ke stdout: `login_sukses`, `login_gagal`, `mfa_gagal`, `akses_ditolak`, `suara_masuk` (tanpa pilihan kandidat), `aksi_panitia` | backend |
| Host & SSH | Login `root` dan password dimatikan, `MaxAuthTries 3`, hanya SSH key, `ufw` inbound ketat + `fail2ban` (`sshd`), paket OS ter-update | `vm-dmz` & `vm-data` (`deploy/hardening/`) |
| Deteksi host | `auditd` memantau `/etc/cron*` + `/var/spool/cron/crontabs` (`cron_mod`) dan `curl`/`wget` (`tool_download`) | `vm-dmz` & `vm-data` (`docs/HARDENING.md`) |

### Belum ada (bagian anggota kelompok / tahap Azure)

- Deploy ke Azure: VNet, NSG, VM.
- WAF: Nginx + ModSecurity + OWASP CRS (slot sudah disiapkan di konfigurasi Nginx).
- Batas percobaan per IP (rencana di Nginx/WAF). Penghitung batas di aplikasi tersimpan di memori dan kembali nol saat backend restart.
- Pembatasan koneksi keluar final (`ufw` & `NSG outbound` `vm-data`, dipasang setelah Azure Monitor Agent aktif).
- Log Analytics dan alert.
- Lockout akun dan CRUD kandidat **dibuang atas keputusan tim** (pemangkasan scope).
