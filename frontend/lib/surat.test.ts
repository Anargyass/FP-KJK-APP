import { test } from "node:test";
import assert from "node:assert/strict";
import { inisial, jeda, jepitLubang, nomorDua } from "./surat.ts";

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

test("lubang coblos dijepit ke bagian atas potret, tidak menimpa nama", () => {
  const area = { x: 0, y: 40, lebar: 96, tinggi: 200 };
  // ketukan di teks sebelah kanan bawah → tetap di potret, di atas inisial
  assert.deepEqual(jepitLubang({ x: 250, y: 220 }, area), { x: 74, y: 140 });
  assert.deepEqual(jepitLubang({ x: 0, y: 0 }, area), { x: 22, y: 62 });
  assert.deepEqual(jepitLubang({ x: 50, y: 100 }, area), { x: 50, y: 100 });
});
