# Target izin pemira_app
Target mengikuti [migrasi](../../backend/migrations/) 0003–0005. Catat versi yang diterapkan ketika membandingkan hasil server.

| Objek | Baca | Tambah | Ubah | Hapus |
|---|---|---|---|---|
| users | 8 kolom | Tidak | sudah_memilih | Tidak |
| sessions | Ya | Ya | Tidak | Ya |
| candidates | Ya | Tidak | Tidak | Tidak |
| ballots | Tidak | Ya | Tidak | Tidak |
| tanda_terima | Ya | Ya | Tidak | Tidak |
| pemilihan | Ya | Tidak | status, dibuka_at, ditutup_at | Tidak |
| v_hasil | Ya, agregat setelah ditutup | Tidak | Tidak | Tidak |

0004 membatasi pembacaan users pada id, username, nama, password_hash, role, totp_secret_enc, totp_nonce dan sudah_memilih. 0005 mencabut hak tulis candidates serta USAGE pada candidates_id_seq. Pengujian awal masih menunjukkan hak tulis kandidat. Verifikasi ulang setelah penerapan 0005.

Hasil false pada izin tingkat tabel masih memungkinkan izin pada kolom tertentu. Hak INSERT pada ballots tidak menjamin aturan satu suara per pemilih. Backend menangani aturan tersebut melalui transaksi.
