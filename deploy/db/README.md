# Skrip init database

Folder ini dipasang ke `/docker-entrypoint-initdb.d` di container `db`.

## Isi folder

| File | Fungsi |
|---|---|
| `00-roles.sh` | Membuat role `pemira_migrate` (pemilik tabel) dan `pemira_app` (hak minimal). Dijalankan paling dulu. |

Tabel dan grant aplikasi dibuat oleh migrasi backend (`backend/migrations/`), bukan dari folder ini.

## Aturan dari image postgres

- Postgres menjalankan file **`.sh`** dan **`.sql`** dari folder ini, diurutkan dari nama (`00-...` lebih dulu).
- File lain (mis. README ini) diabaikan.
- Skrip hanya jalan saat volume `pemira-db-data` masih **kosong**.
- Untuk menjalankan ulang: `docker compose down -v` (ini menghapus data lokal).

## Password

`00-roles.sh` membaca `DB_MIGRATE_PASSWORD` dan `DB_APP_PASSWORD` dari env container `db`, yang diambil dari `.env`. Password tidak pernah ditulis di file. Jika salah satu kosong, skrip berhenti dengan pesan jelas.
