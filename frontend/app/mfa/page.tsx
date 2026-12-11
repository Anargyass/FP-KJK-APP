"use client";
import { FormEvent, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { ErrorAlert } from "@/components/ErrorAlert";
import { api, ApiError, pesanError } from "@/lib/api";
import { tujuanSesi } from "@/lib/rute";
import type { LoginRespons, Me } from "@/lib/types";

export default function Mfa() {
  const router = useRouter();
  const [kode, setKode] = useState("");
  const [error, setError] = useState("");
  const [memverifikasi, setMemverifikasi] = useState(false);

  // Hanya untuk sesi yang sedang menunggu MFA.
  useEffect(() => {
    api<Me>("/auth/me")
      .then((me) => {
        if (me.role === "pemilih" || me.mfa_ok) router.replace(tujuanSesi(me));
      })
      .catch((e) => {
        if (e instanceof ApiError && e.status === 401) router.replace("/login");
        else setError(pesanError(e));
      });
  }, [router]);

  async function verifikasi(event: FormEvent) {
    event.preventDefault();
    if (kode.length !== 6) return setError("Kode terdiri dari 6 angka.");

    setError("");
    setMemverifikasi(true);
    try {
      const { user } = await api<Pick<LoginRespons, "user">>("/auth/mfa", { kode });
      router.replace(tujuanSesi({ role: user.role, mfa_ok: true }));
    } catch (e) {
      if (e instanceof ApiError && e.kode === "BELUM_LOGIN") return router.replace("/login?sesi=habis");
      setError(pesanError(e));
      setKode("");
      setMemverifikasi(false);
    }
  }

  async function keluar() {
    await api("/auth/logout", {}).catch(() => {});
    router.replace("/login");
  }

  return (
    <div className="meja">
      <main className="buku">
        <form onSubmit={verifikasi} noValidate>
          <h1>Cap kedua</h1>
          <p>Ketik 6 angka dari aplikasi autentikator di HP kamu.</p>
          <label>
            Kode MFA
            <input
              className="kode-mfa"
              value={kode}
              onChange={(e) => setKode(e.target.value.replace(/\D/g, "").slice(0, 6))}
              inputMode="numeric"
              autoComplete="one-time-code"
              autoFocus
            />
          </label>
          {error && <ErrorAlert pesan={error} />}
          <button className="tombol-cap" disabled={memverifikasi}>
            {memverifikasi ? "Memverifikasi..." : "Verifikasi"}
          </button>
          <button type="button" className="batal" onClick={keluar}>
            Batal dan keluar
          </button>
        </form>
      </main>
    </div>
  );
}
