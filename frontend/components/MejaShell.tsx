"use client";
import Link from "next/link";
import { ReactNode, useState } from "react";
import type { Role } from "@/lib/types";

export type Menu = { href: string; teks: string; aktif: boolean };

type Props = {
  namaPemilihan: string;
  nama: string;
  role: Role;
  menu: Menu[];
  onKeluar: () => void;
  children: ReactNode;
};

/** Kerangka meja panitia/pengawas: menu samping di laptop, tombol hamburger di HP. */
export function MejaShell({ namaPemilihan, nama, role, menu, onKeluar, children }: Props) {
  const [buka, setBuka] = useState(false);

  return (
    <div className="mj">
      <header className="mj-atas">
        <b>Meja {role}</b>
        <button type="button" aria-label="Menu" aria-expanded={buka} aria-controls="mj-sisi" onClick={() => setBuka(!buka)}>
          ☰
        </button>
      </header>
      <aside id="mj-sisi" className={buka ? "mj-sisi tampil" : "mj-sisi"}>
        <div className="mj-merek">
          <b>Meja {role}</b>
          <span>{namaPemilihan}</span>
        </div>
        <nav aria-label="Menu utama">
          {menu.map((m) => {
            // Tautan "#bagian" harus <a> biasa: Link Next.js tidak memicu event hashchange.
            const Tautan = m.href.startsWith("#") ? "a" : Link;
            return (
              <Tautan key={m.href} href={m.href} aria-current={m.aktif ? "page" : undefined} onClick={() => setBuka(false)}>
                {m.teks}
              </Tautan>
            );
          })}
        </nav>
        <div className="mj-akun">
          <span>
            {nama}, {role}
          </span>
          <button type="button" onClick={onKeluar}>
            Keluar
          </button>
        </div>
      </aside>
      <main className="mj-isi">{children}</main>
    </div>
  );
}
