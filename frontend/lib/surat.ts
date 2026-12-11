// Hal-hal kecil untuk surat suara.

/** RANCANGAN §7: huruf pertama nama ketua dan nama wakil. */
export function inisial(namaKetua: string, namaWakil: string): [string, string] {
  const huruf = (nama: string) => nama.trim().charAt(0).toUpperCase();
  return [huruf(namaKetua), huruf(namaWakil)];
}

export const nomorDua = (nomor: number) => String(nomor).padStart(2, "0");

/** Lama menunggu animasi. 0 bila perangkat meminta gerak dikurangi. */
export function jeda(ms: number): number {
  return matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : ms;
}

/** Tempat singgah kode tanda terima antara /surat-suara dan /tanda-terima. Tidak pernah masuk URL. */
export const KUNCI_KODE = "pemira_kode";

/**
 * Lubang coblos selalu jatuh di potret, di bagian atasnya, supaya tidak menimpa nama,
 * prodi, atau inisial. Titik dan area diukur dari pojok kiri atas kartu.
 */
export function jepitLubang(
  titik: { x: number; y: number },
  area: { x: number; y: number; lebar: number; tinggi: number },
) {
  const r = 22; // setengah lebar lubang
  const jepit = (n: number, min: number, maks: number) => Math.min(Math.max(n, min), maks);
  return {
    x: jepit(titik.x, area.x + r, area.x + area.lebar - r),
    y: jepit(titik.y, area.y + r, area.y + area.tinggi / 2),
  };
}
