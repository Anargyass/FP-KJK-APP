-- 6 tabel (RANCANGAN §2). Sengaja tidak ada relasi users <-> ballots / tanda_terima.

CREATE TABLE users (
    id              BIGSERIAL PRIMARY KEY,
    username        TEXT NOT NULL UNIQUE CHECK (length(username) BETWEEN 1 AND 32),
    nama            TEXT NOT NULL,
    password_hash   TEXT NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('pemilih', 'panitia', 'pengawas')),
    totp_secret_enc BYTEA,
    totp_nonce      BYTEA CHECK (length(totp_nonce) = 12),
    sudah_memilih   BOOLEAN NOT NULL DEFAULT false,
    gagal_login     INT NOT NULL DEFAULT 0,
    terkunci_sampai TIMESTAMPTZ,
    -- Pemilih tanpa MFA; panitia dan pengawas wajib punya.
    CHECK ((role = 'pemilih') = (totp_secret_enc IS NULL)),
    CHECK ((totp_secret_enc IS NULL) = (totp_nonce IS NULL))
);

CREATE TABLE sessions (
    id_hash    TEXT PRIMARY KEY,
    user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    mfa_ok     BOOLEAN NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE candidates (
    id          SERIAL PRIMARY KEY,
    nomor_urut  INT NOT NULL UNIQUE CHECK (nomor_urut BETWEEN 1 AND 20),
    nama_ketua  TEXT NOT NULL CHECK (length(nama_ketua) BETWEEN 1 AND 100),
    prodi_ketua TEXT NOT NULL CHECK (length(prodi_ketua) BETWEEN 1 AND 100),
    nama_wakil  TEXT NOT NULL CHECK (length(nama_wakil) BETWEEN 1 AND 100),
    prodi_wakil TEXT NOT NULL CHECK (length(prodi_wakil) BETWEEN 1 AND 100),
    visi        TEXT NOT NULL CHECK (length(visi) <= 1000)
);

-- Suara: tanpa pemilih, tanpa waktu, ID acak (tidak berurutan).
CREATE TABLE ballots (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kandidat_id INT NOT NULL REFERENCES candidates (id)
);

-- Kode tanda terima: terpisah dari suara, tanpa kandidat.
CREATE TABLE tanda_terima (
    kode TEXT PRIMARY KEY
);

CREATE TABLE pemilihan (
    id          INT PRIMARY KEY CHECK (id = 1),
    nama        TEXT NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('draft', 'dibuka', 'ditutup')),
    dibuka_at   TIMESTAMPTZ,
    ditutup_at  TIMESTAMPTZ
);
