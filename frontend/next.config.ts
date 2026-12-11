import type { NextConfig } from "next";
import { PHASE_DEVELOPMENT_SERVER } from "next/constants";

export default function config(phase: string): NextConfig {
  const dev = phase === PHASE_DEVELOPMENT_SERVER;

  // Hanya boleh memuat apa pun dari origin sendiri (termasuk font).
  // 'unsafe-inline' diperlukan skrip bawaan Next.js; 'unsafe-eval' hanya untuk `next dev`.
  const csp = [
    "default-src 'self'",
    `script-src 'self' 'unsafe-inline'${dev ? " 'unsafe-eval'" : ""}`,
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data:",
    "font-src 'self'",
    "connect-src 'self'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
  ].join("; ");

  return {
    // Dipakai Dockerfile. Di Windows tidak dinyalakan karena butuh izin symlink.
    output: process.env.DOCKER_BUILD ? "standalone" : undefined,
    poweredByHeader: false,
    agentRules: false, // jangan buat file AGENTS.md otomatis
    headers: async () => [
      { source: "/:path*", headers: [{ key: "Content-Security-Policy", value: csp }] },
    ],
    // `next dev` tidak lewat Nginx, jadi /api diteruskan ke mock lokal.
    rewrites: async () =>
      dev ? [{ source: "/api/:path*", destination: "http://127.0.0.1:4010/api/:path*" }] : [],
  };
}
