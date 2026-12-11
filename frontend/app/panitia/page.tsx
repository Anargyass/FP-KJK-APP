"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { ErrorAlert } from "@/components/ErrorAlert";
import { MejaShell } from "@/components/MejaShell";
import { Partisipasi } from "@/components/Partisipasi";
import { api, ApiError, unduh } from "@/lib/api";
import { tombolPanel } from "@/lib/panel";
import { nomorDua } from "@/lib/surat";
import type { Kandidat, Partisipasi as DataPartisipasi } from "@/lib/types";
import { PANITIA, useGagal, useSesi } from "@/lib/useSesi";

export default function Panitia() {
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(PANITIA);
  const gagal = useGagal();
  const [data, setData] = useState<{ partisipasi: DataPartisipasi; kandidat: Kandidat[] } | null>(null);
  const [pesan, setPesan] = useState("");
  const [kabar, setKabar] = useState("");
  const [sibuk, setSibuk] = useState<"" | "status" | "unduh">("");
  const dialog = useRef<HTMLDialogElement>(null);

  const muat = useCallback(async () => {
    try {
      const [partisipasi, kandidat] = await Promise.all([
        api<DataPartisipasi>("/partisipasi"),
        api<Kandidat[]>("/kandidat"),
      ]);
      setData({ partisipasi, kandidat });
    } catch (e) {
      setPesan(gagal(e));
    }
  }, [gagal]);

  useEffect(() => {
    if (me) muat();
  }, [me, muat]);

  async function ubahStatus(aksi: "buka" | "tutup") {
    setPesan("");
    setKabar("");
    setSibuk("status");
    try {
      await api(`/panitia/pemilihan/${aksi}`, {});
      setKabar(aksi === "buka" ? "Voting dibuka." : "Voting ditutup.");
    } catch (e) {
      setPesan(gagal(e));
    }
    await muat(); // status di layar selalu dari server
    setSibuk("");
  }

  async function unduhPemilih() {
    setPesan("");
    setKabar("");
    setSibuk("unduh");
    try {
      const url = URL.createObjectURL(await unduh("/panitia/export"));
      const a = document.createElement("a");
      a.href = url;
      a.download = "daftar-hadir.csv";
      a.click();
      URL.revokeObjectURL(url);
      setKabar("daftar-hadir.csv diunduh.");
    } catch (e) {
      setPesan(
        e instanceof ApiError && e.status === 429
          ? "Data pemilih hanya bisa diunduh 1 kali per menit. Tunggu sebentar, lalu coba lagi."
          : gagal(e),
      );
    }
    setSibuk("");
  }

  if (!me || !pemilihan) {
    return (
      <main className="tunggu">
        {error ? <ErrorAlert pesan={error} onCobaLagi={muatUlang} /> : <p>Memuat...</p>}
      </main>
    );
  }

  const tombol = data && tombolPanel(data.partisipasi.status, data.kandidat.length);

  return (
    <MejaShell
      namaPemilihan={pemilihan.nama}
      nama={me.nama}
      role={me.role}
      onKeluar={keluar}
      menu={[
        { href: "/panitia", teks: "Panel", aktif: true },
        { href: "/hasil", teks: "Hasil", aktif: false },
      ]}
    >
      {error && <ErrorAlert pesan={error} />}
      {pesan && (
        <ErrorAlert
          pesan={pesan}
          onCobaLagi={
            data
              ? undefined
              : () => {
                  setPesan("");
                  muat();
                }
          }
        />
      )}
      <p className="mj-kabar" role="status">
        {sibuk === "status" ? "Mengubah status..." : kabar}
      </p>

      {!data || !tombol ? (
        !pesan && <p className="mj-lembar">Memuat panel...</p>
      ) : (
        <>
          <section className="mj-lembar">
            <div className="mj-baris">
              <h1>Status voting</h1>
              <span className="mj-cap">{data.partisipasi.status}</span>
            </div>
            <Partisipasi data={data.partisipasi} />
            <div className="mj-aksi">
              <button type="button" className="mj-btn" disabled={!tombol.bisaBuka || sibuk !== ""} onClick={() => ubahStatus("buka")}>
                Buka voting
              </button>
              <button type="button" className="mj-btn" disabled={!tombol.bisaTutup || sibuk !== ""} onClick={() => dialog.current?.showModal()}>
                Tutup voting
              </button>
              <button type="button" className="mj-btn sepi" disabled={sibuk !== ""} onClick={unduhPemilih}>
                {sibuk === "unduh" ? "Mengunduh..." : "Unduh data pemilih"}
              </button>
            </div>
            <p>{tombol.alasan}</p>
          </section>

          <section className="mj-lembar">
            <h2>Pasangan calon</h2>
            {data.kandidat.length === 0 ? (
              <p>Belum ada pasangan calon.</p>
            ) : (
              <table>
                <thead>
                  <tr>
                    <th>No.</th>
                    <th>Ketua</th>
                    <th>Wakil</th>
                    <th>Visi</th>
                  </tr>
                </thead>
                <tbody>
                  {data.kandidat.map((k) => (
                    <tr key={k.id}>
                      <td className="mj-no">{nomorDua(k.nomor_urut)}</td>
                      <td data-l="Ketua">
                        {k.nama_ketua}, {k.prodi_ketua}
                      </td>
                      <td data-l="Wakil">
                        {k.nama_wakil}, {k.prodi_wakil}
                      </td>
                      <td data-l="Visi">{k.visi}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>
        </>
      )}

      <dialog ref={dialog} className="mj-dialog" aria-labelledby="judul-tutup">
        <h2 id="judul-tutup">Tutup voting?</h2>
        <p>Setelah ditutup, tidak ada suara lagi yang bisa masuk dan voting tidak bisa dibuka ulang.</p>
        <form method="dialog" className="mj-aksi">
          {/* Tombol pertama = fokus awal, sengaja yang aman. */}
          <button className="mj-btn sepi">Batal</button>
          <button className="mj-btn bahaya" onClick={() => ubahStatus("tutup")}>
            Ya, tutup voting
          </button>
        </form>
      </dialog>
    </MejaShell>
  );
}
