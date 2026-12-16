# Pemisahan akun database
| Role | Penggunaan |
|---|---|
| postgres | Administrasi cluster oleh pengelola yang berwenang |
| pemira_migrate | Migrasi skema dan pengisian awal sesuai jadwal deployment |
| pemira_app | Koneksi operasional backend dan uji izin aplikasi |

Peran pemilih, panitia dan pengawas berlaku di aplikasi. PostgreSQL melihat koneksi backend sebagai pemira_app. Backend memeriksa hak setiap pengguna sebelum mengakses database.

## Identitas pengujian
Jalankan di psql sebelum mengambil bukti.

```sql
SELECT session_user, current_user, current_database();
```

Untuk uji aplikasi, pastikan kedua nama role adalah pemira_app dan database adalah pemira. Jika berbeda, hentikan uji dan buka sesi dengan akun yang tepat. Jangan memasukkan sandi ke laporan.
