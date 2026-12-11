import type { Partisipasi as Data } from "@/lib/types";

/** Angka partisipasi saja: tidak pernah memuat suara per pasangan. */
export function Partisipasi({ data }: { data: Data }) {
  return (
    <>
      <p>
        <span className="mj-angka">
          {data.sudah_memilih} / {data.total_pemilih}
        </span>{" "}
        pemilih sudah memilih ({data.persen}%)
      </p>
      <progress value={data.sudah_memilih} max={data.total_pemilih || 1} aria-label="Partisipasi pemilih" />
    </>
  );
}
