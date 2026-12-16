// Data sesi yang diingat di memori tab (lihat ingatan.ts) dan aturan kapan boleh dipercaya.
import { ambil, simpan } from "./ingatan.ts";
import type { Me, Pemilihan } from "./types";

export type DataSesi = { me: Me; pemilihan: Pemilihan };
export const KUNCI_SESI = "sesi";

/**
 * Dipanggil tepat setelah server menerima suara. Tanpa ini, halaman tanda terima
 * sempat membaca ingatan lama "belum memilih", lalu melempar pemilih kembali ke
 * surat suara dan kode tanda terima hilang.
 */
export function tandaiSudahMemilih(): void {
  const lama = ambil<DataSesi>(KUNCI_SESI);
  if (lama) simpan(KUNCI_SESI, { ...lama, me: { ...lama.me, sudah_memilih: true } });
}

/**
 * Halaman tanda terima hanya boleh melempar pemilih ke surat suara kalau server
 * sendiri (bukan ingatan tab) yang bilang belum memilih.
 */
export function harusKeSuratSuara(me: Pick<Me, "sudah_memilih"> | undefined, dariServer: boolean): boolean {
  return dariServer && !!me && !me.sudah_memilih;
}
