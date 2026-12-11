// Satu-satunya tempat frontend memanggil backend.
export class ApiError extends Error {
  status: number; // 0 = server tidak terjangkau
  kode: string;

  constructor(status: number, kode: string, message: string) {
    super(message);
    this.status = status;
    this.kode = kode;
  }
}

/** api("/auth/me") = GET. api("/auth/login", {...}) = POST dengan body JSON. */
export async function api<T = void>(path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch("/api" + path, {
      method: body === undefined ? "GET" : "POST",
      credentials: "same-origin", // cookie sesi ikut dikirim
      signal: AbortSignal.timeout(15_000), // jangan menggantung bila server diam
      headers: body === undefined ? undefined : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "JARINGAN", "Server tidak terjangkau");
  }

  if (res.status === 204) return undefined as T;

  const data = await res.json().catch(() => null);
  if (!res.ok || data === null) {
    throw new ApiError(res.status, data?.kode ?? "SERVER", data?.message ?? "Terjadi kesalahan");
  }
  return data as T;
}

/** Teks yang boleh dilihat pengguna (UI.md §5). Detail teknis tidak pernah ditampilkan. */
export function pesanError(e: unknown): string {
  const gangguan = "Ada gangguan. Coba lagi sebentar.";
  if (!(e instanceof ApiError)) return gangguan;
  if (e.status === 429) return "Terlalu banyak percobaan. Coba lagi beberapa menit lagi.";
  if (e.status === 0 || e.status >= 500) return gangguan;
  if (e.status === 403 || e.status === 404) return "Halaman ini tidak tersedia.";
  return e.message.endsWith(".") ? e.message : e.message + ".";
}
