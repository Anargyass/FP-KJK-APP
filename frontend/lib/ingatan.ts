// Ingatan sementara di memori tab (bukan localStorage): data terakhir per kunci.
// Dipakai supaya pindah menu langsung menampilkan data lama sambil memuat yang baru,
// bukan layar "Memuat..." penuh. Hilang saat tab dimuat ulang, dan dikosongkan saat
// keluar atau sesi habis supaya tidak terbawa ke akun lain.
const isi = new Map<string, unknown>();

export function ambil<T>(kunci: string): T | null {
  return (isi.get(kunci) as T | undefined) ?? null;
}

export function simpan<T>(kunci: string, nilai: T): void {
  isi.set(kunci, nilai);
}

export function lupakanSemua(): void {
  isi.clear();
}
