# Penjelasan: Backend Pemira

## Ringkasan
- **Sudah ada (`be/skema`, `be/auth`, `be/suara`, `be/admin`):** database 6 tabel, akun demo, enkripsi secret MFA, login, MFA panitia/pengawas, memilih, cek tanda terima, buka/tutup voting, partisipasi, hasil, dan export daftar hadir.
- **Sengaja TIDAK dibuat (keputusan user, ruang lingkup dipangkas):** `POST`/`PUT`/`DELETE /api/panitia/kandidat` (pasangan calon cukup dari seed), kunci akun/lockout login 15 menit (sebagai gantinya: batas 5 percobaan login per menit per username di backend, ditambah batas per IP di WAF dan alert), pendaftaran MFA lewat UI.
- **Tiga hal untuk demo:**
  - secret MFA tersimpan terenkripsi, bukan teks biasa;
  - tabel suara tidak punya kolom pemilih atau waktu;
  - akun database aplikasi hanya bisa menambah suara, tidak bisa membaca atau mengubahnya.
- **Cara tes:** `sh backend/uji.sh` (hanya butuh Docker).
- **Cara menyiapkan:** `docker compose --profile migrasi run --rm migrate migrate`, lalu `... migrate seed`. Seed hanya sekali; catat sandi dan URI yang tercetak.

---

# 1. Fungsi tiap file
| File (di `backend/`) | Fungsi |
|---|---|
| `src/main.rs` | Perintah `serve` (bawaan), `migrate`, `seed`, `healthcheck`. |
| `src/lib.rs` | Daftar route dan daftar migrasi yang ditanam ke program. |
| `src/config.rs` | Membaca environment; berhenti dengan pesan jelas bila ada yang salah. |
| `src/error.rs` | Bentuk error seragam `{ kode, message, errors }`. |
| `src/log.rs` | Log JSON satu baris, termasuk 6 event keamanan. |
| `src/routes/health.rs` | `/health`: bertanya `SELECT 1` ke database. |
| `src/seed.rs` | 1 panitia, 1 pengawas, 10 pemilih, 3 pasangan calon, 1 pemilihan. |
| `src/auth/password.rs` | Hash dan cek sandi (argon2id). |
| `src/auth/sesi.rs` | Membuat, mencari, menghapus sesi; menyusun cookie. |
| `src/auth/guard.rs` | Penjaga: `wajib_role` mengecek MFA lalu role. |
| `src/routes/auth.rs` | Login, verifikasi MFA, logout, `me`. |
| `src/routes/badan.rs` | Menolak body bukan JSON atau lebih dari 8 KB. |
| `src/routes/panitia.rs` | Buka dan tutup voting, export daftar hadir (CSV). |
| `src/routes/laporan.rs` | Partisipasi dan hasil. |
| `src/routes/pemilihan.rs` | Status pemilihan. |
| `src/routes/kandidat.rs` | Daftar dan cari pasangan calon. |
| `src/routes/suara.rs` | Transaksi memilih dan cek tanda terima. |
| `src/batas.rs` | Pembatas percobaan: cek kode, MFA, export. |
| `src/auth/mfa.rs` | Secret TOTP (kode 6 digit di aplikasi autentikator) dan cek kode. |
| `src/auth/rahasia.rs` | Enkripsi dan dekripsi secret TOTP. |
| `src/auth/acak.rs` | Sandi dan kode acak yang tidak bisa ditebak. |
| `migrations/0001-0003` | Tabel, view hasil, dan hak akses. |
| `tests/`, `uji.sh` | Uji ke PostgreSQL asli. |
| `Dockerfile` | Build dua tahap; jalan sebagai user biasa (uid 10001). |

# 2. Alur data
**Seed:** buat sandi acak → hash argon2id → (panitia/pengawas) buat secret TOTP → enkripsi → simpan → cetak sandi dan URI sekali. Semua dalam satu transaksi: gagal satu, batal semua.

**Health:** `GET /health` → `routes/health.rs` → `SELECT 1` → `200 {"status":"ok","db":"ok"}` atau `503 {"status":"error","db":"error"}`.

**Login:** form → `POST /api/auth/login` → cek bentuk data → cari user (query berparameter) → cek argon2 → buat token acak → simpan hash token di `sessions` → kirim cookie → frontend memanggil `GET /api/auth/me`.

**Request yang dijaga:** cookie → cari hash token yang belum kedaluwarsa → `wajib_role` → handler. Ditolak: 401 atau 403, dicatat `akses_ditolak`.

**MFA:** login panitia memberi sesi 5 menit yang belum boleh apa-apa → `POST /api/auth/mfa` kode 6 digit → server membuka kunci secret, mencocokkan kode → sesi lama dihapus, sesi baru 30 menit. Salah 5 kali: sesi dihapus, harus login ulang. Satu kode hanya bisa dipakai sekali, jadi bila login ulang tunggu kode berikutnya (maks. 30 detik).

**Buka/tutup:** tombol → endpoint → `wajib_role` (panitia) → satu `UPDATE` bersyarat status → log `aksi_panitia`. Dua klik bersamaan: hanya satu berhasil, sisanya 409.

**Export:** `GET /api/panitia/export` → hanya panitia → maks. 1 kali per menit → ambil 3 kolom pemilih → CSV → log `aksi_panitia` + `jumlah_baris`.

# 3. Enkripsi secret TOTP (bahasa sederhana)
Secret TOTP adalah "benih" kode 6 digit. Siapa pun yang tahu secret bisa membuat kodenya, jadi tidak boleh disimpan apa adanya.
- **Kotak berkunci:** secret dikunci dengan AES-256-GCM sebelum masuk database.
- **Kunci terpisah:** kuncinya `TOTP_ENC_KEY` di environment, tidak di database. Pencuri database hanya dapat deretan byte acak.
- **Nonce:** angka acak 12 byte per baris. Isi yang sama menghasilkan hasil kunci yang berbeda.
- **Label pemilik (AAD):** id user ikut disegel. Bila isi baris panitia disalin ke baris lain, kotaknya gagal dibuka.
- **Segel:** satu byte saja diubah, dekripsi gagal.

**Mengapa enkripsi, bukan hash?** Server harus membaca secret asli untuk menghitung kode. Hash tidak bisa dibalik.

# 4. Hak akses database
| Akun | Dipakai oleh | Bisa |
|---|---|---|
| `pemira_migrate` | `migrate`, `seed` | pemilik tabel |
| `pemira_app` | server | hanya yang tertulis di `0003_grant.sql` |

`pemira_app` pada `ballots` hanya bisa `INSERT`. Jumlah suara dibaca lewat `v_hasil`, yang kosong sampai pemilihan ditutup.

# 5. Transaksi suara (bahasa sederhana)
**Transaksi** = sekelompok langkah yang berhasil semua atau batal semua. Seperti transfer bank: tidak boleh uang keluar tapi tidak sampai.

Di `catat_suara` (`src/routes/suara.rs`):
1. Cek voting sedang dibuka, sambil "menahan" statusnya supaya tidak ditutup di tengah jalan.
2. Cek kandidatnya ada.
3. Tandai "sudah memilih", **hanya bila sebelumnya belum**.
4. Masukkan suara ke `ballots` (hanya nomor kandidat).
5. Masukkan kode ke `tanda_terima` (hanya kode).
6. Simpan permanen (commit).

**Klik dua kali bersamaan?** Langkah 3 hanya bisa dilakukan satu per satu oleh database. Request kedua menunggu, lalu melihat tandanya sudah ada, dan ditolak (409).

**Gagal di tengah?** Semua dibatalkan. Tidak ada pemilih "sudah memilih" tanpa suara, atau suara tanpa penanda.

**Cari kandidat dan SQL injection:** teks cari dikirim sebagai parameter `$1`, terpisah dari perintah SQL. `' OR 1=1--` hanya dianggap nama yang dicari, hasilnya kosong.

# 6. Pertanyaan yang mungkin ditanya
- **Kenapa argon2id, bukan SHA-256?** SHA-256 terlalu cepat sehingga mudah ditebak massal. Argon2id sengaja lambat dan boros memori.
- **Apa itu salt?** Angka acak per sandi. Sandi sama tetap menghasilkan hash berbeda.
- **Kalau database bocor, apakah ketahuan siapa memilih siapa?** Tidak dari isi tabel: suara tidak punya id pemilih, waktu, atau nomor urut (id-nya acak).
- **Batasnya?** Orang yang menguasai server database sebagai superuser masih bisa melihat data internal PostgreSQL. Desain ini membatasi akun aplikasi, bukan administrator server.
- **Kalau `TOTP_ENC_KEY` hilang?** Secret lama tidak bisa dibuka. Panitia dan pengawas harus didaftarkan ulang.
- **Kenapa seed menolak dijalankan lagi?** Supaya akun dan sandi tidak tertimpa atau berlipat.
- **Kenapa log JSON?** Mudah disaring per kolom, dan baris baru dari input tidak bisa memalsukan baris log.
- **Kenapa container tidak root?** Bila aplikasi dibobol, penyerang hanya dapat hak user biasa.

- **Kenapa pesan login gagal selalu sama?** Supaya penyerang tidak bisa menebak NIM mana yang terdaftar. Argon2 tetap dihitung untuk akun yang tidak ada, jadi lama responsnya juga mirip.
- **Kenapa sesi di server, bukan JWT?** Logout benar-benar mencabut sesi.
- **Apa guna HttpOnly dan SameSite=Strict?** JavaScript tidak bisa membaca cookie, dan situs lain tidak bisa mengirimnya.
- **Bagaimana SQL injection dicegah?** Input dikirim terpisah dari teks query (parameter), tidak pernah digabung.
- **Sudah tahan tebak sandi massal?** Aplikasi tidak mengunci akun (keputusan user). Brute force ditangani WAF dan alert dari log `login_gagal`. MFA dibatasi 5 percobaan per sesi.
- **Kenapa panitia perlu MFA?** Sandi saja bisa bocor; MFA butuh juga HP berisi kode 6 digit.
- **Kenapa kode MFA tidak bisa dipakai dua kali?** Supaya kode yang terintip tidak bisa diulang orang lain.
- **Apa yang bisa dibawa kabur lewat export?** Hanya NIM, nama, sudah/belum memilih. Tidak ada sandi, secret, atau pilihan.
- **Apa itu CSV injection?** Nama berawalan `=` bisa dijalankan Excel sebagai rumus. Sel seperti itu diberi tanda petik di depan.
- **Batas pembatas di memori?** Hitungan MFA, export, dan kode terpakai hilang bila server dinyalakan ulang, dan tidak dibagi antar server. Cukup untuk satu VM.

- **Apa yang dibuktikan kode tanda terima?** Bahwa suara kita tercatat, bukan memilih siapa. Jadi tidak berguna bagi pembeli suara.
- **Kenapa cek kode memakai POST?** Supaya kode tidak masuk log alamat URL.
- **Batas cek kode bisa diakali?** Bisa dengan login ulang karena dihitung per sesi. Kodenya 12 karakter acak, jadi menebaknya tetap tidak praktis.

# 7. Kalau mau mengubah X, buka
- Pengaturan baru: `src/config.rs`, `from_lookup`.
- Akun atau pasangan demo: `src/seed.rs`, `PEMILIH` dan `PASANGAN`.
- Struktur tabel: tambah file migrasi baru. Jangan ubah yang sudah pernah dijalankan.
- Hak akses: migrasi baru berisi `GRANT` atau `REVOKE`.
- Aturan kode MFA: `src/auth/mfa.rs`, `builder`.
- Masa berlaku sesi: `src/auth/sesi.rs`, konstanta `UMUR_...`.
- Aturan memilih: `src/routes/suara.rs`, `catat_suara`.
- Jumlah salah MFA: `src/lib.rs`, `MAKS_MFA`.
- Batas export: `src/lib.rs`, `batas_export`.
- Syarat buka/tutup: `src/routes/panitia.rs`, `SQL_BUKA` dan `SQL_TUTUP`.
- Kolom pencarian kandidat: `src/routes/kandidat.rs`, query di `daftar`.
- Siapa boleh membuka route: argumen `wajib_role` di handler; daftar route di `src/lib.rs`.
