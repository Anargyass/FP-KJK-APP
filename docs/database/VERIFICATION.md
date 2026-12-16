# Verifikasi setelah deployment
Gunakan sesi psql pemira_app pada database pemira. Jalankan dari root repositori di lingkungan yang memiliki akses database resmi. Bila psql berjalan di VM-Data, pastikan ketiga file SQL tersedia di sana dan sesuaikan jalur dengan lokasi salinannya.

```text
\conninfo
\i deploy/vm-data/verification/table-privileges.sql
\i deploy/vm-data/verification/column-privileges.sql
\i deploy/vm-data/verification/ballot-privileges.sql
```

| Pemeriksaan | Target skema saat ini |
|---|---|
| Tabel dan view | 40 baris, seluruh ok bernilai t |
| Kolom | 15 baris, seluruh ok bernilai t |
| Surat suara | Satu baris, enam nilai t |

Periksa juga sequence kandidat setelah migrasi 0005.

```sql
SELECT has_sequence_privilege('pemira_app','public.candidates_id_seq','USAGE');
```

Targetnya false. Jika berbeda, minta pengelola deployment memeriksa versi migrasi yang tercatat. Hindari menjalankan seed ulang.

## Catatan hasil
Catat waktu UTC, versi aplikasi, versi migrasi, pemeriksa, hasil tiap pemeriksaan dan tautan bukti. Tandai pemeriksaan yang belum dijalankan sebagai belum diuji.
