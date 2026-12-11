//! Pembatas jumlah percobaan di memori: maksimal `maks` kali per `jendela` untuk tiap kunci.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct Batas {
    maks: usize,
    jendela: Duration,
    catatan: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Batas {
    pub fn new(maks: usize, jendela: Duration) -> Self {
        Self {
            maks,
            jendela,
            catatan: Mutex::default(),
        }
    }

    /// `Ok(n)`: percobaan ke-n dalam jendela ini. `Err(detik)` bila kuota habis;
    /// `detik` untuk header `Retry-After`.
    pub fn pakai(&self, kunci: &str, kini: Instant) -> Result<usize, u64> {
        let mut catatan = self.catatan.lock().unwrap_or_else(|e| e.into_inner());
        let masih = |t: &Instant| kini.saturating_duration_since(*t) < self.jendela;
        // Buang kunci lama supaya memori tidak terus tumbuh.
        if catatan.len() > 10_000 {
            catatan.retain(|_, v| v.iter().any(masih));
        }
        let waktu = catatan.entry(kunci.to_string()).or_default();
        waktu.retain(masih);
        if waktu.len() >= self.maks {
            let sisa = self.jendela - kini.saturating_duration_since(waktu[0]);
            return Err(sisa.as_secs().max(1));
        }
        waktu.push(kini);
        Ok(waktu.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn habis_lalu_pulih_setelah_jendela_lewat() {
        let batas = Batas::new(2, Duration::from_secs(60));
        let t = Instant::now();
        assert_eq!(batas.pakai("a", t), Ok(1));
        assert_eq!(batas.pakai("a", t), Ok(2));
        assert_eq!(batas.pakai("a", t + Duration::from_secs(20)), Err(40));
        assert_eq!(batas.pakai("b", t), Ok(1));
        assert_eq!(batas.pakai("a", t + Duration::from_secs(60)), Ok(1));
    }
}
