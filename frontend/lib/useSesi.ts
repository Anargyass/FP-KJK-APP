"use client";
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { api, ApiError, pesanError } from "./api";
import { ambil, lupakanSemua, simpan } from "./ingatan";
import { tujuanSesi } from "./rute";
import { KUNCI_SESI, type DataSesi } from "./sesi";
import { KUNCI_KODE } from "./surat";
import type { Me, Pemilihan, Role } from "./types";

// Konstanta di luar komponen supaya daftar role tidak berubah di tiap render.
export const PEMILIH = ["pemilih"] as const;
export const PANITIA = ["panitia"] as const;
export const ADMIN = ["panitia", "pengawas"] as const;

/** Sesi habis: lupakan semua data di memori, lalu ke halaman masuk. */
function sesiHabis(router: ReturnType<typeof useRouter>, e: ApiError, tujuan: string) {
  lupakanSemua();
  router.replace(e.kode === "PERLU_MFA" ? "/mfa" : tujuan);
}

/** Error dari halaman panel: sesi mati → pindah halaman, selain itu kembalikan pesannya. */
export function useGagal() {
  const router = useRouter();
  return useCallback(
    (e: unknown): string => {
      if (e instanceof ApiError && e.status === 401) {
        sesiHabis(router, e, "/login?sesi=habis");
        return "";
      }
      return pesanError(e);
    },
    [router],
  );
}

/**
 * Dipakai tiap halaman yang butuh login: ambil "siapa aku" dan data pemilihan.
 * Belum login → /login. Role tidak cocok → halaman role itu sendiri.
 *
 * Saat pindah menu, data sesi terakhir langsung dipakai (kerangka halaman tidak
 * hilang), lalu dicek ulang ke server di belakang. Hak akses tetap diputuskan
 * backend di setiap request.
 */
export function useSesi(boleh: readonly Role[]) {
  const router = useRouter();
  const [data, setData] = useState<DataSesi | null>(() => {
    const lama = ambil<DataSesi>(KUNCI_SESI);
    return lama && boleh.includes(lama.me.role) ? lama : null;
  });
  const [error, setError] = useState("");
  // true setelah data di atas dicek langsung ke server pada kunjungan ini.
  const [dariServer, setDariServer] = useState(false);

  const muat = useCallback(async () => {
    setError("");
    try {
      const me = await api<Me>("/auth/me");
      if (!boleh.includes(me.role)) return router.replace(tujuanSesi(me));
      const pemilihan = await api<Pemilihan>("/pemilihan");
      simpan(KUNCI_SESI, { me, pemilihan });
      setData({ me, pemilihan });
      setDariServer(true);
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        setData(null);
        sesiHabis(router, e, "/login");
      } else {
        setError(pesanError(e));
      }
    }
  }, [boleh, router]);

  useEffect(() => {
    muat();
  }, [muat]);

  async function keluar() {
    sessionStorage.removeItem(KUNCI_KODE);
    lupakanSemua();
    try {
      await api("/auth/logout", {});
      router.replace("/login");
    } catch (e) {
      // 401 = sesi memang sudah habis, jadi sudah keluar.
      if (e instanceof ApiError && e.status === 401) router.replace("/login");
      else setError(pesanError(e));
    }
  }

  return { me: data?.me, pemilihan: data?.pemilihan, dariServer, error, muatUlang: muat, keluar };
}
