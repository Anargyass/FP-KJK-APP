# Hardening Host & Deteksi Intrusi (`vm-dmz` dan `vm-data`)

## Ringkasan (1 halaman)

- **Apa:** pengamanan akses SSH, pemasangan deteksi host (`auditd` + `audisp-syslog` ke Syslog), backup & penguatan PostgreSQL (`pg_dump`, `hostssl`, `CONNECTION LIMIT`), pengamanan cookie sesi (`COOKIE_SECURE=true`), pembaruan paket OS, serta firewall `ufw` (inbound & outbound ketat) + `fail2ban` pada kedua VM Azure Ubuntu 24.04 (`vm-dmz` `10.10.1.4` dan `vm-data` `10.10.2.4`).
- **Kenapa:** menutup celah login `root` dan brute-force SSH, memastikan aktivitas dua kartu serangan (**New cron job** dan **Tool download**) tercatat di log host sekaligus otomatis diteruskan ke Syslog untuk Azure Log Analytics, memaksa enkripsi TLS pada koneksi database, mengamankan cookie sesi HTTPS, membatasi koneksi keluar liar dari VM, serta menyediakan cadangan database sebelum perubahan sistem.
- **Urutan singkat:**
  1. Pastikan kunci SSH anggota tim sudah terdaftar di `~/.ssh/authorized_keys` pada kedua VM.
  2. Terapkan hardening SSH (`/etc/ssh/sshd_config.d/00-pemira-hardening.conf`), validasi dengan `sshd -t`, lalu muat ulang `ssh`.
  3. Pasang `auditd` + `audispd-plugins`, aktifkan aturan permanen (`/etc/audit/rules.d/99-pemira-audit.rules`), dan aktifkan `audisp-syslog` (`/etc/audit/plugins.d/syslog.conf` → `active = yes`) agar log masuk ke `/var/log/syslog`.
  4. Buat backup database `pg_dump` di `vm-data`, pasang pembaruan paket Ubuntu di kedua VM, dan reboot `vm-data` agar seluruh pembaruan aktif.
  5. Aktifkan `COOKIE_SECURE=true` di `vm-dmz` (hapus berkas cadangan `.env.prod.bak-tag`), wajibkan `hostssl` + `CONNECTION LIMIT 20` di PostgreSQL `vm-data`, serta aktifkan `ufw` (inbound & outbound ketat) dan `fail2ban` (`sshd`) di kedua VM.
  6. **Tahap akhir di Azure Portal (setelah Anggota E memasang Azure Monitor Agent):** pasang 3 aturan `NSG outbound` pada `nsg-data` (`Allow AzureMonitor 443`, `Allow AzureActiveDirectory 443`, `Deny Internet *`).
- **Bagian yang harus diingat:**
  - Skrip `deploy/hardening/harden-host.sh` fokus pada hardening SSH + `auditd` + `audisp-syslog` dan **tidak menyentuh** PostgreSQL, Docker, `.env.prod`, maupun aturan firewall.
  - Log `auditd` tercatat di `/var/log/audit/audit.log` dan otomatis diteruskan ke `/var/log/syslog` (`audisp-syslog`) di kedua VM dengan key konsisten: `cron_mod` dan `tool_download`.
  - Karena `ufw` di OS tidak mendukung *Azure Service Tag*, penyempitan port `443` keluar khusus `AzureMonitor` & `AzureActiveDirectory` pada `vm-data` dilakukan di lapisan **NSG Outbound Azure (`nsg-data`)**.

---

## Penjelasan per file & konfigurasi

| File | Lokasi | Fungsi |
|---|---|---|
| `deploy/hardening/harden-host.sh` | Repo (dijalankan di `vm-dmz` & `vm-data`) | Skrip idempoten untuk menerapkan hardening SSH dan memasang aturan `auditd` |
| `00-pemira-hardening.conf` | `/etc/ssh/sshd_config.d/` di kedua VM | Mematikan login `root` & password serta membatasi percobaan autentikasi |
| `99-pemira-audit.rules` | `/etc/audit/rules.d/` di kedua VM | Aturan permanen `auditd` untuk kartu *New cron job* (`cron_mod`) dan *Tool download* (`tool_download`) |

### 1. Konfigurasi SSH (`/etc/ssh/sshd_config.d/00-pemira-hardening.conf`)

```text
PermitRootLogin no
PasswordAuthentication no
KbdInteractiveAuthentication no
PubkeyAuthentication yes
MaxAuthTries 3
```

File diberi awalan `00-` karena OpenSSH mengevaluasi file secara alfabetis dan **nilai pertama yang dibaca yang berlaku**. Dengan `00-`, aturan ini selalu menang atas berkas bawaan cloud-init (`50-cloud-init.conf`, `50-cloudimg-settings.conf`, `60-cloudimg-settings.conf`).

### 2. Aturan `auditd` (`/etc/audit/rules.d/99-pemira-audit.rules`)

```text
# Kartu: New cron job - pantau perubahan cron di sistem & user
-w /etc/crontab -p wa -k cron_mod
-w /etc/cron.d -p wa -k cron_mod
-w /etc/cron.daily -p wa -k cron_mod
-w /etc/cron.hourly -p wa -k cron_mod
-w /etc/cron.weekly -p wa -k cron_mod
-w /etc/cron.monthly -p wa -k cron_mod
-w /var/spool/cron/crontabs -p wa -k cron_mod

# Kartu: Tool download - pantau eksekusi curl dan wget di host
-w /usr/bin/curl -p x -k tool_download
-w /usr/bin/wget -p x -k tool_download
```

---

## Cara menerapkan di kedua VM

> **Peringatan:** Jangan tutup sesi SSH yang sedang aktif sebelum memastikan sesi SSH baru dengan kunci `ed25519` berhasil masuk.

### Di `vm-dmz` (`40.83.91.116` / `10.10.1.4`)

```powershell
scp deploy/hardening/harden-host.sh azureuser@40.83.91.116:~/
ssh azureuser@40.83.91.116 "sudo bash ~/harden-host.sh"
```

### Di `vm-data` (`10.10.2.4`, lewat jump host `vm-dmz`)

```powershell
scp -J azureuser@40.83.91.116 deploy/hardening/harden-host.sh azureuser@10.10.2.4:~/
ssh -J azureuser@40.83.91.116 azureuser@10.10.2.4 "sudo bash ~/harden-host.sh"
```

---

## Integrasi untuk Log Analytics & Alert (Anggota E)

Kedua VM (`vm-dmz` dan `vm-data`) sudah menulis log deteksi host secara persisten dengan format dan key yang seragam:

| Parameter | Nilai |
|---|---|
| Path log host | `/var/log/audit/audit.log` dan diteruskan ke `/var/log/syslog` via `audisp-syslog` |
| Plugin Syslog | `/etc/audit/plugins.d/syslog.conf` (`active = yes`, `path = /sbin/audisp-syslog`, `args = LOG_INFO`) |
| Service | `auditd` (`enabled` dan `active`), `audispd-plugins` terpasang |
| Key kartu **New cron job** | `cron_mod` |
| Key kartu **Tool download** | `tool_download` |

---

## Penguatan Tambahan yang Sudah Diterapkan di VM Produksi

Selain SSH dan `auditd`, penguatan berikut sudah diterapkan dan diverifikasi di kedua VM:

| # | Area | VM | Konfigurasi yang Diterapkan |
|---|---|---|---|
| 1 | Backup database (`pg_dump`) | `vm-data` | Backup format custom terkompresi (`pg_dump -Fc pemira`) di `/var/backups/pemira/pemira-20261214-0958.dump` (folder `700`, file `600` milik `root`, terverifikasi `pg_restore -l`). |
| 2 | Pembaruan paket OS & reboot | `vm-data`, `vm-dmz` | Seluruh 15 paket tertunda di `vm-data` dan 16 paket di `vm-dmz` telah di-upgrade. `vm-data` telah di-reboot bersih (`reboot-required` hilang); `vm-dmz` tidak memerlukan reboot (`NO_REBOOT_REQUIRED`). |
| 3 | Cookie sesi & file rahasia | `vm-dmz` | `COOKIE_SECURE` diubah dari `false` menjadi `true` di `/opt/pemira/.env.prod` (`chmod 600`) setelah HTTPS aktif; berkas cadangan `/opt/pemira/.env.prod.bak-tag` dihapus setelah container `backend` terbukti `healthy`. |
| 4 | Wajib enkripsi TLS DB (`hostssl`) | `vm-data` | Baris `pemira_app` dan `pemira_migrate` pada `/etc/postgresql/16/main/pg_hba.conf` diubah dari `host` menjadi `hostssl` (salinan cadangan disimpan di `pg_hba.conf.bak-hostssl`) lalu dimuat ulang tanpa downtime (`SELECT pg_reload_conf()`). |
| 5 | Batas koneksi role aplikasi | `vm-data` | `ALTER ROLE pemira_app CONNECTION LIMIT 20;` (pool backend memakai `max_connections(10)`, sehingga `20` memberi ruang aman untuk restart sekaligus mencegah kehabisan koneksi DB). |
| 6 | Firewall host (`ufw` inbound & outbound) | `vm-dmz`, `vm-data` | `ufw` aktif dengan **`default deny incoming` dan `default deny outgoing`** di kedua VM. **Inbound:** `vm-data` hanya membuka `5432/tcp` & `22/tcp` dari `10.10.1.4`; `vm-dmz` membuka `22/tcp`, `80/tcp`, `443/tcp` (port Docker tetap disaring utama oleh NSG). **Outbound:** kedua VM hanya mengizinkan komunikasi antar VM (`5432`/`22`, termasuk `route allow` Docker `vm-dmz` → `10.10.2.4:5432`), `168.63.129.16` (WireServer), `169.254.169.254` (IMDS), DNS (`53`), NTP (`123/udp`), dan HTTPS (`443/tcp` — pada `vm-data` dipersempit di NSG `nsg-data` khusus `AzureMonitor` & `AzureActiveDirectory`). |
| 7 | Proteksi brute-force SSH (`fail2ban`) | `vm-dmz`, `vm-data` | `fail2ban` + `python3-systemd` aktif dengan jail `sshd` (`backend = systemd`, `maxretry = 5`, `findtime = 10m`, `bantime = 1h` di `/etc/fail2ban/jail.d/00-sshd.local`). Di `vm-data`, `10.10.1.4` dimasukkan ke `ignoreip` agar jump host tidak mengunci seluruh tim secara tidak sengaja. |

---

## Lapis akhir: container, TLS database terverifikasi, pemindai dependensi

**Status:** sudah diterapkan di produksi pada 17 Desember 2026 (lihat bukti deploy di bawah).

| Area | File | Isi |
|---|---|---|
| Hardening container | `docker-compose.prod.yml` | `frontend`, `backend`, `migrate`: `read_only`, `cap_drop: [ALL]`, `no-new-privileges`, `pids_limit: 200`, `/tmp` di `tmpfs` dengan `noexec,nosuid,nodev`. `proxy` cukup `no-new-privileges` karena menulis config dan log. |
| TLS DB `verify-full` | `deploy/vm-data/setup-db-tls.sh`, `docker-compose.prod.yml` | Skrip membuat CA kecil dan sertifikat server dengan SAN `IP:10.10.2.4`, menyalakan `ssl=on` dan `TLSv1.2` minimum. Backend memeriksa sertifikat lewat `DB_SSL`. |
| Pemindai dependensi | `.github/dependabot.yml`, `.github/workflows/audit-keamanan.yml` | Dependabot mingguan (cargo, npm, docker, actions). Workflow `cargo audit`, `pnpm audit`, `npm audit`, dan Trivy di tiap PR ke `main` dan tiap Senin. |

**Langkah pasang TLS `verify-full` (sekali, urut):**

1. Backup: `sudo -u postgres pg_dump -Fc pemira > /var/backups/pemira/pemira-$(date +%Y%m%d-%H%M).dump`.
2. Di `vm-data`: `sudo bash setup-db-tls.sh`. Pindahkan `ca.key` keluar server setelah selesai.
3. Salin `/tmp/db-ca.crt` ke `vm-dmz`: `/opt/pemira/certs/db-ca.crt` (izin `644`).
4. Di `/opt/pemira/.env.prod` tambahkan `DB_SSL=sslmode=verify-full&sslrootcert=/certs/db-ca.crt`.
5. `docker compose -f docker-compose.prod.yml --env-file .env.prod up -d`, lalu cek `/health` dan `SELECT usename, ssl, version FROM pg_stat_ssl JOIN pg_stat_activity USING (pid);`.

Rollback: hapus baris `DB_SSL` lalu `up -d` lagi (kembali ke `sslmode=prefer`).

Uji lokal (stack terpisah, Postgres 16 dengan sertifikat uji): `migrate` selesai dengan CA benar; dengan CA palsu gagal `invalid peer certificate: UnknownIssuer`; `pg_stat_ssl` menunjukkan `pemira_app | t | TLSv1.3`; tulis ke `/usr/local/bin` dan `/app` ditolak `Read-only file system`; program yang disalin ke `/tmp` ditolak `Permission denied`; frontend menjawab `200` untuk `/login`.

### Bukti deploy produksi, 17 Desember 2026

Diterapkan setelah PR #17 di-merge. Image aplikasi tetap `sha-d7a6f05` (tanpa migrasi). Akses SSH dibuka sementara di NSG `vm-dmz` khusus satu IP, lalu ditutup lagi setelah selesai (uji ulang: `Connection timed out`).

| # | Langkah | VM | Bukti |
|---|---|---|---|
| 1 | Backup database | `vm-data` | `/var/backups/pemira/pemira-sebelum-tls-verify-20261217-0706.dump` (`-rw-------` `root`, `pg_restore -l` membaca 8 tabel data) |
| 2 | Kondisi awal TLS | `vm-data` | `ssl = on` tetapi memakai sertifikat bawaan Ubuntu (`ssl-cert-snakeoil.pem`), jadi backend belum bisa memeriksa identitas server |
| 3 | `setup-db-tls.sh` | `vm-data` | Hash skrip di server sama dengan `main`; `openssl verify`: `server.crt: OK`; `ssl_cert_file = /etc/postgresql/16/main/tls/server.crt`; log PostgreSQL bersih setelah reload. CA `pemira-db-ca` berlaku sampai 21 Maret 2029 |
| 4 | Kunci CA dipindah | `vm-data` | `ca.key` disalin ke penyimpanan offline pemegang deploy (dicek cocok dengan `ca.crt`), lalu dihapus dari server dengan `shred -u` |
| 5 | Backup konfigurasi | `vm-dmz` | `docker-compose.prod.yml.bak-tls-20261217-1406` dan `.env.prod.bak-tls-20261217-1406` |
| 6 | Pasang compose baru, CA, `DB_SSL` | `vm-dmz` | `docker compose config -q` valid; `certs/db-ca.crt` izin `644` |
| 7 | `up -d` | `vm-dmz` | Ketiga container hidup, `backend` dan `proxy` `healthy` dalam hitungan detik |

**Verifikasi setelah deploy:**

| Uji | Hasil |
|---|---|
| `GET /health` (publik) | `{"db":"ok","status":"ok"}` |
| `GET /login` | `200` |
| `GET /api/kandidat` tanpa sesi | `401` (sesuai harapan) |
| `DATABASE_URL` di container `backend` (sandi disamarkan) | `...@10.10.2.4:5432/pemira?sslmode=verify-full&sslrootcert=/certs/db-ca.crt` |
| `pg_stat_ssl` di `vm-data` | `pemira_app \| t \| TLSv1.3 \| 10.10.1.4` |
| `docker inspect pemira-backend-1` | `ReadonlyRootfs=true`, `CapDrop=[ALL]`, `no-new-privileges:true`, `PidsLimit=200`, `User=10001` |
| `docker inspect pemira-frontend-1` | `ReadonlyRootfs=true`, `CapDrop=[ALL]`, `no-new-privileges:true`, `PidsLimit=200`, `User=node` |
| `docker inspect pemira-proxy-1` | `no-new-privileges:true` (tanpa read-only, sesuai rancangan) |
| `touch /usr/local/bin/x` di `backend` | `Read-only file system` |
| Dependabot (GitHub Settings) | Dependabot alerts, malware alerts, dan security updates `On` |
| Workflow `audit-keamanan` di PR #17 | `success` |

Rollback bila perlu: kembalikan kedua berkas `.bak-tls-20261217-1406` lalu `up -d`.

---

## Uji dan bukti untuk laporan

Pengujian sudah dijalankan pada kedua VM (`vm-dmz` dan `vm-data`) tanpa mengganggu layanan aplikasi maupun PostgreSQL.

| # | Uji | Target | Perintah / Cara | Hasil yang benar |
|---|---|---|---|---|
| 1 | Konfigurasi SSH efektif | `vm-dmz`, `vm-data` | `sudo sshd -T \| grep -E 'permitrootlogin\|passwordauthentication\|kbdinteractiveauthentication\|pubkeyauthentication\|maxauthtries'` | `permitrootlogin no`, `passwordauthentication no`, `kbdinteractiveauthentication no`, `pubkeyauthentication yes`, `maxauthtries 3` |
| 2 | Login `root` ditolak | `vm-dmz`, `vm-data` | `ssh root@40.83.91.116` dan `ssh -J azureuser@40.83.91.116 root@10.10.2.4` | `Permission denied (publickey)` |
| 3 | Login tanpa kunci (password) ditolak | `vm-dmz`, `vm-data` | `ssh -o PubkeyAuthentication=no azureuser@40.83.91.116` dan versi `-J` ke `10.10.2.4` | `Permission denied (publickey)` |
| 4 | Login dengan SSH key tetap berhasil | `vm-dmz`, `vm-data` | `ssh azureuser@40.83.91.116 "echo LOGIN_KEY_OK && hostname"` dan versi `-J` ke `10.10.2.4` | `LOGIN_KEY_OK` + hostname VM |
| 5 | Layanan `auditd` & aturan aktif | `vm-dmz`, `vm-data` | `sudo systemctl is-active auditd` dan `sudo auditctl -l` | `active` dan seluruh 9 aturan (`cron_mod` + `tool_download`) tampil |
| 6 | Deteksi kartu **New cron job** | `vm-dmz`, `vm-data` | Buat lalu hapus `/etc/cron.d/uji-audit-cron`, cek `sudo ausearch -k cron_mod -i \| tail -n 20` | Event `nametype=CREATE` dan `nametype=DELETE` pada `/etc/cron.d/uji-audit-cron` tercatat dengan `key=cron_mod` |
| 7 | Deteksi kartu **Tool download** | `vm-dmz`, `vm-data` | Jalankan `curl --version > /dev/null` dan `wget --version > /dev/null`, cek `sudo ausearch -k tool_download -i \| tail -n 25` | Event `syscall=execve` pada `/usr/bin/curl` dan `/usr/bin/wget` tercatat dengan `key=tool_download`, tanpa false positive dari healthcheck container |
| 8 | Backup `pg_dump` valid | `vm-data` | `sudo ls -lh /var/backups/pemira/*.dump` dan `sudo pg_restore -l <file> \| head -n 20` | File izin `-rw-------` milik `root`, daftar TOC tabel & ACL terbaca normal |
| 9 | Update & persistensi pasca-reboot | `vm-data`, `vm-dmz` | Cek `/var/run/reboot-required`, `sudo systemctl is-active postgresql auditd ssh`, `sudo auditctl -l` | `vm-data` bebas `reboot-required`, semua layanan `active`, 9 rule `auditd` tetap aktif; `vm-dmz` `NO_REBOOT_REQUIRED` |
| 10 | `COOKIE_SECURE=true` aktif | `vm-dmz` | `docker inspect pemira-backend-1 ... \| grep '^COOKIE_SECURE='` dan `ls -la /opt/pemira/.env*` | `COOKIE_SECURE=true`, `pemira-backend-1` `healthy`, `.env.prod.bak-tag` sudah tidak ada |
| 11 | PostgreSQL `hostssl` & batas koneksi | `vm-data` | Query `pg_hba_file_rules` dan `pg_roles` (`rolconnlimit`) | `type = hostssl` tanpa error untuk `pemira_app` & `pemira_migrate`; `pemira_app` `rolconnlimit = 20` |
| 12 | `audisp-syslog` meneruskan log ke Syslog | `vm-dmz`, `vm-data` | Jalankan `curl --version > /dev/null` lalu `sudo grep 'tool_download' /var/log/syslog \| tail -n 5` | Log `audisp-syslog` berisi `key="tool_download"` dan `exe="/usr/bin/curl"` langsung muncul di `/var/log/syslog` |
| 13 | `ufw` (inbound + outbound) & `fail2ban` aktif | `vm-dmz`, `vm-data` | `sudo ufw status verbose`, `sudo fail2ban-client status sshd`, `curl -I --max-time 5 http://example.com`, dan `nc -zv -w 3 1.1.1.1 4444` | `ufw` `Status: active` (`deny incoming`, `deny outgoing`), HTTP port `80` & port `4444` keluar diblokir, jail `sshd` `fail2ban` aktif |
| 14 | PostgreSQL & aplikasi tidak terganggu | `vm-data` & publik | `sudo systemctl is-active postgresql` di `vm-data`, dan `curl.exe -i https://pemira-k3.eastasia.cloudapp.azure.com/health` | `active` dan `HTTP/1.1 200 OK` dengan body `{"db":"ok","status":"ok"}` |

---

## Kartu belajar (tanya-jawab demo)

**1. Kenapa file SSH diberi nama `00-pemira-hardening.conf`, bukan `99-...`?**
Di OpenSSH, parameter pertama yang terbaca adalah yang dipakai. Ubuntu/Azure membawa file bawaan `50-cloud-init.conf` dan `60-cloudimg-settings.conf`, jadi awalan `00-` memastikan aturan hardening kita selalu dievaluasi lebih dulu.

**2. Sebelumnya `PermitRootLogin` bernilai `without-password`. Kenapa tetap diubah ke `no`?**
`without-password` masih mengizinkan login `root` apabila ada kunci SSH di `/root/.ssh/authorized_keys`. Dengan `no`, login langsung sebagai `root` ditolak sepenuhnya di level daemon SSH.

**3. Container `proxy` di `vm-dmz` menjalankan `curl` tiap 30 detik untuk healthcheck. Kenapa tidak memicu spam alert `tool_download`?**
Aturan `-w /usr/bin/curl -p x -k tool_download` memantau eksekusi berdasarkan inode berkas `/usr/bin/curl` milik OS host, bukan berkas `/usr/bin/curl` di dalam overlayfs container Docker. Hasil uji di `vm-dmz` membuktikan tidak ada log spam dari healthcheck container.

**4. Kenapa pembatasan koneksi keluar (`NSG outbound` / `ufw`) tidak dipasang sejak awal?**
Pemasangan `auditd`, update keamanan paket Ubuntu, dan instalasi Azure Monitor Agent (Anggota E) masih memerlukan akses internet keluar. Pembatasan outbound dipasang paling akhir agar proses tersebut tidak terblokir, dengan pengecualian service tag `AzureMonitor` supaya log tetap terkirim ke Log Analytics.

---

## Yang belum dikerjakan & keterbatasan

- **Aturan `NSG outbound` di Azure Portal (`nsg-data`):** `ufw` outbound sudah aktif di kedua VM; langkah penutup di Azure Portal (`nsg-data` → *Outbound security rules*) adalah memasang 3 aturan berikut sesuai urutan priority agar HTTPS keluar dari `vm-data` hanya mengarah ke Azure Monitor & Azure AD:
  - Priority **100**: `Allow-AzureMonitor-Out` | Destination Service Tag `AzureMonitor` | Port `443` TCP | **Allow**
  - Priority **110**: `Allow-AzureAD-Out` | Destination Service Tag `AzureActiveDirectory` | Port `443` TCP | **Allow**
  - Priority **4000**: `Deny-Internet-Keluar` | Destination Service Tag `Internet` | Port `*` Any | **Deny**
  Setelah dipasang, verifikasi di `vm-data` dengan `curl -I --max-time 5 https://example.com` (harus timeout/diblokir, sementara log `tool_download`-nya tetap masuk Log Analytics).
- **Konfigurasi lain di Azure Portal:** snapshot disk `vm-data`, penyempitan NSG port `5432` ke `10.10.1.4/32`, dan Resource Lock pada `rg-pemira` dikelola langsung melalui Azure Portal oleh pemegang akun Azure.
- **CSP `script-src 'unsafe-inline'`:** belum diganti nonce karena butuh perubahan middleware Next.js. Diterima sebagai risiko sisa; input pengguna sudah di-escape oleh React dan tidak ada HTML mentah dari pengguna.
- **Akun `azureuser` dipakai bersama oleh tim:** untuk kebutuhan audit personal yang lebih ketat idealnya tiap anggota memakai akun OS terpisah, namun dengan keterbatasan waktu proyek akun `azureuser` dipertahankan agar tidak mengganggu akses operasional tim dan dicatat sebagai keterbatasan sistem.
