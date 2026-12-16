"use client";
import { useCallback, useEffect, useState } from "react";
import { ErrorAlert } from "@/components/ErrorAlert";
import { Kerangka, MejaKerangka, MejaShell, Menu } from "@/components/MejaShell";
import { Partisipasi } from "@/components/Partisipasi";
import { api } from "@/lib/api";
import { ambil, simpan } from "@/lib/ingatan";
import { nomorDua } from "@/lib/surat";
import type { Hasil as DataHasil, Partisipasi as DataPartisipasi, Riwayat } from "@/lib/types";
import { ADMIN, useGagal, useSesi } from "@/lib/useSesi";

type DataHalaman = { partisipasi: DataPartisipasi; hasil: DataHasil | null; riwayat: Riwayat["putaran"] };
const KUNCI_HASIL = "hasil";

function waktu(iso: string) {
  return new Date(iso).toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" });
}

export default function Hasil() {
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(ADMIN);
  const gagal = useGagal();
  // Data terakhir langsung tampil saat kembali ke menu ini, lalu diperbarui di belakang.
  const [data, setData] = useState<DataHalaman | null>(() => ambil<DataHalaman>(KUNCI_HASIL));
  const [pesan, setPesan] = useState("");
  const [bagian, setBagian] = useState("#partisipasi"); // menu pengawas yang sedang aktif

  const muat = useCallback(async () => {
    setPesan("");
    try {
      const [partisipasi, riwayat] = await Promise.all([
        api<DataPartisipasi>("/partisipasi"),
        api<Riwayat>("/riwayat"),
      ]);
      // Angka per pasangan hanya diminta setelah voting ditutup (KONTRAK A5).
      const hasil = partisipasi.status === "ditutup" ? await api<DataHasil>("/hasil") : null;
      const baru = { partisipasi, hasil, riwayat: riwayat.putaran };
      simpan(KUNCI_HASIL, baru);
      setData(baru);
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

  if (!me || !pemilihan) return <MejaKerangka error={error} onCobaLagi={muatUlang} />;

  const menu: Menu[] =
    me.role === "panitia"
      ? [
          { href: "/panitia", teks: "Panel", aktif: false },
          { href: "/hasil", teks: "Hasil", aktif: true },
        ]
      : [
          { href: "#partisipasi", teks: "Partisipasi", aktif: bagian === "#partisipasi" },
          { href: "#hasil", teks: "Hasil", aktif: bagian === "#hasil" },
          { href: "#riwayat", teks: "Riwayat", aktif: bagian === "#riwayat" },
        ];
  const hasil = data?.hasil;
  const terbanyak = Math.max(1, ...(hasil?.hasil.map((h) => h.jumlah) ?? []));

  return (
    <MejaShell namaPemilihan={pemilihan.nama} nama={me.nama} role={me.role} menu={menu} onKeluar={keluar}>
      {error && <ErrorAlert pesan={error} />}
      {pesan && <ErrorAlert pesan={pesan} onCobaLagi={muat} />}

      {!data ? (
        !pesan && <Kerangka baris={4} />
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

          <section className="mj-lembar" id="riwayat">
            <h2>Riwayat putaran</h2>
            {data.riwayat.length === 0 ? (
              <p>Belum ada putaran yang direset.</p>
            ) : (
              <table>
                <thead>
                  <tr>
                    <th>Putaran</th>
                    <th>Direset</th>
                    <th>Partisipasi</th>
                    <th>Perolehan</th>
                  </tr>
                </thead>
                <tbody>
                  {data.riwayat.map((p) => (
                    <tr key={p.id}>
                      <td className="mj-no">{p.id}</td>
                      <td data-l="Direset">
                        {waktu(p.direset_at)} oleh {p.direset_oleh}
                      </td>
                      <td data-l="Partisipasi">
                        {p.sudah_memilih} dari {p.total_pemilih} pemilih, {p.total_suara} suara
                      </td>
                      <td data-l="Perolehan">
                        {p.hasil.length === 0
                          ? "Tidak ada pasangan"
                          : p.hasil.map((h) => (
                              <span key={h.nomor_urut} className="mj-perolehan">
                                {nomorDua(h.nomor_urut)} {h.nama_ketua} &amp; {h.nama_wakil}: {h.jumlah}
                              </span>
                            ))}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>
        </>
      )}
    </MejaShell>
  );
}
