# Data Grab — hasil pengujian Anggota C
Sesi lokal di VM-Data menggunakan pemira_app pada database pemira. Tujuan pengujian adalah memastikan pembacaan langsung isi suara ditolak.

| Pemeriksaan | Hasil yang diamati |
|---|---|
| Membaca seluruh ballots | permission denied for table ballots |
| Membaca gagal_login dan terkunci_sampai | Kedua permintaan ditolak |
| Membuat tabel di public | permission denied for schema public |
| Menghapus users | must be owner of table users |
| Izin tingkat tabel ballots | INSERT tersedia. UPDATE, DELETE dan TRUNCATE tidak diberikan |

Pengujian struktur dilakukan dalam transaksi yang diakhiri ROLLBACK. Pemeriksaan hak ubah suara menggunakan metadata izin. Tidak ada percobaan mengubah suara.

Penolakan ini membuktikan pembatasan pada objek yang diuji. Belum ada uji dump massal. Konfirmasi alert Azure memerlukan bukti terpisah dari pengelola monitoring.
