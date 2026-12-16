# Dashboard SOC Pemira

Halaman pemantauan keamanan Pemira yang jalan di laptop sendiri. Datanya dibaca dari Log Analytics `law-pemira` (hanya baca), dan ada mode demo dengan data contoh.

Butuh: Node.js 24 (cek dengan `node -v`).

## 1. Coba dulu tanpa Azure (mode demo)

```bash
git fetch
git checkout fitur/soc-dashboard
cd soc-dashboard
npm install
npm run demo
```

Buka http://127.0.0.1:4500. Semua angka di mode ini data contoh. Berhenti dengan `Ctrl+C`.

## 2. Pakai data asli

1. **Ambil Workspace ID.** Buka [portal.azure.com](https://portal.azure.com), cari `law-pemira`, buka **Overview**, salin **Workspace ID** (bentuknya `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`).
2. **Buat file `.env.local`** di folder `soc-dashboard`:
   - PowerShell: `Copy-Item .env.example .env.local`
   - Mac atau Linux: `cp .env.example .env.local`
3. **Isi** baris `WORKSPACE_ID=` dengan ID tadi. File ini tidak ikut ke git.
4. **Login Azure.** Pilih salah satu:
   - Kalau Azure CLI sudah terpasang: jalankan `az login`.
   - Kalau tidak: langsung lanjut ke langkah 5. Jendela login Microsoft terbuka sendiri saat halaman dashboard dibuka.
5. **Jalankan** `npm start`, lalu buka http://127.0.0.1:4500.

Akunmu butuh peran **Log Analytics Reader** (atau Reader) pada `law-pemira`.

## Kalau ada masalah

| Yang tampil | Artinya | Yang dilakukan |
| --- | --- | --- |
| `WORKSPACE_ID belum diisi` | `.env.local` belum ada atau kosong | Ulangi langkah 2 dan 3 |
| Akun ini belum punya akses baca ke law-pemira | Login berhasil tapi perannya kurang | Minta peran Log Analytics Reader, lalu jalankan ulang |
| Login Azure belum berhasil | Belum login, atau jendela login ditutup | Jalankan `az login`, atau tunggu 1 menit lalu muat ulang |
| Workspace tidak ditemukan | Workspace ID salah salin | Salin ulang dari Overview |
| Azure menolak kueri panel ini | Tabel atau kolomnya tidak ada | Cek di portal (Logs) apakah `PemiraDocker_CL` dan `PemiraPostgres_CL` ada |
| Login di akun lain terus | Tenant yang dipakai keliru | Isi `TENANT_ID` di `.env.local` dengan Directory (tenant) ID |
| `EADDRINUSE` | Port 4500 dipakai program lain | Isi `PORT=4600` di `.env.local`, buka http://127.0.0.1:4600 |

## Aman dipakai karena

- Server hanya mendengarkan di `127.0.0.1`, jadi tidak bisa dibuka dari laptop lain.
- Kueri ditulis tetap di server (`lib/panel.mjs`). Browser hanya mengirim nama panel dan rentang waktu.
- Token Azure hanya ada di server, tidak dikirim ke browser dan tidak dicetak ke terminal.
- Dashboard hanya membaca. Tidak ada yang diubah di Azure atau di VM.

## Tes

```bash
npm test
```
