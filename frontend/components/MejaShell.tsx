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

/** Garis abu-abu pengganti isi yang sedang dimuat. Muncul pelan, bukan berkedip. */
export function Kerangka({ baris = 3 }: { baris?: number }) {
  return (
    <section className="mj-lembar mj-kerangka" aria-busy="true" aria-label="Sedang memuat">
      <span className="mj-bayang judul" />
      {Array.from({ length: baris }, (_, i) => (
        <span key={i} className="mj-bayang" />
      ))}
    </section>
  );
}

/**
 * Kerangka meja saat sesi belum diketahui (hanya saat halaman pertama kali dibuka).
 * Tata letak sama dengan MejaShell, jadi layar tidak berganti penuh saat data datang.
 */
export function MejaKerangka({ error, onCobaLagi }: { error: string; onCobaLagi: () => void }) {
  return (
    <div className="mj">
      <header className="mj-atas">
        <b>Meja</b>
      </header>
      <aside className="mj-sisi" aria-hidden="true">
        <div className="mj-merek">
          <b>Meja</b>
        </div>
      </aside>
      <main className="mj-isi">
        {error ? (
          <div className="error" role="alert">
            <span>{error}</span>
            <button type="button" onClick={onCobaLagi}>
              Coba lagi
            </button>
          </div>
        ) : (
          <Kerangka />
        )}
      </main>
    </div>
  );
}
