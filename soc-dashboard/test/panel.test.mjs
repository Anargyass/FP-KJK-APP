import { test } from "node:test";
import assert from "node:assert/strict";
import { PANEL, RENTANG, cekPermintaan, susunKueri, olah, uraiLog } from "../lib/panel.mjs";

const hasil = (kolom, baris) => ({ tables: [{ columns: kolom.map((name) => ({ name })), rows: baris }] });
const SEKARANG = Date.parse("2026-12-16T10:02:30Z");
const app = (isi) => hasil(["TimeGenerated", "Detail"], [["2026-12-16T10:00:00Z", JSON.stringify(isi) + "\n"]]);
const kosongDb = hasil(["TimeGenerated", "Computer", "RawData"], []);

test("allowlist: panel dan rentang yang dikenal diterima", () => {
  for (const p of PANEL) for (const r of Object.keys(RENTANG)) assert.equal(cekPermintaan(p, r), null);
});

test("allowlist: nilai di luar daftar ditolak", () => {
  for (const [p, r] of [["rahasia", "1h"], ["login", "30d"], ["login", "1h | take 1"], ["login", null], ["__proto__", "1h"], ["login", "toString"]])
    assert.ok(cekPermintaan(p, r), `${p} ${r}`);
});

test("susunKueri menolak rentang di luar daftar", () => {
  assert.throws(() => susunKueri("login", "1h) | union Syslog"));
});

test("pemetaan rentang ke ago dan bin", () => {
  for (const [r, bin] of [["1h", "5m"], ["24h", "30m"], ["7d", "6h"]]) {
    for (const p of ["login", "waf"]) {
      const [q] = susunKueri(p, r);
      assert.ok(q.includes(`ago(${r})`));
      assert.ok(q.includes(`bin(TimeGenerated, ${bin})`));
    }
    assert.ok(susunKueri("suara", r)[0].includes("bin(TimeGenerated, 1h)"));
  }
});

test("uraiLog: JSON valid dengan newline", () => {
  assert.equal(uraiLog('{"event":"mfa_gagal"}\n').event, "mfa_gagal");
});

test("uraiLog: JSON rusak atau bukan objek menjadi objek kosong", () => {
  for (const s of ['{"event":', "null", "42", "", undefined]) assert.deepEqual(uraiLog(s), {});
});

test("keamanan: field hilang tidak membuat error", () => {
  const [b] = olah("keamanan", "24h", [app({ event: "mfa_gagal" }), kosongDb], SEKARANG).baris;
  assert.equal(b.jenis, "MFA gagal");
  assert.equal(b.ip, "");
  assert.equal(b.aksi, "");
});

test("keamanan: baris JSON rusak tetap tampil", () => {
  const rusak = hasil(["TimeGenerated", "Detail"], [["2026-12-16T10:00:00Z", "{rusak"]]);
  assert.equal(olah("keamanan", "24h", [rusak, kosongDb], SEKARANG).baris[0].jenis, "Tidak dikenal");
});

test("penanda reset, dengan dan tanpa putaran_arsip", () => {
  const satu = (isi) => olah("keamanan", "24h", [app({ event: "aksi_panitia", ...isi }), kosongDb], SEKARANG).baris[0];
  assert.deepEqual([satu({ aksi: "reset", putaran_arsip: 3 }).reset, satu({ aksi: "reset", putaran_arsip: 3 }).ringkasan], [true, "Putaran arsip 3"]);
  assert.equal(satu({ aksi: "reset" }).aksi, "Reset voting");
  assert.equal(satu({ aksi: "export", jumlah_baris: 10 }).reset, false);
});

test("keamanan: gabung app dan Postgres, terbaru dulu, maksimal 20", () => {
  const baris = Array.from({ length: 20 }, (_, i) => [`2026-12-16T08:${String(i).padStart(2, "0")}:00Z`, "{}"]);
  const db = hasil(["TimeGenerated", "Computer", "RawData"], [["2026-12-16T09:59:00Z", "vm-data", 'FATAL:  password authentication failed for user "pemira_app"']]);
  const out = olah("keamanan", "24h", [hasil(["TimeGenerated", "Detail"], baris), db], SEKARANG).baris;
  assert.equal(out.length, 20);
  assert.equal(out[0].jenis, "DB password salah");
});

test("Postgres: password di DDL disamarkan", () => {
  const db = hasil(["TimeGenerated", "Computer", "RawData"], [["2026-12-16T09:59:00Z", "vm-data", "LOG:  statement: ALTER ROLE x PASSWORD 'sangat''rahasia';"]]);
  const out = olah("keamanan", "24h", [hasil(["TimeGenerated", "Detail"], []), db], SEKARANG);
  assert.ok(!JSON.stringify(out).includes("rahasia"));
});

test("vm: dua VM selalu tampil, yang tidak melapor OFFLINE", () => {
  const r = hasil(["Computer", "ComputerIP", "TerakhirLapor", "Status"], [["vm-data", "104.208.88.116", "2026-12-16T10:01:00Z", "ONLINE"]]);
  assert.deepEqual(olah("vm", "1h", [r], SEKARANG).vm, [
    { nama: "vm-dmz", ip: "", terakhir: null, online: false },
    { nama: "vm-data", ip: "104.208.88.116", terakhir: "2026-12-16T10:01:00Z", online: true },
  ]);
});

test("vm: bila ada dua IP, pakai laporan terbaru", () => {
  const r = hasil(["Computer", "ComputerIP", "TerakhirLapor", "Status"], [["vm-dmz", "baru", "2026-12-16T10:01:00Z", "ONLINE"], ["vm-dmz", "lama", "2026-12-16T09:00:00Z", "OFFLINE"]]);
  assert.equal(olah("vm", "24h", [r], SEKARANG).vm[0].ip, "baru");
});

test("seri: bin kosong diisi nol dan total dijumlah", () => {
  const r = hasil(["TimeGenerated", "Event", "Jumlah"], [["2026-12-16T10:00:00Z", "login_gagal", 4], ["2026-12-16T09:30:00Z", "login_sukses", 2]]);
  const out = olah("login", "1h", [r], SEKARANG);
  assert.equal(out.bin.length, 13);
  assert.deepEqual(out.seri.map((s) => [s.kunci, s.total]), [["login_gagal", 4], ["login_sukses", 2]]);
  assert.equal(out.seri[0].nilai.at(-1), 4);
  assert.equal(out.seri[0].nilai[1], 0);
});

test("syslog: dipisah Accepted, Failed, sudo, audit", () => {
  const k = ["TimeGenerated", "Computer", "ProcessName", "SyslogMessage"];
  const t = "2026-12-16T10:00:00Z";
  const r = hasil(k, [[t, "vm-dmz", "sshd", "Accepted publickey for azureuser"], [t, "vm-dmz", "sshd", "Failed password for root"], [t, "vm-dmz", "sshd", "Invalid user admin"], [t, "vm-data", "sudo", "COMMAND=/usr/bin/ls"], [t, "vm-data", "audispd", "type=EXECVE"]]);
  assert.deepEqual(olah("syslog", "1h", [r], SEKARANG).baris.map((b) => b.jenis), ["Accepted", "Failed", "Failed", "sudo", "audit"]);
});

test("kueri DB keamanan tetap jalan walau tabel tidak punya kolom Computer", () => {
  const [, db] = susunKueri("keamanan", "24h");
  assert.ok(db.includes('Computer = column_ifexists("Computer", "")'));
  assert.ok(!/project TimeGenerated, Computer,/.test(db));
});
