import { useEffect, useRef } from "react";

type Props = {
  pilihan: string;
  mengirim: boolean;
  masuk: boolean; // animasi surat masuk kotak
  onBatal: () => void;
  onKirim: () => void;
};

/** Surat sudah dilipat: pemilih memastikan sebelum memasukkannya ke kotak. */
export function Konfirmasi({ pilihan, mengirim, masuk, onBatal, onKirim }: Props) {
  const judul = useRef<HTMLHeadingElement>(null);
  useEffect(() => judul.current?.focus(), []);

  return (
    <section className="layar" aria-labelledby="judul-konfirmasi">
      <h1 id="judul-konfirmasi" ref={judul} tabIndex={-1}>
        Masukkan ke kotak?
      </h1>
      <div className={`adegan${masuk ? " masuk" : ""}`} aria-hidden="true">
        <div className="surat">Surat suara terlipat</div>
        <div className="kotak">Kotak suara BEM</div>
      </div>
      <p className="awas">
        Kamu mencoblos <b>{pilihan}</b>.
        <br />
        <b>Pilihan tidak bisa diubah setelah dikirim.</b>
      </p>
      <div className="deret">
        <button type="button" className="btn sepi" onClick={onBatal} disabled={mengirim}>
          Buka lagi
        </button>
        <button type="button" className="btn" onClick={onKirim} disabled={mengirim}>
          {mengirim ? "Mengirim..." : "Masukkan ke kotak suara"}
        </button>
      </div>
    </section>
  );
}
