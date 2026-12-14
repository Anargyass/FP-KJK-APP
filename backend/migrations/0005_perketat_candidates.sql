-- Perketat hak pemira_app pada tabel candidates (menggantikan bagian candidates di 0003).
-- Aplikasi hanya membaca daftar kandidat; kandidat diisi lewat seed oleh pemira_migrate.
-- File 0003 tidak diedit karena sudah dijalankan: sqlx menolak migrasi yang isinya berubah.

REVOKE INSERT, UPDATE, DELETE ON candidates FROM pemira_app;
REVOKE USAGE ON SEQUENCE candidates_id_seq FROM pemira_app;
