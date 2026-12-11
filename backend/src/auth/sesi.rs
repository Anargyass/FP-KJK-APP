//! Sesi di server: cookie berisi token acak, database hanya menyimpan hash-nya.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::acak::byte_acak;

pub const NAMA_COOKIE: &str = "pemira_sesi";
/// Masa berlaku absolut (detik), RANCANGAN §6.
pub const UMUR_PEMILIH: i64 = 900;
pub const UMUR_MENUNGGU_MFA: i64 = 300;
pub const UMUR_ADMIN: i64 = 1800;

/// Sesi yang masih berlaku beserta pemiliknya.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Sesi {
    /// Hash token; dipakai sebagai kunci pembatas per sesi.
    pub id_hash: String,
    pub user_id: i64,
    pub username: String,
    pub nama: String,
    pub role: String,
    pub mfa_ok: bool,
    pub sudah_memilih: bool,
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Buat sesi baru dan kembalikan token untuk cookie.
pub async fn buat(db: &PgPool, user_id: i64, mfa_ok: bool, umur: i64) -> sqlx::Result<String> {
    let token = URL_SAFE_NO_PAD.encode(byte_acak::<32>());
    // Sekalian bersihkan sesi yang sudah lewat masa berlakunya.
    sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(db)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (id_hash, user_id, mfa_ok, expires_at) \
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
    )
    .bind(hash(&token))
    .bind(user_id)
    .bind(mfa_ok)
    .bind(umur as f64)
    .execute(db)
    .await?;
    Ok(token)
}

pub async fn cari(db: &PgPool, token: &str) -> sqlx::Result<Option<Sesi>> {
    sqlx::query_as(
        "SELECT s.id_hash, u.id AS user_id, u.username, u.nama, u.role, s.mfa_ok, u.sudah_memilih \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.id_hash = $1 AND s.expires_at > now()",
    )
    .bind(hash(token))
    .fetch_optional(db)
    .await
}

pub async fn hapus(db: &PgPool, token: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE id_hash = $1")
        .bind(hash(token))
        .execute(db)
        .await?;
    Ok(())
}

/// Nilai header `Set-Cookie`. `umur` 0 menghapus cookie di browser.
pub fn cookie(token: &str, umur: i64, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{NAMA_COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={umur}{secure}")
}

/// Ambil token dari satu nilai header `Cookie`.
pub fn token_dari(header: &str) -> Option<&str> {
    header.split(';').find_map(|bagian| {
        let (nama, nilai) = bagian.trim().split_once('=')?;
        (nama == NAMA_COOKIE && !nilai.is_empty()).then_some(nilai)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baca_cookie() {
        assert_eq!(token_dari("a=1; pemira_sesi=abc; b=2"), Some("abc"));
        for kosong in ["", "pemira_sesi=", "xpemira_sesi=abc", "pemira_sesi"] {
            assert_eq!(token_dari(kosong), None, "{kosong}");
        }
    }
}
