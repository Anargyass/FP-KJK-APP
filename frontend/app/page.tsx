"use client";
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { ErrorAlert } from "@/components/ErrorAlert";
import { api, ApiError, pesanError } from "@/lib/api";
import { tujuanSesi } from "@/lib/rute";
import type { Me } from "@/lib/types";

// "/" tidak punya tampilan sendiri: hanya mengarahkan sesuai sesi.
export default function Beranda() {
  const router = useRouter();
  const [error, setError] = useState("");

  const arahkan = useCallback(async () => {
    setError("");
    try {
      router.replace(tujuanSesi(await api<Me>("/auth/me")));
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        router.replace(e.kode === "PERLU_MFA" ? "/mfa" : "/login");
      } else {
        setError(pesanError(e));
      }
    }
  }, [router]);

  useEffect(() => {
    arahkan();
  }, [arahkan]);

  return (
    <main className="tunggu">
      {error ? <ErrorAlert pesan={error} onCobaLagi={arahkan} /> : <p>Memuat...</p>}
    </main>
  );
}
