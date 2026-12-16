# Jalur akses PostgreSQL
| Asal | Tujuan | Kebijakan |
|---|---|---|
| Backend VM-DMZ | VM-Data TCP 5432 | Koneksi privat aplikasi dengan TLS |
| Administrator tim | VM-Data melalui jump host | SSH key masing-masing anggota |
| Internet | PostgreSQL | Tidak ada akses langsung |

## Diagnosis koneksi
- Timeout dari backend. Periksa status cluster, NSG dan firewall host bersama pengelola jaringan.
- Pesan `no pg_hba.conf entry`. Cocokkan asal koneksi, database, role dan jenis koneksi TLS dengan aturan aktif.
- Pesan `permission denied for table`. Koneksi sudah terbentuk. Periksa izin objek dan identitas sesi sebelum mengusulkan perubahan.

Koneksi lokal ke 127.0.0.1 hanya membuktikan jalur lokal. Verifikasi jalur aplikasi secara terpisah dari VM-DMZ. Jangan membuka 5432 ke internet untuk diagnosis.
