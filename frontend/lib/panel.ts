import type { StatusPemilihan } from "./types";

/** Tombol panitia mengikuti KONTRAK A5. Backend tetap yang menentukan boleh atau tidak. */
export function tombolPanel(status: StatusPemilihan, jumlahPasangan: number) {
  if (status === "draft") {
    const cukup = jumlahPasangan >= 2;
    return {
      bisaBuka: cukup,
      bisaTutup: false,
      alasan: cukup
        ? "Tombol tutup aktif setelah voting dibuka."
        : "Butuh minimal 2 pasangan calon untuk membuka voting.",
    };
  }
  if (status === "dibuka") return { bisaBuka: false, bisaTutup: true, alasan: "Voting sedang dibuka." };
  return { bisaBuka: false, bisaTutup: false, alasan: "Voting sudah ditutup dan tidak bisa dibuka lagi." };
}
