# RANCANGAN Pemira (e-Voting kampus) untuk Secure Service Stack

> Penulis: Arsitek · Status: **disetujui 2026-12-11** (keputusan user di §10, revisi Team Leader di §3, §4, §8)
> Dasar: `BRIEF-PROYEK.md`, slide `referensi/`, `BRIEF-TIM.md` §5, `decisions.md`, kerangka repo `triple-s` branch `devops/kerangka`.
> Pasangan: `KONTRAK-API.md` (endpoint + **Bagian B: kontrak untuk anggota kelompok manusia**).
> Tidak ada kode fitur di sini. Versi library dicek Backend/Frontend di docs.rs / nextjs.org saat setup; tidak ada versi yang dikarang.

## Ringkasan (1 halaman)

**Apa:** pemilih login dengan NIM, memilih **satu kali**, lalu mendapat kode tanda terima yang hanya membuktikan "suaraku tercatat". Panitia (wajib MFA) mengelola pasangan calon dan membuka atau menutup voting. Pengawas (wajib MFA) melihat partisipasi, dan hasil muncul setelah voting ditutup. Aplikasi ini lapisan "Your app" di slide; anggota kelompok lain mengamankan lapisan sekitarnya.

**Keputusan terpenting**
| # | Keputusan | Alasan singkat (untuk demo) | § |
|---|---|---|---|
| 1 | Satu pintu masuk: Nginx/WAF. `/` diteruskan ke Next.js, `/api/` ke Rust | WAF melihat **semua** lalu lintas | §1 |
| 2 | `ballots` hanya berisi `kandidat_id`. Kode tanda terima ada di tabel **terpisah** `tanda_terima` tanpa kandidat | Siapa pun yang memegang DB tidak bisa menghubungkan pemilih atau kode ke pilihan | §2, §4 |
| 3 | Memilih = **1 transaksi**: update bersyarat `sudah_memilih=false → true`, INSERT suara, INSERT kode | Klik ganda hanya berhasil sekali; gagal di tengah berarti semua batal | §4 |
| 4 | Role DB aplikasi hanya **INSERT** ke `ballots`; hasil dibaca lewat view agregat | Aplikasi yang dibobol pun tidak bisa mengubah atau membaca suara satu per satu | §2, KONTRAK B5 |
| 5 | Sesi = cookie acak `HttpOnly; SameSite=Strict`, hash-nya di DB. Panitia/pengawas wajib TOTP. Secret TOTP **dienkripsi AES-256-GCM** dengan kunci `TOTP_ENC_KEY` dari env | Dump DB tidak cukup untuk membajak sesi atau membuat kode MFA | §6 |
| 6 | Status satu arah `draft → dibuka → ditutup`; hasil dikunci di aplikasi **dan** di view DB | Dua lapis penjaga | §5 |
| 7 | Log JSON ke stdout, 6 event tetap | Anggota log tinggal membuat alert dari nama event | KONTRAK B4 |
| 8 | SQL: migrasi di `backend/migrations/` (tertanam di binary); `deploy/db/` hanya membuat role | Satu sumber skema; superuser tidak dipakai aplikasi | §3 |

**Urutan kerja:** **login + memilih** dulu (M1, target 13 Des), lalu MFA + panel panitia + hasil (M2, 15 Des), lalu uji user + review keamanan (16–17 Des). Lihat §8.

**4 hal yang paling mungkin ditanya dosen**
1. *"Kalau database bocor, apakah pilihan seseorang ketahuan?"* → Tidak. `ballots` tidak punya kolom pemilih, waktu, maupun kode (§2).
2. *"Kenapa SQL injection gagal walau WAF dimatikan?"* → Query pencarian memakai parameter `$1`, sehingga input dibaca sebagai teks biasa (KONTRAK B6).
3. *"Bagaimana mencegah satu orang memilih dua kali?"* → `UPDATE ... WHERE sudah_memilih = false` di dalam transaksi. Percobaan kedua mengubah 0 baris dan mendapat 409 (§4).
4. *"Apakah kode tanda terima bisa dipakai untuk jual-beli suara atau paksaan?"* → Tidak sebagai bukti pilihan. Kode hanya membuktikan "suaraku tercatat", dan bahkan admin DB tidak bisa menghubungkan kode ke kandidat. Batas jujurnya: aplikasi tidak bisa mencegah orang yang memaksa dengan menonton langsung saat pemilih memilih (§4.1).

---

## 1. Arsitektur

```mermaid
flowchart LR
  I[Internet<br/>pemilih & penyerang] -->|443/80 saja| NSG[Azure NSG<br/>default deny]
  subgraph DMZ[Subnet DMZ · VM aplikasi · Docker Compose]
    W[proxy: Nginx + ModSecurity CRS<br/>WAF · :80/:443]
    F[frontend: Next.js<br/>:3000 internal]
    A[backend: API Rust Axum<br/>:8080 internal]
    W -->|/ | F
    W -->|/api/ dan /health| A
  end
  NSG --> W
  subgraph DATA[Subnet Data · VM DB]
    P[(db: PostgreSQL 16 :5432<br/>role pemira_app hak minimal)]
  end
  A -->|5432 hanya dari subnet DMZ| P
  subgraph MGMT[Zona Mgmt]
    L[Log Analytics + alert<br/>injection · cron baru · unduhan aneh]
  end
  NSG -.flow log.-> L
  W -.log WAF.-> L
  A -.log JSON stdout.-> L
  P -.log DB.-> L
  F -.-x P
```

| Lapisan slide | Wujud di Pemira | Pemilik |
|---|---|---|
| Firewall | NSG: inbound hanya 80/443 ke VM DMZ; SSH dari IP admin; 5432 hanya DMZ → Data; outbound dibatasi | anggota Azure/NSG |
| WAF | Nginx + ModSecurity + OWASP CRS di depan frontend dan backend | anggota WAF (DevOps menyediakan proxy polos dengan slot WAF) |
| App | role, MFA TOTP admin, transaksi suara, log event | **tim (bagian user)** |
| DB | role `pemira_app` hak minimal, `ballots` INSERT-only, view agregat | anggota DB (tim menyediakan skrip role + grant) |
| Mgmt | Log Analytics + alert | anggota log; hardening host + auditd oleh anggota host |

Nama service sesuai `docker-compose.yml` di branch `devops/kerangka`: `db`, `backend`, `frontend`, `proxy`. Jaringan Docker dibagi dua, `dmz` dan `data` (`internal: true`), sehingga `proxy` tidak punya jalur ke `db`.

**Keputusan & alasan**
- **Browser tidak pernah memanggil API langsung.** Halaman memanggil `/api/...` di origin yang sama lewat proxy. Tidak perlu CORS, cookie tetap `SameSite=Strict`, dan WAF melihat semua request.
- **Halaman Next.js dirender di browser** (client component) dan server Next tidak memanggil API. Satu jalur data lebih mudah dijelaskan. Akibatnya env `BACKEND_URL` di service `frontend` tidak diperlukan (dihapus di D1).
- **Next.js tidak pernah terhubung ke DB.** Hanya API Rust yang memegang kredensial DB.
- **Migrasi dan seed memakai kredensial lain** (`pemira_migrate`) dan dijalankan manual lewat `docker compose run --rm migrate ...`, tidak saat API start. Role aplikasi tidak boleh punya hak DDL, dan output seed (password + URI MFA) tidak tertinggal di `docker logs`.

---

## 2. ERD

```mermaid
erDiagram
  users ||--o{ sessions : "punya"
  candidates ||--o{ ballots : "dipilih di"
  users {
    bigint id PK
    text username UK "NIM untuk pemilih"
    text nama
    text password_hash "argon2id"
    text role "pemilih | panitia | pengawas (CHECK)"
    bytea totp_secret_enc "AES-256-GCM; NULL untuk pemilih"
    bytea totp_nonce "12 byte acak per baris; NULL untuk pemilih"
    bool sudah_memilih "default false"
    int gagal_login "default 0"
    timestamptz terkunci_sampai "NULL"
  }
  sessions {
    text id_hash PK "SHA-256 dari token cookie"
    bigint user_id FK
    bool mfa_ok
    timestamptz expires_at
    timestamptz created_at
  }
  candidates {
    int id PK
    int nomor_urut UK "1-20"
    text nama_ketua
    text prodi_ketua
    text nama_wakil
    text prodi_wakil
    text visi
  }
  ballots {
    uuid id PK "gen_random_uuid()"
    int kandidat_id FK
  }
  tanda_terima {
    text kode PK "acak, tanpa kandidat"
  }
  pemilihan {
    int id PK "selalu 1 (CHECK id = 1)"
    text nama
    text status "draft | dibuka | ditutup (CHECK)"
    timestamptz dibuka_at
    timestamptz ditutup_at
  }
```

Tidak ada relasi `users` ↔ `ballots` maupun `tanda_terima` ↔ `ballots`. Itu sengaja.

**Keputusan & alasan**
- **6 tabel.** Asumsi no. 4 (5 tabel) sudah disetujui user. `tanda_terima` ditambah karena revisi Team Leader soal jual-beli suara (§4.1); tabelnya hanya punya satu kolom.
  - `pemilihan` menyimpan status dalam satu baris; `sessions` menyimpan sesi login.
  - Penanda "sudah memilih" cukup satu kolom di `users`, jadi tidak ada tabel `voted`.
- **Kandidat = pasangan ketua + wakil**, masing-masing dengan nama dan prodi. Tanpa foto (keputusan user): frontend menampilkan **inisial** yang dibentuk dari `nama_ketua` dan `nama_wakil`. Tanpa unggah file, tidak ada celah upload.
- **`ballots` tanpa `created_at`, ID-nya UUID acak.** Stempel waktu atau ID berurutan bisa dicocokkan dengan waktu log `suara_masuk` untuk menebak pemilik suara.
- **`totp_secret_enc` + `totp_nonce`** (keputusan user no. 5): rincian di §6.
- **Status disimpan sebagai `TEXT` + `CHECK`, bukan enum Postgres.** Pemetaan sqlx ke `String` lebih sederhana, dan nilainya tetap dijaga DB.
- **View `v_hasil`** dimiliki `pemira_migrate` dan berjalan dengan hak pemiliknya. Isinya jumlah suara per kandidat, dan **kosong bila status bukan `ditutup`**.
- **Batas yang jujur:** urutan fisik baris di disk tidak bisa disembunyikan sepenuhnya. Admin DB yang membaca posisi baris (`ctid`) secara teori bisa memasangkan baris ke-n di `ballots` dengan baris ke-n di `tanda_terima`, atau dengan urutan log. Mitigasinya: role aplikasi tidak bisa SELECT `ballots`, dan akses superuser DB dipegang anggota DB, bukan aplikasi.

---

## 3. Struktur folder repo `triple-s` (final)

**Keputusan lokasi SQL** (revisi Team Leader no. 1, usul TL diterima):
| Lokasi | Isi | Dijalankan oleh | Kapan |
|---|---|---|---|
| `deploy/db/00-roles.sh` | membuat role `pemira_migrate` & `pemira_app`, menyerahkan schema `public` ke `pemira_migrate`, mencabut hak PUBLIC | superuser postgres (entrypoint image) | sekali, saat volume `db` masih kosong. Di Azure: anggota DB menjalankan isi yang sama |
| `backend/migrations/0001…0003` | tabel, view, **GRANT** | `pemira_migrate` lewat `backend migrate` | setiap setup; sqlx mencatat versi yang sudah jalan |
| seed (kode Rust, `backend seed`) | akun demo, kandidat, baris `pemilihan` | `pemira_migrate` | sekali; menolak jalan bila `users` sudah berisi |

Alasan:
- **Satu sumber skema.** Migrasi ikut tertanam di binary (`sqlx::migrate!` membaca `backend/migrations` saat kompilasi), sehingga lokal dan Azure memakai file yang sama.
- **GRANT ditulis oleh pemilik tabel.** Migrasi berjalan sebagai `pemira_migrate`, pemilik tabel, jadi grant ikut versi skema dan tidak butuh superuser.
- **Init berupa `.sh`, bukan `.sql`.** Password role diambil dari env dan tidak tertulis di repo. Entrypoint image postgres resmi menjalankan `*.sh` dan `*.sql`; catatan "file selain .sql diabaikan" di `deploy/db/README.md` perlu diperbaiki DevOps.
- **Seed ditulis di Rust, bukan SQL.** Seed harus meng-hash password (argon2) dan mengenkripsi secret TOTP; SQL tidak bisa melakukannya tanpa ekstensi tambahan.

```
triple-s/
├─ docker-compose.yml        db · migrate (run --rm, tidak ikut `up`) · backend · frontend · proxy   [DevOps]
├─ .env.example              lihat daftar env di bawah                                            [DevOps]
├─ README.md                 cara jalan + cara seed                                               [DevOps]
├─ backend/                                                                                       [Backend]
│  ├─ Cargo.toml · Dockerfile (multi-stage, final non-root, tanpa curl/wget/shell)
│  ├─ migrations/ 0001_skema.sql · 0002_view.sql · 0003_grant.sql
│  └─ src/
│     ├─ main.rs             subcommand: serve | migrate | seed | healthcheck
│     ├─ config.rs           baca env; berhenti dengan pesan jelas bila TOTP_ENC_KEY tidak 32 byte
│     ├─ error.rs            AppError → { kode, message, errors } + kode HTTP
│     ├─ log.rs              tracing JSON + fungsi catat_event()
│     ├─ seed.rs             akun demo + kandidat; cetak password & URI otpauth SEKALI
│     ├─ auth/  password.rs (argon2) · sesi.rs (cookie + sessions) · rahasia.rs (AES-GCM TOTP) · mfa.rs (TOTP) · guard.rs (wajib_role)
│     └─ routes/ health.rs · auth.rs · pemilihan.rs · kandidat.rs · suara.rs · panitia.rs · hasil.rs
├─ frontend/                                                                                      [Frontend & UI/UX]
│  ├─ next.config.ts         rewrites /api → backend hanya untuk `next dev` tanpa proxy; security headers
│  ├─ app/ layout.tsx · page.tsx (arahkan per role) · login/ · mfa/ · surat-suara/ · tanda-terima/ · panitia/ · hasil/
│  ├─ components/ AppShell.tsx · KartuKandidat.tsx · ErrorAlert.tsx · TombolKonfirmasi.tsx
│  └─ lib/ api.ts · types.ts · useSesi.ts
└─ deploy/                                                                                        [DevOps]
   ├─ db/ 00-roles.sh · README.md
   ├─ nginx/default.conf     proxy polos + slot WAF (anggota WAF)
   └─ azure/CATATAN.md       port, subnet, dan permintaan untuk anggota Azure/DB/log
```

**Daftar env final** (`.env.example`, semua nilai palsu; `.env` tidak di-commit)
| Variabel | Dipakai service | Isi |
|---|---|---|
| `POSTGRES_DB`, `POSTGRES_SUPERUSER`, `POSTGRES_SUPERUSER_PASSWORD` | db | sudah ada |
| `DB_MIGRATE_USER` (=`pemira_migrate`), `DB_MIGRATE_PASSWORD` | db (init), migrate | sudah ada; **diteruskan juga ke db** |
| `DB_APP_USER` (=`pemira_app`), `DB_APP_PASSWORD` | db (init), backend | sudah ada; **diteruskan juga ke db**. Nama role harus tetap, karena dirujuk di migrasi GRANT |
| `DATABASE_URL` | backend: role app; migrate: role migrate | dirangkai di compose, seperti sekarang |
| `APP_ENV`, `LOG_LEVEL`, `TOTP_ISSUER` | backend, migrate | sudah ada |
| **`TOTP_ENC_KEY`** | backend, migrate | **baru**: 32 byte acak base64 (`openssl rand -base64 32`) |
| **`COOKIE_SECURE`** | backend | **baru**: `false` lokal (http), `true` di Azure |
| ~~`SESSION_SECRET`~~ | – | **dihapus**: sesi memakai token acak + hash di DB, tanpa tanda tangan |
| ~~`BACKEND_URL`~~ | – | **dihapus** dari frontend (lihat §1) |

---

## 4. Alur memilih

```mermaid
sequenceDiagram
  participant B as Browser (surat-suara)
  participant N as proxy (Nginx/WAF)
  participant A as API Rust
  participant D as PostgreSQL
  B->>N: POST /api/suara {kandidat_id} + cookie
  N->>A: teruskan (lolos WAF)
  A->>A: sesi valid? role = pemilih?
  A->>D: BEGIN
  A->>D: SELECT status FROM pemilihan WHERE id=1 FOR SHARE
  Note over A,D: status ≠ dibuka → ROLLBACK, 409
  A->>D: SELECT 1 FROM candidates WHERE id=$1
  Note over A,D: tidak ada → ROLLBACK, 400
  A->>D: UPDATE users SET sudah_memilih=true<br/>WHERE id=$u AND role='pemilih' AND sudah_memilih=false
  Note over A,D: 0 baris → ROLLBACK, 409 "Kamu sudah memilih"
  A->>D: INSERT INTO ballots (kandidat_id) VALUES ($1)
  A->>D: INSERT INTO tanda_terima (kode) VALUES ($kode)
  A->>D: COMMIT
  A->>A: log suara_masuk (tanpa kandidat, tanpa kode)
  A-->>B: 201 {kode_tanda_terima}
  B->>B: simpan kode di sessionStorage → /tanda-terima
```

**Keputusan & alasan**
- **Update bersyarat, bukan "cek dulu lalu update".** Pada dua request bersamaan, yang kedua menunggu kunci baris, lalu melihat `sudah_memilih = true` dan mengubah 0 baris → 409.
- **`FOR SHARE` pada baris `pemilihan`.** Penutupan voting menunggu transaksi suara yang sedang berjalan selesai.
- **INSERT tanpa `RETURNING`.** Role aplikasi tidak punya SELECT di `ballots`.
- **Kode** dibuat di Rust dengan RNG kriptografis: 12 karakter dari alfabet tanpa huruf mirip, format `ABCD-EFGH-JKMN`. Bila kode bertabrakan (sangat jarang), INSERT gagal, seluruh transaksi batal, dan respons 409 `COBA_LAGI`; pemilih belum tercatat memilih.
- **Kode tidak pernah masuk URL** (yang tercatat di log proxy dan riwayat browser). Frontend memakai `sessionStorage` dan menghapusnya setelah ditampilkan.

### 4.1 Tanda terima, jual-beli suara, dan paksaan (revisi TL no. 2)
| Pertanyaan | Jawaban |
|---|---|
| Apa yang **bisa** dibuktikan kode? | Bahwa transaksi suara pemilih ini benar-benar masuk (commit). Cek kode → "Kode tercatat." |
| Apa yang **tidak bisa** dibuktikan? | **Pilihan kandidat.** Kode tidak tersimpan bersama kandidat (tabel terpisah), respons API tidak memuat kandidat, dan halaman tanda terima tidak menampilkan pilihan |
| Bisakah pembeli suara meminta kode sebagai bukti? | Kode hanya membuktikan orang itu **sudah memilih**, bukan memilih siapa. Itu tidak berguna bagi pembeli suara |
| Bisakah orang dalam (admin DB) + kode mengungkap pilihan? | Tidak lewat data. Tidak ada kolom yang menghubungkan `tanda_terima` dengan `ballots`. Sisa risikonya hanya urutan fisik baris (§2, batas yang jujur) |
| Batas yang jujur | (1) **Paksaan langsung:** pemaksa menonton atau merekam layar saat pemilih memilih. Ini masalah semua voting jarak jauh, dan aplikasi tidak bisa mencegahnya. Sistem nyata memakai bilik suara atau fitur "boleh memilih ulang, yang terakhir dihitung". Fitur itu tidak dipakai di sini karena bertentangan dengan aturan `ballots` INSERT-only dan menambah kerumitan. (2) Tangkapan layar **dialog konfirmasi** memperlihatkan pilihan, tapi tidak membuktikan suara itu benar-benar dikirim. (3) Kode tidak membuktikan bahwa suara **dihitung untuk kandidat yang benar**. Itu butuh kriptografi end-to-end verifiable, di luar lingkup tugas |
| Aturan turunan untuk Frontend | Halaman `/tanda-terima` **tidak boleh** menampilkan nama atau nomor kandidat; teks "Kode tidak memuat pilihanmu" tetap dipakai. Dialog konfirmasi boleh menampilkan pilihan (dibutuhkan pemilih) |

---

## 5. Status pemilihan

```mermaid
stateDiagram-v2
  [*] --> draft
  draft --> dibuka: panitia buka (min. 2 pasangan)
  dibuka --> ditutup: panitia tutup
  ditutup --> [*]
```

| Status | Pemilih | Panitia | Pengawas |
|---|---|---|---|
| draft | lihat pasangan, belum bisa memilih | tambah/ubah/hapus pasangan, buka | lihat partisipasi (0) |
| dibuka | memilih 1x | tutup, lihat partisipasi, export daftar hadir | lihat partisipasi |
| ditutup | lihat status saja | lihat hasil, export | **lihat hasil** |

- Transisi hanya maju: `UPDATE pemilihan SET status='dibuka' WHERE id=1 AND status='draft'`; 0 baris → 409.
- **Hasil dikunci dua kali:** endpoint `/api/hasil` → 409 bila belum `ditutup`, dan view `v_hasil` kosong bila belum `ditutup`.
- Pasangan calon hanya boleh diubah di `draft`, supaya daftar pilihan tidak berubah saat orang sedang memilih.

---

## 6. Sesi, cookie, dan MFA

**Cookie `pemira_sesi`**
| Atribut | Nilai | Alasan |
|---|---|---|
| Isi | 32 byte acak (base64url) | Tidak bisa ditebak, tidak berisi data |
| Di DB | `sessions.id_hash = SHA-256(token)` | Dump DB tidak bisa dipakai membajak sesi |
| `HttpOnly` | ya | JavaScript (dan XSS) tidak bisa membacanya |
| `Secure` | `COOKIE_SECURE=true` di Azure; `false` lokal (http) | Cookie hanya lewat HTTPS |
| `SameSite` | `Strict` | Menahan CSRF; ditambah API hanya menerima `Content-Type: application/json` |
| `Path` | `/` | |
| Masa berlaku | pemilih 15 menit, panitia/pengawas 30 menit (absolut); sesi menunggu MFA 5 menit | Pendek, tanpa logika perpanjangan |

**Alur login**
```mermaid
flowchart TD
  L[POST /api/auth/login] --> C{password benar?}
  C -- tidak --> G[gagal_login+1 · log login_gagal · 401<br/>5x gagal → terkunci 15 menit · 429]
  C -- ya --> R{role}
  R -- pemilih --> S[sesi mfa_ok=true · log login_sukses]
  R -- panitia/pengawas --> P[sesi mfa_ok=false, 5 menit<br/>perlu_mfa: true]
  P --> M[POST /api/auth/mfa kode 6 digit]
  M -- salah --> MG[log mfa_gagal · 401<br/>5x salah → sesi dihapus]
  M -- benar --> N[hapus sesi lama · buat sesi BARU mfa_ok=true<br/>log login_sukses]
```

**MFA: pendaftaran dan penyimpanan secret** (keputusan user no. 2 dan no. 5)
```mermaid
flowchart LR
  S[backend seed] -->|buat secret 20 byte acak| E[enkripsi AES-256-GCM<br/>kunci TOTP_ENC_KEY · nonce 12 byte acak<br/>AAD = user id]
  E --> DB[(users.totp_secret_enc + totp_nonce)]
  S -->|cetak SEKALI ke terminal| U[URI otpauth:// → dipindai panitia/pengawas]
  V[POST /api/auth/mfa] -->|baca baris user| DB
  V -->|dekripsi di memori| T[cek kode TOTP]
```
- **Tanpa halaman setup QR.** URI hanya dicetak saat `seed`, dan seed menolak jalan lagi bila `users` sudah berisi. Alasannya: tidak ada celah "siapa pun yang tahu password duluan bisa mendaftarkan MFA", dan ada satu halaman serta satu endpoint lebih sedikit. Layar "Aktivasi MFA" di `UI.md` dihapus.
- **AES-256-GCM** (AEAD = enkripsi + segel anti-ubah). Crate yang diusulkan `aes-gcm` (RustCrypto); Backend mengecek API-nya di docs.rs.
  - Nonce 12 byte acak per baris, disimpan di sebelah ciphertext. Nonce tidak rahasia, tapi tidak boleh dipakai ulang dengan kunci yang sama.
  - AAD = `user_id`, sehingga ciphertext yang dipindah ke baris user lain gagal didekripsi.
- **Kunci hanya di env** (`TOTP_ENC_KEY`, base64 32 byte), tidak pernah di DB atau repo.
  - `backend` dan `migrate` berhenti saat start bila kunci kosong atau panjangnya salah.
  - Dekripsi gagal → 500 + log, tanpa detail ke pengguna.
  - Kunci hilang berarti semua admin harus di-seed ulang. Rotasi kunci di luar lingkup.
- **Batas yang jujur:** enkripsi melindungi dari **dump DB saja** (backup bocor, SQL injection yang membaca tabel). Penyerang yang menguasai VM aplikasi bisa membaca env sekaligus DB. Karena itu hardening host tetap tugas anggota host.
- **TOTP:** 6 digit, periode 30 detik, toleransi ±1 langkah, SHA-1 (bawaan aplikasi authenticator). Crate yang diusulkan `totp-rs`.
- **Sesi di server, bukan JWT.** Logout benar-benar mencabut sesi (baris dihapus).
- **Sesi baru setelah MFA** (rotasi ID) mencegah *session fixation*.
- **Pesan login sama** untuk username dan password yang salah.
- **Penjaga role ada di backend** (`guard.rs`, `wajib_role(sesi, &[..])`). Frontend hanya mengarahkan halaman dari `GET /api/auth/me`.

---

## 7. Halaman (Next.js)

| Halaman | Role | Isi | Endpoint |
|---|---|---|---|
| `/login` | publik | NIM/username + password | `POST /api/auth/login` |
| `/mfa` | panitia, pengawas (sesi menunggu MFA) | kode 6 digit (verifikasi saja, tanpa aktivasi) | `POST /api/auth/mfa` |
| `/surat-suara` | pemilih | kartu pasangan (nomor, **inisial**, nama + prodi ketua & wakil, visi), cari, pilih + konfirmasi | `GET /api/pemilihan`, `GET /api/kandidat`, `POST /api/suara` |
| `/tanda-terima` | pemilih | kode (sekali tampil, **tanpa pilihan**) + form cek kode | `POST /api/tanda-terima/cek` |
| `/panitia` | panitia | status + buka/tutup, kelola pasangan (di draft), partisipasi, unduh daftar hadir | `/api/panitia/*`, `/api/partisipasi` |
| `/hasil` | panitia, pengawas | partisipasi; hasil per pasangan bila ditutup | `GET /api/partisipasi`, `GET /api/hasil` |

- **App shell:** header dengan nama pemilihan, nama pengguna + role, dan tombol keluar. Menu per role: pemilih → Surat suara; panitia → Panel, Hasil; pengawas → Hasil.
- **`/` mengarahkan** sesuai role dari `/api/auth/me`.
- Setiap halaman punya kondisi memuat, kosong, dan error, dengan teks dari `UI.md`.
- **Inisial:** huruf pertama dari kata pertama `nama_ketua` + huruf pertama dari kata pertama `nama_wakil`, contoh "Andi Pratama" & "Budi Santoso" → `AB`. Dihitung di frontend; API tidak mengirim field inisial.

---

## 8. Pembagian tugas per agent

Tujuan **M1**: pemilih bisa login dan memilih lewat `proxy` di Docker Compose. Setelah itu anggota WAF dan DB bisa mulai menguji.

```mermaid
gantt
  dateFormat YYYY-MM-DD
  title Urutan kerja Pemira
  section DevOps & Docs
  D1 revisi kerangka (migrate, roles, env, proxy) :d1, 2026-12-11, 1d
  D2 hardening image + README + CATATAN azure :d2, 2026-12-14, 2d
  D3 kartu belajar :d3, 2026-12-16, 1d
  section Backend
  B1 kerangka + migrasi + seed + health :b1, 2026-12-11, 1d
  B2 login/logout/me + sesi :b2, 2026-12-12, 1d
  B3 kandidat + pemilihan + suara :b3, 2026-12-12, 1d
  B4 MFA + lockout + log lengkap :b4, 2026-12-14, 1d
  B5 panitia + partisipasi + export + hasil :b5, 2026-12-14, 2d
  section Frontend & UI/UX
  F1 api.ts + app shell + login :f1, 2026-12-12, 1d
  F2 surat suara + tanda terima :f2, 2026-12-13, 1d
  F3 mfa + panitia + hasil :f3, 2026-12-15, 2d
  section User
  Uji §9 + review keamanan :u1, 2026-12-16, 2d
```

### 8.1 Backend M1 (final, siap diteruskan)
Branch berantai, masing-masing dibuat dari branch sebelumnya: `be/kerangka` → `be/skema` → `be/auth` → `be/suara`. Commit lokal, tidak push. Kompilasi dan tes lewat Docker (image resmi `rust`).

| Kode | Branch | File | Isi | Selesai bila |
|---|---|---|---|---|
| **B1** | `be/skema` | `backend/Cargo.toml`, `Dockerfile`, `src/main.rs`, `config.rs`, `error.rs`, `log.rs`, `seed.rs`, `auth/rahasia.rs`, `routes/health.rs`, `migrations/0001_skema.sql`, `0002_view.sql`, `0003_grant.sql` | 6 tabel §2 (CHECK, UNIQUE, FK), view `v_hasil`, GRANT persis KONTRAK B5. Subcommand `serve`/`migrate`/`seed`/`healthcheck`. Seed: 1 panitia, 1 pengawas, 10 pemilih, 3 pasangan (dengan prodi), `pemilihan` = `draft` (env `SEED_STATUS=dibuka` boleh untuk uji M1). Password acak + URI otpauth dicetak sekali; secret dienkripsi `rahasia.rs`. Seed menolak bila `users` sudah berisi. `GET /health` sesuai KONTRAK B3 | `migrate` lalu `seed` sukses dari volume kosong. Uji §9 no. 9, 15, 16, 17 lulus. `backend serve` tanpa `TOTP_ENC_KEY` berhenti dengan pesan jelas. `/health` 200 lewat proxy |
| **B2** | `be/auth` | `auth/password.rs`, `auth/sesi.rs`, `auth/guard.rs`, `routes/auth.rs` | login (argon2, hash palsu bila user tidak ada), logout, `me`, cookie §6, `wajib_role`, pengecekan JSON/8 KB, log `login_gagal`, `login_sukses`, `akses_ditolak`. Admin yang login mendapat `perlu_mfa: true` dan sesi `mfa_ok=false` (endpoint MFA menyusul di B4) | Uji §9 no. 1, 14 lulus. Uji no. 2 cukup bagian 401 dengan pesan sama (lockout di B4). Respons sama persis dengan KONTRAK A2 |
| **B3** | `be/suara` | `routes/pemilihan.rs`, `routes/kandidat.rs`, `routes/suara.rs` | `GET /api/pemilihan`, `GET /api/kandidat?cari=` (berparameter, mencari di `nama_ketua` dan `nama_wakil`), `POST /api/suara` (transaksi §4), `POST /api/tanda-terima/cek` (+ batas 10/menit), log `suara_masuk` | Uji §9 no. 3–7 lulus → **M1** tercapai (bersama D1, F1, F2) |

Aturan review Arsitek untuk M1: setiap file mudah dijelaskan di demo, tanpa ORM atau macro buatan sendiri, dan query SQL ditulis apa adanya dengan `$1`.

### 8.2 Tugas lain
| Kode | Agent | Branch | Isi | Selesai bila |
|---|---|---|---|---|
| **D1** | DevOps & Docs | `devops/kerangka` (lanjutan) | `deploy/db/00-roles.sh` (isi KONTRAK B5 bagian superuser; password dari env lewat variabel psql). Compose: teruskan `DB_MIGRATE_*`/`DB_APP_*` ke `db`; service `migrate` (image backend, `DATABASE_URL` role migrate, `TOTP_ENC_KEY`, tidak ikut `up`); `TOTP_ENC_KEY` + `COOKIE_SECURE` ke `backend`; hapus `SESSION_SECRET` & `BACKEND_URL`. `.env.example` sesuai §3. Proxy: tambah `X-Request-Id`, ganti `X-Forwarded-For` jadi `$remote_addr`, `client_max_body_size 8k` untuk `/api/`. Perbaiki `deploy/db/README.md` | `docker compose down -v && up` → role terbentuk; `run --rm migrate migrate` + `seed` jalan; `curl localhost:8080/health` 200 |
| **F1** | Frontend & UI/UX | `fe/login` | `lib/api.ts`, `types.ts` dari KONTRAK, `useSesi`, AppShell, `/login`, `/` | login pemilih di browser lewat proxy |
| **F2** | Frontend & UI/UX | `fe/surat-suara` | `/surat-suara` (inisial + prodi), konfirmasi, `/tanda-terima` (tanpa pilihan) | memilih → kode tampil; memilih lagi → "sudah memilih" |
| **B4** | Backend | `be/mfa` | `auth/mfa.rs`, `POST /api/auth/mfa`, rotasi sesi, lockout 5x (login & MFA), batas 10/menit per IP, log `mfa_gagal` | uji §9 no. 2, 8 |
| **B5** | Backend | `be/panitia` | buka/tutup, CRUD pasangan (draft), `/partisipasi`, export CSV + rate limit, `/hasil`, log `aksi_panitia` | uji §9 no. 10–13 |
| **F3** | Frontend & UI/UX | `fe/admin` | `/mfa` (verifikasi saja), `/panitia`, `/hasil` | alur panitia lengkap di browser |
| **D2** | DevOps & Docs | `devops/hardening` | image final non-root, tanpa shell/curl/wget, `read_only: true`; `deploy/azure/CATATAN.md` dari KONTRAK B; README | `docker exec backend sh` gagal; README dicoba dari clone bersih |
| **D3** | DevOps & Docs | `docs/kartu-belajar` | `KARTU-BELAJAR.md`: tanya-jawab demo, termasuk 4 pertanyaan di Ringkasan dan §4.1 | |

**Kenapa urutan ini:** B1, D1, dan F1 tidak saling menunggu (F1 cukup memakai KONTRAK). M1 hanya butuh auth pemilih + 4 endpoint suara. MFA dan panel admin menyusul, karena anggota WAF dan DB sudah bisa menguji SQL injection dan grant dengan alur pemilih saja. Enkripsi TOTP masuk B1 (bukan B4) supaya skema dan seed tidak berubah lagi setelah M1.

---

## 9. Daftar uji untuk user (QA dipegang user)

Siapkan: `docker compose down -v`, `docker compose up -d --build`, `docker compose run --rm migrate migrate`, `docker compose run --rm migrate seed` (catat password & URI yang tercetak). Lalu `H=http://localhost:8080`, dan pakai `curl -c c.txt -b c.txt -H "Content-Type: application/json"`.

| # | Uji | Langkah singkat | Hasil yang benar |
|---|---|---|---|
| 1 | Login pemilih | `POST $H/api/auth/login` NIM + password seed | 200, `Set-Cookie: pemira_sesi=...; HttpOnly; SameSite=Strict` |
| 2 | Login salah | password salah 6x | 401 dengan pesan sama; mulai percobaan ke-6 → 429; log `login_gagal` |
| 3 | Memilih | `POST /api/suara {"kandidat_id":1}` | 201 + `kode_tanda_terima` |
| 4 | Memilih dua kali | ulangi no. 3 | 409 `SUDAH_MEMILIH`; jumlah baris `ballots` tidak bertambah |
| 5 | Dua klik bersamaan | pemilih baru, 2 request sekaligus (`curl ... & curl ...`) | satu 201, satu 409 |
| 6 | SQL injection | `GET /api/kandidat?cari=' OR 1=1--` (WAF mode deteksi/belum ada) | 200 `[]`; dengan WAF aktif → 403 dari WAF |
| 7 | Role | pemilih → `POST /api/panitia/pemilihan/tutup` | 403; log `akses_ditolak` |
| 8 | MFA wajib | panitia login tanpa `/mfa` lalu `GET /api/partisipasi` | 401 `PERLU_MFA` |
| 9 | Hak DB | `docker compose exec db psql -U pemira_app -d pemira`: `UPDATE ballots SET kandidat_id=2;`, `SELECT * FROM ballots;`, `UPDATE users SET role='panitia';` | ketiganya `permission denied` |
| 10 | Hasil terkunci | `/api/hasil` saat `dibuka`; `SELECT * FROM v_hasil` sebagai app | 409; 0 baris |
| 11 | Tutup lalu hasil | panitia tutup → pengawas `/api/hasil` | 200; total suara = jumlah pemilih yang memilih |
| 12 | Memilih setelah tutup | pemilih yang belum memilih kirim suara | 409 `STATUS_TIDAK_SESUAI` |
| 13 | Export dibatasi | panitia export 2x dalam 1 menit; pemilih coba export | 200 lalu 429; pemilih 403; log `aksi_panitia` |
| 14 | Logout | logout lalu `/api/auth/me` dengan cookie lama | 401 |
| 15 | Kerahasiaan suara | `\d ballots` dan `\d tanda_terima` | `ballots` hanya `id, kandidat_id`; `tanda_terima` hanya `kode` |
| 16 | Secret MFA terenkripsi | `SELECT username, totp_secret_enc FROM users WHERE role<>'pemilih'` sebagai superuser | isi biner acak, bukan teks base32 dari URI |
| 17 | Kunci wajib | jalankan backend dengan `TOTP_ENC_KEY` kosong | container berhenti dengan pesan jelas, tanpa mencetak kunci |
| 18 | Tanda terima | cek kode yang benar dan kode asal | "tercatat: true" / "false", tanpa kandidat; halaman tanda terima tidak menampilkan pilihan |

---

## 10. Keputusan user (2026-12-11)
| # | Pertanyaan | Keputusan |
|---|---|---|
| 1 | Topologi Azure | Diterima: 1 VM DMZ (proxy/WAF + frontend + backend via Compose) + 1 VM DB di subnet Data + Log Analytics. Final diputuskan anggota Azure |
| 2 | Pendaftaran MFA | **Lewat seed**: URI otpauth dicetak sekali, tanpa halaman setup QR (§6) |
| 3 | Siapa melihat hasil | Diterima: panitia + pengawas, setelah ditutup |
| 4 | Jumlah tabel | Diterima. Revisi TL kemudian menambah tabel `tanda_terima`, jadi 6 tabel (§2, §4.1) |
| 5 | `totp_secret` | **Dienkripsi AES-256-GCM**, kunci `TOTP_ENC_KEY` dari env, nonce acak per baris (§6) |
| 6 | Login pemilih | Diterima: NIM + password dari seed, tanpa SSO |
| 7 | TLS/HTTPS | Diterima: anggota WAF di proxy; aplikasi memasang `Secure` lewat `COOKIE_SECURE` |
| 8 | CRUD kandidat | Diterima: CRUD di status draft |
| 9 | Foto kandidat | **Tanpa unggah foto, tampilkan inisial**; tambah `prodi_ketua` & `prodi_wakil` (§2, §7) |

Perubahan desain sesudah persetujuan yang **perlu diketahui user**:
- Tabel `tanda_terima` dipisah dari `ballots` (§4.1).
- Nama role migrasi mengikuti repo: `pemira_migrate`.
- `SESSION_SECRET` dan `BACKEND_URL` dihapus dari env.
