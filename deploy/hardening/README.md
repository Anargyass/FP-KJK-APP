# Skrip hardening host & deteksi intrusi

Folder ini berisi skrip hardening OS untuk kedua VM Azure (`vm-dmz` dan `vm-data`, Ubuntu 24.04).

## Isi folder

| File | Fungsi | Dijalankan di |
|---|---|---|
| `harden-host.sh` | Mengamankan SSH (tanpa `root`, tanpa password, `MaxAuthTries 3`) serta memasang dan mengonfigurasi `auditd` untuk memantau perubahan cron (`cron_mod`) dan eksekusi `curl`/`wget` (`tool_download`). Idempoten (aman dijalankan ulang). | `vm-dmz` dan `vm-data` |

## Cara menjalankan singkat

Salin ke VM dari laptop, lalu jalankan dengan `sudo`:

```powershell
# ke vm-dmz
scp deploy/hardening/harden-host.sh azureuser@40.83.91.116:~/
ssh azureuser@40.83.91.116 "sudo bash ~/harden-host.sh"

# ke vm-data (lewat vm-dmz sebagai jump host)
scp -J azureuser@40.83.91.116 deploy/hardening/harden-host.sh azureuser@10.10.2.4:~/
ssh -J azureuser@40.83.91.116 azureuser@10.10.2.4 "sudo bash ~/harden-host.sh"
```

Panduan lengkap, daftar uji bukti laporan, dan catatan integrasi ke Log Analytics ada di [docs/HARDENING.md](../../docs/HARDENING.md).
