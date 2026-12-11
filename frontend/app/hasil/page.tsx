"use client";
import { useCallback, useEffect, useState } from "react";
import { ErrorAlert } from "@/components/ErrorAlert";
import { MejaShell, Menu } from "@/components/MejaShell";
import { Partisipasi } from "@/components/Partisipasi";
import { api } from "@/lib/api";
import { nomorDua } from "@/lib/surat";
import type { Hasil as DataHasil, Partisipasi as DataPartisipasi } from "@/lib/types";
import { ADMIN, useGagal, useSesi } from "@/lib/useSesi";

export default function Hasil() {
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(ADMIN);
  const gagal = useGagal();
  const [data, setData] = useState<{ partisipasi: DataPartisipasi; hasil: DataHasil | null } | null>(null);
  const [pesan, setPesan] = useState("");
  const [bagian, setBagian] = useState("#partisipasi"); // menu pengawas yang sedang aktif

  const muat = useCallback(async () => {
    setPesan("");
    try {
      const partisipasi = await api<DataPartisipasi>("/partisipasi");
      // Angka per pasangan hanya diminta setelah voting ditutup (KONTRAK A5).
      const hasil = partisipasi.status === "ditutup" ? await api<DataHasil>("/hasil") : null;
      setData({ partisipasi, hasil });
    } catch (e) {
      setPesan(gagal(e));
    }
  }, [gagal]);

  useEffect(() => {
    if (me) muat();
  }, [me, muat]);

  useEffect(() => {
    const baca = () => setBagian(location.hash || "#partisipasi");
    baca();
    addEventListener("hashchange", baca);
    return () => removeEventListener("hashchange", baca);
  }, []);

  if (!me || !pemilihan) {
    return (
      <main className="tunggu">
        {error ? <ErrorAlert pesan={error} onCobaLagi={muatUlang} /> : <p>Memuat...</p>}
      </main>
    );
  }

  const menu: Menu[] =
    me.role === "panitia"
      ? [
          { href: "/panitia", teks: "Panel", aktif: false },
          { href: "/hasil", teks: "Hasil", aktif: true },
        ]
      : [
          { href: "#partisipasi", teks: "Partisipasi", aktif: bagian === "#partisipasi" },
          { href: "#hasil", teks: "Hasil", aktif: bagian === "#hasil" },
        ];
  const hasil = data?.hasil;
  const terbanyak = Math.max(1, ...(hasil?.hasil.map((h) => h.jumlah) ?? []));

  return (
    <MejaShell namaPemilihan={pemilihan.nama} nama={me.nama} role={me.role} menu={menu} onKeluar={keluar}>
      {error && <ErrorAlert pesan={error} />}
      {pesan && <ErrorAlert pesan={pesan} onCobaLagi={muat} />}

      {!data ? (
        !pesan && <p className="mj-lembar">Menghitung hasil...</p>
      ) : (
        <>
          <section className="mj-lembar" id="partisipasi">
            <div className="mj-baris">
              <h1>Partisipasi</h1>
              <span className="mj-cap">{data.partisipasi.status}</span>
            </div>
            <Partisipasi data={data.partisipasi} />
          </section>

          <section className="mj-lembar" id="hasil">
            <h2>Hasil</h2>
            {!hasil ? (
              <p>Hasil belum tersedia. Angka per pasangan tampil setelah voting ditutup.</p>
            ) : hasil.total_suara === 0 ? (
              <p>Tidak ada suara yang masuk.</p>
            ) : (
              <>
                <table>
                  <thead>
                    <tr>
                      <th>No.</th>
                      <th>Pasangan</th>
                      <th>Suara</th>
                      <th className="mj-lebar">Perbandingan</th>
                    </tr>
                  </thead>
                  <tbody>
                    {hasil.hasil.map((h) => (
                      <tr key={h.kandidat_id}>
                        <td className="mj-no">{nomorDua(h.nomor_urut)}</td>
                        <td data-l="Pasangan">
                          {h.nama_ketua} &amp; {h.nama_wakil}
                        </td>
                        <td data-l="Suara">{h.jumlah}</td>
                        <td aria-hidden="true">
                          <div className="mj-batang" style={{ width: `${(h.jumlah / terbanyak) * 100}%` }} />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <p>Total suara: {hasil.total_suara}</p>
              </>
            )}
          </section>
        </>
      )}
    </MejaShell>
  );
}
