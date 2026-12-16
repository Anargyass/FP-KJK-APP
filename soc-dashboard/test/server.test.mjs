import { test } from "node:test";
import assert from "node:assert/strict";
import http from "node:http";
import { buatServer } from "../lib/http.mjs";
import { buatPengambilAzure } from "../lib/azure.mjs";

const kosong = { tables: [{ columns: [], rows: [] }] };
async function jalan(ambil, uji) {
  const s = buatServer(ambil, { demo: true }).listen(0, "127.0.0.1");
  await new Promise((ok) => s.once("listening", ok));
  const get = (path, headers = {}) => new Promise((ok, gagal) => {
    http.get({ host: "127.0.0.1", port: s.address().port, path, headers }, (res) => {
      let isi = "";
      res.on("data", (d) => (isi += d)).on("end", () => ok({ status: res.statusCode, headers: res.headers, isi }));
    }).on("error", gagal);
  });
  try { await uji(get); } finally { s.close(); }
}

test("rentang atau panel di luar allowlist dijawab 400 tanpa memanggil Azure", () => {
  let panggilan = 0;
  return jalan(async () => { panggilan++; return kosong; }, async (get) => {
    assert.equal((await get("/api/panel/login?rentang=30d")).status, 400);
    assert.equal((await get("/api/panel/apa?rentang=1h")).status, 400);
    assert.equal(panggilan, 0);
  });
});

test("cache 30 detik per (panel, rentang)", () => {
  let panggilan = 0;
  return jalan(async () => { panggilan++; return kosong; }, async (get) => {
    await Promise.all([get("/api/panel/login?rentang=1h"), get("/api/panel/login?rentang=1h")]);
    await get("/api/panel/login?rentang=1h");
    assert.equal(panggilan, 1);
    await get("/api/panel/login?rentang=24h");
    assert.equal(panggilan, 2);
  });
});

test("header keamanan ada, tanpa CORS, Host asing ditolak", () => jalan(async () => kosong, async (get) => {
  const r = await get("/");
  assert.match(r.headers["content-security-policy"], /default-src 'none'/);
  assert.equal(r.headers["x-content-type-options"], "nosniff");
  assert.equal(r.headers["access-control-allow-origin"], undefined);
  assert.equal((await get("/", { host: "jahat.example" })).status, 403);
}));

test("file di luar public tidak bisa dibaca", () => jalan(async () => kosong, async (get) => {
  for (const p of ["/../.env.local", "/.env.local", "/%2e%2e/package.json", "/lib/azure.mjs"])
    assert.equal((await get(p)).status, 404, p);
}));

for (const status of [401, 403]) {
  test(`Azure ${status}: pesan akses, token tidak ikut ke browser atau console`, async (t) => {
    const catatan = [];
    t.mock.method(console, "error", (...a) => catatan.push(a.join(" ")));
    const kredensial = { getToken: async () => ({ token: "TOKEN-RAHASIA", expiresOnTimestamp: Date.now() + 3600e3 }) };
    const ambil = buatPengambilAzure("00000000-0000-0000-0000-000000000000", kredensial,
      async () => new Response("gema TOKEN-RAHASIA", { status }));
    await jalan(ambil, async (get) => {
      const r = await get("/api/panel/vm?rentang=1h");
      assert.equal(r.status, status);
      assert.match(r.isi, /Akun ini belum punya akses baca ke law-pemira/);
      assert.ok(!r.isi.includes("TOKEN"));
    });
    assert.ok(!catatan.join("\n").includes("TOKEN"));
  });
}

test("login gagal: tidak membuka jendela login berulang dalam satu menit", async () => {
  let coba = 0;
  const ambil = buatPengambilAzure("x", { getToken: async () => { coba++; throw new Error("batal"); } }, fetch);
  await assert.rejects(ambil("q"));
  await assert.rejects(ambil("q"));
  assert.equal(coba, 1);
});
