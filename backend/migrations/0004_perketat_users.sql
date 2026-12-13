-- Perketat hak pemira_app pada tabel users (menggantikan bagian users di 0003).
-- File 0003 tidak diedit karena sudah dijalankan: sqlx menolak migrasi yang isinya berubah.
-- Aman dijalankan pada database yang haknya sudah diperketat manual.

-- Mencabut hak tabel sekaligus hak per kolom.
REVOKE ALL ON users FROM pemira_app;

-- Baca HANYA kolom yang dipakai aplikasi (tanpa kolom lockout lama).
GRANT SELECT (id, username, nama, password_hash, role, totp_secret_enc, totp_nonce, sudah_memilih)
    ON users TO pemira_app;

-- Ubah HANYA penanda sudah memilih.
GRANT UPDATE (sudah_memilih) ON users TO pemira_app;
