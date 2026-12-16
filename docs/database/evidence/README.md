# Bukti pengujian PostgreSQL
Bukti berasal dari uji awal. Gunakan matriks migrasi untuk target izin terbaru.

## Identitas role dan penolakan operasi struktur
![Sesi pemira_app dan penolakan SELECT, CREATE serta DROP](role-and-ddl.webp)

Peringatan transaksi terakhir muncul karena ROLLBACK dipanggil kembali setelah transaksi selesai.

## Pembatasan pembacaan suara
![Izin tabel dan penolakan SELECT ballots](data-grab.webp)

## Pembatasan kolom users
![Akses gagal_login ditolak](login-counter.webp)

![Akses terkunci_sampai ditolak](lock-time.webp)
