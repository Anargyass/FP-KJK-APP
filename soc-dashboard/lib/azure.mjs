// Satu-satunya file yang memegang token Azure. Token tidak pernah dikembalikan atau dicetak.
export class GalatPanel extends Error {
  constructor(status, pesan) {
    super(pesan);
    this.status = status;
  }
}

const PESAN_AKSES = "Akun ini belum punya akses baca ke law-pemira. Minta peran Log Analytics Reader di rg-pemira, lalu jalankan ulang dashboard.";

/** Mengembalikan fungsi ambil(kql) -> respons Log Analytics. */
export function buatPengambilAzure(workspaceId, kredensial, fetchFn = fetch) {
  let token = null;
  let sedang = null; // enam panel meminta bersamaan, cukup satu proses login
  let gagalSampai = 0;

  async function ambilToken() {
    if (token && token.expiresOnTimestamp - Date.now() > 5 * 60e3) return token.token;
    if (Date.now() < gagalSampai) throw new GalatPanel(401, "Login Azure belum berhasil. Jalankan az login, atau tunggu satu menit untuk jendela login baru.");
    sedang ??= kredensial.getToken("https://api.loganalytics.io/.default")
      .then((t) => (token = t), (e) => {
        gagalSampai = Date.now() + 60e3;
        console.error(`Login Azure gagal (${e?.name ?? "Error"}).`);
        throw new GalatPanel(401, "Login Azure belum berhasil. Jalankan az login, atau selesaikan login di jendela Microsoft.");
      })
      .finally(() => (sedang = null));
    return (await sedang).token;
  }

  return async function ambil(kql) {
    const t = await ambilToken();
    let res;
    try {
      res = await fetchFn(`https://api.loganalytics.io/v1/workspaces/${encodeURIComponent(workspaceId)}/query`, {
        method: "POST",
        headers: { authorization: `Bearer ${t}`, "content-type": "application/json" },
        body: JSON.stringify({ query: kql }),
        signal: AbortSignal.timeout(20e3),
      });
    } catch {
      throw new GalatPanel(502, "Tidak bisa menghubungi Azure. Periksa koneksi internet.");
    }
    if (res.ok) return res.json();
    // Isi respons error sengaja tidak diteruskan dan tidak dicetak.
    console.error(`Log Analytics menjawab ${res.status}.`);
    if (res.status === 401 || res.status === 403) {
      if (res.status === 401) token = null;
      throw new GalatPanel(res.status, PESAN_AKSES);
    }
    if (res.status === 404) throw new GalatPanel(502, "Workspace tidak ditemukan. Periksa WORKSPACE_ID di .env.local.");
    if (res.status === 429) throw new GalatPanel(502, "Azure sedang membatasi permintaan. Tunggu sebentar.");
    if (res.status === 400) throw new GalatPanel(502, "Azure menolak kueri panel ini. Periksa apakah tabelnya ada di law-pemira.");
    throw new GalatPanel(502, `Azure sedang bermasalah (kode ${res.status}). Coba lagi sebentar.`);
  };
}
