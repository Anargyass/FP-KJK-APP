//! Uji §9 no. 3-6, pemilihan, kandidat, dan cek tanda terima (KONTRAK A3-A4).

mod bersama;

use axum::Router;
use bersama::{Siap, aplikasi, kirim, masuk, siapkan};
use pemira_backend::routes::suara::catat_suara;
use serde_json::{Value, json};

async fn sesi(app: &Router, s: &Siap, username: &str) -> String {
    masuk(app, s, username).await.sesi()
}

async fn hitung(s: &Siap) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM ballots), (SELECT count(*) FROM tanda_terima), \
         (SELECT count(*) FROM users WHERE sudah_memilih)",
    )
    .fetch_one(&s.owner)
    .await
    .unwrap()
}

async fn pilih(app: &Router, cookie: &str, kandidat: i64) -> bersama::Jawaban {
    kirim(
        app,
        "POST",
        "/api/suara",
        Some(cookie),
        Some(json!({"kandidat_id": kandidat})),
    )
    .await
}

fn bentuk_kode(kode: &str) -> bool {
    kode.split('-').count() == 3
        && kode.split('-').all(|k| {
            k.len() == 4
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() && !"ILO01".contains(c))
        })
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn pemilihan_dan_kandidat_sesuai_kontrak() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    for path in ["/api/pemilihan", "/api/kandidat"] {
        assert_eq!(
            kirim(&app, "GET", path, None, None).await.status,
            401,
            "{path}"
        );
    }
    let c = sesi(&app, &s, "2207001").await;

    let r = kirim(&app, "GET", "/api/pemilihan", Some(&c), None).await;
    let dibuka_at = r.body["dibuka_at"].as_str().unwrap();
    assert!(
        dibuka_at.len() == 20 && dibuka_at.ends_with('Z'),
        "{dibuka_at}"
    );
    assert_eq!(
        r.body,
        json!({"nama": "Pemira BEM 2026", "status": "dibuka", "dibuka_at": dibuka_at, "ditutup_at": null})
    );

    let r = kirim(&app, "GET", "/api/kandidat", Some(&c), None).await;
    let daftar = r.body.as_array().unwrap();
    assert_eq!(daftar.len(), 3);
    assert_eq!(
        daftar[0],
        json!({"id": 1, "nomor_urut": 1, "nama_ketua": "Azfaro Zid Ilmi", "prodi_ketua": "Teknologi Informasi",
               "nama_wakil": "Anargya Shafa Setiyadi Putra", "prodi_wakil": "Teknologi Informasi",
               "visi": "Kampus terbuka"})
    );

    // Cocok pada nama ketua atau wakil, tanpa peduli huruf besar.
    for (cari, nomor) in [("alghifari", 2), ("ganestri", 3)] {
        let r = kirim(
            &app,
            "GET",
            &format!("/api/kandidat?cari={cari}"),
            Some(&c),
            None,
        )
        .await;
        assert_eq!(r.body.as_array().unwrap().len(), 1);
        assert_eq!(r.body[0]["nomor_urut"], nomor);
    }
    for buruk in ["a".repeat(51), "%00".to_string()] {
        let r = kirim(
            &app,
            "GET",
            &format!("/api/kandidat?cari={buruk}"),
            Some(&c),
            None,
        )
        .await;
        assert_eq!(
            (r.status, r.body["kode"].as_str()),
            (400, Some("VALIDASI")),
            "{buruk}"
        );
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_6_sql_injection_tidak_berpengaruh() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    let c = sesi(&app, &s, "2207001").await;
    let r = kirim(
        &app,
        "GET",
        "/api/kandidat?cari=%27%20OR%201%3D1--",
        Some(&c),
        None,
    )
    .await;
    assert_eq!((r.status, r.body), (200, json!([])));
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_3_dan_4_memilih_sekali() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    let c = sesi(&app, &s, "2207001").await;

    let r = pilih(&app, &c, 1).await;
    assert_eq!(r.status, 201);
    let kode = r.body["kode_tanda_terima"].as_str().unwrap().to_string();
    assert!(bentuk_kode(&kode), "{kode}");
    assert_eq!(r.body, json!({"kode_tanda_terima": kode}));
    assert_eq!(hitung(&s).await, (1, 1, 1));

    let r = pilih(&app, &c, 2).await;
    assert_eq!(r.status, 409);
    assert_eq!(
        r.body,
        json!({"kode": "SUDAH_MEMILIH", "message": "Kamu sudah memilih"})
    );
    assert_eq!(hitung(&s).await, (1, 1, 1));

    let me = kirim(&app, "GET", "/api/auth/me", Some(&c), None).await;
    assert_eq!(me.body["sudah_memilih"], true);

    let cek = |kode: Value| {
        kirim(
            &app,
            "POST",
            "/api/tanda-terima/cek",
            Some(&c),
            Some(json!({"kode": kode})),
        )
    };
    assert_eq!(cek(json!(kode)).await.body, json!({"tercatat": true}));
    assert_eq!(
        cek(json!(kode.to_lowercase())).await.body,
        json!({"tercatat": true})
    );
    assert_eq!(
        cek(json!("AAAA-AAAA-AAAA")).await.body,
        json!({"tercatat": false})
    );
    assert_eq!(cek(json!("")).await.status, 400);
    assert_eq!(cek(json!("A".repeat(33))).await.status, 400);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_5_dua_klik_bersamaan() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    for i in 1..=5 {
        let c = sesi(&app, &s, &format!("220700{i}")).await;
        let (a, b) = tokio::join!(pilih(&app, &c, 1), pilih(&app, &c, 2));
        let mut status = [a.status, b.status];
        status.sort();
        assert_eq!(status, [201, 409], "pemilih {i}");
        assert_eq!(hitung(&s).await, (i, i, i));
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn suara_ditolak_tanpa_mengubah_data() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let c = sesi(&app, &s, "2207001").await;

    let r = pilih(&app, &c, 1).await;
    assert_eq!(
        r.body,
        json!({"kode": "STATUS_TIDAK_SESUAI", "message": "Voting tidak sedang dibuka"})
    );
    assert_eq!(r.status, 409);

    sqlx::query("UPDATE pemilihan SET status = 'dibuka'")
        .execute(&s.owner)
        .await
        .unwrap();
    let r = pilih(&app, &c, 999).await;
    assert_eq!((r.status, r.body["kode"].as_str()), (400, Some("VALIDASI")));
    let r = kirim(&app, "POST", "/api/suara", Some(&c), Some(json!({}))).await;
    assert_eq!(r.status, 400);

    let panitia = sesi(&app, &s, "panitia1").await;
    sqlx::query("UPDATE sessions SET mfa_ok = true")
        .execute(&s.owner)
        .await
        .unwrap();
    assert_eq!(pilih(&app, &panitia, 1).await.status, 403);
    assert_eq!(hitung(&s).await, (0, 0, 0));
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn kode_bertabrakan_membatalkan_seluruh_transaksi() {
    let s = siapkan("dibuka").await;
    sqlx::query("INSERT INTO tanda_terima (kode) VALUES ('AAAA-AAAA-AAAA')")
        .execute(&s.owner)
        .await
        .unwrap();
    let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = '2207001'")
        .fetch_one(&s.owner)
        .await
        .unwrap();
    let error = catat_suara(&s.app, id, 1, "AAAA-AAAA-AAAA")
        .await
        .unwrap_err();
    assert_eq!((error.status.as_u16(), error.kode), (409, "COBA_LAGI"));
    assert_eq!(hitung(&s).await, (0, 1, 0));
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn cek_kode_dibatasi_10_per_menit_per_sesi() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    let a = sesi(&app, &s, "2207001").await;
    let b = sesi(&app, &s, "2207002").await;
    let cek = |c: String| {
        let app = app.clone();
        async move {
            kirim(
                &app,
                "POST",
                "/api/tanda-terima/cek",
                Some(&c),
                Some(json!({"kode": "x"})),
            )
            .await
        }
    };
    for _ in 0..10 {
        assert_eq!(cek(a.clone()).await.status, 200);
    }
    let r = cek(a.clone()).await;
    assert_eq!(
        (r.status, r.body["kode"].as_str()),
        (429, Some("TERLALU_SERING"))
    );
    assert_eq!(cek(b).await.status, 200);
}
