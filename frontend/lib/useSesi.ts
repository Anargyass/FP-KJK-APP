"use client";
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { api, ApiError, pesanError } from "./api";
import { tujuanSesi } from "./rute";
import { KUNCI_KODE } from "./surat";
import type { Me, Pemilihan, Role } from "./types";

/**
 * Dipakai tiap halaman yang butuh login: ambil "siapa aku" dan data pemilihan.
 * Belum login → /login. Role tidak cocok → halaman role itu sendiri.
 */
export function useSesi(boleh: Role) {
  const router = useRouter();
  const [data, setData] = useState<{ me: Me; pemilihan: Pemilihan } | null>(null);
  const [error, setError] = useState("");

  const muat = useCallback(async () => {
    setError("");
    try {
      const me = await api<Me>("/auth/me");
      if (me.role !== boleh) return router.replace(tujuanSesi(me));
      const pemilihan = await api<Pemilihan>("/pemilihan");
      setData({ me, pemilihan });
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        router.replace(e.kode === "PERLU_MFA" ? "/mfa" : "/login");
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
    try {
      await api("/auth/logout", {});
      router.replace("/login");
    } catch (e) {
      // 401 = sesi memang sudah habis, jadi sudah keluar.
      if (e instanceof ApiError && e.status === 401) router.replace("/login");
      else setError(pesanError(e));
    }
  }

  return { me: data?.me, pemilihan: data?.pemilihan, error, muatUlang: muat, keluar };
}
