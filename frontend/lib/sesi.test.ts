import { test } from "node:test";
import assert from "node:assert/strict";
import { ambil, lupakanSemua, simpan } from "./ingatan.ts";
import { harusKeSuratSuara, KUNCI_SESI, tandaiSudahMemilih, type DataSesi } from "./sesi.ts";

const sesi: DataSesi = {
  me: { id: 3, username: "2207001", nama: "Sari", role: "pemilih", mfa_ok: true, sudah_memilih: false },
  pemilihan: { nama: "Pemira BEM 2026", status: "dibuka", dibuka_at: null, ditutup_at: null },
};

test("setelah suara terkirim, ingatan tab ikut jadi sudah memilih", () => {
  lupakanSemua();
  simpan(KUNCI_SESI, sesi);
  tandaiSudahMemilih();
  assert.equal(ambil<DataSesi>(KUNCI_SESI)?.me.sudah_memilih, true);
  assert.equal(sesi.me.sudah_memilih, false, "objek lama tidak diubah di tempat");
});

test("tanpa ingatan, tandai tidak membuat data baru", () => {
  lupakanSemua();
  tandaiSudahMemilih();
  assert.equal(ambil(KUNCI_SESI), null);
});

test("ingatan lama 'belum memilih' tidak boleh melempar dari tanda terima", () => {
  assert.equal(harusKeSuratSuara({ sudah_memilih: false }, false), false);
});

test("server bilang belum memilih: kembali ke surat suara", () => {
  assert.equal(harusKeSuratSuara({ sudah_memilih: false }, true), true);
});

test("sudah memilih atau data belum ada: tetap di tanda terima", () => {
  assert.equal(harusKeSuratSuara({ sudah_memilih: true }, true), false);
  assert.equal(harusKeSuratSuara(undefined, true), false);
});
