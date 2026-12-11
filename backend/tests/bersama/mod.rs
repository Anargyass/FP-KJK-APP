//! Persiapan tes integrasi. Butuh postgres dengan role dari `deploy/db/00-roles.sh`
//! (lihat `backend/uji.sh`).
#![allow(dead_code)]

use pemira_backend::{MIGRASI, seed};
use sqlx::PgPool;

pub const KUNCI: [u8; 32] = [9; 32];

pub struct Siap {
    /// Role `pemira_app`: sama dengan yang dipakai server.
    pub app: PgPool,
    /// Role `pemira_migrate`: pemilik tabel.
    pub owner: PgPool,
    pub akun: Vec<seed::Akun>,
}

impl Siap {
    pub fn sandi(&self, username: &str) -> &str {
        &self
            .akun
            .iter()
            .find(|a| a.username == username)
            .unwrap()
            .password
    }
}

async fn konek(var: &str) -> PgPool {
    let url = std::env::var(var).unwrap_or_else(|_| panic!("{var} belum diisi"));
    PgPool::connect(&url).await.unwrap()
}

/// Migrasi, kosongkan data, lalu seed ulang. Jalankan dengan `--test-threads=1`.
pub async fn siapkan(status: &str) -> Siap {
    let owner = konek("TEST_MIGRATE_URL").await;
    MIGRASI.run(&owner).await.unwrap();
    sqlx::query(
        "TRUNCATE users, sessions, candidates, ballots, tanda_terima, pemilihan RESTART IDENTITY",
    )
    .execute(&owner)
    .await
    .unwrap();
    let akun = seed::jalankan(&owner, &KUNCI, "Pemira", status)
        .await
        .unwrap();
    Siap {
        app: konek("TEST_APP_URL").await,
        owner,
        akun,
    }
}
