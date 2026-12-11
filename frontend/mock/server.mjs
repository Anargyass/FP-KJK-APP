// MOCK backend untuk pengembangan dan demo frontend. BUKAN bagian aplikasi:
// tidak ikut image Docker. Bentuk jawaban mengikuti KONTRAK-API.md.
// Data hanya di memori; akun dan sandinya palsu.
import { createServer } from "node:http";
import { randomBytes } from "node:crypto";

const PORT = Number(process.env.PORT ?? 4010);
const HOST = process.env.HOST ?? "127.0.0.1";

const users = [
  { id: 12, username: "13520001", password: "mock-pemilih", nama: "Sari", role: "pemilih", sudah_memilih: false },
  { id: 1, username: "panitia", password: "mock-panitia", nama: "Panitia Contoh", role: "panitia", sudah_memilih: false },
];
const pemilihan = {
  nama: "Pemira BEM 2026",
  status: process.env.MOCK_STATUS ?? "dibuka",
  dibuka_at: null,
  ditutup_at: null,
};
const kandidat = [
  [1, "Andi Pratama", "Informatika", "Budi Santoso", "Sistem Informasi", "Laporan dana kegiatan terbit tiap bulan."],
  [2, "Citra Lestari", "Hukum", "Dewi Anggraini", "Akuntansi", "Ruang belajar buka sampai malam."],
  [3, "Eko Saputra", "Teknik Elektro", "Fajar Nugroho", "Manajemen", "Dana UKM cair paling lama dua minggu."],
].map(([nomor, nama_ketua, prodi_ketua, nama_wakil, prodi_wakil, visi]) => ({
  id: nomor, nomor_urut: nomor, nama_ketua, prodi_ketua, nama_wakil, prodi_wakil, visi,
}));
const tandaTerima = new Set(); // hanya kode, tanpa pemilih dan tanpa kandidat
const HURUF = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const kodeBaru = () =>
  Array.from(randomBytes(12), (b, i) => (i && i % 4 === 0 ? "-" : "") + HURUF[b % HURUF.length]).join("");
const sesi = new Map(); // token → { user, mfa_ok }

function kirim(res, status, data, headers = {}) {
  res.writeHead(status, { "Content-Type": "application/json", ...headers });
  res.end(data === undefined ? undefined : JSON.stringify(data));
}
const gagal = (res, status, kode, message) => kirim(res, status, { kode, message });
const cookie = (token, umur) => `pemira_sesi=${token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=${umur}`;

createServer(async (req, res) => {
  const url = new URL(req.url, "http://mock");
  const rute = `${req.method} ${url.pathname}`;

  let body = {};
  if (req.method === "POST") {
    if (!req.headers["content-type"]?.startsWith("application/json")) {
      return gagal(res, 415, "VALIDASI", "Data belum lengkap");
    }
    let teks = "";
    for await (const potongan of req) {
      teks += potongan;
      if (teks.length > 8192) return gagal(res, 413, "VALIDASI", "Data belum lengkap");
    }
    try {
      body = JSON.parse(teks);
    } catch {
      return gagal(res, 400, "VALIDASI", "Data belum lengkap");
    }
  }

  if (rute === "POST /api/auth/login") {
    const user = users.find((u) => u.username === body.username && u.password === body.password);
    if (!user) return gagal(res, 401, "LOGIN_GAGAL", "NIM/username atau password salah");
    const token = randomBytes(24).toString("hex");
    sesi.set(token, { user, mfa_ok: false });
    const { id, nama, role, sudah_memilih } = user;
    return kirim(
      res,
      200,
      { user: { id, nama, role, sudah_memilih }, perlu_mfa: role !== "pemilih" },
      { "Set-Cookie": cookie(token, 900) },
    );
  }

  // Semua rute di bawah ini butuh sesi.
  const token = /(?:^|;\s*)pemira_sesi=([a-f0-9]+)/.exec(req.headers.cookie ?? "")?.[1];
  const s = sesi.get(token);
  if (!s) return gagal(res, 401, "BELUM_LOGIN", "Silakan masuk dulu");

  if (rute === "GET /api/auth/me") {
    const { id, username, nama, role, sudah_memilih } = s.user;
    return kirim(res, 200, { id, username, nama, role, mfa_ok: s.mfa_ok, sudah_memilih });
  }
  if (rute === "POST /api/auth/logout") {
    sesi.delete(token);
    return kirim(res, 204, undefined, { "Set-Cookie": cookie("", 0) });
  }
  if (s.user.role !== "pemilih" && !s.mfa_ok) return gagal(res, 401, "PERLU_MFA", "Verifikasi MFA dulu");

  if (rute === "GET /api/pemilihan") return kirim(res, 200, pemilihan);

  if (rute === "GET /api/kandidat") {
    const cari = (url.searchParams.get("cari") ?? "").toLowerCase();
    if (cari.length > 50) return gagal(res, 400, "VALIDASI", "Data belum lengkap");
    return kirim(res, 200, kandidat.filter((k) =>
      k.nama_ketua.toLowerCase().includes(cari) || k.nama_wakil.toLowerCase().includes(cari)));
  }
  if (rute === "POST /api/suara" || rute === "POST /api/tanda-terima/cek") {
    if (s.user.role !== "pemilih") return gagal(res, 403, "AKSES_DITOLAK", "Kamu tidak punya akses ke fitur ini");
  }
  if (rute === "POST /api/suara") {
    if (!kandidat.some((k) => k.id === body.kandidat_id)) return gagal(res, 400, "VALIDASI", "Data belum lengkap");
    if (pemilihan.status !== "dibuka") return gagal(res, 409, "STATUS_TIDAK_SESUAI", "Voting tidak sedang dibuka");
    if (s.user.sudah_memilih) return gagal(res, 409, "SUDAH_MEMILIH", "Kamu sudah memilih");
    s.user.sudah_memilih = true;
    const kode = kodeBaru();
    tandaTerima.add(kode);
    return kirim(res, 201, { kode_tanda_terima: kode });
  }
  if (rute === "POST /api/tanda-terima/cek") {
    const kini = Date.now();
    s.cek = (s.cek ?? []).filter((t) => kini - t < 60_000);
    if (s.cek.push(kini) > 10) return gagal(res, 429, "TERLALU_SERING", "Terlalu sering mencoba, tunggu sebentar");
    return kirim(res, 200, { tercatat: tandaTerima.has(body.kode) });
  }

  return gagal(res, 404, "TIDAK_DITEMUKAN", "Tidak ditemukan");
}).listen(PORT, HOST, () => console.log(`mock API di http://${HOST}:${PORT} (status ${pemilihan.status})`));
