//! Akun demo, pasangan calon, dan baris pemilihan. Dijalankan sekali.

use sqlx::PgPool;

use crate::auth::{acak::teks_acak, mfa, password, rahasia};

/// Akun yang baru dibuat. Dicetak sekali oleh `backend seed`, tidak disimpan.
pub struct Akun {
    pub username: String,
    pub password: String,
    pub role: &'static str,
    /// URI `otpauth://` untuk panitia dan pengawas.
    pub otpauth: Option<String>,
}

const PEMILIH: [&str; 10] = [
    "Sari", "Bagas", "Citra", "Dimas", "Eka", "Fajar", "Gita", "Hana", "Indra", "Joko",
];

const PASANGAN: [[&str; 5]; 3] = [
    [
        "Azfaro Zid Ilmi",
        "Teknologi Informasi",
        "Anargya Shafa Setiyadi Putra",
        "Teknologi Informasi",
        "Kampus terbuka",
    ],
    [
        "Alghifari Rantiga Isdar",
        "Teknologi Informasi",
        "Bambang Nasarillah",
        "Teknologi Informasi",
        "Transparansi anggaran",
    ],
    [
        "Nadia Iqlima Al Fairuz",
        "Teknologi Informasi",
        "Ganestri Naurah",
        "Teknologi Informasi",
        "Fasilitas untuk semua",
    ],
];

pub async fn jalankan(
    db: &PgPool,
    kunci: &[u8; 32],
    issuer: &str,
    status: &str,
) -> Result<Vec<Akun>, String> {
    let err = |e: sqlx::Error| format!("seed gagal: {e}");
    let mut tx = db.begin().await.map_err(err)?;

    // Kunci tabel supaya dua seed bersamaan tidak sama-sama lolos pengecekan.
    sqlx::query("LOCK TABLE users IN EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    let ada: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;
    if ada {
        return Err("seed ditolak: tabel users sudah berisi".into());
    }

    let mut daftar = vec![
        ("panitia1".to_string(), "Panitia 1".to_string(), "panitia"),
        (
            "pengawas1".to_string(),
            "Pengawas 1".to_string(),
            "pengawas",
        ),
    ];
    for (i, nama) in PEMILIH.iter().enumerate() {
        daftar.push((format!("22070{:02}", i + 1), nama.to_string(), "pemilih"));
    }

    let mut akun = Vec::new();
    for (username, nama, role) in daftar {
        // ID diambil dulu karena dipakai sebagai AAD saat enkripsi secret.
        let id: i64 = sqlx::query_scalar("SELECT nextval(pg_get_serial_sequence('users', 'id'))")
            .fetch_one(&mut *tx)
            .await
            .map_err(err)?;
        let sandi = teks_acak(12);
        let hash = password::hash(&sandi)?;

        let (mut isi, mut nonce, mut otpauth) = (None, None, None);
        if role != "pemilih" {
            let secret = mfa::generate_secret();
            let t = rahasia::enkripsi(kunci, id, &secret)?;
            isi = Some(t.isi);
            nonce = Some(t.nonce.to_vec());
            otpauth = Some(mfa::otpauth_url(&secret, issuer, &username)?);
        }

        sqlx::query(
            "INSERT INTO users (id, username, nama, password_hash, role, totp_secret_enc, totp_nonce) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(&username)
        .bind(nama)
        .bind(hash)
        .bind(role)
        .bind(isi)
        .bind(nonce)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

        akun.push(Akun {
            username,
            password: sandi,
            role,
            otpauth,
        });
    }

    for (nomor, [ketua, prodi_ketua, wakil, prodi_wakil, visi]) in (1i32..).zip(PASANGAN) {
        sqlx::query(
            "INSERT INTO candidates (nomor_urut, nama_ketua, prodi_ketua, nama_wakil, prodi_wakil, visi) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(nomor)
        .bind(ketua)
        .bind(prodi_ketua)
        .bind(wakil)
        .bind(prodi_wakil)
        .bind(visi)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    }

    sqlx::query(
        "INSERT INTO pemilihan (id, nama, status, dibuka_at) \
         VALUES (1, 'Pemira BEM 2026', $1, CASE WHEN $1 = 'dibuka' THEN now() END)",
    )
    .bind(status)
    .execute(&mut *tx)
    .await
    .map_err(err)?;

    tx.commit().await.map_err(err)?;
    Ok(akun)
}
