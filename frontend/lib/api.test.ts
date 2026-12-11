import { test } from "node:test";
import assert from "node:assert/strict";
import { api, ApiError, pesanError } from "./api.ts";

function palsukanFetch(respons: Response | Error) {
  const dipanggil: { url: string; opsi: RequestInit }[] = [];
  globalThis.fetch = async (url, opsi) => {
    dipanggil.push({ url: String(url), opsi: opsi ?? {} });
    if (respons instanceof Error) throw respons;
    return respons;
  };
  return dipanggil;
}

async function tangkap(janji: Promise<unknown>): Promise<ApiError> {
  try {
    await janji;
  } catch (e) {
    assert.ok(e instanceof ApiError);
    return e;
  }
  assert.fail("seharusnya error");
}

test("GET memakai awalan /api dan cookie same-origin", async () => {
  const dipanggil = palsukanFetch(Response.json({ ok: 1 }));
  assert.deepEqual(await api("/auth/me"), { ok: 1 });
  assert.equal(dipanggil[0].url, "/api/auth/me");
  assert.equal(dipanggil[0].opsi.method, "GET");
  assert.equal(dipanggil[0].opsi.credentials, "same-origin");
});

test("body dikirim sebagai POST JSON", async () => {
  const dipanggil = palsukanFetch(Response.json({}));
  await api("/auth/login", { username: "a", password: "b" });
  assert.equal(dipanggil[0].opsi.method, "POST");
  assert.deepEqual(dipanggil[0].opsi.headers, { "Content-Type": "application/json" });
  assert.equal(dipanggil[0].opsi.body, '{"username":"a","password":"b"}');
});

test("204 tidak dibaca sebagai JSON", async () => {
  palsukanFetch(new Response(null, { status: 204 }));
  assert.equal(await api("/auth/logout", {}), undefined);
});

test("error API membawa status dan kode", async () => {
  palsukanFetch(Response.json({ kode: "LOGIN_GAGAL", message: "NIM/username atau password salah" }, { status: 401 }));
  const e = await tangkap(api("/auth/login", {}));
  assert.equal(e.status, 401);
  assert.equal(e.kode, "LOGIN_GAGAL");
  assert.equal(pesanError(e), "NIM/username atau password salah.");
});

test("429, 500, dan jaringan putus memakai teks UI.md", async () => {
  palsukanFetch(Response.json({ kode: "TERLALU_SERING", message: "x" }, { status: 429 }));
  assert.equal(pesanError(await tangkap(api("/x"))), "Terlalu banyak percobaan. Coba lagi beberapa menit lagi.");

  palsukanFetch(new Response("<html>502</html>", { status: 502 }));
  assert.equal(pesanError(await tangkap(api("/x"))), "Ada gangguan. Coba lagi sebentar.");

  palsukanFetch(new TypeError("fetch failed"));
  const putus = await tangkap(api("/x"));
  assert.equal(putus.status, 0);
  assert.equal(pesanError(putus), "Ada gangguan. Coba lagi sebentar.");
});
