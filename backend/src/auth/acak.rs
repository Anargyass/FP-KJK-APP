//! Nilai acak kriptografis (dari generator acak milik sistem operasi).

/// Huruf dan angka tanpa yang mirip (tanpa I, L, O, 0, 1).
pub const ALFABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub fn byte_acak<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    // Tanpa sumber acak, aplikasi tidak boleh lanjut membuat sandi atau token.
    getrandom::fill(&mut buf).expect("generator acak sistem tidak tersedia");
    buf
}

/// Teks acak sepanjang `n` dari `ALFABET`.
pub fn teks_acak(n: usize) -> String {
    // Byte di atas batas dibuang supaya tiap karakter punya peluang sama.
    let batas = (256 / ALFABET.len() * ALFABET.len()) as u8;
    let mut hasil = String::with_capacity(n);
    while hasil.len() < n {
        let [b] = byte_acak::<1>();
        if b < batas {
            hasil.push(ALFABET[b as usize % ALFABET.len()] as char);
        }
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panjang_dan_alfabet_sesuai() {
        let a = teks_acak(40);
        assert_eq!(a.len(), 40);
        assert!(a.bytes().all(|b| ALFABET.contains(&b)));
        assert_ne!(a, teks_acak(40));
    }
}
