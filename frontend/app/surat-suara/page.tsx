"use client";
import { AppShell } from "@/components/AppShell";
import { ErrorAlert } from "@/components/ErrorAlert";
import { useSesi } from "@/lib/useSesi";

// F1: isi sementara. Surat suara sungguhan dibuat di F2 (branch fe/surat-suara).
export default function SuratSuara() {
  const { me, pemilihan, error, muatUlang, keluar } = useSesi("pemilih");

  if (!me || !pemilihan) {
    return (
      <main className="tunggu">
        {error ? <ErrorAlert pesan={error} onCobaLagi={muatUlang} /> : <p>Memuat surat suara...</p>}
      </main>
    );
  }

  return (
    <AppShell namaPemilihan={pemilihan.nama} nama={me.nama} role={me.role} onKeluar={keluar}>
      {error && <ErrorAlert pesan={error} />}
      <section className="lembar">
        <h1>Surat suara</h1>
        <p>Kamu sudah masuk. Surat suara belum dipasang di tahap ini.</p>
      </section>
    </AppShell>
  );
}
