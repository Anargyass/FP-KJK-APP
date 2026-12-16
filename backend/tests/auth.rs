//! Uji §9 no. 1, 7, 14 dan aturan auth KONTRAK A0/A2.

mod bersama;

use axum::{body::Body, http::Request};
use bersama::{aplikasi, jalankan, kirim, masuk, siapkan};
use serde_json::json;

const LOGIN: &str = "/api/auth/login";
const ME: &str = "/api/auth/me";
const TUTUP: &str = "/api/panitia/pemilihan/tutup";

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_1_login_pemilih() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let r = masuk(&app, &s, "2207001").await;
    assert_eq!(r.status, 200);
    let id = r.body["user"]["id"].as_i64().unwrap();
    assert_eq!(
        r.body,
        json!({"user": {"id": id, "nama": "Sari", "role": "pemilih", "sudah_memilih": false}, "perlu_mfa": false})
    );
    let cookie = r.cookie.clone().unwrap();
    for bagian in [
        "pemira_sesi=",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=900",
    ] {
        assert!(cookie.contains(bagian), "{cookie}");
    }
    assert!(!cookie.contains("Secure"));

    // Database hanya menyimpan hash token.
    let token = r.sesi().split_once('=').unwrap().1.to_string();
    let simpan: String = sqlx::query_scalar("SELECT id_hash FROM sessions")
        .fetch_one(&s.owner)
        .await
        .unwrap();
    assert_eq!(simpan.len(), 64);
    assert_ne!(simpan, token);

    let me = kirim(&app, "GET", ME, Some(&r.sesi()), None).await;
    assert_eq!(me.status, 200);
    assert_eq!(
        me.body,
        json!({"id": id, "username": "2207001", "nama": "Sari", "role": "pemilih", "mfa_ok": true, "sudah_memilih": false})
    );

    let aman = aplikasi(&s, true);
    assert!(
        masuk(&aman, &s, "2207002")
            .await
            .cookie
            .unwrap()
            .contains("; Secure")
    );
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn login_gagal_pesannya_seragam() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let seragam = json!({"kode": "LOGIN_GAGAL", "message": "NIM/username atau password salah"});
    for body in [
        json!({"username": "2207001", "password": "salah"}),
        json!({"username": "tidak-ada", "password": "salah"}),
        json!({"username": "admin' --", "password": "salah"}),
    ] {
        let r = kirim(&app, "POST", LOGIN, None, Some(body)).await;
        assert_eq!((r.status, r.cookie.is_none()), (401, true));
        assert_eq!(r.body, seragam);
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn login_dibatasi_per_username() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let salah = json!({"username": "2207001", "password": "salah"});
    for _ in 0..5 {
        let r = kirim(&app, "POST", LOGIN, None, Some(salah.clone())).await;
        assert_eq!(r.status, 401);
    }
    // Percobaan ke-6 dalam semenit ditolak, walau sandinya benar. Spasi tambahan tidak mengakali batas.
    let r = masuk(&app, &s, "2207001").await;
    assert_eq!(
        (r.status, r.body["kode"].as_str()),
        (429, Some("TERLALU_SERING"))
    );
    let spasi = json!({"username": " 2207001 ", "password": "salah"});
    assert_eq!(
        kirim(&app, "POST", LOGIN, None, Some(spasi)).await.status,
        429
    );
    // Username lain tidak ikut terkunci.
    assert_eq!(masuk(&app, &s, "2207002").await.status, 200);
}

/// Login dengan header X-Real-IP, seperti yang diisi Nginx.
async fn login_dari(app: &axum::Router, ip: &str, username: &str, password: &str) -> u16 {
    let req = Request::builder()
        .method("POST")
        .uri(LOGIN)
        .header("content-type", "application/json")
        .header("x-real-ip", ip)
        .body(Body::from(
            json!({"username": username, "password": password}).to_string(),
        ))
        .unwrap();
    jalankan(app, req).await.status
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn penyerang_satu_ip_tidak_mengunci_pemilih_di_ip_lain() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    for _ in 0..5 {
        assert_eq!(login_dari(&app, "203.0.113.9", "2207001", "salah").await, 401);
    }
    assert_eq!(login_dari(&app, "203.0.113.9", "2207001", "salah").await, 429);
    // Pemilih asli dari IP lain tetap bisa masuk.
    let sandi = s.sandi("2207001").to_string();
    assert_eq!(login_dari(&app, "10.0.0.5", "2207001", &sandi).await, 200);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn login_dibatasi_total_per_username_dari_banyak_ip() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    // 4 IP x 5 percobaan = 20, batas total per username.
    for ip in ["198.51.100.1", "198.51.100.2", "198.51.100.3", "198.51.100.4"] {
        for _ in 0..5 {
            assert_eq!(login_dari(&app, ip, "2207001", "salah").await, 401);
        }
    }
    let sandi = s.sandi("2207001").to_string();
    assert_eq!(login_dari(&app, "198.51.100.5", "2207001", &sandi).await, 429);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn request_buruk_ditolak_dengan_bentuk_seragam() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    for body in [
        json!({}),
        json!({"username": "", "password": "x"}),
        json!({"username": "a".repeat(33), "password": "x"}),
        json!({"username": "a", "password": "x".repeat(129)}),
        json!({"username": "a\u{0}", "password": "x"}),
        json!({"username": 5, "password": "x"}),
    ] {
        let r = kirim(&app, "POST", LOGIN, None, Some(body.clone())).await;
        assert_eq!(
            (r.status, r.body["kode"].as_str()),
            (400, Some("VALIDASI")),
            "{body}"
        );
    }

    let post = |jenis: &str, isi: String| {
        Request::post(LOGIN)
            .header("content-type", jenis)
            .body(Body::from(isi))
            .unwrap()
    };
    let r = jalankan(
        &app,
        post("application/x-www-form-urlencoded", "a=b".into()),
    )
    .await;
    assert_eq!(
        (r.status, r.body["kode"].as_str()),
        (415, Some("JENIS_TIDAK_DIDUKUNG"))
    );
    let r = jalankan(
        &app,
        post("application/json", format!("\"{}\"", "a".repeat(9000))),
    )
    .await;
    assert_eq!(
        (r.status, r.body["kode"].as_str()),
        (413, Some("TERLALU_BESAR"))
    );
    let r = jalankan(
        &app,
        post("application/json; charset=utf-8", "{rusak".into()),
    )
    .await;
    assert_eq!((r.status, r.body["kode"].as_str()), (400, Some("VALIDASI")));

    for (method, path) in [("GET", "/api/tidak-ada"), ("GET", LOGIN)] {
        let r = kirim(&app, method, path, None, None).await;
        assert_eq!(
            (r.status, r.body["kode"].as_str()),
            (404, Some("TIDAK_DITEMUKAN"))
        );
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_14_logout_mencabut_sesi() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let sesi = masuk(&app, &s, "2207001").await.sesi();
    let r = kirim(&app, "POST", "/api/auth/logout", Some(&sesi), None).await;
    assert_eq!(r.status, 204);
    assert!(r.cookie.unwrap().contains("Max-Age=0"));
    let me = kirim(&app, "GET", ME, Some(&sesi), None).await;
    assert_eq!(me.status, 401);
    assert_eq!(
        me.body,
        json!({"kode": "BELUM_LOGIN", "message": "Silakan masuk dulu"})
    );
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn sesi_kedaluwarsa_palsu_atau_diganti_ditolak() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    for cookie in [None, Some("pemira_sesi=karangan")] {
        assert_eq!(kirim(&app, "GET", ME, cookie, None).await.status, 401);
    }

    // Login ulang dengan cookie lama: sesi lama dicabut.
    let lama = masuk(&app, &s, "2207001").await.sesi();
    let body = json!({"username": "2207001", "password": s.sandi("2207001")});
    let baru = kirim(&app, "POST", LOGIN, Some(&lama), Some(body))
        .await
        .sesi();
    assert_eq!(kirim(&app, "GET", ME, Some(&lama), None).await.status, 401);
    assert_eq!(kirim(&app, "GET", ME, Some(&baru), None).await.status, 200);

    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(&s.owner)
        .await
        .unwrap();
    assert_eq!(kirim(&app, "GET", ME, Some(&baru), None).await.status, 401);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn uji_7_guard_role_dan_mfa() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);

    let pemilih = masuk(&app, &s, "2207001").await.sesi();
    let r = kirim(&app, "POST", TUTUP, Some(&pemilih), None).await;
    assert_eq!(r.status, 403);
    assert_eq!(
        r.body,
        json!({"kode": "AKSES_DITOLAK", "message": "Kamu tidak punya akses ke fitur ini"})
    );
    assert_eq!(kirim(&app, "POST", TUTUP, None, None).await.status, 401);

    // Admin sebelum MFA: sesi pendek, hanya me dan logout.
    let r = masuk(&app, &s, "panitia1").await;
    assert_eq!((r.status, r.body["perlu_mfa"].as_bool()), (200, Some(true)));
    assert!(r.cookie.as_deref().unwrap().contains("Max-Age=300"));
    let admin = r.sesi();
    assert_eq!(
        kirim(&app, "GET", ME, Some(&admin), None).await.body["mfa_ok"],
        false
    );
    let r = kirim(&app, "POST", TUTUP, Some(&admin), None).await;
    assert_eq!(
        (r.status, r.body["kode"].as_str()),
        (401, Some("PERLU_MFA"))
    );

    // Setelah MFA (disimulasikan) penjaga meloloskan; 409 karena masih draft.
    sqlx::query("UPDATE sessions SET mfa_ok = true")
        .execute(&s.owner)
        .await
        .unwrap();
    assert_eq!(
        kirim(&app, "POST", TUTUP, Some(&admin), None).await.status,
        409
    );
}
