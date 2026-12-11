import type { Me } from "./types";

/** Halaman awal tiap pengguna. Backend tetap yang menjaga hak akses. */
export function tujuanSesi(me: Pick<Me, "role" | "mfa_ok">): string {
  if (me.role === "pemilih") return "/surat-suara";
  if (!me.mfa_ok) return "/mfa";
  return me.role === "panitia" ? "/panitia" : "/hasil";
}
