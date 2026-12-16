# PostgreSQL 16 di VM-Data
Tim memasang PostgreSQL langsung pada Ubuntu di VM-Data. Compose di VM-DMZ menjalankan layanan web. Panduan ini melengkapi [deployment Azure](../DEPLOY-AZURE.md).

## Instalasi awal
1. Pastikan hostname tujuan adalah `vm-data`. Salin [skrip instalasi](../../deploy/vm-data/setup-postgres.sh) melalui jalur administrasi tim.
2. Tinjau skrip sebelum menjalankannya dengan sudo. Siapkan dua sandi berbeda di pengelola sandi. Menjalankan ulang skrip dapat mengganti sandi role.
3. Cocokkan keluaran skrip dengan daftar periksa berikut.

| Pemeriksaan | Kriteria penerimaan |
|---|---|
| `pg_lsclusters` | Cluster 16/main online pada port 5432 |
| `systemctl is-enabled postgresql` | enabled |
| `SHOW listen_addresses;` di psql | localhost dan alamat privat VM-Data |
| Identitas di psql | Database pemira dan role yang sesuai tugas |

Jika pemeriksaan gagal, catat tahap dan pesan error yang sudah disensor. Hindari instalasi ulang pada server aktif hanya untuk verifikasi.
