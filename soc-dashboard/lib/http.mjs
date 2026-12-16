// Server HTTP lokal: file statis dari public/ dan satu endpoint data.
import http from "node:http";
import { readFile } from "node:fs/promises";
import { GalatPanel } from "./azure.mjs";
import { cekPermintaan, susunKueri, olah } from "./panel.mjs";

const FONT = ["barlow-condensed-latin-600-normal", "barlow-condensed-latin-800-normal", "barlow-latin-400-normal", "barlow-latin-600-normal", "barlow-latin-700-normal"];
// Allowlist file statis: path dari browser tidak pernah dipakai untuk menyusun nama file.
const STATIS = {
  "/": ["index.html", "text/html; charset=utf-8"],
  "/app.js": ["app.js", "text/javascript; charset=utf-8"],
  "/gaya.css": ["gaya.css", "text/css; charset=utf-8"],
  ...Object.fromEntries(FONT.map((f) => [`/fonts/${f}.woff2`, [`fonts/${f}.woff2`, "font/woff2"]])),
};

const HEADER = {
  "content-security-policy": "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
  "cache-control": "no-store",
};

const CACHE_MS = 30e3;

export function buatServer(ambil, { demo }) {
  const cache = new Map(); // "panel|rentang" -> { sampai, janji }

  function data(panel, rentang) {
    const kunci = `${panel}|${rentang}`;
    const ada = cache.get(kunci);
    if (ada && ada.sampai > Date.now()) return ada.janji;
    const janji = Promise.all(susunKueri(panel, rentang).map((q) => ambil(q, panel, rentang)))
      .then((respons) => ({ ...olah(panel, rentang, respons), diambil: Date.now(), demo }));
    cache.set(kunci, { sampai: Date.now() + CACHE_MS, janji });
    janji.catch(() => cache.delete(kunci)); // kegagalan tidak disimpan
    return janji;
  }

  const kirim = (res, status, tipe, isi) =>
    res.writeHead(status, { ...HEADER, "content-type": tipe, ...(tipe === "font/woff2" ? { "cache-control": "max-age=86400" } : {}) }).end(isi);
  const json = (res, status, isi) => kirim(res, status, "application/json; charset=utf-8", JSON.stringify(isi));

  return http.createServer(async (req, res) => {
    // Menolak Host asing menutup serangan DNS rebinding terhadap server lokal.
    if (!/^(127\.0\.0\.1|localhost)(:\d+)?$/.test(req.headers.host ?? "")) return json(res, 403, { message: "Host tidak diizinkan." });
    if (req.method !== "GET") return json(res, 405, { message: "Hanya GET." });
    const [path, query] = req.url.split("?", 2);

    if (Object.hasOwn(STATIS, path)) {
      const [file, tipe] = STATIS[path];
      return kirim(res, 200, tipe, await readFile(new URL(`../public/${file}`, import.meta.url)));
    }
    const panel = path.match(/^\/api\/panel\/([^/]+)$/)?.[1];
    if (!panel) return json(res, 404, { message: "Tidak ditemukan." });

    const rentang = new URLSearchParams(query).get("rentang");
    const salah = cekPermintaan(panel, rentang);
    if (salah) return json(res, 400, { message: salah });
    try {
      json(res, 200, await data(panel, rentang));
    } catch (e) {
      if (e instanceof GalatPanel) return json(res, e.status, { message: e.message });
      console.error(`Panel ${panel} gagal diolah (${e?.name ?? "Error"}).`);
      json(res, 500, { message: "Data panel ini tidak bisa dibaca. Lihat terminal dashboard." });
    }
  });
}
