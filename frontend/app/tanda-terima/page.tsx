"use client";
import Link from "next/link";
import { FormEvent, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/components/AppShell";
import { CapJari } from "@/components/CapJari";
import { ErrorAlert } from "@/components/ErrorAlert";
import { api, ApiError, pesanError } from "@/lib/api";
import { harusKeSuratSuara } from "@/lib/sesi";
import { KUNCI_KODE } from "@/lib/surat";
import type { CekRespons } from "@/lib/types";
import { PEMILIH, useSesi } from "@/lib/useSesi";

// Halaman ini sengaja tidak tahu siapa yang dicoblos: yang dibawa ke sini hanya kode.
export default function TandaTerima() {
  const router = useRouter();
  const { me, pemilihan, dariServer, error, muatUlang, keluar } = useSesi(PEMILIH);
  const [kode, setKode] = useState<string | null | undefined>(undefined); // undefined = belum dibaca
  const [salin, setSalin] = useState("");
  const [cek, setCek] = useState("");
  const [hasilCek, setHasilCek] = useState("");
  const [memeriksa, setMemeriksa] = useState(false);

  useEffect(() => {
    const tersimpan = sessionStorage.getItem(KUNCI_KODE);
    setKode((lama) => lama ?? tersimpan);
  }, []);

  // Kode baru dihapus dari tab setelah server memastikan suara tercatat dan kode tampil.
  // Setelah itu muat ulang tidak menampilkannya lagi.
  const kodeTampil = dariServer && !!me?.sudah_memilih && !!kode;
  useEffect(() => {
    if (kodeTampil) sessionStorage.removeItem(KUNCI_KODE);
  }, [kodeTampil]);

  // Kode hanya tampil sekali: ingatkan sebelum halaman dimuat ulang atau ditutup.
  useEffect(() => {
    if (!kode) return;
    const tahan = (e: BeforeUnloadEvent) => e.preventDefault();
    addEventListener("beforeunload", tahan);
    return () => removeEventListener("beforeunload", tahan);
  }, [kode]);

  // Dibuka langsung padahal belum memilih: kembali ke surat suara. Hanya kalau server
  // yang bilang begitu, bukan ingatan tab yang bisa saja tertinggal.
  useEffect(() => {
    if (harusKeSuratSuara(me, dariServer)) router.replace("/surat-suara");
  }, [me, dariServer, router]);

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
            ? "Suaramu tercatat. Kode di bawah tidak memuat pilihanmu."
            : "Suaramu sudah tercatat. Demi kerahasiaan, kode tanda terima hanya tampil sekali tepat setelah mencoblos. Kalau tidak sempat dicatat, suaramu tetap dihitung."}
        </p>
        {kode && (
          <p className="awas">
            <strong>Catat atau salin kode sekarang.</strong> Kode tidak bisa dilihat lagi setelah halaman ini dimuat
            ulang atau ditutup.
          </p>
        )}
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
          {!kode && <p>Punya kode? Cek di sini.</p>}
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
