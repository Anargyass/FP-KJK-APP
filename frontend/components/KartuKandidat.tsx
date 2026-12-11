import type { MouseEvent } from "react";
import { inisial, jepitLubang, nomorDua } from "@/lib/surat";
import type { Kandidat } from "@/lib/types";

export type Titik = { x: number; y: number };

type Props = {
  kandidat: Kandidat;
  bisaDicoblos: boolean;
  lubang: Titik | null; // null = tidak dicoblos
  redup: boolean; // tidak cocok dengan pencarian
  onCoblos: (titik: Titik) => void;
};

function Orang({ x, huruf }: { x: number; huruf: string }) {
  return (
    <>
      <circle cx={x} cy="48" r="21" />
      <path d={`M${x - 38} 120c0-34 16-48 38-48s38 14 38 48z`} />
      <text x={x} y="105" textAnchor="middle">
        {huruf}
      </text>
    </>
  );
}

/** Satu kolom surat suara. Semua pasangan memakai bentuk yang sama persis. */
export function KartuKandidat({ kandidat, bisaDicoblos, lubang, redup, onCoblos }: Props) {
  const k = kandidat;
  const [hurufKetua, hurufWakil] = inisial(k.nama_ketua, k.nama_wakil);

  function coblos(e: MouseEvent<HTMLButtonElement>) {
    const kartu = e.currentTarget;
    // Posisi lubang dihitung dari dalam garis tepi kartu (acuan position: absolute).
    const tepi = kartu.getBoundingClientRect();
    const kotak = { left: tepi.left + kartu.clientLeft, top: tepi.top + kartu.clientTop };
    const foto = e.currentTarget.querySelector(".potret")!.getBoundingClientRect();
    const area = { x: foto.left - kotak.left, y: foto.top - kotak.top, lebar: foto.width, tinggi: foto.height };
    // e.detail = 0 berarti ditekan lewat keyboard: lubang di tengah atas potret.
    const titik = e.detail
      ? { x: e.clientX - kotak.left, y: e.clientY - kotak.top }
      : { x: area.x + area.lebar / 2, y: area.y + area.tinggi / 3 };
    onCoblos(jepitLubang(titik, area));
  }

  return (
    <button
      type="button"
      className={`calon${lubang ? " kena" : ""}${redup ? " redup" : ""}`}
      aria-pressed={lubang !== null}
      disabled={!bisaDicoblos}
      onClick={coblos}
    >
      <span className="nomor">{nomorDua(k.nomor_urut)}</span>
      <span className="potret" aria-hidden="true">
        <svg viewBox="0 0 200 150" preserveAspectRatio="xMidYMax meet">
          <g transform="translate(0 30)">
            <Orang x={60} huruf={hurufKetua} />
            <Orang x={140} huruf={hurufWakil} />
          </g>
        </svg>
      </span>
      <span className="nama">
        <b>{k.nama_ketua}</b>
        <small>Ketua, {k.prodi_ketua}</small>
        <b>{k.nama_wakil}</b>
        <small>Wakil, {k.prodi_wakil}</small>
      </span>
      <span className="visi">{k.visi}</span>
      {bisaDicoblos && (
        <span className="cap">{lubang ? "Tercoblos" : `Coblos nomor ${k.nomor_urut}`}</span>
      )}
      {lubang && (
        <svg className="lubang" viewBox="-22 -22 44 44" style={{ left: lubang.x, top: lubang.y }} aria-hidden="true">
          <path d="M0-17L5-9L14-12L10-3L18 3L9 6L11 15L2 10L-5 18L-7 8L-17 9L-10 1L-16-8L-7-8Z" />
        </svg>
      )}
    </button>
  );
}
