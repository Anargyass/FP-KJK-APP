// Logika panel: allowlist, kueri KQL terkunci, dan pengolah respons Log Analytics.
// Tidak ada jaringan di file ini, jadi mudah dites.

// Nilai dari browser hanya dipakai sebagai KUNCI objek ini. Yang masuk ke KQL adalah string tetap di bawah.
export const RENTANG = {
  "1h": { ago: "ago(1h)", bin: "5m", binMs: 5 * 60e3, lamaMs: 3600e3 },
  "24h": { ago: "ago(24h)", bin: "30m", binMs: 30 * 60e3, lamaMs: 86400e3 },
  "7d": { ago: "ago(7d)", bin: "6h", binMs: 6 * 3600e3, lamaMs: 7 * 86400e3 },
};

const docker = (ago) => `PemiraDocker_CL
| where TimeGenerated > ${ago}
| extend j = parse_json(trim_end("\\n", log))`;

const KUERI = {
  vm: (r) => [`Heartbeat
| where TimeGenerated > ${r.ago}
| summarize TerakhirLapor = max(TimeGenerated) by Computer, ComputerIP
| extend Status = iff(TerakhirLapor > ago(5m), "ONLINE", "OFFLINE")`],
  login: (r) => [`${docker(r.ago)}
| where tostring(j.app) == "pemira-api" and tostring(j.event) in ("login_gagal", "login_sukses")
| summarize Jumlah = count() by bin(TimeGenerated, ${r.bin}), Event = tostring(j.event)
| order by TimeGenerated asc`],
  waf: (r) => [`${docker(r.ago)}
| where tostring(j.app) == "pemira-waf" and toint(j.status) in (403, 429)
| summarize Jumlah = count() by bin(TimeGenerated, ${r.bin}), Status = tostring(j.status)
| order by TimeGenerated asc`],
  suara: (r) => [`${docker(r.ago)}
| where tostring(j.app) == "pemira-api" and tostring(j.event) == "suara_masuk"
| summarize SuaraMasuk = count() by bin(TimeGenerated, 1h)
| order by TimeGenerated asc`],
  keamanan: (r) => [`${docker(r.ago)}
| where tostring(j.app) == "pemira-api" and tostring(j.event) in ("mfa_gagal", "akses_ditolak", "aksi_panitia")
| project TimeGenerated, Detail = log
| order by TimeGenerated desc
| take 20`, `PemiraPostgres_CL
| where TimeGenerated > ${r.ago}
| where RawData has_any ("permission denied", "password authentication failed", "no pg_hba.conf entry", "STATEMENT:  GRANT", "STATEMENT:  ALTER", "STATEMENT:  DROP")
| project TimeGenerated, Computer = column_ifexists("Computer", ""), RawData
| order by TimeGenerated desc
| take 20`],
  syslog: (r) => [`Syslog
| where TimeGenerated > ${r.ago}
| where (ProcessName == "sshd" and SyslogMessage has_any ("Accepted", "Failed password", "Invalid user"))
   or ProcessName == "sudo"
   or ProcessName has_any ("audit", "audispd")
| project TimeGenerated, Computer, ProcessName, SyslogMessage
| order by TimeGenerated desc
| take 20`],
};

export const PANEL = Object.keys(KUERI);

/** null bila boleh, selain itu pesan untuk respons 400. */
export function cekPermintaan(panel, rentang) {
  if (!PANEL.includes(panel)) return "Panel tidak dikenal.";
  if (!Object.hasOwn(RENTANG, rentang ?? "")) return "Rentang harus 1h, 24h, atau 7d.";
  return null;
}

export function susunKueri(panel, rentang) {
  const salah = cekPermintaan(panel, rentang);
  if (salah) throw new Error(salah);
  return KUERI[panel](RENTANG[rentang]);
}

/** tables[0] -> array objek { namaKolom: nilai }. */
function baca(respons) {
  const t = respons?.tables?.[0];
  if (!t) throw new Error("Bentuk respons Log Analytics tidak dikenal.");
  return t.rows.map((r) => Object.fromEntries(t.columns.map((k, i) => [k.name, r[i]])));
}

export function uraiLog(teks) {
  try {
    const v = JSON.parse(teks);
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

const teks = (v) => (v === null || v === undefined ? "" : String(v));
const samarkan = (s) => s.replace(/(password\s+)(E?'(?:[^']|'')*'?|\$\$[\s\S]*?(?:\$\$|$))/gi, "$1'***'");

function seri(baris, r, binMs, sekarang, daftar, kolomKunci, kolomNilai) {
  const awal = Math.floor((sekarang - r.lamaMs) / binMs) * binMs;
  const bin = [];
  for (let t = awal; t <= sekarang; t += binMs) bin.push(t);
  return {
    bin,
    binMs,
    seri: daftar.map(([kunci, label]) => {
      const nilai = bin.map(() => 0);
      let total = 0;
      for (const b of baris) {
        if (kolomKunci && teks(b[kolomKunci]) !== kunci) continue;
        const n = Number(b[kolomNilai]) || 0;
        total += n;
        const i = (Date.parse(b.TimeGenerated) - awal) / binMs;
        if (nilai[i] !== undefined) nilai[i] += n;
      }
      return { kunci, label, total, nilai };
    }),
  };
}

const JENIS_APP = { mfa_gagal: "MFA gagal", akses_ditolak: "Akses ditolak", aksi_panitia: "Aksi panitia" };

function kejadianApp(b) {
  const j = uraiLog(b.Detail);
  const reset = j.event === "aksi_panitia" && j.aksi === "reset";
  const ringkasan = [
    j.username ? `Akun ${j.username}` : "",
    teks(j.alasan).replaceAll("_", " "),
    j.percobaan_ke != null ? `Percobaan ke-${j.percobaan_ke}` : "",
    j.jumlah_baris != null ? `${j.jumlah_baris} baris` : "",
    reset && j.putaran_arsip != null ? `Putaran arsip ${j.putaran_arsip}` : "",
    j.status != null ? `Status ${j.status}` : "",
  ].filter(Boolean);
  return {
    waktu: b.TimeGenerated,
    jenis: JENIS_APP[j.event] ?? "Tidak dikenal",
    ip: teks(j.ip),
    aksi: reset ? "Reset voting" : teks(j.aksi) || [j.method, j.path].filter(Boolean).join(" "),
    ringkasan: (reset && j.putaran_arsip != null ? [`Putaran arsip ${j.putaran_arsip}`] : ringkasan).join(", ") || (j.event ? "" : samarkan(teks(b.Detail)).slice(0, 240)),
    reset,
  };
}

function kejadianDb(b) {
  const s = samarkan(teks(b.RawData)).trim();
  const jenis = /password authentication failed/i.test(s) ? "DB password salah"
    : /permission denied/i.test(s) ? "DB izin ditolak"
    : /pg_hba/i.test(s) ? "DB koneksi ditolak"
    : "DB perubahan skema atau hak";
  // Format baris: '%m [%p] user@db/ip PESAN'
  const ip = s.match(/@[^/\s]*\/(\S+)/)?.[1] ?? "";
  const pesan = s.match(/\b(?:FATAL|ERROR|LOG|STATEMENT|WARNING):\s+([\s\S]*)/)?.[1] ?? s;
  return { waktu: b.TimeGenerated, jenis, ip, aksi: teks(b.Computer), ringkasan: pesan.slice(0, 240), reset: false };
}

function jenisSyslog(b) {
  if (b.ProcessName === "sudo") return "sudo";
  if (b.ProcessName === "sshd") return /^Accepted|\bAccepted\b/.test(b.SyslogMessage) ? "Accepted" : "Failed";
  return "audit";
}

const OLAH = {
  vm: ([res]) => {
    const baris = baca(res);
    return {
      vm: ["vm-dmz", "vm-data"].map((nama) => {
        const b = baris
          .filter((x) => teks(x.Computer).toLowerCase().split(".")[0] === nama)
          .sort((a, z) => Date.parse(z.TerakhirLapor) - Date.parse(a.TerakhirLapor))[0];
        return b
          ? { nama, ip: teks(b.ComputerIP), terakhir: b.TerakhirLapor, online: b.Status === "ONLINE" }
          : { nama, ip: "", terakhir: null, online: false };
      }),
    };
  },
  login: ([res], r, kini) => seri(baca(res), r, r.binMs, kini, [["login_gagal", "Login gagal"], ["login_sukses", "Login sukses"]], "Event", "Jumlah"),
  waf: ([res], r, kini) => seri(baca(res), r, r.binMs, kini, [["403", "Diblokir (403)"], ["429", "Dibatasi (429)"]], "Status", "Jumlah"),
  suara: ([res], r, kini) => seri(baca(res), r, 3600e3, kini, [["suara", "Suara masuk"]], null, "SuaraMasuk"),
  keamanan: ([app, db]) => ({
    baris: [...baca(app).map(kejadianApp), ...baca(db).map(kejadianDb)]
      .sort((a, z) => Date.parse(z.waktu) - Date.parse(a.waktu))
      .slice(0, 20),
  }),
  syslog: ([res]) => ({
    baris: baca(res).map((b) => ({
      waktu: b.TimeGenerated, jenis: jenisSyslog(b), vm: teks(b.Computer), proses: teks(b.ProcessName), pesan: teks(b.SyslogMessage).slice(0, 300),
    })),
  }),
};

/** Ubah respons mentah (satu per kueri) menjadi data siap tampil. */
export function olah(panel, rentang, respons, sekarang = Date.now()) {
  return OLAH[panel](respons, RENTANG[rentang], sekarang);
}
