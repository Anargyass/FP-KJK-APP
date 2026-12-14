# Hardening Host & Deteksi Intrusi (`vm-dmz` dan `vm-data`)

## Ringkasan (1 halaman)

- **Apa:** pengamanan akses SSH dan pemasangan deteksi host (`auditd`) pada kedua VM Azure Ubuntu 24.04 (`vm-dmz` `10.10.1.4` dan `vm-data` `10.10.2.4`).
- **Kenapa:** menutup celah login `root` dan brute-force password SSH, serta memastikan aktivitas pasca-kompromi untuk dua kartu serangan (**New cron job** dan **Tool download**) langsung tercatat di log host dan siap ditarik ke Azure Log Analytics.
- **Urutan singkat:**
  1. Pastikan kunci SSH anggota tim sudah terdaftar di `~/.ssh/authorized_keys` pada kedua VM.
  2. Terapkan hardening SSH (`/etc/ssh/sshd_config.d/00-pemira-hardening.conf`), validasi dengan `sshd -t`, lalu muat ulang `ssh`.
  3. Pasang `auditd` + `audispd-plugins` dan aktifkan aturan permanen (`/etc/audit/rules.d/99-pemira-audit.rules`).
  4. Uji login SSH (tolak `root` & password, terima SSH key), uji buat/hapus cron dummy, uji eksekusi `curl`/`wget`, dan pastikan endpoint `/health` aplikasi tetap `200 OK`.
  5. **Tahap akhir (setelah Anggota E memasang Azure Monitor Agent & backup DB selesai):** pasang update keamanan OS dan aktifkan pembatasan koneksi keluar (`ufw` & `NSG outbound` dengan pengecualian `AzureMonitor`).
- **Bagian yang harus diingat:**
  - Skrip `deploy/hardening/harden-host.sh` **tidak menyentuh** PostgreSQL, Docker, `.env.prod`, maupun aturan firewall.
  - File log `auditd` ada di `/var/log/audit/audit.log` di kedua VM dengan key konsisten: `cron_mod` dan `tool_download`.
  - Pembatasan internet keluar (`NSG outbound` / `ufw`) sengaja ditunda sampai pemasangan agent log Anggota E selesai.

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
| Path log host | `/var/log/audit/audit.log` |
| Service | `auditd` (`enabled` dan `active`), `audispd-plugins` terpasang |
| Key kartu **New cron job** | `cron_mod` |
| Key kartu **Tool download** | `tool_download` |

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
| 8 | PostgreSQL & aplikasi tidak terganggu | `vm-data` & publik | `sudo systemctl is-active postgresql` di `vm-data`, dan `curl.exe -i https://pemira-k3.eastasia.cloudapp.azure.com/health` | `active` dan `HTTP/1.1 200 OK` dengan body `{"db":"ok","status":"ok"}` |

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

- **Pembatasan koneksi keluar (`ufw` outbound & `NSG outbound` di `nsg-data`):** menunggu pemasangan Azure Monitor Agent (Anggota E), backup database, dan update paket keamanan Ubuntu selesai. Saat diaktifkan, layanan `AzureMonitor` serta IP sistem Azure (`168.63.129.16`, `169.254.169.254`) tetap diizinkan.
- **Update paket keamanan Ubuntu tertunda:** dijadwalkan sebelum outbound ditutup (untuk `vm-data`, dijalankan setelah snapshot disk / `pg_dump` database dibuat).
- **Akun `azureuser` dipakai bersama oleh tim:** untuk kebutuhan audit personal yang lebih ketat idealnya tiap anggota memakai akun OS terpisah, namun dengan keterbatasan waktu proyek akun `azureuser` dipertahankan agar tidak mengganggu akses operasional tim dan dicatat sebagai keterbatasan sistem.
