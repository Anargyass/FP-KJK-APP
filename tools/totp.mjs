#!/usr/bin/env node
// Pembuat kode MFA (TOTP, RFC 6238) untuk demo lokal Pemira.
// Pakai:
//   node tools/totp.mjs                 -> tempel URI otpauth://... atau secret base32, Enter
//   echo "<uri>" | node tools/totp.mjs  -> baca dari stdin
// Opsi: --next  cetak juga kode periode berikutnya (berguna bila sisa waktu < 5 detik).
// Secret TIDAK disimpan di mana pun. Jangan menaruh secret di file repo.
import { createHmac } from 'node:crypto';
import { createInterface } from 'node:readline';

const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

function ambilSecret(input) {
  const teks = input.trim();
  if (teks.startsWith('otpauth://')) {
    const secret = new URL(teks).searchParams.get('secret');
    if (!secret) throw new Error('URI tidak punya parameter secret');
    return secret;
  }
  return teks;
}

function base32Ke(buffer) {
  let bits = '';
  for (const c of buffer.replace(/[\s=]/g, '').toUpperCase()) {
    const i = BASE32.indexOf(c);
    if (i < 0) throw new Error(`karakter base32 tidak valid: ${c}`);
    bits += i.toString(2).padStart(5, '0');
  }
  return Buffer.from((bits.match(/.{8}/g) ?? []).map((b) => parseInt(b, 2)));
}

function kode(key, periode) {
  const ctr = Buffer.alloc(8);
  ctr.writeBigUInt64BE(BigInt(periode));
  const h = createHmac('sha1', key).update(ctr).digest();
  const o = h[h.length - 1] & 15;
  return String((h.readUInt32BE(o) & 0x7fffffff) % 1e6).padStart(6, '0');
}

async function bacaInput() {
  if (!process.stdin.isTTY) {
    let data = '';
    for await (const potong of process.stdin) data += potong;
    return data;
  }
  const rl = createInterface({ input: process.stdin, output: process.stderr });
  const jawab = await new Promise((r) => rl.question('Tempel URI otpauth:// atau secret: ', r));
  rl.close();
  return jawab;
}

try {
  const key = base32Ke(ambilSecret(await bacaInput()));
  const detik = Math.floor(Date.now() / 1000);
  const periode = Math.floor(detik / 30);
  console.log(`${kode(key, periode)}  (berlaku ${30 - (detik % 30)} detik lagi)`);
  if (process.argv.includes('--next')) console.log(`${kode(key, periode + 1)}  (periode berikutnya)`);
} catch (e) {
  console.error(`Gagal: ${e.message}`);
  process.exit(1);
}
