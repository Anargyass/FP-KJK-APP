import { test } from "node:test";
import assert from "node:assert/strict";
import { resetSiap, tombolPanel } from "./panel.ts";

test("draft dengan 2 pasangan: hanya buka yang aktif", () => {
  const t = tombolPanel("draft", 2);
  assert.equal(t.bisaBuka, true);
  assert.equal(t.bisaTutup, false);
  assert.equal(t.alasan, "Tombol tutup aktif setelah voting dibuka.");
});

test("draft dengan pasangan kurang dari 2: buka nonaktif dengan alasan", () => {
  const t = tombolPanel("draft", 1);
  assert.equal(t.bisaBuka, false);
  assert.equal(t.alasan, "Butuh minimal 2 pasangan calon untuk membuka voting.");
});

test("dibuka: hanya tutup yang aktif", () => {
  const t = tombolPanel("dibuka", 3);
  assert.equal(t.bisaBuka, false);
  assert.equal(t.bisaTutup, true);
  assert.equal(t.alasan, "Voting sedang dibuka.");
});

test("ditutup: dua-duanya nonaktif", () => {
  const t = tombolPanel("ditutup", 3);
  assert.equal(t.bisaBuka, false);
  assert.equal(t.bisaTutup, false);
  assert.equal(t.bisaReset, false);
  assert.equal(t.alasan, "Voting sudah ditutup dan tidak bisa dibuka lagi.");
});

test("ditutup dengan reset aktif: hanya reset yang aktif", () => {
  const t = tombolPanel("ditutup", 3, true);
  assert.equal(t.bisaBuka, false);
  assert.equal(t.bisaTutup, false);
  assert.equal(t.bisaReset, true);
  assert.match(t.alasan, /reset voting/);
});

test("reset tidak pernah aktif sebelum ditutup", () => {
  for (const status of ["draft", "dibuka"] as const) {
    assert.equal(tombolPanel(status, 3, true).bisaReset, false, status);
  }
});

test("dialog reset siap hanya dengan 6 digit dan kata RESET persis", () => {
  assert.equal(resetSiap("123456", "RESET"), true);
  for (const [kode, kata] of [
    ["12345", "RESET"],
    ["1234567", "RESET"],
    ["12a456", "RESET"],
    ["123456", "reset"],
    ["123456", "RESET "],
    ["123456", ""],
  ]) {
    assert.equal(resetSiap(kode, kata), false, `${kode}/${kata}`);
  }
});
