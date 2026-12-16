"use client";
import Link from "next/link";
import { FormEvent, useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { AppShell } from "@/components/AppShell";
import { ErrorAlert } from "@/components/ErrorAlert";
import { KartuKandidat, Titik } from "@/components/KartuKandidat";
import { Konfirmasi } from "@/components/Konfirmasi";
import { api, ApiError, pesanError } from "@/lib/api";
import { tandaiSudahMemilih } from "@/lib/sesi";
import { jeda, KUNCI_KODE } from "@/lib/surat";
import type { Kandidat, Me, SuaraRespons } from "@/lib/types";
import { PEMILIH, useSesi } from "@/lib/useSesi";

type Tahap = "tertutup" | "terbuka" | "melipat" | "konfirmasi";

export default function SuratSuara() {
  const router = useRouter();
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(PEMILIH);
  const [kandidat, setKandidat] = useState<Kandidat[] | null>(null);
  const [tahap, setTahap] = useState<Tahap>("tertutup");
  const [coblosan, setCoblosan] = useState<{ id: number; titik: Titik } | null>(null);
  const [cari, setCari] = useState("");
  const [cocok, setCocok] = useState<number[] | null>(null); // null = tidak sedang mencari
  const [pesan, setPesan] = useState("");
  const [mengirim, setMengirim] = useState(false);
  const [masuk, setMasuk] = useState(false);

  const gagal = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) router.replace("/login?sesi=habis");
      else setPesan(pesanError(e));
    },
    [router],
  );

  const muatKandidat = useCallback(async () => {
    setPesan("");
    try {
      setKandidat(await api<Kandidat[]>("/kandidat"));
    } catch (e) {
      gagal(e);
    }
  }, [gagal]);

  useEffect(() => {
    muatKandidat();
  }, [muatKandidat]);

  // Pencarian tidak membuang pasangan dari surat suara, hanya meredupkan yang tidak cocok.
  async function mencari(e: FormEvent) {
    e.preventDefault();
    setPesan("");
    if (!cari.trim()) return setCocok(null);
    try {
      const hasil = await api<Kandidat[]>("/kandidat?cari=" + encodeURIComponent(cari.trim()));
      setCocok(hasil.map((k) => k.id));
    } catch (err) {
      gagal(err);
    }
  }

  function lipat() {
    setTahap("melipat");
    setTimeout(() => setTahap("konfirmasi"), jeda(700));
  }

  async function kirim() {
    if (!coblosan) return;
    setMengirim(true);
    setPesan("");
    try {
      const { kode_tanda_terima } = await api<SuaraRespons>("/suara", { kandidat_id: coblosan.id });
      sessionStorage.setItem(KUNCI_KODE, kode_tanda_terima);
      tandaiSudahMemilih();
      setMasuk(true);
      setTimeout(() => router.replace("/tanda-terima"), jeda(1100));
    } catch (e) {
      await setelahGagalKirim(e);
      setMengirim(false);
    }
  }

  async function setelahGagalKirim(e: unknown) {
    if (!(e instanceof ApiError)) return gagal(e);
    // Server sudah menjawab dengan jelas: muat ulang status, layar menyesuaikan sendiri.
    if (e.kode === "SUDAH_MEMILIH" || e.kode === "STATUS_TIDAK_SESUAI") return muatUlang();
    // Tidak jelas terkirim atau tidak: tanya server dulu, jangan kirim buta.
    if (e.status === 0 || e.status >= 500) {
      try {
        if ((await api<Me>("/auth/me")).sudah_memilih) return muatUlang();
      } catch {
        // server masih tidak terjangkau
      }
      return setPesan("Suara belum terkirim. Coba lagi.");
    }
    gagal(e);
  }

  if (!me || !pemilihan) {
    return (
      <main className="tunggu">
        {error ? <ErrorAlert pesan={error} onCobaLagi={muatUlang} /> : <p>Memuat surat suara...</p>}
      </main>
    );
  }

  const shell = { namaPemilihan: pemilihan.nama, nama: me.nama, role: me.role, onKeluar: keluar };

  // Sudah memilih atau voting ditutup: tidak ada surat suara.
  if (me.sudah_memilih || pemilihan.status === "ditutup") {
    return (
      <AppShell {...shell}>
        {error && <ErrorAlert pesan={error} />}
        <section className="lembar">
          {me.sudah_memilih ? (
            <>
              <h1>Kamu sudah memilih</h1>
              <p>Akun ini sudah dipakai memilih di putaran ini. Satu akun hanya satu suara.</p>
              <p>Bukan kamu yang memilih? Segera lapor panitia.</p>
              <p>
                <Link href="/tanda-terima">Cek kode tanda terima</Link>
              </p>
            </>
          ) : (
            <>
              <h1>Pemungutan suara sudah ditutup</h1>
              <p>Surat suara tidak bisa dikirim lagi.</p>
            </>
          )}
        </section>
      </AppShell>
    );
  }

  const dibuka = pemilihan.status === "dibuka";
  const dipilih = kandidat?.find((k) => k.id === coblosan?.id);
  const pilihan = dipilih ? `nomor ${dipilih.nomor_urut}, ${dipilih.nama_ketua} & ${dipilih.nama_wakil}` : "";
  const terlipat = dibuka && (tahap === "tertutup" || tahap === "melipat");

  return (
    <AppShell {...shell}>
      {error && <ErrorAlert pesan={error} />}
      {pesan && <ErrorAlert pesan={pesan} onCobaLagi={kandidat ? undefined : muatKandidat} />}

      {tahap === "konfirmasi" ? (
        <Konfirmasi
          pilihan={pilihan}
          mengirim={mengirim}
          masuk={masuk}
          onBatal={() => {
            setPesan("");
            setTahap("terbuka");
          }}
          onKirim={kirim}
        />
      ) : (
        <>
          {!dibuka && <p className="info">Voting belum dibuka. Kamu bisa melihat pasangan calon dulu.</p>}
          <form className="cari" onSubmit={mencari} role="search">
            <label htmlFor="cari">Cari pasangan calon</label>
            <input id="cari" type="search" maxLength={50} value={cari} onChange={(e) => setCari(e.target.value)} />
            <button className="btn sepi kecil">Cari</button>
            <span aria-live="polite">
              {cocok === null
                ? ""
                : cocok.length
                  ? `${cocok.length} pasangan cocok`
                  : "Tidak ada pasangan yang cocok. Coba nama lain."}
            </span>
          </form>

          <div className={`lipatan${terlipat ? " tutup" : ""}`}>
            <div className="kop">
              <h1>Surat suara</h1>
              <p>Pemilihan Ketua dan Wakil Ketua BEM 2026</p>
            </div>
            <div className="isi">
              {kandidat === null && <p>Memuat surat suara...</p>}
              {kandidat?.length === 0 && <p>Belum ada pasangan calon.</p>}
              <div className="kolom">
                {kandidat?.map((k) => (
                  <KartuKandidat
                    key={k.id}
                    kandidat={k}
                    bisaDicoblos={dibuka}
                    lubang={coblosan?.id === k.id ? coblosan.titik : null}
                    redup={cocok !== null && !cocok.includes(k.id)}
                    onCoblos={(titik) => setCoblosan({ id: k.id, titik })}
                  />
                ))}
              </div>
            </div>
          </div>

          {dibuka && tahap === "tertutup" && (
            <button type="button" className="btn buka" onClick={() => setTahap("terbuka")}>
              Buka surat suara
            </button>
          )}
          {dibuka && tahap !== "tertutup" && (
            <div className="bar">
              <span aria-live="polite">
                {pilihan ? `Kamu mencoblos ${pilihan}.` : "Coblos satu pasangan: klik kolomnya."}
              </span>
              <button type="button" className="btn" onClick={lipat} disabled={!dipilih || tahap === "melipat"}>
                Lipat surat suara
              </button>
            </div>
          )}
        </>
      )}
    </AppShell>
  );
}
