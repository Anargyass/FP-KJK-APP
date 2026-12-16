// Tampilan dashboard. Isi log berasal dari luar (username bisa diisi penyerang),
// jadi semua teks dimasukkan lewat textContent. Jangan pakai innerHTML di file ini.
const $ = (s) => document.querySelector(s);
const PANEL = ["vm", "login", "waf", "suara", "keamanan", "syslog"];
const RENTANG = ["1h", "24h", "7d"];

function el(tag, atribut = {}, ...anak) {
  const svg = ["svg", "rect", "line", "text", "title"].includes(tag);
  const e = svg ? document.createElementNS("http://www.w3.org/2000/svg", tag) : document.createElement(tag);
  for (const [k, v] of Object.entries(atribut)) e.setAttribute(k, v);
  e.append(...anak);
  return e;
}

const wib = (opsi) => {
  const f = new Intl.DateTimeFormat("id-ID", { timeZone: "Asia/Jakarta", hourCycle: "h23", ...opsi });
  return (t) => f.format(new Date(t));
};
const jam = wib({ hour: "2-digit", minute: "2-digit" });
const jamDetik = wib({ hour: "2-digit", minute: "2-digit", second: "2-digit" });
const tanggal = wib({ day: "numeric", month: "short" });
const lengkap = wib({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const titikDua = (s) => s.replaceAll(".", ":");

const KOSONG = {
  login: ["Belum ada percobaan login di rentang ini", "Coba pilih rentang yang lebih panjang."],
  waf: ["Belum ada blokir atau rate limit di rentang ini", "Coba pilih rentang yang lebih panjang."],
  suara: ["Belum ada suara di rentang ini", "Grafik terisi setelah ada pemilih yang mencoblos."],
  keamanan: ["Tidak ada kejadian keamanan di rentang ini", "MFA gagal, akses ditolak, aksi panitia, dan peringatan database akan tampil di sini."],
  syslog: ["Tidak ada aktivitas SSH, sudo, atau audit di rentang ini", "Coba pilih rentang yang lebih panjang."],
};
const kosong = (nama) => el("div", { class: "kosong" }, el("b", {}, KOSONG[nama][0]), KOSONG[nama][1]);

function grafik(wadah, d) {
  const L = Math.max(wadah.clientWidth, 280), T = wadah.dataset.panel === "suara" ? 150 : 190;
  const kiri = 30, bawah = 22, atas = 8, tinggi = T - bawah - atas;
  const maks = Math.max(1, ...d.seri.flatMap((s) => s.nilai));
  const lebarBin = (L - kiri) / d.bin.length;
  const svg = el("svg", { viewBox: `0 0 ${L} ${T}`, role: "img", "aria-label": d.seri.map((s) => `${s.label}: ${s.total}`).join(", ") });
  for (const n of [...new Set([0, Math.ceil(maks / 2), maks])]) {
    const y = atas + tinggi - (n / maks) * tinggi;
    svg.append(el("line", { x1: kiri, x2: L, y1: y, y2: y, class: n ? "" : "dasar" }), el("text", { x: kiri - 6, y: y + 4, "text-anchor": "end" }, String(n)));
  }
  const label = rentang === "7d" ? tanggal : (t) => titikDua(jam(t));
  const tiap = Math.ceil(d.bin.length / Math.max(2, Math.floor((L - kiri) / 90)));
  const sela = lebarBin > 8 ? 2 : 0.5;
  const b = (lebarBin - sela * 2) / d.seri.length;
  d.bin.forEach((t, i) => {
    const x = kiri + i * lebarBin;
    d.seri.forEach((s, k) => {
      const h = (s.nilai[i] / maks) * tinggi;
      if (h) svg.append(el("rect", { x: x + sela + k * b, y: atas + tinggi - h, width: Math.max(b, 0.6), height: h, class: `s${k}` }));
    });
    svg.append(el("rect", { x, y: atas, width: lebarBin, height: tinggi, class: "sorot" },
      el("title", {}, [titikDua(lengkap(t)) + " WIB", ...d.seri.map((s) => `${s.label}: ${s.nilai[i]}`)].join("\n"))));
    if (i % tiap === 0 && x < L - 40) svg.append(el("text", { x, y: T - 6 }, label(t)));
  });
  const legenda = el("ul", { class: "legenda" }, ...d.seri.map((s, k) => el("li", {}, el("i", { class: `s${k}` }), s.label, el("b", {}, String(s.total)))));
  wadah.replaceChildren(legenda, svg);
}

function tabel(kolom, baris) {
  return el("table", {},
    el("thead", {}, el("tr", {}, ...kolom.map(([, judul]) => el("th", { scope: "col" }, judul)))),
    el("tbody", {}, ...baris.map((b) => el("tr", { "data-jenis": b.jenis, ...(b.reset ? { class: "reset" } : {}) },
      ...kolom.map(([k, judul]) => {
        const isi = k === "waktu" ? titikDua(lengkap(b.waktu)) : b[k];
        return el("td", { class: k, ...(["ip", "aksi", "vm", "proses"].includes(k) ? { "data-l": judul } : {}) }, ...(isi ? [isi] : []));
      })))));
}

const TAMPIL = {
  vm: (d) => el("ul", { class: "daftar-vm" }, ...d.vm.map((v) => el("li", {},
    el("span", { class: v.online ? "cap" : "cap mati" }, v.online ? "ONLINE" : "OFFLINE"),
    el("div", {}, el("b", {}, v.nama),
      el("small", {}, v.terakhir ? `Terakhir lapor ${titikDua(lengkap(v.terakhir))} WIB` : "Tidak ada laporan di rentang ini"),
      el("small", {}, v.ip ? `IP ${v.ip}` : ""))))),
  keamanan: (d) => d.baris.length ? tabel([["waktu", "Waktu"], ["jenis", "Jenis"], ["ip", "IP"], ["aksi", "Path atau aksi"], ["ringkasan", "Ringkasan"]], d.baris) : kosong("keamanan"),
  syslog: (d) => d.baris.length ? tabel([["waktu", "Waktu"], ["jenis", "Jenis"], ["vm", "VM"], ["proses", "Proses"], ["pesan", "Pesan"]], d.baris) : kosong("syslog"),
};

const data = {}; // hasil terakhir per panel untuk rentang yang sedang tampil
let rentang = new URLSearchParams(location.search).get("rentang");
if (!RENTANG.includes(rentang)) rentang = "24h";
let batal = null;

function gambar(nama) {
  const wadah = $(`[data-panel="${nama}"]`), d = data[nama];
  if (!d) return wadah.replaceChildren(el("p", { class: "memuat" }, "Memuat..."));
  if (d.galat) return wadah.replaceChildren(el("p", { class: "galat", role: "alert" }, d.galat));
  if (TAMPIL[nama]) return wadah.replaceChildren(TAMPIL[nama](d));
  if (d.seri.every((s) => !s.total)) return wadah.replaceChildren(kosong(nama));
  grafik(wadah, d);
}

function rekap() {
  const angka = (nama, hitung) => (!data[nama] ? "..." : data[nama].galat ? "?" : String(hitung(data[nama])));
  $("#angka-vm").textContent = angka("vm", (d) => `${d.vm.filter((v) => v.online).length}/${d.vm.length}`);
  $("#angka-login").textContent = angka("login", (d) => d.seri[0].total);
  $("#angka-waf").textContent = angka("waf", (d) => d.seri[0].total);
  $("#angka-suara").textContent = angka("suara", (d) => d.seri[0].total);
}

async function muat() {
  batal?.abort();
  batal = new AbortController();
  const { signal } = batal;
  await Promise.all(PANEL.map(async (nama) => {
    try {
      const res = await fetch(`/api/panel/${nama}?rentang=${rentang}`, { signal });
      const isi = await res.json();
      data[nama] = res.ok ? isi : { galat: isi.message };
    } catch (e) {
      if (signal.aborted) return;
      data[nama] = { galat: "Server dashboard tidak menjawab. Pastikan terminal dashboard masih berjalan." };
    }
    if (signal.aborted) return;
    gambar(nama);
    rekap();
  }));
  if (signal.aborted) return;
  const waktu = PANEL.map((n) => data[n]?.diambil).filter(Boolean);
  $("#diperbarui").textContent = waktu.length ? `Diperbarui pukul ${titikDua(jamDetik(Math.min(...waktu)))}` : "Belum ada data yang berhasil dimuat";
  const demo = PANEL.some((n) => data[n]?.demo);
  $("#demo").hidden = !demo;
  $("#sumber").textContent = demo ? "Data contoh" : "law-pemira";
}

function bersihkan() {
  for (const nama of PANEL) { delete data[nama]; gambar(nama); }
  rekap();
}

for (const radio of document.querySelectorAll('[name="rentang"]')) {
  radio.checked = radio.value === rentang;
  radio.addEventListener("change", () => {
    rentang = radio.value;
    history.replaceState(null, "", `?rentang=${rentang}${location.hash}`);
    bersihkan();
    muat();
  });
}

let timer = setInterval(muat, 30e3);
$("#otomatis").addEventListener("change", (e) => {
  clearInterval(timer);
  if (e.target.checked) { muat(); timer = setInterval(muat, 30e3); }
});

const menu = $("#tombol-menu"), sisi = $("#sisi");
const bukaMenu = (buka) => { sisi.classList.toggle("tampil", buka); menu.setAttribute("aria-expanded", buka); };
menu.addEventListener("click", () => bukaMenu(!sisi.classList.contains("tampil")));
sisi.addEventListener("click", (e) => {
  const a = e.target.closest("nav a");
  if (!a) return;
  sisi.querySelector("[aria-current]")?.removeAttribute("aria-current");
  a.setAttribute("aria-current", "true");
  bukaMenu(false);
});

let jedaUkuran;
addEventListener("resize", () => {
  clearTimeout(jedaUkuran);
  jedaUkuran = setTimeout(() => ["login", "waf", "suara"].forEach(gambar), 150);
});

bersihkan();
muat();
