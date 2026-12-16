// Bentuk data persis seperti KONTRAK-API.md. Nama field tidak boleh diubah di sini
// tanpa mengubah kontraknya dulu.
export type Role = "pemilih" | "panitia" | "pengawas";
export type StatusPemilihan = "draft" | "dibuka" | "ditutup";

/** GET /api/auth/me */
export type Me = {
  id: number;
  username: string;
  nama: string;
  role: Role;
  mfa_ok: boolean;
  sudah_memilih: boolean;
};

/** POST /api/auth/login */
export type LoginRespons = {
  user: { id: number; nama: string; role: Role; sudah_memilih: boolean };
  perlu_mfa: boolean;
};

/** GET /api/pemilihan */
export type Pemilihan = {
  nama: string;
  status: StatusPemilihan;
  dibuka_at: string | null;
  ditutup_at: string | null;
};

/** GET /api/kandidat (urut nomor_urut) */
export type Kandidat = {
  id: number;
  nomor_urut: number;
  nama_ketua: string;
  prodi_ketua: string;
  nama_wakil: string;
  prodi_wakil: string;
  visi: string;
};

/** GET /api/partisipasi */
export type Partisipasi = {
  status: StatusPemilihan;
  total_pemilih: number;
  sudah_memilih: number;
  persen: number;
  /** Server mengizinkan panitia mereset voting yang sudah ditutup (IZINKAN_RESET). */
  reset_aktif: boolean;
};

/** POST /api/panitia/pemilihan/reset */
export type ResetRespons = { status: "draft"; putaran_arsip: number };

/** GET /api/riwayat: arsip putaran yang sudah direset, terbaru dulu. */
export type Riwayat = {
  putaran: {
    id: number;
    direset_at: string;
    direset_oleh: string;
    dibuka_at: string | null;
    ditutup_at: string | null;
    total_pemilih: number;
    sudah_memilih: number;
    total_suara: number;
    hasil: { nomor_urut: number; nama_ketua: string; nama_wakil: string; jumlah: number }[];
  }[];
};

/** GET /api/hasil (hanya saat ditutup) */
export type Hasil = {
  ditutup_at: string;
  total_suara: number;
  hasil: {
    kandidat_id: number;
    nomor_urut: number;
    nama_ketua: string;
    nama_wakil: string;
    jumlah: number;
  }[];
};

/** POST /api/suara */
export type SuaraRespons = { kode_tanda_terima: string };

/** POST /api/tanda-terima/cek */
export type CekRespons = { tercatat: boolean };
