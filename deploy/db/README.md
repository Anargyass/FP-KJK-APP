# Skrip init database

Folder ini dipasang ke `/docker-entrypoint-initdb.d` di container `db`.

**Status: placeholder.** Isinya menunggu rancangan Arsitek, yaitu:
- role **migrasi** (membuat tabel, dipakai saat setup),
- role **aplikasi** dengan hak minimal (hanya `SELECT`/`INSERT` sesuai aturan; tabel suara hanya `INSERT`, tanpa `UPDATE`/`DELETE`).

Aturan dari Docker:
- Skrip `.sql` hanya jalan saat volume `pemira-db-data` masih kosong.
- Untuk menjalankan ulang: `docker compose down -v` (ini menghapus data lokal).
- File selain `.sql` diabaikan.
