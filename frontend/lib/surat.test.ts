import { test } from "node:test";
import assert from "node:assert/strict";
import { inisial, jeda, nomorDua } from "./surat.ts";

test("inisial dari huruf pertama nama ketua dan wakil", () => {
  assert.deepEqual(inisial("Andi Pratama", "Budi Santoso"), ["A", "B"]);
  assert.deepEqual(inisial("  citra", "dewi"), ["C", "D"]);
});

test("nomor urut selalu dua angka", () => {
  assert.equal(nomorDua(1), "01");
  assert.equal(nomorDua(12), "12");
});

test("jeda animasi jadi 0 bila gerak dikurangi", () => {
  globalThis.matchMedia = ((q: string) => ({ matches: q.includes("reduce") })) as typeof matchMedia;
  assert.equal(jeda(700), 0);
  globalThis.matchMedia = (() => ({ matches: false })) as unknown as typeof matchMedia;
  assert.equal(jeda(700), 700);
});
