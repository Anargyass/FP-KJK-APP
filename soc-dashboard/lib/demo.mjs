// Data contoh untuk mode demo. Bentuknya sama dengan respons Log Analytics (tables[0].columns + rows).
// Semua IP memakai blok dokumentasi (203.0.113.x, 198.51.100.x) kecuali IP internal VM.
import { RENTANG } from "./panel.mjs";

const tabel = (kolom, rows) => ({ tables: [{ name: "PrimaryResult", columns: kolom.map((name) => ({ name })), rows }] });
const iso = (ms) => new Date(ms).toISOString();
const acak = (n) => {
  const x = Math.sin(n * 12.9898) * 43758.5453;
  return x - Math.floor(x);
};

function deret(rentang, binMs, kini, jenis, puncak) {
  const awal = Math.floor((kini - RENTANG[rentang].lamaMs) / binMs) * binMs;
  const rows = [];
  for (let t = awal, i = 0; t <= kini; t += binMs, i++)
    jenis.forEach((j, k) => {
      const n = Math.floor(acak(i * 7 + k * 31 + 3) * puncak[k]);
      if (n) rows.push(j === null ? [iso(t), n] : [iso(t), j, n]);
    });
  return rows;
}

export function buatPengambilDemo(jam = Date.now) {
  return async function ambil(kql, panel, rentang) {
    const kini = jam();
    const lalu = (menit) => iso(kini - menit * 60e3);
    const bin = RENTANG[rentang].binMs;
    const api = (menit, isi) => [lalu(menit), JSON.stringify({ app: "pemira-api", level: "WARN", ...isi }) + "\n"];

    switch (panel) {
      case "vm":
        return tabel(["Computer", "ComputerIP", "TerakhirLapor", "Status"], [
          ["vm-dmz", "10.10.1.4", lalu(1), "ONLINE"],
          ["vm-data", "104.208.88.116", lalu(2), "ONLINE"],
        ]);
      case "login":
        return tabel(["TimeGenerated", "Event", "Jumlah"], deret(rentang, bin, kini, ["login_gagal", "login_sukses"], [9, 15]));
      case "waf":
        return tabel(["TimeGenerated", "Status", "Jumlah"], deret(rentang, bin, kini, ["403", "429"], [7, 5]));
      case "suara":
        return tabel(["TimeGenerated", "SuaraMasuk"], deret(rentang, 3600e3, kini, [null], [6]));
      case "keamanan":
        if (kql.startsWith("PemiraPostgres_CL"))
          return tabel(["TimeGenerated", "Computer", "RawData"], [
            [lalu(9), "vm-data", '2026-12-16 09:51:12 UTC [4121] pemira_app@pemira/10.10.1.4 FATAL:  password authentication failed for user "pemira_app"'],
            [lalu(31), "vm-data", "2026-12-16 09:29:40 UTC [4088] pemira_app@pemira/10.10.1.4 ERROR:  permission denied for table ballots"],
            [lalu(47), "vm-data", "2026-12-16 09:13:05 UTC [4012] postgres@pemira/[local] LOG:  statement: GRANT SELECT ON v_hasil TO pemira_app;"],
          ]);
        return tabel(["TimeGenerated", "Detail"], [
          api(4, { event: "mfa_gagal", ip: "203.0.113.7", method: "POST", path: "/api/auth/mfa", status: 401, username: "panitia", percobaan_ke: 3 }),
          api(14, { event: "akses_ditolak", ip: "198.51.100.23", method: "GET", path: "/api/panitia/export", status: 403, username: "13520001" }),
          api(22, { event: "aksi_panitia", level: "INFO", ip: "203.0.113.20", method: "POST", path: "/api/panitia/pemilihan/reset", status: 200, aksi: "reset", putaran_arsip: 2 }),
          api(38, { event: "aksi_panitia", level: "INFO", ip: "203.0.113.20", method: "GET", path: "/api/panitia/export", status: 200, aksi: "export", jumlah_baris: 10 }),
          api(52, { event: "aksi_panitia", level: "INFO", ip: "203.0.113.20", method: "POST", path: "/api/panitia/pemilihan/buka", status: 200, aksi: "buka" }),
          api(56, { event: "akses_ditolak", ip: "203.0.113.41", method: "GET", path: "/api/hasil", status: 401, alasan: "perlu_mfa" }),
        ]);
      case "syslog":
        return tabel(["TimeGenerated", "Computer", "ProcessName", "SyslogMessage"], [
          [lalu(3), "vm-dmz", "sshd", "Failed password for invalid user admin from 198.51.100.23 port 51544 ssh2"],
          [lalu(6), "vm-dmz", "sshd", "Invalid user oracle from 198.51.100.23 port 51602"],
          [lalu(12), "vm-dmz", "sshd", "Accepted publickey for azureuser from 203.0.113.20 port 60112 ssh2: ED25519"],
          [lalu(13), "vm-dmz", "sudo", "azureuser : TTY=pts/0 ; PWD=/home/azureuser ; USER=root ; COMMAND=/usr/bin/docker compose ps"],
          [lalu(19), "vm-data", "audispd", 'type=SYSCALL exe="/usr/bin/curl" key="tool_download"'],
          [lalu(28), "vm-data", "audispd", 'type=PATH name="/etc/cron.d/uji" key="cron"'],
          [lalu(44), "vm-data", "sshd", "Accepted publickey for azureuser from 10.10.1.4 port 40212 ssh2: ED25519"],
          [lalu(45), "vm-data", "sudo", "azureuser : TTY=pts/0 ; PWD=/home/azureuser ; USER=root ; COMMAND=/usr/bin/tail /var/log/postgresql/postgresql-16-main.log"],
        ]);
    }
  };
}
