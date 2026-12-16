import type { StatusPemilihan } from "./types";

/** Tombol panitia mengikuti KONTRAK A5. Backend tetap yang menentukan boleh atau tidak. */
export function tombolPanel(status: StatusPemilihan, jumlahPasangan: number, resetAktif = false) {
  if (status === "draft") {
    const cukup = jumlahPasangan >= 2;
    return {
      bisaBuka: cukup,
      bisaTutup: false,
      bisaReset: false,
      alasan: cukup
        ? "Tombol tutup aktif setelah voting dibuka."
        : "Butuh minimal 2 pasangan calon untuk membuka voting.",
    };
  }
  if (status === "dibuka") {
    return { bisaBuka: false, bisaTutup: true, bisaReset: false, alasan: "Voting sedang dibuka." };
  }
  return {
    bisaBuka: false,
    bisaTutup: false,
    bisaReset: resetAktif,
    alasan: resetAktif
      ? "Voting sudah ditutup. Untuk mengulang simulasi, reset voting. Hasil putaran ini tetap tersimpan di riwayat."
      : "Voting sudah ditutup dan tidak bisa dibuka lagi.",
  };
}

/** Isi dialog reset sudah lengkap: kode 6 digit dan kata RESET persis. */
export function resetSiap(kode: string, konfirmasi: string) {
  return /^\d{6}$/.test(kode) && konfirmasi === "RESET";
}
