//! Uji §9 no. 9, 15, 16 dan aturan seed, langsung ke postgres.

mod bersama;

use bersama::{KUNCI, siapkan};
use pemira_backend::{auth::rahasia, seed};

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_9_role_aplikasi_hak_minimal() {
    let s = siapkan("draft").await;
    for sql in [
        "UPDATE ballots SET kandidat_id = 2",
        "SELECT * FROM ballots",
        "DELETE FROM ballots",
        "TRUNCATE ballots",
        "UPDATE users SET role = 'panitia'",
        "UPDATE users SET password_hash = 'x'",
        "DELETE FROM tanda_terima",
        "UPDATE candidates SET nama_ketua = 'x'",
        "DELETE FROM candidates",
        "INSERT INTO candidates (nomor_urut) VALUES (99)",
        "INSERT INTO pemilihan (id, nama, status) VALUES (1, 'x', 'draft')",
        "CREATE TABLE jahat (x int)",
        "DROP TABLE ballots",
        "SELECT * FROM _sqlx_migrations",
    ] {
        let error = sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&s.app)
            .await
            .expect_err(sql)
            .to_string();
        assert!(
            error.contains("permission denied") || error.contains("must be owner"),
            "{sql}: {error}"
        );
    }
    // Yang memang dibutuhkan tetap bisa.
    sqlx::query("INSERT INTO ballots (kandidat_id) VALUES (1)")
        .execute(&s.app)
        .await
        .unwrap();
    let tertutup: i64 = sqlx::query_scalar("SELECT count(*) FROM v_hasil")
        .fetch_one(&s.app)
        .await
        .unwrap();
    assert_eq!(tertutup, 0, "hasil harus kosong sebelum ditutup");
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_15_suara_tanpa_identitas() {
    let s = siapkan("draft").await;
    let kolom = |tabel: &'static str| {
        let owner = s.owner.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT column_name::text FROM information_schema.columns \
                 WHERE table_schema = 'public' AND table_name = $1 ORDER BY ordinal_position",
            )
            .bind(tabel)
            .fetch_all(&owner)
            .await
            .unwrap()
        }
    };
    assert_eq!(kolom("ballots").await, ["id", "kandidat_id"]);
    assert_eq!(kolom("tanda_terima").await, ["kode"]);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_16_secret_mfa_terenkripsi() {
    let s = siapkan("draft").await;
    let baris: Vec<(i64, String, Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT id, username, totp_secret_enc, totp_nonce FROM users WHERE role <> 'pemilih' ORDER BY id",
    )
    .fetch_all(&s.owner)
    .await
    .unwrap();
    assert_eq!(baris.len(), 2);
    for (id, username, isi, nonce) in baris {
        let secret = rahasia::dekripsi(&KUNCI, id, &isi, &nonce).unwrap();
        let uri = s
            .akun
            .iter()
            .find(|a| a.username == username)
            .unwrap()
            .otpauth
            .clone()
            .unwrap();
        assert!(uri.contains(&secret));
        assert!(!String::from_utf8_lossy(&isi).contains(&secret));
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn seed_berisi_akun_demo_dan_menolak_diulang() {
    let s = siapkan("draft").await;
    let jumlah = |role: &str| s.akun.iter().filter(|a| a.role == role).count();
    assert_eq!(
        (jumlah("panitia"), jumlah("pengawas"), jumlah("pemilih")),
        (1, 1, 10)
    );
    let error = seed::jalankan(&s.owner, &KUNCI, "Pemira", "draft")
        .await
        .err()
        .unwrap();
    assert!(error.contains("sudah berisi"));
    let (status, pasangan): (String, i64) =
        sqlx::query_as("SELECT status, (SELECT count(*) FROM candidates) FROM pemilihan")
            .fetch_one(&s.owner)
            .await
            .unwrap();
    assert_eq!((status.as_str(), pasangan), ("draft", 3));
}
