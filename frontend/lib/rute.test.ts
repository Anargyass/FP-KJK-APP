import { test } from "node:test";
import assert from "node:assert/strict";
import { tujuanSesi } from "./rute.ts";

test("pemilih diarahkan ke surat suara", () => {
  assert.equal(tujuanSesi({ role: "pemilih", mfa_ok: false }), "/surat-suara");
});

test("panitia dan pengawas tanpa MFA diarahkan ke /mfa", () => {
  assert.equal(tujuanSesi({ role: "panitia", mfa_ok: false }), "/mfa");
  assert.equal(tujuanSesi({ role: "pengawas", mfa_ok: false }), "/mfa");
});

test("setelah MFA, tiap role punya halaman sendiri", () => {
  assert.equal(tujuanSesi({ role: "panitia", mfa_ok: true }), "/panitia");
  assert.equal(tujuanSesi({ role: "pengawas", mfa_ok: true }), "/hasil");
});
