REVOKE ALL ON ALL TABLES IN SCHEMA public FROM pemira_app;

-- users: baca untuk login/partisipasi; ubah HANYA kolom penanda & lockout
GRANT SELECT ON users TO pemira_app;
GRANT UPDATE (sudah_memilih, gagal_login, terkunci_sampai) ON users TO pemira_app;

-- sessions: siklus hidup sesi
GRANT SELECT, INSERT, DELETE ON sessions TO pemira_app;

-- candidates: CRUD panitia (aplikasi membatasi ke status draft)
GRANT SELECT, INSERT, UPDATE, DELETE ON candidates TO pemira_app;
GRANT USAGE ON SEQUENCE candidates_id_seq TO pemira_app;

-- pemilihan: baca status; ubah HANYA kolom status & waktunya
GRANT SELECT ON pemilihan TO pemira_app;
GRANT UPDATE (status, dibuka_at, ditutup_at) ON pemilihan TO pemira_app;

-- ballots: HANYA INSERT. Tanpa SELECT, UPDATE, DELETE, TRUNCATE.
GRANT INSERT ON ballots TO pemira_app;

-- tanda_terima: tambah kode + cek kode (tabel ini tidak memuat kandidat)
GRANT SELECT, INSERT ON tanda_terima TO pemira_app;

-- jumlah suara hanya lewat view milik pemira_migrate
GRANT SELECT ON v_hasil TO pemira_app;
