# Panduan Pengguna Pemira BEM 2026

Aplikasi pemungutan suara online untuk memilih Ketua dan Wakil Ketua BEM. Panduan ini untuk tiga jenis pengguna: **pemilih**, **panitia**, dan **pengawas**.

> Nama paslon, angka, dan kode di gambar adalah contoh data uji.

## Ringkasan alur

```mermaid
flowchart LR
  A[Panitia: Buka voting] --> B[Pemilih: coblos]
  B --> C[Panitia: Tutup voting]
  C --> D[Panitia / Pengawas: lihat Hasil]
```

| Peran | Bisa apa | Perlu kode MFA? |
|---|---|---|
| Pemilih | Mencoblos satu kali, menyimpan dan mengecek kode tanda terima | Tidak |
| Panitia | Buka/tutup voting, lihat partisipasi, unduh daftar hadir, lihat hasil | Ya |
| Pengawas | Lihat partisipasi dan hasil saja | Ya |

Status voting selalu salah satu dari tiga ini:

| Status | Artinya |
|---|---|
| **draft** | Voting belum dibuka. Pemilih belum bisa mencoblos. |
| **dibuka** | Pemilih bisa mencoblos. |
| **ditutup** | Tidak ada suara lagi yang bisa masuk. Hasil bisa dilihat. Tidak bisa dibuka ulang. |

---

## 1. Pemilih

### 1.1 Masuk

1. Buka alamat web Pemira.
2. Isi **NIM** dan **password** yang diberikan panitia.
3. Klik **Masuk ke bilik**.

![Halaman masuk](gambar/login-desktop.png)

Kalau NIM atau password salah, muncul pesan dan kamu bisa mencoba lagi. Pesan yang sama dipakai untuk NIM salah maupun password salah, demi keamanan.

### 1.2 Mencoblos

1. Baca semua pasangan calon di **surat suara**.
2. Ketuk kotak gambar paslon pilihanmu. Muncul tanda coblos dan tulisan **Tercoblos**.
3. Salah pilih? Ketuk paslon lain. Tanda coblos pindah.
4. Klik **Lipat surat suara**.

![Surat suara di HP](gambar/surat-suara-coblos-hp360.png)

Kolom **Cari pasangan calon** di atas bisa dipakai untuk mencari nama calon.

### 1.3 Memasukkan ke kotak suara

1. Periksa pilihanmu di kotak keterangan.
2. Masih ragu? Klik **Buka lagi** untuk kembali ke surat suara.
3. Sudah yakin? Klik **Masukkan ke kotak suara**.

**Pilihan tidak bisa diubah setelah dikirim.**

![Konfirmasi sebelum dikirim](gambar/konfirmasi-hp-360.png)

### 1.4 Tanda terima

Setelah suara masuk, muncul **kode tanda terima**.

- Kode ini **hanya ditampilkan sekali**. Klik **Salin kode** dan simpan.
- Kode **tidak memuat pilihanmu**. Kode hanya membuktikan bahwa suaramu sudah tercatat.
- Untuk mengecek, tempel kode di kolom **Cek kode tanda terima** lalu klik **Cek**. Jika benar, muncul "Kode tercatat".
- Klik **Selesai dan keluar bilik** untuk keluar.

![Tanda terima](gambar/tanda-terima-hp-390.png)

### 1.5 Kalau sudah memilih

Setiap akun hanya bisa memilih **satu kali**. Kalau masuk lagi, muncul pesan **Kamu sudah memilih**.

![Sudah memilih](gambar/sudah-memilih-hp-360.png)

---

## 2. Panitia

### 2.1 Masuk dengan MFA

Akun panitia dan pengawas dilindungi **MFA**, yaitu kode tambahan 6 angka dari aplikasi autentikator di HP (misalnya Google Authenticator), selain password.

1. Masuk dengan username dan password.
2. Muncul halaman **Cap kedua**. Ketik 6 angka dari aplikasi autentikator, lalu klik **Verifikasi**.
3. Kode berganti tiap 30 detik dan **hanya bisa dipakai sekali**. Kalau baru saja dipakai, tunggu kode berikutnya.
4. Salah 5 kali berturut-turut membuat sesi dihapus dan kamu kembali ke halaman masuk.

![Halaman MFA](gambar/mfa-kode-salah-desktop.png)

Sesi panitia berlaku 30 menit. Setelah itu kamu perlu masuk lagi.

### 2.2 Meja panitia

Halaman **Panel** berisi:

- **Status voting**: draft, dibuka, atau ditutup.
- **Partisipasi**: berapa pemilih yang sudah memilih dari total pemilih.
- Tiga tombol: **Buka voting**, **Tutup voting**, **Unduh data pemilih**.
- Daftar **pasangan calon** (hanya dilihat, tidak bisa diubah dari aplikasi).

Tombol yang tidak berlaku tampil nonaktif, dan alasannya tertulis di bawahnya.

![Meja panitia, status draft](gambar/panitia-draft-desktop.png)

### 2.3 Membuka voting

Saat status **draft**, klik **Buka voting**. Status berubah menjadi **dibuka** dan pemilih mulai bisa mencoblos.

### 2.4 Menutup voting

1. Saat status **dibuka**, klik **Tutup voting**.
2. Muncul pertanyaan **Tutup voting?** Klik **Ya, tutup voting** untuk melanjutkan atau **Batal**.

**Setelah ditutup, voting tidak bisa dibuka lagi.**

![Konfirmasi tutup voting](gambar/panitia-dialog-tutup-desktop.png)

### 2.5 Mengunduh data pemilih

Klik **Unduh data pemilih** untuk mengunduh file `daftar-hadir.csv` (bisa dibuka di Excel).

- Isinya hanya **username, nama, dan status sudah memilih**. **Pilihan pemilih tidak pernah ikut.**
- Hanya bisa **1 kali per menit**. Kalau terlalu cepat, muncul pesan "Data pemilih hanya bisa diunduh 1 kali per menit".
- Setiap unduhan tercatat di log keamanan.

### 2.6 Melihat hasil

Klik menu **Hasil**. Hasil hanya muncul setelah voting **ditutup**. Sebelum itu tertulis "Hasil belum tersedia".

![Halaman hasil](gambar/hasil-panitia-ditutup-desktop.png)

---

## 3. Pengawas

1. Masuk dengan username, password, lalu kode MFA (sama seperti panitia, lihat 2.1).
2. Pengawas melihat **Partisipasi** dan **Hasil**.
3. Pengawas **tidak punya tombol** buka, tutup, atau unduh.

![Tampilan pengawas](gambar/pengawas-hasil-desktop.png)

Di HP, menu ada di tombol garis tiga di pojok atas.

![Menu pengawas di HP](gambar/pengawas-menu-hp360.png)

---

## 4. Pertanyaan umum

| Pertanyaan | Jawaban |
|---|---|
| Apakah panitia bisa tahu saya memilih siapa? | Tidak. Suara disimpan tanpa nama dan tanpa waktu. Data pemilih hanya mencatat sudah atau belum memilih. |
| Kode tanda terima saya hilang. | Kode hanya tampil sekali dan tidak bisa ditampilkan ulang. Suaramu tetap tercatat. |
| Saya salah pilih setelah memasukkan ke kotak. | Tidak bisa diubah. Periksa baik-baik di langkah 1.3. |
| Muncul "Silakan masuk dulu". | Sesi habis atau kamu sudah keluar. Masuk lagi. |
| Kode MFA selalu salah. | Pastikan jam HP otomatis (sinkron), lalu pakai kode terbaru. |
| Tombol Buka/Tutup tidak bisa diklik. | Baca alasan di bawah tombol. Misalnya, tutup hanya bisa saat voting dibuka. |

---

## 5. Mencoba di laptop (demo lokal)

- Alamat demo: `http://localhost:8080` (bawaan `docker-compose.yml`). Cara menyalakan server ada di [README](../README.md), bagian "Cara menjalankan lokal".
- Akun demo dibuat otomatis oleh seed dan dicetak sekali di terminal. Jangan menaruh password atau kode MFA di laporan atau grup. Kode MFA bisa dibuat dengan `node tools/totp.mjs` (lihat bagian "Akun demo" di README).
- Urutan coba lengkap: panitia buka voting → beberapa pemilih mencoblos → panitia tutup voting → panitia/pengawas lihat hasil.
