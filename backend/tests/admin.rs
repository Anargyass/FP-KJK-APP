//! MFA (B4) dan fitur panitia/pengawas (B5): KONTRAK A2 dan A5.

mod bersama;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use bersama::{Jawaban, Siap, aplikasi, kirim, masuk, siapkan};
use serde_json::{Value, json};
use totp_rs::{Builder, Secret};

const MFA: &str = "/api/auth/mfa";
const BUKA: &str = "/api/panitia/pemilihan/buka";
const TUTUP: &str = "/api/panitia/pemilihan/tutup";
const EXPORT: &str = "/api/panitia/export";

/// Kode TOTP yang benar saat ini, dibuat dari URI yang dicetak seed.
fn kode_benar(s: &Siap, username: &str) -> String {
    let akun = s.akun.iter().find(|a| a.username == username).unwrap();
    let url = akun.otpauth.as_ref().unwrap();
    let secret = url
        .split("secret=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let kini = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    Builder::new()
        .with_secret(Secret::try_from_base32(secret).unwrap())
        .build()
        .unwrap()
        .generate(kini)
        .to_string()
}

/// Kode 6 digit yang pasti salah (di luar jendela waktu sekarang).
fn kode_salah(s: &Siap, username: &str) -> String {
    let benar: u32 = kode_benar(s, username).parse().unwrap();
    format!("{:06}", (benar + 500_000) % 1_000_000)
}

async fn mfa(app: &Router, cookie: &str, kode: &str) -> Jawaban {
    kirim(app, "POST", MFA, Some(cookie), Some(json!({"kode": kode}))).await
}

/// Login admin sampai lulus MFA; mengembalikan cookie sesi baru.
async fn admin(app: &Router, s: &Siap, username: &str) -> String {
    let c = masuk(app, s, username).await.sesi();
    let r = mfa(app, &c, &kode_benar(s, username)).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.sesi()
}

async fn get(app: &Router, path: &str, cookie: &str) -> Jawaban {
    kirim(app, "GET", path, Some(cookie), None).await
}

async fn post(app: &Router, path: &str, cookie: &str) -> Jawaban {
    kirim(app, "POST", path, Some(cookie), Some(json!({}))).await
}

fn kode(r: &Jawaban) -> (u16, &str) {
    (r.status, r.body["kode"].as_str().unwrap_or(""))
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn mfa_wajib_dan_sesi_diganti() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let lama = masuk(&app, &s, "panitia1").await.sesi();

    assert_eq!(get(&app, "/api/auth/me", &lama).await.body["mfa_ok"], false);
    for path in ["/api/partisipasi", "/api/hasil", EXPORT] {
        assert_eq!(
            kode(&get(&app, path, &lama).await),
            (401, "PERLU_MFA"),
            "{path}"
        );
    }
    assert_eq!(kode(&post(&app, BUKA, &lama).await), (401, "PERLU_MFA"));
    for salah in ["", "12345", "abcdef"] {
        assert_eq!(
            kode(&mfa(&app, &lama, salah).await),
            (400, "VALIDASI"),
            "{salah}"
        );
    }
    let r = mfa(&app, &lama, &kode_salah(&s, "panitia1")).await;
    assert_eq!(kode(&r), (401, "MFA_GAGAL"));

    let benar = kode_benar(&s, "panitia1");
    let r = mfa(&app, &lama, &benar).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["user"]["role"], "panitia");
    let cookie = r.cookie.clone().unwrap();
    for bagian in ["HttpOnly", "SameSite=Strict", "Max-Age=1800"] {
        assert!(cookie.contains(bagian), "{bagian}");
    }
    let baru = r.sesi();
    assert_ne!(baru, lama);
    assert_eq!(get(&app, "/api/auth/me", &lama).await.status, 401);
    assert_eq!(get(&app, "/api/auth/me", &baru).await.body["mfa_ok"], true);
    assert_eq!(get(&app, "/api/partisipasi", &baru).await.status, 200);
    // Sesi yang sudah lulus tidak boleh memanggil MFA lagi.
    assert_eq!(
        kode(&mfa(&app, &baru, &benar).await),
        (403, "AKSES_DITOLAK")
    );

    // Kode yang sudah dipakai tidak berlaku lagi di sesi lain.
    let lain = masuk(&app, &s, "panitia1").await.sesi();
    assert_eq!(kode(&mfa(&app, &lain, &benar).await), (401, "MFA_GAGAL"));

    let pemilih = masuk(&app, &s, "2207001").await.sesi();
    assert_eq!(
        kode(&mfa(&app, &pemilih, "123456").await),
        (403, "AKSES_DITOLAK")
    );
    assert_eq!(
        kirim(&app, "POST", MFA, None, Some(json!({"kode": "123456"})))
            .await
            .status,
        401
    );
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn lima_kali_salah_sesi_mati() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let c = masuk(&app, &s, "pengawas1").await.sesi();
    for ke in 1..=4 {
        let r = mfa(&app, &c, &kode_salah(&s, "pengawas1")).await;
        assert_eq!(kode(&r), (401, "MFA_GAGAL"), "percobaan {ke}");
    }
    let r = mfa(&app, &c, &kode_salah(&s, "pengawas1")).await;
    assert_eq!(kode(&r), (401, "BELUM_LOGIN"));
    let r = mfa(&app, &c, &kode_benar(&s, "pengawas1")).await;
    assert_eq!(kode(&r), (401, "BELUM_LOGIN"));
    assert_eq!(get(&app, "/api/auth/me", &c).await.status, 401);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn buka_tutup_partisipasi_dan_hasil() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let panitia = admin(&app, &s, "panitia1").await;
    let pengawas = admin(&app, &s, "pengawas1").await;
    let pemilih = masuk(&app, &s, "2207001").await.sesi();

    let r = get(&app, "/api/hasil", &panitia).await;
    assert_eq!(kode(&r), (409, "STATUS_TIDAK_SESUAI"));
    assert_eq!(r.body["message"], "Hasil belum tersedia");
    assert_eq!(
        kode(&post(&app, TUTUP, &panitia).await),
        (409, "STATUS_TIDAK_SESUAI")
    );
    assert_eq!(post(&app, BUKA, &pengawas).await.status, 403);
    assert_eq!(post(&app, BUKA, &pemilih).await.status, 403);
    for path in ["/api/partisipasi", "/api/hasil"] {
        assert_eq!(get(&app, path, &pemilih).await.status, 403, "{path}");
    }

    let r = post(&app, BUKA, &panitia).await;
    assert_eq!((r.status, r.body), (200, json!({"status": "dibuka"})));
    assert_eq!(
        kode(&post(&app, BUKA, &panitia).await),
        (409, "STATUS_TIDAK_SESUAI")
    );
    let r = kirim(
        &app,
        "POST",
        "/api/suara",
        Some(&pemilih),
        Some(json!({"kandidat_id": 2})),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(
        get(&app, "/api/partisipasi", &pengawas).await.body,
        json!({"status": "dibuka", "total_pemilih": 10, "sudah_memilih": 1, "persen": 10.0})
    );
    assert_eq!(get(&app, "/api/hasil", &pengawas).await.status, 409);

    assert_eq!(post(&app, TUTUP, &pengawas).await.status, 403);
    let r = post(&app, TUTUP, &panitia).await;
    assert_eq!((r.status, r.body), (200, json!({"status": "ditutup"})));
    assert_eq!(post(&app, TUTUP, &panitia).await.status, 409);
    assert_eq!(post(&app, BUKA, &panitia).await.status, 409);

    for c in [&panitia, &pengawas] {
        let r = get(&app, "/api/hasil", c).await;
        assert_eq!(r.status, 200);
        assert!(r.body["ditutup_at"].as_str().unwrap().ends_with('Z'));
        assert_eq!(r.body["total_suara"], 1);
        let hasil = r.body["hasil"].as_array().unwrap();
        let jumlah: Vec<&Value> = hasil.iter().map(|h| &h["jumlah"]).collect();
        assert_eq!(jumlah, [&json!(0), &json!(1), &json!(0)]);
        assert_eq!(
            hasil[0],
            json!({"kandidat_id": 1, "nomor_urut": 1, "nama_ketua": "Andi Pratama",
                   "nama_wakil": "Budi Santoso", "jumlah": 0})
        );
    }
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn buka_butuh_dua_kandidat() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let panitia = admin(&app, &s, "panitia1").await;
    sqlx::query("DELETE FROM candidates WHERE id > 1")
        .execute(&s.owner)
        .await
        .unwrap();
    assert_eq!(
        kode(&post(&app, BUKA, &panitia).await),
        (409, "STATUS_TIDAK_SESUAI")
    );
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn export_hanya_panitia_dan_dibatasi() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    let pemilih = masuk(&app, &s, "2207001").await.sesi();
    let pengawas = admin(&app, &s, "pengawas1").await;
    let panitia = admin(&app, &s, "panitia1").await;
    for c in [&pemilih, &pengawas] {
        assert_eq!(kode(&get(&app, EXPORT, c).await), (403, "AKSES_DITOLAK"));
    }

    let r = get(&app, EXPORT, &panitia).await;
    assert_eq!(r.status, 200);
    let baris: Vec<&str> = r.teks.lines().collect();
    assert_eq!(baris[0], "username,nama,sudah_memilih");
    assert_eq!(baris.len(), 11);
    assert!(
        baris[1].starts_with("2207001,") && baris[1].ends_with(",false"),
        "{}",
        baris[1]
    );
    assert!(!r.teks.contains("argon2"));

    let r = get(&app, EXPORT, &panitia).await;
    assert_eq!(kode(&r), (429, "TERLALU_SERING"));
    let detik: u64 = r.retry_after.unwrap().parse().unwrap();
    assert!((1..=60).contains(&detik), "{detik}");

    // CRUD kandidat sengaja tidak dibuat (keputusan user).
    assert_eq!(
        post(&app, "/api/panitia/kandidat", &panitia).await.status,
        404
    );
}
