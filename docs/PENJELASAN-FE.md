# Penjelasan frontend Pemira

**Ringkas:** F1 (branch `fe/login`) membuat login pemilih dan kerangka bilik. F2 (branch `fe/surat-suara`) menambah surat suara (coblos, lipat, masukkan kotak), tanda terima, dan layar "sudah memilih". F3 (branch `fe/admin`) menambah kode MFA, meja panitia, dan hasil. Endpoint F3 awalnya diuji dengan **mock** (tiruan) di `frontend/mock/server.mjs`. Sekarang semua halaman tersambung ke backend Rust asli (Docker Compose lokal dan Azure); mock hanya dipakai saat `pnpm dev`.

## 1. Fungsi tiap file (`frontend/`)
| File | Fungsi |
|---|---|
| `lib/api.ts` | Satu-satunya pemanggil `/api`. `pesanError` mengubah error jadi teks aman untuk pengguna. |
| `lib/types.ts` | Bentuk data persis seperti `KONTRAK-API.md`. |
| `lib/rute.ts` | Menentukan halaman awal menurut peran. |
| `lib/useSesi.ts` | Mengecek "siapa aku" (`/auth/me`), mengambil data pemilihan, dan logout. |
| `app/page.tsx` | `/` hanya mengarahkan. |
| `app/login/page.tsx` | Form "Daftar hadir TPS". |
| `app/surat-suara/page.tsx` | Surat suara: buka, cari, coblos, lipat, kirim; juga layar draft, ditutup, dan sudah memilih. |
| `app/tanda-terima/page.tsx` | Menampilkan kode sekali, salin, cek kode, keluar. Tidak menerima data pilihan. |
| `components/KartuKandidat.tsx` | Satu kolom pasangan (nomor, inisial, nama, prodi, visi). Bentuknya sama untuk semua. |
| `components/Konfirmasi.tsx`, `CapJari.tsx` | Layar "Masukkan ke kotak?" dan gambar cap kelingking. |
| `lib/surat.ts` | Inisial, nomor dua angka, lama animasi (0 bila gerak dikurangi). |
| `app/mfa/page.tsx` | Isi kode 6 angka untuk panitia dan pengawas. |
| `app/panitia/page.tsx` | Status, partisipasi, buka/tutup voting, unduh data pemilih, daftar pasangan (hanya baca). |
| `app/hasil/page.tsx` | Partisipasi dan jumlah suara per pasangan (setelah ditutup). Pengawas hanya punya halaman ini. |
| `components/MejaShell.tsx`, `Partisipasi.tsx` | Kerangka menu samping/hamburger, dan baris "X / Y sudah memilih". |
| `lib/panel.ts` | Menentukan tombol buka/tutup mana yang aktif beserta alasannya. |
| `app/layout.tsx`, `app/globals.css`, `app/fonts/` | Font lokal dan seluruh warna. |
| `components/AppShell.tsx`, `ErrorAlert.tsx` | Header bilik dan kotak pesan error. |
| `next.config.ts` | Header CSP; saat `pnpm dev` meneruskan `/api` ke mock. |
| `Dockerfile` | Image untuk service `frontend` di compose. |
| `mock/server.mjs` | API tiruan. Tidak ikut image. |

## 2. Alur data: klik "Masuk ke bilik"
`login/page.tsx` → `api("/auth/login", {username, password})` → Nginx (`/api/`) → backend Rust (saat `pnpm dev`: mock) → jawaban + cookie `pemira_sesi` → `tujuanSesi` → `/surat-suara` → `useSesi` memanggil `/auth/me` dan `/pemilihan` → header menampilkan nama.

### Alur data: klik "Masukkan ke kotak suara"
`surat-suara/page.tsx` (`kirim`) → `api("/suara", {kandidat_id})` → Nginx → backend Rust (cek sesi, status, belum memilih; saat `pnpm dev`: mock) → `{kode_tanda_terima}` → disimpan sementara di `sessionStorage` → `/tanda-terima` membacanya sekali lalu menghapusnya.

### Alur data: panitia klik "Tutup voting"
`panitia/page.tsx` membuka dialog konfirmasi → `ubahStatus("tutup")` → `api("/panitia/pemilihan/tutup", {})` → Nginx → backend Rust (cek peran, MFA, status; saat `pnpm dev`: mock) → halaman memuat ulang status → cap menjadi "ditutup", kedua tombol mati dengan alasan.

## 3. Pertanyaan yang mungkin ditanya juri
- **Kenapa panitia perlu kode 6 angka?** Itu MFA (lapis masuk kedua): password yang bocor saja tidak cukup. Lima kali salah, sesi dihapus dan harus login ulang.
- **Kalau tombol dibuat aktif lewat DevTools?** Tombol mati hanya petunjuk. Backend yang menolak permintaan dari peran atau status yang salah.
- **Kenapa unduhan data pemilih dibatasi?** Supaya data tidak bisa disedot berulang. Pembatasnya di backend (429), frontend hanya menampilkan pesannya.
- **Kenapa hasil disembunyikan sebelum ditutup?** Supaya angka sementara tidak mempengaruhi pemilih. Frontend tidak memintanya, dan backend wajib menolaknya.
- **Bisakah orang memilih dua kali?** Tombolnya hilang setelah memilih, tetapi penjaga sebenarnya adalah backend (409 `SUDAH_MEMILIH`). Frontend hanya menampilkannya.
- **Kenapa tanda terima tidak menampilkan pilihan?** Supaya tidak bisa dipakai sebagai bukti jual beli suara.
- **Kalau internet putus saat mengirim?** Aplikasi bertanya dulu ke server apakah suara sudah masuk, baru menawarkan kirim lagi.
- **Apakah ada pasangan yang diuntungkan tampilannya?** Tidak: lebar, tinggi, warna sama, urut nomor. Pencarian hanya meredupkan, tidak mengubah urutan.
- **Di mana token disimpan?** Di cookie `HttpOnly`, jadi JavaScript tidak bisa membacanya. Frontend tidak menyimpan token.
- **Kalau pengguna mengetik `/panitia` langsung?** Frontend hanya mengarahkan. Yang menjaga hak akses adalah backend.
- **Kenapa pesan login gagal selalu sama?** Supaya orang tidak bisa menebak NIM mana yang terdaftar.
- **Apa itu CSP di sini?** Aturan browser: halaman hanya boleh memuat file dan memanggil server dari alamatnya sendiri. Skrip `inline` masih diizinkan karena dibutuhkan Next.js; itu batas yang perlu disebut jujur.
- **Kenapa font disimpan di repo?** Supaya browser pemilih tidak menghubungi pihak ketiga.

## 4. Kalau mau mengubah...
- Pesan validasi login: `app/login/page.tsx` baris 22-23.
- Halaman tujuan per peran: `lib/rute.ts` baris 5-7.
- Teks error umum: `lib/api.ts` mulai baris 52 (`pesanError`).
- Warna: `app/globals.css`, blok `:root` di atas.
- Pengiriman suara: `app/surat-suara/page.tsx` baris 67; penanganan gagal baris 76.
- Lama animasi lipat: `app/surat-suara/page.tsx` baris 64.
- Aturan tombol buka/tutup dan alasannya: `lib/panel.ts` baris 4-16.
- Pesan batas unduhan (429): `app/panitia/page.tsx` baris 66.
- Menu panitia/pengawas di halaman hasil: `app/hasil/page.tsx` baris 50-58.
- Batas posisi lubang coblos: `lib/surat.ts` baris 27-31.
- Siapa boleh membuka halaman: `lib/useSesi.ts` baris 11-12.
- Penghapusan kode setelah tampil: `app/tanda-terima/page.tsx` baris 26.
- Batas tunggu server (15 detik): `lib/api.ts` baris 40.
- Susunan kolom surat suara: `app/globals.css` baris 85.

## 5. Cara mencoba dan menjelaskan saat demo
- Tanpa Docker: di `frontend/`, jalankan `pnpm install`, lalu `pnpm mock` dan `pnpm dev` di dua terminal. Buka `http://localhost:3000`.
- Akun **mock**: `13520001` / `mock-pemilih`, `panitia` / `mock-panitia`, `pengawas` / `mock-pengawas`, kode MFA `123456`.
- Urutan demo: password salah (pesan seragam) → password benar → Buka surat suara → coblos → Lipat → Masukkan ke kotak → salin dan cek kode → masuk lagi, muncul "Kamu sudah memilih".
- Mengulang demo: jalankan ulang `pnpm mock` (data mock hanya di memori). Layar draft/ditutup: set `MOCK_STATUS=draft` atau `ditutup`.
- Demo F3 (`MOCK_STATUS=draft`): login panitia → kode salah sekali → kode benar → Buka voting → Unduh data pemilih dua kali (kedua ditolak) → Tutup voting → menu Hasil. Lalu login pengawas: hanya Partisipasi dan Hasil, tanpa tombol aksi.
