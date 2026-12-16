# Peninjauan hardening PostgreSQL
Gunakan bersama [panduan host](../HARDENING.md). Daftar ini menjelaskan target dan cara mengumpulkan bukti.

| Kontrol | Bukti yang diperiksa |
|---|---|
| Enkripsi koneksi | Konfirmasi TLS pada sesi backend dari DMZ dan aturan hostssl aktif |
| Batas koneksi | Bandingkan batas role dengan jumlah pool seluruh replika backend |
| Hak minimum | Cocokkan konfigurasi aktif dengan migrasi 0004 dan 0005 |
| Pencatatan | Pastikan waktu, role dan objek pada error dapat dikorelasikan dengan monitoring |
| Pemulihan | Catat hasil uji pemulihan cadangan pada lingkungan terpisah |

## Serah terima
Anggota C mendokumentasikan hasil akses database. Anggota D memeriksa pengamanan host dan jaringan. Anggota E mengonfirmasi penerimaan log dan status alert. Sertakan waktu UTC dan ID pengujian. Jangan unggah dump, URI TOTP, token atau nilai kolom pengguna.
