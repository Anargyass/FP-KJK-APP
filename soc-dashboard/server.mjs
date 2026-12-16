// Titik masuk: baca konfigurasi, pilih sumber data (demo atau Azure), jalankan di 127.0.0.1.
import { fileURLToPath } from "node:url";
import { buatServer } from "./lib/http.mjs";

try {
  process.loadEnvFile(fileURLToPath(new URL(".env.local", import.meta.url)));
} catch (e) {
  if (e.code !== "ENOENT") throw e;
}

const demo = process.env.DEMO === "1" || process.argv.includes("--demo");
const port = Number(process.env.PORT) || 4500;

let ambil;
if (demo) {
  ambil = (await import("./lib/demo.mjs")).buatPengambilDemo();
} else {
  const workspaceId = process.env.WORKSPACE_ID;
  if (!workspaceId) {
    console.error("WORKSPACE_ID belum diisi. Salin .env.example menjadi .env.local lalu isi, atau coba dulu dengan: npm run demo");
    process.exit(1);
  }
  const { ChainedTokenCredential, AzureCliCredential, InteractiveBrowserCredential } = await import("@azure/identity");
  const opsi = process.env.TENANT_ID ? { tenantId: process.env.TENANT_ID } : {};
  const kredensial = new ChainedTokenCredential(new AzureCliCredential(opsi), new InteractiveBrowserCredential(opsi));
  ambil = (await import("./lib/azure.mjs")).buatPengambilAzure(workspaceId, kredensial);
}

buatServer(ambil, { demo }).listen(port, "127.0.0.1", () => {
  console.log(`Dashboard SOC Pemira: http://127.0.0.1:${port}  (${demo ? "mode demo, data contoh" : "data dari law-pemira"})`);
  console.log("Tekan Ctrl+C untuk berhenti.");
});
