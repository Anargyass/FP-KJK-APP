# Panduan Azure dari Nol (bagian: Azure, firewall, deploy)

> **Keterangan status terkini (2026-12-14; isi panduan di bawah tidak diubah):**
> - **Tahap 2 sudah selesai:** database berjalan di VM-Data (PostgreSQL 16 tanpa Docker), VM-DMZ menjalankan `docker-compose.prod.yml` dengan image dari GHCR. Langkah deploy yang berlaku sekarang ada di [docs/DEPLOY-AZURE.md](../../docs/DEPLOY-AZURE.md).
> - **HTTPS dan WAF aktif** di `https://pemira-k3.eastasia.cloudapp.azure.com`, dan `COOKIE_SECURE=true`. Bagian panduan ini yang menyebut `COOKIE_SECURE=false`, `http://40.83.91.116`, atau build image di VM adalah keadaan Tahap 1.
> - **Hardening VM** (SSH, `auditd`, `ufw`, `fail2ban`, `hostssl`) tercatat di [docs/HARDENING.md](../../docs/HARDENING.md). Pembatasan internet keluar VM-Data (§5.3 no. 4) masih menunggu Azure Monitor Agent.

Panduan ini untuk yang **belum pernah pakai Azure sama sekali**. Semua langkah lewat website **Azure Portal** (https://portal.azure.com), tanpa perintah Azure khusus.

Target akhir bagian ini:

- VM-DMZ (punya IP publik) menjalankan aplikasi Pemira.
- VM-Data (tanpa IP publik) hanya bisa dihubungi dari VM-DMZ.
- Firewall (NSG) default deny: dari internet hanya 80/443 yang terbuka, SSH hanya dari IP kelompok.
- Budget alert aktif.

---

## 0. Kamus singkat (baca dulu, 3 menit)

Analoginya: Azure itu **kompleks perumahan** yang kamu sewa.

| Istilah Azure | Artinya | Analogi |
|---|---|---|
| **Subscription** | Akun tagihan. Punyamu: "Azure for Students", kredit USD 100 | Rekening untuk bayar sewa |
| **Region** | Lokasi data center (mis. Indonesia Central) | Kota tempat kompleks |
| **Resource Group (RG)** | Folder yang menampung semua barang proyek | Satu kavling. Hapus kavling = semua isinya ikut hilang |
| **VNet (Virtual Network)** | Jaringan privat milikmu di Azure | Pagar keliling kompleks |
| **Subnet** | Bagian dari VNet | Blok rumah di dalam kompleks (blok DMZ, blok Data) |
| **NSG (Network Security Group)** | Firewall: daftar aturan izinkan/tolak per port dan alamat | Satpam di gerbang tiap blok |
| **VM (Virtual Machine)** | Komputer Linux sewaan | Rumahnya |
| **Public IP** | Alamat yang bisa dihubungi dari internet | Nomor rumah yang tercantum di peta |
| **Disk** | Harddisk VM. Tetap ditagih walau VM mati | Gudang |

Desain kita:

```
Internet ──(80/443 saja)──> [NSG DMZ] ──> VM-DMZ  10.10.1.x  (IP publik, Docker: proxy+frontend+backend)
                                              │ 5432 & 22
                                              ▼
                             [NSG Data] ──> VM-Data 10.10.2.x  (TANPA IP publik, PostgreSQL)
```

| Nama | Nilai yang dipakai di panduan ini |
|---|---|
| Resource group | `rg-pemira` |
| VNet | `vnet-pemira`, alamat `10.10.0.0/16` |
| Subnet DMZ | `snet-dmz`, `10.10.1.0/24` |
| Subnet Data | `snet-data`, `10.10.2.0/24` |
| NSG | `nsg-dmz`, `nsg-data` |
| VM | `vm-dmz` (B2als_v2: 2 vCPU, 4 GB), `vm-data` (B2ats_v2: 2 vCPU, 1 GB, gratis 750 jam/bulan) |
| User Linux | `azureuser` |

> Pakai **satu region yang sama** untuk semuanya: **East Asia** (Hong Kong).
> Akun Azure for Students kami dibatasi policy *Allowed resource deployment regions* hanya ke: `uaenorth`, `indiasouthcentral`, `australiaeast`, `koreacentral`, `eastasia`. Indonesia Central ditolak dengan error "policy violation". East Asia dipilih karena paling dekat ke Indonesia. Cek daftarmu sendiri di Portal → Policy → Assignments.

---

## 1. Aktifkan Azure for Students

1. Buka https://azure.microsoft.com/free/students → **Start free**.
2. Login dengan **email ITS**. Ikuti verifikasi (tanpa kartu kredit).
3. Setelah selesai buka https://portal.azure.com. Di kolom pencarian atas ketik **Subscriptions** → harus ada **Azure for Students** dengan status *Active*.

Ingat: VM kelompok tinggal di **satu akun** (akunmu). Anggota lain masuk ke VM lewat SSH, bukan lewat portal.

## 2. Budget alert (lakukan paling awal)

1. Cari **Cost Management** → menu kiri **Budgets** → **+ Add**.
2. Scope: subscription Azure for Students.
3. Name `budget-fp`, Reset period *Monthly*, Amount **50** (USD).
4. Alert conditions: *Actual* 50%, 80%, 100%. Masukkan emailmu.
5. **Create**. Screenshot halaman ini untuk laporan.

> Budget **hanya mengirim email**, tidak mematikan VM. Yang menghemat kredit adalah mematikan VM (lihat §11).

## 3. Resource group

1. Cari **Resource groups** → **+ Create**.
2. Name `rg-pemira`, Region **East Asia** → **Review + create** → **Create**.

## 4. VNet dan dua subnet

1. Cari **Virtual networks** → **+ Create**.
2. Tab **Basics**: Resource group `rg-pemira`, Name `vnet-pemira`, Region sama.
3. Tab **IP addresses**:
   - Ubah address space jadi `10.10.0.0/16`.
   - Hapus/ubah subnet `default`, lalu buat dua subnet:
     - `snet-dmz` → `10.10.1.0/24`
     - `snet-data` → `10.10.2.0/24`
   - Kalau di form subnet ada centang **"Private subnet" / "Enable private subnet (no default outbound access)"**, **jangan dicentang** untuk keduanya. Tanpa itu VM-Data tidak bisa `apt install` karena ia tidak punya IP publik. Keluar-internet VM-Data akan kita tutup sendiri lewat NSG setelah instalasi selesai (§5.3).
4. **Review + create** → **Create**.

## 5. Firewall: NSG

### 5.1 Cari IP publik anggota kelompok

Setiap anggota buka https://ifconfig.me (atau Google "what is my ip") dan kirim angkanya ke grup. Catatan: IP rumah/HP bisa berubah. Kalau tiba-tiba SSH ditolak, cek IP lagi lalu perbarui aturan `Allow-SSH-Kelompok`.

### 5.2 Buat `nsg-dmz`

1. Cari **Network security groups** → **+ Create** → RG `rg-pemira`, Name `nsg-dmz`, region sama → **Create**.
2. Buka `nsg-dmz` → **Settings › Inbound security rules** → **+ Add**, buat tiga aturan:

| Priority | Name | Source | Source IP / tag | Dest. port | Protocol | Action |
|---|---|---|---|---|---|---|
| 100 | `Allow-HTTP` | Service Tag | `Internet` | 80 | TCP | Allow |
| 110 | `Allow-HTTPS` | Service Tag | `Internet` | 443 | TCP | Allow |
| 120 | `Allow-SSH-Kelompok` | IP Addresses | `IP1,IP2,IP3,...` (IP anggota, pisahkan koma) | 22 | TCP | Allow |

3. **Settings › Subnets** → **+ Associate** → VNet `vnet-pemira`, subnet `snet-dmz`.

Aturan bawaan Azure (priority 65000–65500, tidak bisa dihapus) sudah menolak semua inbound lain dari internet (`DenyAllInBound`). Jadi ini **default deny**.

### 5.3 Buat `nsg-data`

1. Buat NSG baru `nsg-data` dengan cara yang sama.
2. **Inbound security rules**:

| Priority | Name | Source | Source IP | Dest. port | Protocol | Action |
|---|---|---|---|---|---|---|
| 100 | `Allow-Postgres-dari-DMZ` | IP Addresses | `10.10.1.0/24` | 5432 | TCP | Allow |
| 110 | `Allow-SSH-dari-DMZ` | IP Addresses | `10.10.1.0/24` | 22 | TCP | Allow |
| 4000 | `Deny-VNet-Lain` | Service Tag | `VirtualNetwork` | `*` | Any | **Deny** |

   Aturan 4000 penting: aturan bawaan `AllowVnetInBound` (65000) mengizinkan **semua** lalu lintas di dalam VNet. Aturan 4000 menimpanya, jadi yang lolos hanya 5432 dan 22 dari subnet DMZ.
3. **Subnets** → **+ Associate** → `snet-data`.
4. **Outbound (lakukan NANTI, setelah Postgres terpasang di VM-Data):** **Outbound security rules** → **+ Add**:
   - Priority 4000, Name `Deny-Internet-Keluar`, Destination Service Tag `Internet`, port `*`, Any, **Deny**.

   Setelah ini VM-Data tidak bisa mengirim data ke internet (kartu *Data grab* / *Tool download*). Kalau perlu `apt install` lagi, nonaktifkan sementara aturan ini.

## 6. Kunci SSH

Kamu sudah punya kunci di `C:\Users\Nasar\.ssh\id_ed25519` (privat, **jangan dibagikan**) dan `id_ed25519.pub` (publik, boleh dibagikan). Lihat isinya:

```powershell
Get-Content $HOME\.ssh\id_ed25519.pub
```

Anggota lain yang belum punya kunci menjalankan `ssh-keygen -t ed25519` di laptop mereka, lalu mengirim **isi file `.pub`** ke grup. Kunci mereka ditambahkan ke VM di §9.

## 7. Buat VM-DMZ

Cari **Virtual machines** → **+ Create** → **Azure virtual machine**.

**Tab Basics**

| Isian | Nilai |
|---|---|
| Resource group | `rg-pemira` |
| Virtual machine name | `vm-dmz` |
| Region | sama dengan VNet |
| Availability options | No infrastructure redundancy required |
| Security type | Standard (atau Trusted launch, dua-duanya boleh) |
| Image | **Ubuntu Server 24.04 LTS - x64 Gen2** (gratis, dari Microsoft/Canonical; **jangan** image Marketplace berbayar) |
| Size | **See all sizes** → cari **B2als_v2** (2 vCPU, 4 GB, ±USD 0,053/jam). B2s setara, pilih yang lebih murah. Jangan B2ats_v2/B2ts_v2 (RAM 1 GB) |
| Authentication type | SSH public key |
| Username | `azureuser` |
| SSH public key source | **Use existing public key** → tempel isi `id_ed25519.pub` |
| Public inbound ports | **None** (pintu dibuka lewat NSG subnet, bukan di sini) |

**Tab Disks**: OS disk type **Standard SSD**, centang *Delete with VM*.

**Tab Networking**

| Isian | Nilai |
|---|---|
| Virtual network | `vnet-pemira` |
| Subnet | `snet-dmz` |
| Public IP | (new) `vm-dmz-ip` |
| NIC network security group | **None** (NSG sudah dipasang di subnet) |
| Delete public IP and NIC when VM is deleted | centang |

**Tab Management**: aktifkan **Auto-shutdown**, jam mis. `01:00`, Time zone `(UTC+07:00) Bangkok, Hanoi, Jakarta`. Ini mematikan VM dengan benar (berhenti ditagih) kalau kamu lupa.

**Review + create** → **Create**. Tunggu ±2 menit. Buka VM → catat **Public IP address** dan **Private IP address** (mis. `10.10.1.4`).

## 8. Buat VM-Data

Sama seperti §7, bedanya:

| Isian | Nilai |
|---|---|
| Name | `vm-data` |
| Size | **B2ats_v2** (2 vCPU, 1 GB, gratis 750 jam/bulan untuk akun students, cukup untuk PostgreSQL saja) |
| Subnet | `snet-data` |
| Public IP | **None** ← penting |

Catat **Private IP**-nya (mis. `10.10.2.4`).

> Kalau muncul error kuota vCPU: B2als_v2 (2) + B2ats_v2 (2) = 4 vCPU. Kalau melewati batas, pakai B1s (1 vCPU, juga gratis) untuk VM-Data.

## 9. Masuk ke VM lewat SSH

Dari PowerShell di laptop:

```powershell
ssh azureuser@40.83.91.116
```

Ketik `yes` saat ditanya fingerprint. Keluar dengan `exit`.

VM-Data tidak punya IP publik, jadi masuk **lewat** VM-DMZ (jump host):

```powershell
ssh -J azureuser@40.83.91.116 azureuser@10.10.2.4
```

**Menambah kunci anggota lain** (lakukan di kedua VM):

```bash
echo "ssh-ed25519 AAAA... nama-anggota" >> ~/.ssh/authorized_keys
```

## 10. Uji dan bukti untuk laporan

Ambil screenshot setiap hasil di bawah.

| # | Uji | Cara | Hasil benar |
|---|---|---|---|
| 1 | VM-Data tidak punya IP publik | Portal → `vm-data` → Overview | "Public IP address: -" |
| 2 | Internet tidak bisa ke VM-Data | Portal → cari **Network Watcher** → **IP flow verify**: VM `vm-data`, Inbound, TCP, local port 5432, remote IP `8.8.8.8`, remote port 12345 | **Access denied** + nama aturan yang menolak |
| 3 | DMZ bisa ke VM-Data | Di VM-DMZ: `nc -zv 10.10.2.4 22` | `succeeded` |
| 4 | Port aneh di DMZ tertutup | Di laptop: `Test-NetConnection 40.83.91.116 -Port 5432` | `TcpTestSucceeded : False` |
| 5 | SSH dari IP luar kelompok ditolak | Pakai hotspot HP (IP beda) → `ssh azureuser@40.83.91.116` | timeout |
| 6 | Aturan NSG | Portal → `nsg-dmz` dan `nsg-data` → Inbound/Outbound rules | tabel aturan |
| 7 | Budget | Cost Management → Budgets | `budget-fp` |
| 8 | Aplikasi jalan | Browser: `http://40.83.91.116/health` (nanti `https://` setelah WAF) | 200 |

## 11. Hemat kredit (WAJIB dibaca)

- **Matikan VM dari Portal**: buka VM → **Stop**. Status harus **Stopped (deallocated)**. Perintah `shutdown` dari dalam Ubuntu **tidak** menghentikan tagihan.
- Saat VM stop, yang masih ditagih hanya disk dan IP publik (beberapa dolar per bulan).
- Perkiraan: B2als_v2 ±USD 0,053/jam (±USD 1,3/hari kalau nyala terus). B2ats_v2 gratis 750 jam/bulan.
- Setelah demo dan nilai keluar: hapus **resource group `rg-pemira`** → semuanya ikut terhapus, tagihan berhenti.
- **Jangan** beli apa pun dari Marketplace. **Jangan** buat NAT Gateway, Azure Firewall, Bastion, atau Application Gateway: mahal dan tidak diperlukan.

## 12. Deploy aplikasi ke VM-DMZ

Deploy dibagi dua tahap:

- **Tahap 1 (sudah jalan):** seluruh Docker Compose (proxy, frontend, backend, db) berjalan di VM-DMZ. Tujuannya membuktikan aplikasi live di Azure.
- **Tahap 2 (menyusul, bersama anggota Database):** db dipindah ke VM-Data, backend diarahkan ke `10.10.2.4:5432`, lalu internet keluar VM-Data ditutup (§5.3 no. 4).

Image di-build **langsung di VM-DMZ**, karena laptop belum memasang Docker Desktop. Build pertama di B2als_v2 selesai dalam beberapa menit.

Semua perintah `bash` di bawah dijalankan **di dalam VM-DMZ**. Masuk dulu dengan:

```powershell
ssh azureuser@40.83.91.116
```

### 12.1 Pasang Docker di VM-DMZ

```bash
sudo apt-get update
curl -fsSL https://get.docker.com -o /tmp/get-docker.sh
sudo sh /tmp/get-docker.sh
sudo usermod -aG docker azureuser
sudo docker version
sudo docker compose version
```

Hasil saat dipasang: Docker 29.10.2, Docker Compose v5.8.1.

`usermod` membuat `azureuser` bisa memakai `docker` tanpa `sudo`, tapi baru berlaku setelah logout lalu SSH lagi. Sampai saat itu, pakai `sudo docker ...`.

### 12.2 Kirim kode aplikasi ke VM

Dijalankan **di laptop** (PowerShell), dari folder `FP-KJK-APP`. `git archive` hanya mengemas file yang sudah di-commit, jadi `.env` lokal dan folder build tidak ikut terkirim.

```powershell
git archive --format=tar.gz -o pemira.tar.gz HEAD
scp pemira.tar.gz azureuser@40.83.91.116:/home/azureuser/pemira.tar.gz
ssh azureuser@40.83.91.116 "mkdir -p ~/pemira && tar -xzf ~/pemira.tar.gz -C ~/pemira && rm ~/pemira.tar.gz && ls ~/pemira"
Remove-Item pemira.tar.gz
```

Isi `~/pemira` di VM: `README.md`, `backend`, `deploy`, `docker-compose.yml`, `docs`, `frontend`, `tools`.

### 12.3 Buat `.env` produksi

Semua sandi dan kunci **dibuat baru di VM**, tidak memakai nilai dari laptop atau dari `.env.example`. Sandi database memakai `openssl rand -hex 24` (hanya huruf a–f dan angka) supaya aman ditaruh di dalam `DATABASE_URL` tanpa perlu di-encode.

```bash
cd ~/pemira
umask 077
cat > .env <<ENV
POSTGRES_DB=pemira
POSTGRES_SUPERUSER=pemira_super
POSTGRES_SUPERUSER_PASSWORD=$(openssl rand -hex 24)
DB_MIGRATE_USER=pemira_migrate
DB_MIGRATE_PASSWORD=$(openssl rand -hex 24)
DB_APP_USER=pemira_app
DB_APP_PASSWORD=$(openssl rand -hex 24)
APP_ENV=production
LOG_LEVEL=info
TOTP_ISSUER=Pemira
TOTP_ENC_KEY=$(openssl rand -base64 32)
# Belum ada HTTPS. Ganti ke true setelah WAF memasang HTTPS.
COOKIE_SECURE=false
SEED_STATUS=draft
ENV
ls -l .env
```

`umask 077` membuat file hanya bisa dibaca `azureuser` (`-rw-------`). **Jangan** menampilkan isi `.env` di chat, grup, atau screenshot.

> ⚠️ **Jangan membuat ulang `.env` setelah database terisi.** Sandi role database hanya dibuat saat volume db masih kosong, dan `TOTP_ENC_KEY` dipakai untuk mendekripsi secret MFA yang sudah tersimpan. Kalau `.env` diganti, backend tidak bisa login ke db dan MFA admin rusak. Untuk mulai dari nol, lihat §12.7.

### 12.4 Buka aplikasi di port 80

`docker-compose.yml` lokal membuka proxy di port 8080, sedangkan NSG hanya mengizinkan 80/443. File override ini menambahkan port 80 khusus di VM:

```bash
cat > docker-compose.override.yml <<'YML'
# Khusus Azure: proxy dibuka di port 80 VM (NSG hanya mengizinkan 80/443).
services:
  proxy:
    ports:
      - "80:80"
YML
```

Docker Compose membaca `docker-compose.override.yml` secara otomatis. Port 8080 tetap ada di dalam VM, tapi tertutup dari internet oleh NSG.

### 12.5 Build dan jalankan

```bash
cd ~/pemira
sudo docker compose build > build.log 2>&1; echo "EXIT $?"
tail -n 25 build.log
sudo docker compose up -d
sudo docker compose ps
```

Build yang berhasil diakhiri `EXIT 0` dan baris `Image pemira-backend:local Built` serta `Image pemira-frontend Built`.

### 12.6 Migrasi dan seed

```bash
cd ~/pemira
sudo docker compose run --rm -T migrate migrate < /dev/null
umask 077
sudo docker compose run --rm -T migrate seed > ~/seed-akun-demo.txt 2>&1 < /dev/null
echo "seed exit $?"
ls -l ~/seed-akun-demo.txt
```

- `-T` dan `< /dev/null` membuat perintah tidak membaca input dari terminal. Tanpa itu, kalau perintah-perintah ini dijalankan sekaligus dari satu skrip, `docker compose run` "menelan" sisa skrip dan langkah berikutnya tidak jalan.
- Seed mencetak password akun demo dan URI MFA **sekali saja**. Output-nya disimpan ke `~/seed-akun-demo.txt` (hanya bisa dibaca `azureuser`), bukan ditampilkan di layar.
- Seed menolak berjalan kalau tabel `users` sudah berisi. Jadi jangan jalankan ulang kecuali database sudah di-reset (§12.7).

Melihat akun demo dari laptop:

```powershell
ssh azureuser@40.83.91.116 "cat ~/seed-akun-demo.txt"
```

> ⚠️ Password dan baris `otpauth://...` di file ini **jangan** ditempel di chat atau grup WA. Siapa pun yang punya keduanya bisa login sebagai panitia/pengawas.

### 12.7 Reset database dan seed ulang (sebelum demo final)

Dipakai kalau password atau kunci MFA demo sempat bocor, atau untuk mulai dari data kosong. **Semua data (akun, suara) terhapus.**

```bash
cd ~/pemira
sudo docker compose down -v
sudo docker compose up -d
sudo docker compose run --rm -T migrate migrate < /dev/null
umask 077
sudo docker compose run --rm -T migrate seed > ~/seed-akun-demo.txt 2>&1 < /dev/null
```

`-v` menghapus volume database, sehingga role database dibuat ulang dari `.env` yang sama. `.env` tidak perlu diubah.

### 12.8 Uji dari internet

Dijalankan **di laptop** (PowerShell):

```powershell
curl.exe -i http://40.83.91.116/health
Test-NetConnection 40.83.91.116 -Port 8080
Test-NetConnection 40.83.91.116 -Port 5432
```

Hasil uji setelah deploy Tahap 1:

| Uji | Hasil |
|---|---|
| `GET /health` | `HTTP/1.1 200 OK`, body `{"db":"ok","status":"ok"}` |
| Header keamanan dari Nginx | `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy`, `X-Robots-Tag` ada |
| Halaman `/` dan `/login` | HTTP 200 |
| Port 8080 dari internet | `TcpTestSucceeded : False` (ditolak NSG) |
| Port 5432 dari internet | `TcpTestSucceeded : False` (ditolak NSG) |
| `docker compose ps` | `db` dan `backend` healthy, `frontend` dan `proxy` Up |

### 12.9 Uji fungsi lewat browser

Status awal pemilihan `draft`, jadi **panitia harus membuka voting dulu** sebelum pemilih bisa memilih.

Kode MFA panitia/pengawas dibuat di laptop:

```powershell
node tools/totp.mjs
```

Tempel baris `otpauth://...` milik akun tersebut dari `seed-akun-demo.txt`, lalu tekan Enter. Kode 6 digit berlaku 30 detik dan hanya bisa dipakai sekali. Cara lain: masukkan bagian `secret=...` ke Google Authenticator lewat **Enter a setup key** (tipe *Time based*).

| # | Uji | Langkah | Hasil yang benar |
|---|---|---|---|
| 1 | Admin wajib MFA | Login `panitia1` → isi kode MFA → buka voting → logout | Tanpa kode MFA tidak bisa masuk panel panitia |
| 2 | Memilih | Login `2207001` → pilih paslon → konfirmasi | Muncul kode tanda terima |
| 3 | Satu orang satu suara | Login `2207001` lagi | Tampil "sudah memilih", surat suara tidak muncul |
| 4 | Pemilih tidak bisa buka halaman admin | Sebagai `2207001`, buka `/panitia` dan `/hasil` | Ditolak / dialihkan |
| 5 | Hasil hanya setelah ditutup | `panitia1` tutup voting → login `pengawas1` (+MFA) | Hasil per kandidat tampil |
| 6 | Login gagal tercatat | Login `2207002` dengan password salah | Pesan gagal, log `login_gagal` |

Melihat log aplikasi (untuk bukti uji no. 6):

```bash
cd ~/pemira
sudo docker compose logs backend --tail 50
```

### 12.10 Yang masih harus dilakukan

| Tugas | Kapan |
|---|---|
| Ganti `COOKIE_SECURE=true` di `~/pemira/.env`, lalu `sudo docker compose up -d` | Setelah anggota WAF memasang HTTPS |
| Pindahkan db ke VM-Data (Tahap 2) | Bersama anggota Database |
| Tambah aturan `Deny-Internet-Keluar` di `nsg-data` | Setelah PostgreSQL terpasang di VM-Data |
| Reset database dan seed ulang (§12.7) | Sebelum demo final |
| Masukkan kunci SSH dan IP anggota lain | Setelah dikirim anggota |

## 13. Masalah umum

| Gejala | Penyebab | Solusi |
|---|---|---|
| `ssh: connect ... timed out` | IP-mu berubah / tidak ada di `Allow-SSH-Kelompok` | Cek https://ifconfig.me, perbarui aturan NSG |
| `Permission denied (publickey)` | Kunci salah / user salah | Pastikan `azureuser@...` dan kunci `id_ed25519` yang publiknya ditempel saat membuat VM |
| "policy violation" / `RequestDisallowedByPolicy` | Region tidak diizinkan untuk akun students | Cek Portal → Policy → Assignments → *Allowed resource deployment regions*. Kami pakai East Asia |
| Size B2als_v2 tidak muncul | Tidak tersedia di region itu | Pilih B2s atau B2ls_v2 (sama-sama 2 vCPU, 4 GB) |
| Web tidak terbuka | Port 80 tidak di-map / container mati | `docker compose ps`, `docker compose logs proxy` |
| VM-Data tidak bisa `apt update` (timeout) | Subnet privat, aturan `Deny-Internet-Keluar` aktif, atau VM belum di-restart penuh | Pastikan centang *private subnet* di `snet-data` kosong dan aturan itu nonaktif, lalu **Stop** VM sampai *Stopped (deallocated)* dan **Start** lagi dari portal |
| Peringatan "virtual machine agent status is not ready" | VM baru menyala, agen belum lapor | Tunggu 2–5 menit lalu Refresh. Cek di VM: `systemctl is-active walinuxagent` harus `active` |
| Langkah setelah `docker compose run` tidak jalan | `run` membaca sisa skrip dari input | Tambahkan `-T` dan `< /dev/null` (§12.6) |
| Login berhasil tapi langsung keluar lagi | `COOKIE_SECURE=true` padahal masih HTTP | Set `false` sampai HTTPS ada |
