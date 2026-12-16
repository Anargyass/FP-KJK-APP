# Penjelasan dashboard SOC

## 1. Fungsi tiap file

| File | Isinya |
| --- | --- |
| `server.mjs` | Titik masuk. Membaca `.env.local`, memilih data contoh atau Azure, lalu menyalakan server di 127.0.0.1. |
| `lib/http.mjs` | Server web kecil: menyajikan halaman, endpoint `/api/panel/:nama`, header keamanan, dan cache 30 detik. |
| `lib/panel.mjs` | Daftar panel dan rentang yang boleh, kueri KQL (bahasa kueri Log Analytics), dan pengolah hasilnya menjadi angka atau baris tabel. |
| `lib/azure.mjs` | Minta token ke Azure, kirim kueri ke Log Analytics, ubah error jadi pesan yang bisa dibaca. |
| `lib/demo.mjs` | Data contoh dengan bentuk yang sama persis dengan jawaban Azure. |
| `public/index.html` | Kerangka halaman: sidebar, ringkasan, enam panel. |
| `public/gaya.css` | Tampilan. Semua warna dan font ada di `:root`, diambil dari situs Pemira. |
| `public/app.js` | Mengambil data tiap panel, menggambar grafik (SVG) dan tabel, mengatur rentang dan penyegaran otomatis. |
| `public/fonts/` | Font Barlow disimpan lokal, jadi halaman tidak memuat apa pun dari luar. |
| `test/*.test.mjs` | 22 tes dengan `node:test` (penguji bawaan Node). |
| `.env.example` | Contoh isi `.env.local`, tanpa nilai asli. |

## 2. Alur data: klik "7 hari"

```mermaid
flowchart TD
  A[Klik 7 hari] --> B["app.js: fetch /api/panel/login?rentang=7d"]
  B --> C{"http.mjs: panel dan rentang ada di daftar?"}
  C -- tidak --> D[400, Azure tidak dipanggil]
  C -- ya --> E{Ada di cache 30 detik?}
  E -- ya --> H[panel.mjs olah hasilnya]
  E -- tidak --> F["panel.mjs: ambil KQL tetap untuk login + ago(7d)"]
  F --> G["azure.mjs: token + kirim ke Log Analytics"]
  G --> H
  H --> I[JSON angka per 6 jam]
  I --> J[app.js menggambar grafik batang]
```

## 3. Pertanyaan yang mungkin ditanya

- **Bisakah orang menyisipkan kueri sendiri?** Tidak. Teks dari browser hanya dipakai untuk memilih kunci di objek `RENTANG` dan `KUERI`. Teks itu tidak pernah masuk ke KQL.
- **Token Azure disimpan di mana?** Hanya di memori server. Browser hanya menerima hasil yang sudah diolah.
- **Kenapa perlu server, tidak langsung dari browser?** Kalau langsung, token harus ada di browser dan siapa pun yang membuka DevTools bisa mengambilnya.
- **Kenapa cache 30 detik?** Halaman menyegarkan tiap 30 detik. Cache mencegah beberapa tab menembak Azure berkali-kali untuk jawaban yang sama.
- **Kenapa cek header `Host`?** Untuk menahan DNS rebinding, yaitu situs jahat yang membuat namanya mengarah ke 127.0.0.1 supaya bisa membaca dashboard.
- **Bagaimana tahu VM online?** Dari tabel `Heartbeat`: kalau laporan terakhir kurang dari 5 menit, statusnya ONLINE.
- **Kalau satu panel gagal?** Tiap panel mengambil datanya sendiri, jadi hanya panel itu yang menampilkan pesan error.

## 4. Kalau mau mengubah X

| Mau mengubah | Buka |
| --- | --- |
| Kueri sebuah panel | `lib/panel.mjs` baris 15 (`KUERI`) |
| Lebar batang waktu (5 menit, 30 menit, 6 jam) | `lib/panel.mjs` baris 5 (`RENTANG`) |
| Batas VM dianggap offline | `lib/panel.mjs` baris 19 (`ago(5m)`) |
| Jumlah baris tabel kejadian | `lib/panel.mjs` baris 36, 41, 49 (`take 20`) dan baris 169 (`slice`) |
| Pesan "belum punya akses" | `lib/azure.mjs` baris 9 |
| Warna atau font | `public/gaya.css` bagian `:root` paling atas |
| Data contoh | `lib/demo.mjs` |

## 5. Cara demo

1. `npm run demo`, buka http://127.0.0.1:4500.
2. Tunjuk empat angka ringkasan dan dua cap ONLINE.
3. Ganti rentang ke 1 jam lalu 7 hari, grafik ikut berubah.
4. Tunjuk baris kuning "Reset voting" di Kejadian keamanan.
5. Buka `http://127.0.0.1:4500/api/panel/login?rentang=apa-saja` untuk menunjukkan input di luar daftar ditolak.
6. Kecilkan jendela sampai sidebar berubah jadi tombol menu.
