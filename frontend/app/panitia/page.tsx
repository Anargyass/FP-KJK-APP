"use client";
import { FormEvent, useCallback, useEffect, useRef, useState } from "react";
import { ErrorAlert } from "@/components/ErrorAlert";
import { Kerangka, MejaKerangka, MejaShell } from "@/components/MejaShell";
import { Partisipasi } from "@/components/Partisipasi";
import { api, ApiError, unduh } from "@/lib/api";
import { ambil, simpan } from "@/lib/ingatan";
import { resetSiap, tombolPanel } from "@/lib/panel";
import { nomorDua } from "@/lib/surat";
import type { Kandidat, Partisipasi as DataPartisipasi, ResetRespons } from "@/lib/types";
import { PANITIA, useGagal, useSesi } from "@/lib/useSesi";

type DataPanel = { partisipasi: DataPartisipasi; kandidat: Kandidat[] };
const KUNCI_PANEL = "panel";

export default function Panitia() {
  const { me, pemilihan, error, muatUlang, keluar } = useSesi(PANITIA);
  const gagal = useGagal();
  // Data terakhir langsung tampil saat kembali ke menu ini, lalu diperbarui di belakang.
  const [data, setData] = useState<DataPanel | null>(() => ambil<DataPanel>(KUNCI_PANEL));
  const [pesan, setPesan] = useState("");
  const [kabar, setKabar] = useState("");
  const [sibuk, setSibuk] = useState<"" | "status" | "unduh" | "reset">("");
  const dialog = useRef<HTMLDialogElement>(null);
  const dialogReset = useRef<HTMLDialogElement>(null);
  const [kodeReset, setKodeReset] = useState("");
  const [kataReset, setKataReset] = useState("");
  const [pesanReset, setPesanReset] = useState("");

  const muat = useCallback(async () => {
    try {
      const [partisipasi, kandidat] = await Promise.all([
        api<DataPartisipasi>("/partisipasi"),
        api<Kandidat[]>("/kandidat"),
      ]);
      simpan(KUNCI_PANEL, { partisipasi, kandidat });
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

  function bukaDialogReset() {
    setKodeReset("");
    setKataReset("");
    setPesanReset("");
    dialogReset.current?.showModal();
  }

  async function resetVoting(e: FormEvent) {
    e.preventDefault();
    if (!resetSiap(kodeReset, kataReset)) return;
    setPesan("");
    setKabar("");
    setPesanReset("");
    setSibuk("reset");
    try {
      await api<ResetRespons>("/panitia/pemilihan/reset", { kode: kodeReset, konfirmasi: kataReset });
      dialogReset.current?.close();
      setKabar("Voting direset ke draft. Hasil putaran sebelumnya tersimpan di riwayat.");
    } catch (e) {
      // Pesan dari server untuk kasus yang perlu ditindaklanjuti panitia di dialog ini.
      const jelas = e instanceof ApiError && ["MFA_GAGAL", "FITUR_MATI", "VALIDASI", "STATUS_TIDAK_SESUAI"].includes(e.kode);
      setPesanReset(jelas ? (e as ApiError).message + "." : gagal(e));
      setKodeReset("");
    }
    await muat();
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

  if (!me || !pemilihan) return <MejaKerangka error={error} onCobaLagi={muatUlang} />;

  const tombol = data && tombolPanel(data.partisipasi.status, data.kandidat.length, data.partisipasi.reset_aktif);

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
        !pesan && <Kerangka baris={4} />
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
              {tombol.bisaReset && (
                <button type="button" className="mj-btn bahaya" disabled={sibuk !== ""} onClick={bukaDialogReset}>
                  Reset voting
                </button>
              )}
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
        <p>
          {data?.partisipasi.reset_aktif
            ? "Setelah ditutup, tidak ada suara lagi yang bisa masuk. Untuk mengulang, panitia harus mereset voting."
            : "Setelah ditutup, tidak ada suara lagi yang bisa masuk dan voting tidak bisa dibuka ulang."}
        </p>
        <form method="dialog" className="mj-aksi">
          {/* Tombol pertama = fokus awal, sengaja yang aman. */}
          <button className="mj-btn sepi">Batal</button>
          <button className="mj-btn bahaya" onClick={() => ubahStatus("tutup")}>
            Ya, tutup voting
          </button>
        </form>
      </dialog>

      <dialog ref={dialogReset} className="mj-dialog" aria-labelledby="judul-reset">
        <h2 id="judul-reset">Reset voting?</h2>
        <p>
          Semua suara dan tanda terima putaran ini dihapus, status kembali ke draft, dan pemilih yang sedang masuk
          akan keluar. Hasil putaran ini disimpan di riwayat dan tetap terlihat oleh pengawas.
        </p>
        <form onSubmit={resetVoting}>
          <label htmlFor="kode-reset">Kode MFA dari aplikasi autentikator</label>
          <input
            id="kode-reset"
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={6}
            value={kodeReset}
            onChange={(e) => setKodeReset(e.target.value.replace(/\D/g, ""))}
          />
          <p className="mj-catatan">Pakai kode baru, bukan kode yang barusan dipakai untuk masuk.</p>
          <label htmlFor="kata-reset">Ketik RESET untuk melanjutkan</label>
          <input
            id="kata-reset"
            autoComplete="off"
            autoCapitalize="characters"
            value={kataReset}
            onChange={(e) => setKataReset(e.target.value)}
          />
          {pesanReset && <ErrorAlert pesan={pesanReset} />}
          <div className="mj-aksi">
            <button type="button" className="mj-btn sepi" onClick={() => dialogReset.current?.close()}>
              Batal
            </button>
            <button type="submit" className="mj-btn bahaya" disabled={!resetSiap(kodeReset, kataReset) || sibuk !== ""}>
              {sibuk === "reset" ? "Mereset..." : "Ya, reset voting"}
            </button>
          </div>
        </form>
      </dialog>
    </MejaShell>
  );
}
