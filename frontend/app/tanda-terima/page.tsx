"use client";
import Link from "next/link";
import { FormEvent, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/components/AppShell";
import { CapJari } from "@/components/CapJari";
import { ErrorAlert } from "@/components/ErrorAlert";
import { api, ApiError, pesanError } from "@/lib/api";
import { KUNCI_KODE } from "@/lib/surat";
import type { CekRespons } from "@/lib/types";
import { PEMILIH, useSesi } from "@/lib/useSesi";

// Halaman ini sengaja tidak tahu siapa yang dicoblos: yang dibawa ke sini hanya kode.
export default function TandaTerima() {
  const router = useRouter();
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(PEMILIH);
  const [kode, setKode] = useState<string | null | undefined>(undefined); // undefined = belum dibaca
  const [salin, setSalin] = useState("");
  const [cek, setCek] = useState("");
  const [hasilCek, setHasilCek] = useState("");
  const [memeriksa, setMemeriksa] = useState(false);

  // Dibaca sekali lalu langsung dihapus: setelah muat ulang kode tidak tampil lagi.
  useEffect(() => {
    const tersimpan = sessionStorage.getItem(KUNCI_KODE);
    sessionStorage.removeItem(KUNCI_KODE);
    setKode((lama) => lama ?? tersimpan);
  }, []);

  // Dibuka langsung padahal belum memilih: kembali ke surat suara.
  useEffect(() => {
    if (me && !me.sudah_memilih) router.replace("/surat-suara");
  }, [me, router]);

  if (!me || !pemilihan || !me.sudah_memilih || kode === undefined) {
    return (
      <main className="tunggu">
        {error ? <ErrorAlert pesan={error} onCobaLagi={muatUlang} /> : <p>Memuat...</p>}
      </main>
    );
  }

  async function salinKode(teks: string) {
    try {
      await navigator.clipboard.writeText(teks);
      setSalin("Kode tersalin.");
    } catch {
      setSalin("Tidak bisa menyalin. Catat kodenya.");
    }
  }

  async function cekKode(e: FormEvent) {
    e.preventDefault();
    const bersih = cek.trim().toUpperCase();
    if (!bersih) return setHasilCek("Isi kode tanda terima.");
    setMemeriksa(true);
    setHasilCek("");
    try {
      const { tercatat } = await api<CekRespons>("/tanda-terima/cek", { kode: bersih });
      setHasilCek(tercatat ? "Kode tercatat." : "Kode tidak ditemukan.");
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) router.replace("/login?sesi=habis");
      else setHasilCek(pesanError(err));
    }
    setMemeriksa(false);
  }

  return (
    <AppShell namaPemilihan={pemilihan.nama} nama={me.nama} role={me.role} onKeluar={keluar}>
      {error && <ErrorAlert pesan={error} />}
      <section className="layar">
        <h1>{kode ? "Kelingkingmu sudah bertinta" : "Kamu sudah memilih"}</h1>
        <p>
          {kode
            ? "Suaramu tercatat. Kode tidak memuat pilihanmu dan hanya ditampilkan sekali."
            : "Kode tanda terima sudah pernah ditampilkan. Suara tidak bisa dikirim lagi."}
        </p>
        <div className="kartu">
          {kode && (
            <>
              <CapJari />
              <p>Kode tanda terima:</p>
              <p className="kode">{kode}</p>
              <button type="button" className="btn" onClick={() => salinKode(kode)}>
                Salin kode
              </button>
              <p aria-live="polite">{salin}</p>
            </>
          )}
          <form className="cek" onSubmit={cekKode}>
            <input
              aria-label="Cek kode"
              placeholder="Cek kode tanda terima"
              autoComplete="off"
              maxLength={20}
              value={cek}
              onChange={(e) => setCek(e.target.value)}
            />
            <button className="btn" disabled={memeriksa}>
              {memeriksa ? "Memeriksa..." : "Cek"}
            </button>
          </form>
          <p aria-live="polite">{hasilCek}</p>
        </div>
        <div className="deret">
          {!kode && (
            <Link className="btn sepi" href="/surat-suara">
              Kembali
            </Link>
          )}
          <button type="button" className="btn sepi" onClick={keluar}>
            Selesai dan keluar bilik
          </button>
        </div>
      </section>
    </AppShell>
  );
}
