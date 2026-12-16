//! MFA (B4) dan fitur panitia/pengawas (B5): KONTRAK A2 dan A5.

mod bersama;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use bersama::{Jawaban, Siap, aplikasi, aplikasi_reset, kirim, masuk, siapkan};
use serde_json::{Value, json};
use totp_rs::{Builder, Secret};

const MFA: &str = "/api/auth/mfa";
const BUKA: &str = "/api/panitia/pemilihan/buka";
const TUTUP: &str = "/api/panitia/pemilihan/tutup";
const EXPORT: &str = "/api/panitia/export";
const RESET: &str = "/api/panitia/pemilihan/reset";
const RIWAYAT: &str = "/api/riwayat";

/// Kode TOTP yang benar saat ini, dibuat dari URI yang dicetak seed.
fn kode_benar(s: &Siap, username: &str) -> String {
    kode_pada(s, username, 0)
}

/// Kode untuk langkah waktu berikutnya: masih diterima (toleransi 1 langkah) dan
/// pasti belum dipakai saat login.
fn kode_berikut(s: &Siap, username: &str) -> String {
    kode_pada(s, username, 30)
}

fn kode_pada(s: &Siap, username: &str, geser: u64) -> String {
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
        .generate(kini + geser)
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
async fn login_ulang_tidak_menambah_jatah_tebakan_mfa() {
    let s = siapkan("draft").await;
    let app = aplikasi(&s, false);
    let salah = kode_salah(&s, "panitia1");
    // Dua sesi x 5 tebakan = 10, jatah per akun dalam 15 menit.
    for _ in 0..2 {
        let c = masuk(&app, &s, "panitia1").await.sesi();
        for _ in 0..4 {
            assert_eq!(kode(&mfa(&app, &c, &salah).await), (401, "MFA_GAGAL"));
        }
        assert_eq!(mfa(&app, &c, &salah).await.status, 401);
    }
    // Sesi ketiga ditolak walau kodenya benar.
    let c = masuk(&app, &s, "panitia1").await.sesi();
    assert_eq!(
        kode(&mfa(&app, &c, &kode_benar(&s, "panitia1")).await),
        (429, "TERLALU_SERING")
    );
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
        json!({"status": "dibuka", "total_pemilih": 10, "sudah_memilih": 1, "persen": 10.0,
               "reset_aktif": false})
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
            json!({"kandidat_id": 1, "nomor_urut": 1, "nama_ketua": "Azfaro Zid Ilmi",
                   "nama_wakil": "Anargya Shafa Setiyadi Putra", "jumlah": 0})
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

async fn reset(app: &Router, cookie: &str, kode: &str, konfirmasi: &str) -> Jawaban {
    let body = json!({"kode": kode, "konfirmasi": konfirmasi});
    kirim(app, "POST", RESET, Some(cookie), Some(body)).await
}

async fn hitung(s: &Siap, tabel: &str) -> i64 {
    let sql = match tabel {
        "ballots" => "SELECT count(*) FROM ballots",
        "tanda_terima" => "SELECT count(*) FROM tanda_terima",
        "riwayat_putaran" => "SELECT count(*) FROM riwayat_putaran",
        _ => panic!("tabel tidak dikenal: {tabel}"),
    };
    sqlx::query_scalar(sql)
        .fetch_one(&s.owner)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn reset_mati_secara_bawaan() {
    let s = siapkan("dibuka").await;
    let app = aplikasi(&s, false);
    let panitia = admin(&app, &s, "panitia1").await;
    assert_eq!(post(&app, TUTUP, &panitia).await.status, 200);
    let r = reset(&app, &panitia, &kode_berikut(&s, "panitia1"), "RESET").await;
    assert_eq!(kode(&r), (403, "FITUR_MATI"));
    assert_eq!(get(&app, "/api/pemilihan", &panitia).await.body["status"], "ditutup");
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn reset_voting_lengkap() {
    let s = siapkan("dibuka").await;
    let app = aplikasi_reset(&s);
    let panitia = admin(&app, &s, "panitia1").await;
    let pengawas = admin(&app, &s, "pengawas1").await;
    let pemilih = masuk(&app, &s, "2207001").await.sesi();
    let pilih = |c: String| {
        let app = app.clone();
        async move {
            let body = json!({"kandidat_id": 2});
            kirim(&app, "POST", "/api/suara", Some(&c), Some(body)).await
        }
    };
    assert_eq!(pilih(pemilih.clone()).await.status, 201);
    assert_eq!(get(&app, "/api/partisipasi", &panitia).await.body["reset_aktif"], true);

    // Bukan panitia: ditolak, apa pun isinya.
    for c in [&pengawas, &pemilih] {
        let r = reset(&app, c, &kode_berikut(&s, "panitia1"), "RESET").await;
        assert_eq!(kode(&r), (403, "AKSES_DITOLAK"));
    }
    // Voting yang masih berjalan tidak bisa direset.
    let r = reset(&app, &panitia, "123456", "RESET").await;
    assert_eq!(kode(&r), (409, "STATUS_TIDAK_SESUAI"));

    assert_eq!(post(&app, TUTUP, &panitia).await.status, 200);
    let r = reset(&app, &panitia, "12345", "reset").await;
    assert_eq!(kode(&r), (400, "VALIDASI"));
    assert!(r.body["errors"]["kode"].is_string() && r.body["errors"]["konfirmasi"].is_string());
    let r = reset(&app, &panitia, &kode_salah(&s, "panitia1"), "RESET").await;
    assert_eq!(kode(&r), (403, "MFA_GAGAL"));
    // Kode salah tidak memutus sesi panitia.
    assert_eq!(get(&app, "/api/auth/me", &panitia).await.status, 200);

    let r = reset(&app, &panitia, &kode_berikut(&s, "panitia1"), "RESET").await;
    assert_eq!((r.status, r.body), (200, json!({"status": "draft", "putaran_arsip": 1})));
    // Kode yang sama tidak bisa dipakai dua kali.
    assert_eq!(post(&app, BUKA, &panitia).await.status, 200);
    assert_eq!(post(&app, TUTUP, &panitia).await.status, 200);
    let r = reset(&app, &panitia, &kode_berikut(&s, "panitia1"), "RESET").await;
    assert_eq!(kode(&r), (403, "MFA_GAGAL"));
    assert_eq!(post(&app, "/api/panitia/pemilihan/buka", &panitia).await.status, 409);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn reset_mengarsipkan_lalu_mengosongkan() {
    let s = siapkan("dibuka").await;
    let app = aplikasi_reset(&s);
    let panitia = admin(&app, &s, "panitia1").await;
    let pengawas = admin(&app, &s, "pengawas1").await;
    let pemilih = masuk(&app, &s, "2207001").await.sesi();
    let body = json!({"kandidat_id": 2});
    let r = kirim(&app, "POST", "/api/suara", Some(&pemilih), Some(body.clone())).await;
    assert_eq!(r.status, 201);
    assert_eq!(post(&app, TUTUP, &panitia).await.status, 200);

    let r = reset(&app, &panitia, &kode_berikut(&s, "panitia1"), "RESET").await;
    assert_eq!(r.status, 200, "{}", r.body);

    assert_eq!(get(&app, "/api/pemilihan", &pengawas).await.body["status"], "draft");
    let p = get(&app, "/api/partisipasi", &pengawas).await.body;
    assert_eq!((&p["status"], &p["sudah_memilih"]), (&json!("draft"), &json!(0)));
    assert_eq!(hitung(&s, "ballots").await, 0);
    assert_eq!(hitung(&s, "tanda_terima").await, 0);
    // Sesi pemilih diputus, sesi admin tetap.
    assert_eq!(get(&app, "/api/auth/me", &pemilih).await.status, 401);
    assert_eq!(get(&app, "/api/auth/me", &pengawas).await.status, 200);

    // Arsip terlihat oleh panitia dan pengawas, tidak oleh pemilih.
    let r = get(&app, RIWAYAT, &pengawas).await;
    assert_eq!(r.status, 200);
    let putaran = r.body["putaran"].as_array().unwrap();
    assert_eq!(putaran.len(), 1);
    let p = &putaran[0];
    assert_eq!(p["direset_oleh"], "panitia1");
    assert_eq!((&p["total_suara"], &p["sudah_memilih"], &p["total_pemilih"]), (&json!(1), &json!(1), &json!(10)));
    assert!(p["dibuka_at"].as_str().unwrap().ends_with('Z'));
    let jumlah: Vec<&Value> = p["hasil"].as_array().unwrap().iter().map(|h| &h["jumlah"]).collect();
    assert_eq!(jumlah, [&json!(0), &json!(1), &json!(0)]);
    assert_eq!(get(&app, RIWAYAT, &panitia).await.status, 200);
    let pemilih2 = masuk(&app, &s, "2207002").await.sesi();
    assert_eq!(kode(&get(&app, RIWAYAT, &pemilih2).await), (403, "AKSES_DITOLAK"));

    // Putaran baru berjalan normal: pemilih yang sama bisa memilih lagi.
    assert_eq!(post(&app, BUKA, &panitia).await.status, 200);
    let lagi = masuk(&app, &s, "2207001").await.sesi();
    assert_eq!(kirim(&app, "POST", "/api/suara", Some(&lagi), Some(body)).await.status, 201);
    assert_eq!(get(&app, "/api/partisipasi", &panitia).await.body["sudah_memilih"], 1);
}

#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn reset_dibatasi_lima_percobaan() {
    let s = siapkan("dibuka").await;
    let app = aplikasi_reset(&s);
    let panitia = admin(&app, &s, "panitia1").await;
    assert_eq!(post(&app, TUTUP, &panitia).await.status, 200);
    for _ in 0..5 {
        let r = reset(&app, &panitia, &kode_salah(&s, "panitia1"), "RESET").await;
        assert_eq!(kode(&r), (403, "MFA_GAGAL"));
    }
    let r = reset(&app, &panitia, &kode_berikut(&s, "panitia1"), "RESET").await;
    assert_eq!(kode(&r), (429, "TERLALU_SERING"));
    assert_eq!(get(&app, "/api/pemilihan", &panitia).await.body["status"], "ditutup");
}

/// Lapis database: role aplikasi tetap tidak bisa menghapus suara secara langsung,
/// dan fungsi reset menolak pelaku bukan panitia atau status yang belum ditutup.
#[tokio::test]
#[ignore = "butuh postgres, jalankan lewat uji.sh"]
async fn fungsi_reset_dijaga_di_database() {
    let s = siapkan("dibuka").await;
    for sql in [
        "DELETE FROM ballots",
        "TRUNCATE ballots",
        "DELETE FROM tanda_terima",
        "DELETE FROM riwayat_putaran",
        "UPDATE riwayat_putaran SET total_suara = 0",
        "INSERT INTO riwayat_putaran (direset_oleh, total_pemilih, sudah_memilih, total_suara, hasil) \
         VALUES ('x', 0, 0, 0, '[]')",
    ] {
        let e = sqlx::query(sql).execute(&s.app).await.unwrap_err();
        assert!(e.to_string().contains("permission denied"), "{sql}: {e}");
    }

    let id = async |nama: &str| -> i64 {
        sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
            .bind(nama)
            .fetch_one(&s.owner)
            .await
            .unwrap()
    };
    let panitia = id("panitia1").await;
    let pengawas = id("pengawas1").await;
    // Status masih dibuka: tidak ada yang diubah.
    let r: Option<i64> = sqlx::query_scalar("SELECT reset_pemilihan($1)")
        .bind(panitia)
        .fetch_one(&s.app)
        .await
        .unwrap();
    assert_eq!(r, None);
    sqlx::query("UPDATE pemilihan SET status = 'ditutup' WHERE id = 1")
        .execute(&s.owner)
        .await
        .unwrap();
    let e = sqlx::query("SELECT reset_pemilihan($1)")
        .bind(pengawas)
        .execute(&s.app)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("bukan panitia"), "{e}");
    assert_eq!(hitung(&s, "riwayat_putaran").await, 0);
}
