# Laporan Implementasi Log Terpusat, Alert & Monitoring — Pemira

- **Penanggung Jawab:** Anggota E (Log Terpusat, Alert & Laporan)
- **Lingkungan:** Azure (`rg-pemira`, Region `East Asia`)
- **Target VM:**
  - `vm-dmz` (`10.10.1.4` / IP Publik `40.83.91.116`) — Docker Compose (`proxy` WAF, `frontend`, `backend`)
  - `vm-data` (`10.10.2.4`, tanpa IP publik) — PostgreSQL 16 (`pemira`)

---

## A. Perekam Log di Dalam VM

### A.1 Sinkronisasi Waktu Server (`timedatectl`)

> Memastikan waktu `vm-dmz` dan `vm-data` sinkron (`Etc/UTC`, NTP aktif) agar urutan kejadian saat korelasi log antar-VM akurat.

- **Status:** `[x] Selesai`
- **Bukti Screenshot:**
  - ![a1 vm dmz](screenshot_log/a1%20vm%20dmz.png)
  - ![a1 vm data](screenshot_log/a1%20vm%20data.png)

### A.2 Konfigurasi Log PostgreSQL 16 (`vm-data`)

> Mencatat koneksi masuk/putus (`log_connections = on`, `log_disconnections = on`), error statement (`log_min_error_statement = error`), IP pengirim (`log_line_prefix = '%m [%p] %q%u@%d/%h '`), serta perubahan struktur/hak (`log_statement = ddl`) tanpa mencatat query suara pemilih.

- **Lokasi Log:** `/var/log/postgresql/postgresql-16-main.log`
- **Status:** `[x] Selesai` (diterapkan aman via `ALTER SYSTEM` + `pg_reload_conf()`, tanpa menjalankan ulang migrate/seed)
- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-1.png)

### A.3 Keputusan Pengambilan Log Container Docker (`vm-dmz`)

> Menggunakan Azure Monitor Agent (AMA) untuk membaca file log JSON bawaan Docker (`/var/lib/docker/containers/*/*-json.log`) dengan transformasi KQL di `dcr-pemira-docker-v2`, sehingga `docker-compose.prod.yml` tidak perlu diubah dan `docker compose logs` tetap berjalan normal.

- **Sumber di Container:**
  - `backend` (`pemira-api`) → JSON per baris di `stdout`
  - `proxy` (`pemira-waf` & ModSecurity) → access log JSON (`stdout`) + error/CRS ModSecurity (`stderr`)
- **Status:** `[x] Selesai`

### A.4 Pencatatan Sistem & `auditd` (Koordinasi dengan Anggota D)

> Mencatat login SSH, penggunaan `sudo`, perubahan file penting (`sshd_config`, `pg_hba.conf`, `postgresql.conf`, `.env.prod`, `/etc/cron*`), perubahan akun/admin, perintah `docker`, serta eksekusi `curl`/`wget` yang diteruskan ke `syslog`.

- **Status:** `[ ] Diteruskan ke Syslog setelah Anggota D mengaktifkan audisp-syslog`

---

## B. Pengiriman Log ke Azure (`law-pemira`)

### B.1 Log Analytics Workspace, Retensi & Batas Biaya

- **Nama Workspace:** `law-pemira` (`rg-pemira`, `East Asia`)
- **Data Collection Endpoint:** `dce-pemira`
- **Batas Biaya Harian (Daily Cap):** `0.1 GB/hari`
- **Masa Simpan Log (Retention):** `30 hari`
- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-2.png)
    -> Daily cap (0.1 GB) & Data Retention (30 hari)

### B.2 Konfigurasi AMA & Data Collection Rules (DCR)

| Nama DCR               | Target VM           | Sumber Log                                                                     | Tabel Tujuan        | Status |
| ---------------------- | ------------------- | ------------------------------------------------------------------------------ | ------------------- | ------ |
| `dcr-pemira-syslog`    | `vm-dmz`, `vm-data` | Linux Syslog (`auth`, `authpriv`, `cron`, `syslog`, `daemon`, `audit`, `user`) | `Syslog`            | `[x]`  |
| `dcr-pemira-docker-v2` | `vm-dmz`            | `/var/lib/docker/containers/*/*-json.log` (transform KQL → `log`, `stream`)    | `PemiraDocker_CL`   | `[x]`  |
| `dcr-pemira-postgres`  | `vm-data`           | `/var/log/postgresql/postgresql-16-main.log`                                   | `PemiraPostgres_CL` | `[x]`  |

- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-3.png)

### B.3 Azure Activity Log & NSG Flow Logs

- **Azure Activity Log → `law-pemira`:** `[x] Terhubung` (kategori `Administrative` & `Security` ke `AzureActivity`)
- **NSG Flow Logs (Opsional):** `[x] Tidak digunakan (hemat kredit Azure for Students)`
- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-10.png)

### B.4 Verifikasi Data Masuk di Log Analytics

- **Bukti Screenshot Query KQL:**
  - ![alt text](screenshot_log/image-4.png)
  - ![alt text](screenshot_log/image-5.png)
  - ![alt text](screenshot_log/image-6.png)
  - ![alt text](screenshot_log/image-7.png)

---

## C. Alert Rules & Pengujian Insiden Keamanan

- **Action Group:** `ag-pemira-soc` (Notifikasi Email Tim)
- **Daftar 10 Alert Rules Aktif:**
  1. `alert-pemira-sqli-waf`
  2. `alert-pemira-bruteforce-login`
  3. `alert-pemira-bruteforce-mfa`
  4. `alert-pemira-akses-ditolak`
  5. `alert-pemira-datagrab-export`
  6. `alert-pemira-db-security`
  7. `alert-pemira-ssh-login`
  8. `alert-pemira-host-auditd`
  9. `alert-pemira-backend-500`
  10. `alert-pemira-activity-log`

### C.1 Daftar Alert Rule Terpasang

- ![alt text](screenshot_log/image-8.png)

### C.2 Hasil Uji Alert Aplikasi & WAF (`PemiraDocker_CL`)

#### 1. Serangan SQL Injection & Blokir WAF (`alert-pemira-sqli-waf`) — **Terbukti `Fired`**

- **Skenario Uji:** Mengirim payload `GET /api/kandidat?cari=' OR 1=1--` lewat `curl.exe`, diblokir WAF dengan `403 Forbidden`.
- **Bukti Log & Email Alert:** ![alt text](screenshot_log/image-9.png)

#### 2. Brute Force Login & Rate Limit 429 (`alert-pemira-bruteforce-login`) — **Terbukti `Fired`**

- **Skenario Uji:** Mengirim 11x percobaan `POST /api/auth/login` dengan sandi salah ke akun dummy `uji-alert-e` (menghasilkan `401` `login_gagal` dan `429` dari rate limit WAF).
- ![alt text](screenshot_log/image-11.png)

#### 3. Brute Force MFA (`alert-pemira-bruteforce-mfa`)

- **Status:** Alert rule aktif (`mfa_gagal >= 3` per username); pengujian pemicu langsung menunggu skenario uji akun admin panitia/pengawas.

#### 4. Akses Ditolak Admin (`alert-pemira-akses-ditolak`)

- **Status:** Alert rule aktif (`event == "akses_ditolak"`); pengujian pemicu langsung menunggu skenario uji akun pemilih mengakses endpoint panitia.

#### 5. Data Grab Export (`alert-pemira-datagrab-export`)

- **Status:** Alert rule aktif (`aksi == "export" > 3` dalam 10 menit atau status `429` / `bytes_sent > 50000` pada `/api/panitia/export`); pengujian pemicu langsung menunggu skenario uji akun panitia.

### C.3 Hasil Uji Alert Database (`PemiraPostgres_CL`)

#### 6. Database Security: Auth Gagal, Permission Denied & DDL (`alert-pemira-db-security`)

- **Skenario Uji:** Uji koneksi ke PostgreSQL `vm-data` dengan user `pemira_app` dan sandi salah (`FATAL: password authentication failed for user "pemira_app"`).
- **Bukti Log:** ![alt text](screenshot_log/image-12.png)

### C.4 Hasil Uji Alert Host, Portal & Kesehatan Server

#### 7. Login SSH Berhasil (`alert-pemira-ssh-login`) — **Terbukti Aktif di `Syslog`**

- **Skenario Uji:** Koneksi SSH ke `vm-dmz` dan `vm-data` (`Accepted publickey`).
- **Bukti Log:** ![alt text](screenshot_log/image-13.png)

#### 8. Perubahan File Penting / Cron / Tool Download (`alert-pemira-host-auditd`)

- **Status:** Alert rule aktif memantau log `auditd` di `Syslog`; pengujian pemicu menunggu aktivasi aturan `auditd` + `audisp-syslog` oleh Anggota D.

#### 9. Error Server 500 Backend (`alert-pemira-backend-500`)

- **Status:** Alert rule aktif memantau `level == "ERROR"` pada `pemira-api`.

#### 10. Perubahan Resource di Portal Azure (`alert-pemira-activity-log`)

- **Status:** Alert rule aktif memantau `AzureActivity` (`Administrative` pada NSG, VM, dan IAM).

---

## D. Dashboard CCTV (`wb-pemira-cctv`)

> Satu tampilan terpadu di Azure Workbook untuk pemantauan dan demo ke dosen.

- **Nama Workbook:** `wb-pemira-cctv` (`rg-pemira`, `East Asia`)
- **Panel yang Ditampilkan:**
  1. `Tren Login Gagal vs Login Sukses`
  2. `Blokir WAF (403) & Rate Limit (429)`
  3. `Suara Masuk per Jam (Anonim)`
  4. `Aktivitas Login SSH & Sudo`
  5. `Status Kesehatan VM (Heartbeat)`
- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-14.png)
  - ![alt text](screenshot_log/image-15.png)
    ("Panel Suara Masuk masih kosong karena belum dilakukan simulasi pencoblosan (POST /api/suara).")
  - ![alt text](screenshot_log/image-16.png)

---

## E. Audit Privasi & Kontrol Akses Log

### E.1 Verifikasi Tidak Ada Data Rahasia di Log

- **Backend (`pemira-api`):**
  - Terverifikasi pada baris log `login_gagal` (`username: "uji-alert-e"`, `alasan: "tidak_ada"`) bahwa **password, kode TOTP, cookie sesi, kode tanda terima, dan pilihan kandidat tidak pernah dicatat**.
  - ![alt text](screenshot_log/image-17.png)
- **WAF (`pemira-waf` & ModSecurity):**
  - Dikonfirmasi dengan Anggota WAF (Ganestri): setelan ModSecurity di `vm-dmz` menggunakan `MODSEC_AUDIT_LOG_PARTS: "AZ"`, format `Native`, debug level `0`, dan bagian `C` (request body) tidak aktif, sehingga isi form login/MFA tidak tercatat di log audit WAF.

### E.2 Pembatasan Akses Workspace (`law-pemira`)

- Akses ke `law-pemira` dibatasi melalui Azure RBAC (IAM) hanya untuk anggota tim Pemira.
- **Bukti Screenshot:**
  - ![alt text](screenshot_log/image-18.png)

---

## F. Catatan Koordinasi Firewall Outbound (Anggota D)

Pengecualian outbound yang dikoordinasikan agar AMA tetap berjalan saat VM dikunci:

- **NSG (`nsg-data` & `nsg-dmz`):** Allow Outbound TCP `443` ke Service Tag `AzureMonitor` dan `AzureActiveDirectory` (priority di atas `Deny-Internet-Keluar`).
- **Host Firewall OS (jika pakai `ufw` default deny outgoing):** Allow ke `168.63.129.16` (port `53`, `80`, `32526`), `169.254.169.254` (port `80`), dan HTTPS `443` ke endpoint Azure Monitor / Entra ID.
- **Integrasi `auditd`:** Mengaktifkan `/etc/audit/plugins.d/syslog.conf` (`active = yes`, `args = LOG_INFO`) agar event `auditd` masuk ke `Syslog`.
