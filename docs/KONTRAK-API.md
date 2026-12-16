# KONTRAK API Pemira

> Penulis: Arsitek · Status: **disetujui 2026-12-11** (revisi: pasangan ketua/wakil + prodi, tabel `tanda_terima`, role `pemira_migrate`, TOTP terenkripsi)
> Pasangan: `RANCANGAN.md`. Bagian A untuk agent Backend/Frontend. **Bagian B untuk anggota kelompok manusia** (Azure/NSG, WAF, DB, host, log).
> **Catatan versi repo:** lockout akun dan CRUD kandidat **dibuang atas keputusan tim** (pemangkasan scope). Kandidat diisi lewat seed. Bagian terkait diberi tanda di bawah.
> Kontrak ini mengikat: Backend dan Frontend tidak mengubah nama field, path, atau kode tanpa memperbarui file ini lewat Arsitek.

## Ringkasan
- 16 endpoint di bawah `/api` + `GET /health`. Semua JSON, kecuali export (CSV) dan logout (204).
- Autentikasi memakai cookie `pemira_sesi` (HttpOnly). Frontend memanggil dengan `credentials: "same-origin"` lewat Nginx, tanpa header token.
- Satu bentuk error untuk semua endpoint: `{ "kode", "message", "errors"? }`. Frontend memakai `kode` untuk bercabang dan menampilkan `message`.
- Role: `pemilih`, `panitia`, `pengawas`. Panitia/pengawas harus lulus MFA dulu, kecuali di 3 endpoint auth.
- Kandidat = pasangan: `nama_ketua`, `prodi_ketua`, `nama_wakil`, `prodi_wakil`. Tanpa foto; inisial dihitung frontend. Nama field ini sama di semua endpoint.
- Lokal: proxy di `http://localhost:8080`. Di Azure: 80/443.
- Bagian B: port internal, path yang dijaga WAF, `/health`, format log JSON 6 event, usulan grant SQL, dan peta 4 kartu serangan.

---

# Bagian A: Endpoint

## A0. Aturan umum
| Aturan | Isi | Alasan |
|---|---|---|
| Base | `/api` lewat Nginx (origin sama dengan halaman) | Tanpa CORS, WAF melihat semua |
| Body | `POST`/`PUT` wajib `Content-Type: application/json`, maks 8 KB; selain itu 415/413 | Form lintas situs tidak bisa mengirim JSON → lapis kedua anti-CSRF |
| Sesi | cookie `pemira_sesi`; tanpa/kedaluwarsa → 401 `BELUM_LOGIN` | |
| MFA | sesi panitia/pengawas dengan `mfa_ok=false` hanya boleh `POST /auth/mfa`, `POST /auth/logout`, `GET /auth/me`; selain itu 401 `PERLU_MFA` | Password saja tidak cukup untuk admin |
| Role salah | 403 `AKSES_DITOLAK` + log `akses_ditolak` | |
| Error 500 | `message` umum ("Terjadi kesalahan, coba lagi"), detail hanya di log | Tidak membocorkan SQL/stack ke penyerang |
| Waktu | string ISO 8601 UTC, contoh `"2026-12-18T02:00:00Z"` | |

**Bentuk error (semua endpoint)**
```json
{ "kode": "VALIDASI", "message": "Data belum lengkap", "errors": { "nama_ketua": "Wajib diisi" } }
```
`errors` hanya ada pada `VALIDASI`.

**Daftar kode error**
| HTTP | `kode` | `message` (tampil ke pengguna) |
|---|---|---|
| 400 | `VALIDASI` | Data belum lengkap |
| 401 | `BELUM_LOGIN` | Silakan masuk dulu |
| 401 | `LOGIN_GAGAL` | NIM/username atau password salah |
| 401 | `PERLU_MFA` | Verifikasi MFA dulu |
| 401 | `MFA_GAGAL` | Kode MFA salah |
| 403 | `AKSES_DITOLAK` | Kamu tidak punya akses ke fitur ini |
| 404 | `TIDAK_DITEMUKAN` | Data tidak ditemukan |
| 409 | `SUDAH_MEMILIH` | Kamu sudah memilih |
| 409 | `STATUS_TIDAK_SESUAI` | Voting tidak sedang dibuka / Hasil belum tersedia / Kandidat hanya bisa diubah saat draft (pesan sesuai konteks) |
| 409 | `DUPLIKAT` | Nomor urut sudah dipakai |
| 409 | `COBA_LAGI` | Terjadi bentrok, silakan coba lagi (tabrakan kode tanda terima) |
| 413 | `TERLALU_BESAR` | Data terlalu besar |
| 415 | `JENIS_TIDAK_DIDUKUNG` | Format harus JSON |
| 429 | `TERLALU_SERING` | Terlalu sering mencoba, tunggu sebentar (+ header `Retry-After` detik) |
| 500 | `SERVER` | Terjadi kesalahan, coba lagi |

## A1. Matriks role
| Endpoint | publik | pemilih | panitia* | pengawas* |
|---|---|---|---|---|
| `GET /health` | ✓ | ✓ | ✓ | ✓ |
| `POST /api/auth/login` | ✓ | ✓ | ✓ | ✓ |
| `POST /api/auth/mfa` | — | — | ✓ (sesi menunggu MFA) | ✓ (sesi menunggu MFA) |
| `POST /api/auth/logout` | — | ✓ | ✓ | ✓ |
| `GET /api/auth/me` | — | ✓ | ✓ | ✓ |
| `GET /api/pemilihan` | — | ✓ | ✓ | ✓ |
| `GET /api/kandidat` | — | ✓ | ✓ | ✓ |
| `POST /api/suara` | — | ✓ | — | — |
| `POST /api/tanda-terima/cek` | — | ✓ | — | — |
| `GET /api/partisipasi` | — | — | ✓ | ✓ |
| `GET /api/hasil` | — | — | ✓ (setelah ditutup) | ✓ (setelah ditutup) |
| `POST /api/panitia/pemilihan/buka` | — | — | ✓ | — |
| `POST /api/panitia/pemilihan/tutup` | — | — | ✓ | — |
| ~~`POST /api/panitia/kandidat`~~ (dibuang) | — | — | — | — |
| ~~`PUT /api/panitia/kandidat/:id`~~ (dibuang) | — | — | — | — |
| ~~`DELETE /api/panitia/kandidat/:id`~~ (dibuang) | — | — | — | — |
| `GET /api/panitia/export` | — | — | ✓ | — |

\* setelah MFA. Pemilih dipisah dari admin karena aturan tugas: MFA untuk admin.

## A2. Auth

### `POST /api/auth/login` (publik)
```json
// request
{ "username": "2207001", "password": "rahasia-demo" }
// 200 pemilih
{ "user": { "id": 12, "nama": "Sari", "role": "pemilih", "sudah_memilih": false }, "perlu_mfa": false }
// 200 panitia/pengawas → frontend ke /mfa
{ "user": { "id": 1, "nama": "Panitia 1", "role": "panitia", "sudah_memilih": false }, "perlu_mfa": true }
```
- Set-Cookie `pemira_sesi=<acak>; HttpOnly; SameSite=Strict; Path=/; Max-Age=<900|300>` (+`Secure` bila `COOKIE_SECURE=true`).
- Validasi: `username` 1–32 karakter, `password` 1–128.
- **Batas percobaan (versi repo):** maksimal **5 percobaan login per menit per username** (dihitung di aplikasi, username di-trim dan huruf kecil) → 429 `TERLALU_SERING` + header `Retry-After`. Batasnya per username, bukan per IP, supaya pemilih yang berbagi IP kampus (NAT) tidak ikut terblokir. Batas per IP (10 r/menit) ada di Nginx/WAF.
- **Dibuang atas keputusan tim:** lockout akun (terkunci 15 menit) tidak dibuat; isi 429 pada baris "rancangan awal" di bawah tidak berlaku.
- Error (rancangan awal): 400 `VALIDASI`, 401 `LOGIN_GAGAL` (username tak ada atau password salah, pesan sama), 429 `TERLALU_SERING` (akun terkunci 15 menit setelah 5 gagal, **atau** lebih dari 10 percobaan/menit dari IP yang sama).
- Log: `login_gagal` / `login_sukses` (pemilih). Untuk admin, `login_sukses` baru dicatat setelah MFA.
- Password diperiksa dengan argon2 **walau username tidak ada** (hash palsu), supaya waktu respons tidak membocorkan akun mana yang ada.

### `POST /api/auth/mfa` (sesi menunggu MFA)
```json
// request
{ "kode": "123456" }
// 200 — cookie diganti dengan sesi baru (30 menit)
{ "user": { "id": 1, "nama": "Panitia 1", "role": "panitia", "sudah_memilih": false } }
```
- Error: 400 `VALIDASI` (bukan 6 digit), 401 `MFA_GAGAL` (+log `mfa_gagal`), 401 `BELUM_LOGIN` (sesi habis atau 5x salah → sesi dihapus).

### `POST /api/auth/logout` (semua sesi) → `204`, cookie dihapus (`Max-Age=0`), baris sesi dihapus.

### `GET /api/auth/me`
```json
{ "id": 12, "username": "2207001", "nama": "Sari", "role": "pemilih", "mfa_ok": true, "sudah_memilih": false }
```
Error: 401 `BELUM_LOGIN`. Frontend memanggilnya saat aplikasi dibuka untuk menentukan halaman (§7 RANCANGAN).

## A3. Pemilihan dan kandidat

### `GET /api/pemilihan` (semua yang login)
```json
{ "nama": "Pemira BEM 2026", "status": "dibuka", "dibuka_at": "2026-12-18T01:00:00Z", "ditutup_at": null }
```

### `GET /api/kandidat?cari=<teks>` (semua yang login)
```json
[
  {
    "id": 1, "nomor_urut": 1,
    "nama_ketua": "Azfaro Zid Ilmi", "prodi_ketua": "Teknologi Informasi",
    "nama_wakil": "Anargya Shafa Setiyadi Putra", "prodi_wakil": "Teknologi Informasi",
    "visi": "Kampus terbuka"
  }
]
```
- `cari` opsional, maks 50 karakter (lebih → 400). Mencocokkan `nama_ketua` atau `nama_wakil`. Hasil diurutkan menurut `nomor_urut`.
- **Endpoint demo SQL injection** (B6): query wajib berbentuk `... WHERE nama_ketua ILIKE '%' || $1 || '%' OR nama_wakil ILIKE '%' || $1 || '%'`. Input tidak pernah disambung ke string SQL.
- Inisial kartu (tanpa foto) dihitung frontend dari huruf pertama `nama_ketua` + huruf pertama `nama_wakil` (RANCANGAN §7).

## A4. Memilih

### `POST /api/suara` (pemilih)
```json
// request
{ "kandidat_id": 1 }
// 201
{ "kode_tanda_terima": "K7QM-3XPA-W9TD" }
```
- Error: 400 `VALIDASI` (kandidat tidak ada), 409 `STATUS_TIDAK_SESUAI` (status bukan `dibuka`), 409 `SUDAH_MEMILIH`, 409 `COBA_LAGI`.
- Isi transaksi: RANCANGAN §4. Suara masuk ke `ballots`, kode ke `tanda_terima`; keduanya tidak saling merujuk. Log `suara_masuk` **tanpa** kandidat dan tanpa kode.
- Respons tidak memuat nama kandidat. Frontend menampilkan pilihan dari state halaman sebelum kirim, bukan dari server.

### `POST /api/tanda-terima/cek` (pemilih)
```json
// request
{ "kode": "K7QM-3XPA-W9TD" }
// 200
{ "tercatat": true }
```
- Lewat POST (bukan `?kode=`), supaya kode tidak masuk log URL Nginx.
- Batas 10 kali/menit per sesi → 429.
- Membuktikan "suaraku tercatat", **bukan** pilihan: kandidat memang tidak tersimpan bersama kode (RANCANGAN §4.1). Halaman tanda terima tidak boleh menampilkan pilihan.

## A5. Panitia dan pengawas

### `GET /api/partisipasi` (panitia, pengawas)
```json
{ "status": "dibuka", "total_pemilih": 10, "sudah_memilih": 4, "persen": 40.0, "reset_aktif": false }
```
`reset_aktif` = nilai `IZINKAN_RESET` di server, dipakai frontend untuk menampilkan tombol reset.

### `GET /api/hasil` (panitia, pengawas; hanya saat `ditutup`)
```json
{
  "ditutup_at": "2026-12-18T09:00:00Z",
  "total_suara": 9,
  "hasil": [
    { "kandidat_id": 1, "nomor_urut": 1, "nama_ketua": "Azfaro Zid Ilmi", "nama_wakil": "Anargya Shafa Setiyadi Putra", "jumlah": 5 },
    { "kandidat_id": 2, "nomor_urut": 2, "nama_ketua": "Alghifari Rantiga Isdar", "nama_wakil": "Bambang Nasarillah", "jumlah": 4 }
  ]
}
```
Error: 409 `STATUS_TIDAK_SESUAI` ("Hasil belum tersedia") bila belum ditutup. Data diambil dari view `v_hasil`.

### `POST /api/panitia/pemilihan/buka` dan `/tutup` (panitia)
- Body kosong `{}`. 200 → `{ "status": "dibuka" }` / `{ "status": "ditutup" }`.
- Error 409 `STATUS_TIDAK_SESUAI`: buka hanya dari `draft` dan minimal 2 kandidat; tutup hanya dari `dibuka`.
- Log `aksi_panitia` dengan `aksi: "buka" | "tutup"`.
- Frontend: tombol yang tidak berlaku pada status sekarang **dinonaktifkan + alasan** (misal "Butuh minimal 2 kandidat"). Tombol tutup memakai dialog konfirmasi karena tidak bisa dibatalkan.

### `POST /api/panitia/pemilihan/reset` (panitia, hanya `ditutup`, hanya bila `IZINKAN_RESET=true`)
Untuk mengulang simulasi. Mengarsipkan hasil putaran sekarang, lalu mengosongkan suara.
```json
// request
{ "kode": "123456", "konfirmasi": "RESET" }
// 200
{ "status": "draft", "putaran_arsip": 1 }
```
Urutan pemeriksaan (berhenti di yang pertama gagal):
1. Role panitia (pengawas dan pemilih → 403 `AKSES_DITOLAK`).
2. `IZINKAN_RESET` mati → 403 `FITUR_MATI`, log `akses_ditolak` dengan `aksi: "reset"`, `alasan: "fitur_mati"`.
3. `kode` 6 digit dan `konfirmasi` persis `RESET` → selain itu 400 `VALIDASI`.
4. Status harus `ditutup` → selain itu 409 `STATUS_TIDAK_SESUAI`.
5. Batas 5 percobaan per 5 menit per panitia → 429 `TERLALU_SERING`.
6. Kode TOTP baru (sekali pakai per langkah 30 detik, kode yang dipakai saat login ditolak) → 403 `MFA_GAGAL`, log `mfa_gagal` dengan `aksi: "reset"`.
7. Fungsi database `reset_pemilihan(user_id)` dalam satu transaksi: kunci baris pemilihan, arsipkan ke `riwayat_putaran`, hapus `ballots` dan `tanda_terima`, keluarkan sesi pemilih, `sudah_memilih = false`, status `draft`.

Log `aksi_panitia` dengan `aksi: "reset"` dan `putaran_arsip`. Tidak ada nama event baru.

Pengaman di database (migrasi `0006`):
- `pemira_app` tetap **tidak punya** hak DELETE/TRUNCATE pada `ballots` dan `tanda_terima`. Penghapusan hanya lewat fungsi `reset_pemilihan` (`SECURITY DEFINER`, `search_path` dikunci) yang menolak bila pelaku bukan panitia atau status belum `ditutup`.
- `riwayat_putaran` hanya bisa dibaca `pemira_app` (tidak bisa diubah atau dihapus dari aplikasi).
- Untuk pemilihan sungguhan, matikan di dua lapis: `IZINKAN_RESET=false` di `.env.prod`, dan cabut hak di database (pakai role `pemira_migrate`):
  ```sql
  REVOKE EXECUTE ON FUNCTION reset_pemilihan(BIGINT) FROM pemira_app;
  ```

### `GET /api/riwayat` (panitia, pengawas)
```json
{ "putaran": [ { "id": 1, "direset_at": "2026-12-16T09:00:00Z", "direset_oleh": "panitia", "dibuka_at": "...", "ditutup_at": "...",
  "total_pemilih": 10, "sudah_memilih": 4, "total_suara": 4,
  "hasil": [ { "nomor_urut": 1, "nama_ketua": "Andi Pratama", "nama_wakil": "Budi Santoso", "jumlah": 3 } ] } ] }
```
Terbaru dulu, maksimal 50 putaran. Pengawas bisa melihat semua putaran yang pernah direset.

### `POST /api/panitia/kandidat` · `PUT /api/panitia/kandidat/:id` (panitia, hanya `draft`)
> **Dibuang atas keputusan tim:** CRUD kandidat (POST/PUT/DELETE) tidak dibuat. Kandidat diisi lewat `migrate seed`.

```json
// request
{ "nomor_urut": 3, "nama_ketua": "Eko Saputra", "prodi_ketua": "Teknik Elektro", "nama_wakil": "Fajar Nugroho", "prodi_wakil": "Manajemen", "visi": "Transparansi anggaran" }
// 201 (POST) / 200 (PUT)
{ "id": 3, "nomor_urut": 3, "nama_ketua": "Eko Saputra", "prodi_ketua": "Teknik Elektro", "nama_wakil": "Fajar Nugroho", "prodi_wakil": "Manajemen", "visi": "Transparansi anggaran" }
```
- Validasi: `nomor_urut` 1–20; `nama_ketua`, `nama_wakil`, `prodi_ketua`, `prodi_wakil` 1–100; `visi` 0–1000 karakter. Semua field wajib dikirim (PUT = ganti penuh).
- Tidak ada unggah foto (keputusan user).
- Error: 400, 404, 409 `DUPLIKAT`, 409 `STATUS_TIDAK_SESUAI`. Log `aksi_panitia` (`aksi: "kandidat_tambah" | "kandidat_ubah"`).

### `DELETE /api/panitia/kandidat/:id` (panitia, hanya `draft`) → `204`. Error 404, 409. Log `aksi: "kandidat_hapus"`.

### `GET /api/panitia/export` (panitia)
- `200 text/csv; charset=utf-8`, `Content-Disposition: attachment; filename="daftar-hadir.csv"`.
- Kolom **hanya** `username,nama,sudah_memilih`. Tidak ada hash, secret, suara, atau waktu memilih.
- Batas **1 kali per menit per panitia** → 429. Log `aksi_panitia` dengan `aksi: "export"` dan `jumlah_baris`.
- **Endpoint demo Data grab** (B6).

---

# Bagian B: Kontrak untuk anggota kelompok manusia

> Isi bagian ini yang "dijanjikan" aplikasi ke lapisan lain. Bila Azure/WAF/DB butuh angka lain (port, nama role), kabari tim; aplikasi menyesuaikan lewat env tanpa ubah kode.

## B1. Port dan jaringan
| Komponen | Port | Terbuka untuk | Catatan |
|---|---|---|---|
| `proxy`: Nginx + ModSecurity (WAF) | **80, 443** | Internet (lewat NSG) | Satu-satunya pintu masuk. Lokal dipetakan ke `localhost:8080` |
| Next.js (`frontend`) | 3000 | hanya Nginx (jaringan Docker internal) | Tidak dipublish ke host |
| API Rust (`backend`) | 8080 | hanya Nginx (jaringan Docker internal) | Tidak dipublish ke host |
| PostgreSQL | 5432 | hanya subnet DMZ / IP VM aplikasi | Di Azure: VM DB di subnet Data. Lokal: container tanpa port ke host |
| SSH ke VM | 22 | hanya IP admin kelompok | ditentukan anggota NSG |

Usulan NSG:
- **DMZ inbound:** 80/443 dari Internet, 22 dari IP admin, lainnya ditolak.
- **Data inbound:** 5432 dari subnet DMZ saja.
- **Outbound VM aplikasi:** 5432 ke subnet Data, akses ke Log Analytics, dan update OS. Lainnya ditolak (lihat kartu Tool download).

## B2. Rute di Nginx dan path yang dijaga WAF
| Path | Ke | Metode yang diizinkan | Perhatian WAF |
|---|---|---|---|
| `/` (selain di bawah) | `frontend:3000` | GET, HEAD | aturan CRS standar |
| `/api/auth/login` | `backend:8080` | POST | brute force: usul `limit_req` 10 r/menit per IP; alert banyak `login_gagal` |
| `/api/auth/mfa` | backend | POST | idem, 10 r/menit per IP |
| `/api/kandidat` | backend | GET | **titik demo SQL injection** (`?cari=`), aturan CRS 942xxx |
| `/api/suara`, `/api/tanda-terima/cek` | backend | POST | body JSON kecil |
| `/api/panitia/*` | backend | GET, POST | admin; opsional batasi IP kampus (PUT/DELETE kandidat dibuang) |
| `/api/panitia/export` | backend | GET | **titik demo Data grab**: alert bila >3 kali/10 menit atau ukuran respons besar |
| `/api/*` lainnya | backend | GET, POST | |
| `/health` | backend | GET | boleh dibatasi ke IP internal/probe |

Usulan untuk konfigurasi Nginx:
- `client_max_body_size 8k` untuk `/api/`.
- Hapus `X-Real-IP` dan `X-Forwarded-For` kiriman klien, lalu isi ulang dengan `$remote_addr`.
- Kirim `X-Request-Id: $request_id`.
- Aplikasi **hanya** mempercayai header IP karena backend tidak bisa dijangkau selain dari Nginx.

## B3. `/health`
`GET /health` di backend (`:8080`, lewat Nginx juga `/health`):
```json
// 200
{ "status": "ok", "db": "ok" }
// 503 — DB tidak terjangkau
{ "status": "error", "db": "error" }
```
Tidak memuat versi, hostname, atau info lain. Dipakai healthcheck Docker (`backend healthcheck` subcommand, tanpa curl di image) dan probe Azure/monitoring.

## B4. Format log JSON

Backend menulis **satu objek JSON per baris ke stdout**. Docker menyimpannya, lalu agen log di VM mengirim ke Log Analytics (ditentukan anggota log).

**Field tetap**
| Field | Tipe | Isi |
|---|---|---|
| `timestamp` | string ISO 8601 UTC | waktu kejadian |
| `level` | `INFO` / `WARN` | WARN untuk event gagal/ditolak |
| `app` | `"pemira-api"` | |
| `event` | salah satu dari 6 nama di bawah | kunci untuk alert |
| `request_id` | string | dari header `X-Request-Id` Nginx, untuk mencocokkan dengan log WAF |
| `ip` | string | IP klien dari Nginx |
| `method`, `path` | string | path **tanpa** query string (kode/teks cari tidak ikut) |
| `status` | angka | kode HTTP respons |
| `user_id` | angka / `null` | |
| `role` | string / `null` | |

**Field tambahan per event**
| `event` | level | Kapan | Tambahan |
|---|---|---|---|
| `login_gagal` | WARN | password salah atau akun tak ada | `username` (dipotong 32 karakter), `alasan`: `password_salah` \| `tidak_ada`. (Versi repo: alasan `terkunci` tidak ada karena lockout dibuang; login yang ditolak 429 tidak dicatat sebagai `login_gagal`.) |
| `login_sukses` | INFO | pemilih lulus password; admin lulus MFA | `username` |
| `mfa_gagal` | WARN | kode TOTP salah | `username`, `percobaan_ke` |
| `akses_ditolak` | WARN | 403 role salah, atau 401 `PERLU_MFA` | `butuh_role` (array) |
| `aksi_panitia` | INFO | buka, tutup, reset, CRUD kandidat, export | `aksi`, `target_id` (opsional), `jumlah_baris` (export), `putaran_arsip` (reset) |
| `suara_masuk` | INFO | transaksi suara berhasil commit | **tidak ada** kandidat maupun kode tanda terima |

Contoh:
```json
{"timestamp":"2026-12-18T02:14:07Z","level":"WARN","app":"pemira-api","event":"login_gagal","request_id":"9f2c1a7e","ip":"203.0.113.7","method":"POST","path":"/api/auth/login","status":401,"user_id":null,"role":null,"username":"admin' --","alasan":"tidak_ada"}
{"timestamp":"2026-12-18T02:20:41Z","level":"INFO","app":"pemira-api","event":"aksi_panitia","request_id":"b81d44c0","ip":"10.0.1.20","method":"GET","path":"/api/panitia/export","status":200,"user_id":1,"role":"panitia","aksi":"export","jumlah_baris":10}
{"timestamp":"2026-12-18T02:21:03Z","level":"INFO","app":"pemira-api","event":"suara_masuk","request_id":"0c7e9d12","ip":"203.0.113.9","method":"POST","path":"/api/suara","status":201,"user_id":12,"role":"pemilih"}
```

- **Tidak pernah dicatat:** password, kode TOTP, token/cookie, kode tanda terima, pilihan kandidat.
- **Catatan Backend:** baris ini dibuat dengan `tracing` + formatter JSON. Atur supaya field event berada di level atas (cek opsi `flatten_event` di docs.rs `tracing-subscriber`). Bila tracing menambah field lain (`target`, `fields`), anggota log cukup mengabaikannya. Field di tabel di atas wajib ada.
- **Usulan alert** (dibuat anggota log):
  - `login_gagal` > 10 per IP per 5 menit;
  - `mfa_gagal` ≥ 3 per user;
  - `akses_ditolak` ke `/api/panitia/*`;
  - `aksi_panitia` dengan `aksi = export` > 3 per 10 menit;
  - `suara_masuk` saat pemilihan sudah ditutup (seharusnya mustahil).

## B5. Usulan grant SQL (hak minimal)

Tiga role, sesuai syarat "DB user with least rights". Nama role **tetap** (`pemira_migrate`, `pemira_app`) karena dirujuk di migrasi GRANT. Password final ditentukan anggota DB dan **tidak** ditulis di repo; simpan di `.env` (tidak di-commit) atau secret VM.

| Role | Dipakai oleh | Hak |
|---|---|---|
| superuser postgres | hanya skrip init `deploy/db/00-roles.sh` (lokal) / anggota DB (Azure) | membuat role, menyerahkan schema |
| `pemira_migrate` | `backend migrate` & `backend seed` lewat `docker compose run --rm migrate ...` | pemilik schema `public`, semua tabel, dan view; DDL |
| `pemira_app` | `backend serve` | daftar di bawah; **bukan pemilik apa pun**, tanpa DDL |

**Bagian 1: skrip init superuser** (`deploy/db/00-roles.sh`). Password diambil dari env `DB_MIGRATE_PASSWORD` dan `DB_APP_PASSWORD` sebagai variabel psql, jadi tidak ada di file. Database `pemira` sudah dibuat image dari `POSTGRES_DB`.
```sql
CREATE ROLE pemira_migrate LOGIN PASSWORD :'pw_migrate' NOSUPERUSER NOCREATEDB NOCREATEROLE;
CREATE ROLE pemira_app     LOGIN PASSWORD :'pw_app'     NOSUPERUSER NOCREATEDB NOCREATEROLE;
REVOKE ALL ON DATABASE pemira FROM PUBLIC;
GRANT CONNECT ON DATABASE pemira TO pemira_migrate, pemira_app;
ALTER SCHEMA public OWNER TO pemira_migrate;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO pemira_app;
```

**Bagian 2: migrasi `backend/migrations/0003_grant.sql`** (dijalankan `pemira_migrate` sebagai pemilik tabel)
```sql
REVOKE ALL ON ALL TABLES IN SCHEMA public FROM pemira_app;

-- users: baca untuk login/partisipasi; ubah HANYA kolom penanda & lockout
GRANT SELECT ON users TO pemira_app;
GRANT UPDATE (sudah_memilih, gagal_login, terkunci_sampai) ON users TO pemira_app;

-- sessions: siklus hidup sesi
GRANT SELECT, INSERT, DELETE ON sessions TO pemira_app;

-- candidates: CRUD panitia (aplikasi membatasi ke status draft)
-- Versi repo: dicabut oleh 0005_perketat_candidates.sql, pemira_app hanya SELECT
-- (CRUD kandidat dibuang; kandidat diisi lewat seed).
GRANT SELECT, INSERT, UPDATE, DELETE ON candidates TO pemira_app;
GRANT USAGE ON SEQUENCE candidates_id_seq TO pemira_app;

-- pemilihan: baca status; ubah HANYA kolom status & waktunya
GRANT SELECT ON pemilihan TO pemira_app;
GRANT UPDATE (status, dibuka_at, ditutup_at) ON pemilihan TO pemira_app;

-- ballots: HANYA INSERT. Tanpa SELECT, UPDATE, DELETE, TRUNCATE.
GRANT INSERT ON ballots TO pemira_app;

-- tanda_terima: tambah kode + cek kode (tabel ini tidak memuat kandidat)
GRANT SELECT, INSERT ON tanda_terima TO pemira_app;

-- jumlah suara hanya lewat view milik pemira_migrate
GRANT SELECT ON v_hasil TO pemira_app;
```
Tabel `_sqlx_migrations` (catatan versi migrasi) tidak diberikan ke `pemira_app`.

Kenapa begini (untuk penjelasan demo):
- **`ballots` INSERT-only.** Bila aplikasi dibobol (misal lewat SQL injection), penyerang tidak bisa mengubah, menghapus, atau membaca suara satu per satu.
- **View berjalan dengan hak pemiliknya** (perilaku bawaan view PostgreSQL; jangan diberi `security_invoker`). `v_hasil` hanya memberi jumlah per kandidat, dan kosong bila status ≠ `ditutup`.
- **`tanda_terima` terpisah dari `ballots`.** Admin DB yang memegang kode tetap tidak bisa mencari pilihan lewat data (RANCANGAN §4.1).
- **Kolom `users` yang bisa diubah dibatasi.** Aplikasi tidak bisa mengubah `role`, `password_hash`, `totp_secret_enc`, atau `totp_nonce`, sehingga eskalasi pemilih jadi panitia lewat SQL tidak mungkin.
- **`totp_secret_enc` terenkripsi AES-256-GCM.** Dump DB tanpa `TOTP_ENC_KEY` (yang hanya ada di env VM aplikasi) tidak cukup untuk membuat kode MFA.
- **`SELECT ... FOR SHARE` pada `pemilihan`** butuh hak UPDATE di minimal satu kolom; hak itu sudah ada dari baris `UPDATE (status, ...)`.
- **Uji cepat:** RANCANGAN §9 no. 9, 10, 15, 16.
- **Yang masih diputuskan anggota DB:** TLS ke DB (`sslmode=require`), `pg_hba.conf` hanya dari subnet DMZ, dan log DB (`log_connections`, statement gagal).

## B6. Peta 4 kartu serangan ke aplikasi
| Kartu | Titik di sistem | Pertahanan berlapis | Bukti saat demo |
|---|---|---|---|
| **SQL injection** | `GET /api/kandidat?cari=` | 1) WAF CRS 942xxx memblokir (403). 2) Query berparameter `$1`, sehingga input jadi teks biasa. 3) Role `pemira_app` tidak bisa DDL, tidak bisa SELECT `ballots`, tidak bisa ubah `role`. | WAF aktif → 403 + log WAF + alert. WAF mode deteksi → 200 `[]`, tidak bocor (§9 no. 6). |
| **Data grab** | `GET /api/panitia/export` (satu-satunya endpoint daftar massal) | 1) Hanya panitia + MFA. 2) Rate limit 1x/menit di aplikasi, plus limit Nginx. 3) Kolom minimal; suara tidak pernah bisa diexport. 4) Log `aksi_panitia` + alert frekuensi. | Pemilih coba export → 403 `akses_ditolak`. Panitia export beruntun → 429 + alert. |
| **New cron job** | sisi host (VM) | auditd mengawasi `/etc/cron*`, `/var/spool/cron` → alert di Mgmt (anggota host/log). Aplikasi membantu: container tanpa cron, user non-root, filesystem `read_only`. | Anggota host menambah crontab → alert muncul. |
| **Tool download** | sisi host + jaringan | Outbound NSG dibatasi (B1); auditd pada `execve` curl/wget (anggota host). Aplikasi membantu: image final tanpa shell/curl/wget, jadi RCE di container tidak bisa mengunduh alat. | Coba `curl` dari VM → diblokir/alert. `docker exec backend sh` → gagal. |
