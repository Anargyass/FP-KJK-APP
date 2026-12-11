import type { ReactNode } from "react";

type Props = {
  namaPemilihan: string;
  nama: string;
  role: string;
  onKeluar: () => void;
  children: ReactNode;
};

/** Kerangka halaman pemilih: dinding bilik + header. Tanpa menu karena hanya ada satu halaman. */
export function AppShell({ namaPemilihan, nama, role, onKeluar, children }: Props) {
  return (
    <div className="bilik">
      <div className="dinding kiri" />
      <div className="dinding kanan" />
      <header className="kepala">
        <div>
          <b>Bilik suara 01</b>
          <small>{namaPemilihan}</small>
        </div>
        <div className="akun">
          <span>
            {nama}, {role}
          </span>
          <button type="button" onClick={onKeluar}>
            Keluar
          </button>
        </div>
      </header>
      <main className="isi-bilik">{children}</main>
    </div>
  );
}
