import { test } from "node:test";
import assert from "node:assert/strict";
import { tombolPanel } from "./panel.ts";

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
  assert.equal(t.alasan, "Voting sudah ditutup dan tidak bisa dibuka lagi.");
});
