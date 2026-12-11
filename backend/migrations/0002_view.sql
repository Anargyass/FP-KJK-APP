-- Jumlah suara per kandidat. Berjalan dengan hak pemilik view (jangan security_invoker),
-- dan kosong selama pemilihan belum ditutup.
CREATE VIEW v_hasil AS
SELECT c.id AS kandidat_id,
       c.nomor_urut,
       c.nama_ketua,
       c.nama_wakil,
       count(b.id) AS jumlah
FROM candidates c
LEFT JOIN ballots b ON b.kandidat_id = c.id
WHERE EXISTS (SELECT 1 FROM pemilihan WHERE id = 1 AND status = 'ditutup')
GROUP BY c.id;
