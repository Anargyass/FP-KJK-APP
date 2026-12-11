"use client";
import { useRouter } from "next/navigation";
import { api } from "@/lib/api";

// Verifikasi MFA dibuat di F3. Halaman ini ada supaya login panitia/pengawas tidak jatuh ke 404.
export default function Mfa() {
  const router = useRouter();

  async function keluar() {
    await api("/auth/logout", {}).catch(() => {});
    router.replace("/login");
  }

  return (
    <div className="meja">
      <main className="buku">
        <h1>Cap kedua</h1>
        <p>Verifikasi kode untuk panitia dan pengawas belum tersedia.</p>
        <button type="button" className="tombol-cap" onClick={keluar}>
          Batal dan keluar
        </button>
      </main>
    </div>
  );
}
