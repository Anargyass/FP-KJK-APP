//! Enkripsi secret TOTP dengan AES-256-GCM (enkripsi + segel anti-ubah).
//! AAD = id user: ciphertext yang dipindah ke baris user lain gagal dibuka.

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};

use super::acak::byte_acak;

/// Hasil enkripsi. Keduanya disimpan di database; nonce tidak rahasia.
pub struct Terenkripsi {
    pub isi: Vec<u8>,
    pub nonce: [u8; 12],
}

pub fn enkripsi(kunci: &[u8; 32], user_id: i64, teks: &str) -> Result<Terenkripsi, String> {
    // Nonce baru tiap kali: tidak boleh dipakai ulang dengan kunci yang sama.
    let nonce = byte_acak::<12>();
    let aad = user_id.to_be_bytes();
    let isi = cipher(kunci)
        .encrypt(
            &Nonce::from(nonce),
            Payload {
                msg: teks.as_bytes(),
                aad: &aad,
            },
        )
        .map_err(|_| "enkripsi gagal")?;
    Ok(Terenkripsi { isi, nonce })
}

pub fn dekripsi(
    kunci: &[u8; 32],
    user_id: i64,
    isi: &[u8],
    nonce: &[u8],
) -> Result<String, String> {
    let nonce: [u8; 12] = nonce.try_into().map_err(|_| "nonce rusak")?;
    let aad = user_id.to_be_bytes();
    let teks = cipher(kunci)
        .decrypt(
            &Nonce::from(nonce),
            Payload {
                msg: isi,
                aad: &aad,
            },
        )
        .map_err(|_| "dekripsi gagal")?;
    String::from_utf8(teks).map_err(|_| "isi bukan teks".into())
}

fn cipher(kunci: &[u8; 32]) -> Aes256Gcm {
    Aes256Gcm::new(&(*kunci).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KUNCI: [u8; 32] = [7; 32];

    #[test]
    fn bolak_balik() {
        let t = enkripsi(&KUNCI, 1, "GEZDGNBVGY3TQOJQ").unwrap();
        assert_ne!(t.isi, b"GEZDGNBVGY3TQOJQ");
        assert_eq!(
            dekripsi(&KUNCI, 1, &t.isi, &t.nonce).unwrap(),
            "GEZDGNBVGY3TQOJQ"
        );
    }

    #[test]
    fn gagal_bila_user_kunci_atau_isi_beda() {
        let mut t = enkripsi(&KUNCI, 1, "rahasia").unwrap();
        assert!(dekripsi(&KUNCI, 2, &t.isi, &t.nonce).is_err());
        assert!(dekripsi(&[8; 32], 1, &t.isi, &t.nonce).is_err());
        assert!(dekripsi(&KUNCI, 1, &t.isi, &[0; 3]).is_err());
        t.isi[0] ^= 1;
        assert!(dekripsi(&KUNCI, 1, &t.isi, &t.nonce).is_err());
    }

    #[test]
    fn nonce_baru_tiap_kali() {
        let a = enkripsi(&KUNCI, 1, "x").unwrap();
        let b = enkripsi(&KUNCI, 1, "x").unwrap();
        assert_ne!(a.nonce, b.nonce);
    }
}
