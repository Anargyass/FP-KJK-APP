-- Reset voting untuk simulasi berulang (fitur panitia, KONTRAK A5).
--
-- pemira_app TETAP tidak punya DELETE pada ballots/tanda_terima. Satu-satunya jalan
-- menghapus suara adalah fungsi di bawah: berjalan dengan hak pemiliknya
-- (pemira_migrate), hanya saat status 'ditutup', dan selalu mengarsipkan hasil dulu.
-- Jadi SQL injection pun tidak bisa menghapus suara yang masih berjalan atau
-- menghilangkan hasil tanpa jejak.
--
-- Untuk pemilu sungguhan, matikan di database (lebih kuat dari saklar aplikasi):
--   REVOKE EXECUTE ON FUNCTION reset_pemilihan(BIGINT) FROM pemira_app;

-- Arsip hasil tiap putaran yang direset. Tidak bisa diubah atau dihapus oleh aplikasi.
CREATE TABLE riwayat_putaran (
    id             BIGSERIAL PRIMARY KEY,
    direset_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    direset_oleh   TEXT NOT NULL,
    dibuka_at      TIMESTAMPTZ,
    ditutup_at     TIMESTAMPTZ,
    total_pemilih  INT NOT NULL,
    sudah_memilih  INT NOT NULL,
    total_suara    INT NOT NULL,
    -- [{ nomor_urut, nama_ketua, nama_wakil, jumlah }] urut nomor.
    hasil          JSONB NOT NULL
);

-- Mengembalikan id arsip, atau NULL bila status bukan 'ditutup' (tidak ada yang diubah).
CREATE FUNCTION reset_pemilihan(oleh BIGINT) RETURNS BIGINT
LANGUAGE plpgsql
SECURITY DEFINER
-- search_path dikunci supaya fungsi tidak bisa dibelokkan ke objek palsu.
SET search_path = public, pg_temp
AS $$
DECLARE
    p          pemilihan%ROWTYPE;
    nama_oleh  TEXT;
    id_arsip   BIGINT;
BEGIN
    -- Hanya panitia yang boleh tercatat sebagai pelaku.
    SELECT username INTO nama_oleh FROM users WHERE id = oleh AND role = 'panitia';
    IF nama_oleh IS NULL THEN
        RAISE EXCEPTION 'reset_pemilihan: pelaku bukan panitia' USING ERRCODE = '42501';
    END IF;

    -- Kunci baris status: menunggu suara yang sedang diproses, dan mencegah reset ganda.
    SELECT * INTO p FROM pemilihan WHERE id = 1 FOR UPDATE;
    IF NOT FOUND OR p.status <> 'ditutup' THEN
        RETURN NULL;
    END IF;

    INSERT INTO riwayat_putaran
        (direset_oleh, dibuka_at, ditutup_at, total_pemilih, sudah_memilih, total_suara, hasil)
    SELECT nama_oleh, p.dibuka_at, p.ditutup_at,
           (SELECT count(*) FROM users WHERE role = 'pemilih'),
           (SELECT count(*) FROM users WHERE role = 'pemilih' AND sudah_memilih),
           (SELECT count(*) FROM ballots),
           COALESCE((
               SELECT jsonb_agg(jsonb_build_object(
                          'nomor_urut', h.nomor_urut,
                          'nama_ketua', h.nama_ketua,
                          'nama_wakil', h.nama_wakil,
                          'jumlah', h.jumlah) ORDER BY h.nomor_urut)
               FROM v_hasil h
           ), '[]'::jsonb)
    RETURNING id INTO id_arsip;

    DELETE FROM ballots;
    DELETE FROM tanda_terima;
    -- Sesi pemilih diputus supaya status "sudah memilih" lama tidak terbawa.
    DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE role = 'pemilih');
    UPDATE users SET sudah_memilih = false WHERE sudah_memilih;
    UPDATE pemilihan SET status = 'draft', dibuka_at = NULL, ditutup_at = NULL WHERE id = 1;

    RETURN id_arsip;
END;
$$;

REVOKE ALL ON FUNCTION reset_pemilihan(BIGINT) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION reset_pemilihan(BIGINT) TO pemira_app;

-- Aplikasi hanya membaca arsip (panitia dan pengawas melihat riwayat putaran).
REVOKE ALL ON riwayat_putaran FROM pemira_app;
GRANT SELECT ON riwayat_putaran TO pemira_app;
