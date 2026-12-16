"use client";
import { FormEvent, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { ErrorAlert } from "@/components/ErrorAlert";
import { api, pesanError } from "@/lib/api";
import { lupakanSemua } from "@/lib/ingatan";
import { tujuanSesi } from "@/lib/rute";
import type { LoginRespons } from "@/lib/types";

export default function Login() {
  const router = useRouter();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [memeriksa, setMemeriksa] = useState(false);

  useEffect(() => {
    if (location.search === "?sesi=habis") setError("Sesi berakhir. Silakan masuk lagi.");
  }, []);

  async function masuk(event: FormEvent) {
    event.preventDefault();
    if (!username.trim()) return setError("Isi NIM atau username.");
    if (!password) return setError("Isi password.");

    setError("");
    setMemeriksa(true);
    try {
      const { user, perlu_mfa } = await api<LoginRespons>("/auth/login", {
        username: username.trim(),
        password,
      });
      // Akun baru: jangan sampai data akun sebelumnya di tab ini tampil sesaat.
      lupakanSemua();
      router.replace(tujuanSesi({ role: user.role, mfa_ok: !perlu_mfa }));
    } catch (e) {
      setError(pesanError(e));
      setPassword("");
      setMemeriksa(false);
    }
  }

  return (
    <div className="meja">
      <main className="buku">
        <form onSubmit={masuk} noValidate>
          <h1>Daftar hadir TPS</h1>
          <p>Pemira BEM 2026. Isi seperti tanda tangan di meja panitia.</p>
          <label>
            NIM atau username
            <input
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              autoComplete="username"
              autoCapitalize="none"
              maxLength={32}
            />
          </label>
          <label>
            Password
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="current-password"
              maxLength={128}
            />
          </label>
          {error && <ErrorAlert pesan={error} />}
          <button className="tombol-cap" disabled={memeriksa}>
            {memeriksa ? "Memeriksa..." : "Masuk ke bilik"}
          </button>
        </form>
      </main>
    </div>
  );
}
