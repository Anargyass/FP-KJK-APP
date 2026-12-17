#!/usr/bin/env bash
# Pasang PostgreSQL 16 di vm-data (Ubuntu 24.04), tanpa Docker.
#
# Yang dilakukan skrip ini (aman dijalankan ulang):
#   1. pasang paket postgresql (versi 16 bawaan Ubuntu 24.04) dan nyalakan saat boot
#   2. listen hanya di localhost dan 10.10.2.4 (IP vm-data)
#   3. pg_hba: hanya vm-dmz (10.10.1.4) yang boleh masuk ke database pemira,
#      hanya dengan role pemira_app dan pemira_migrate, metode scram-sha-256
#   4. buat role dan database, dengan hak yang sama seperti deploy/db/00-roles.sh
#
# Cara jalan (di vm-data, dengan user yang punya sudo):
#   sudo bash setup-postgres.sh
# Skrip meminta dua sandi lewat prompt (tidak tampil di layar).
# Sandi TIDAK pernah ditulis ke file mana pun.
#
# Aturan sandi: minimal 16 karakter, hanya huruf, angka, '-' dan '_'.
# Alasannya: sandi ini masuk ke DATABASE_URL di .env.prod, dan karakter lain
# (@ : / ? #) merusak alamat koneksi.
#
# Catatan: skrip ini tidak mengubah firewall (ufw) dan tidak menyentuh SSH.
# Pembatasan jaringan utama ada di NSG Azure (lihat docs/DEPLOY-AZURE.md).

set -euo pipefail

PG_VER=16
PG_CONF="/etc/postgresql/${PG_VER}/main"
HBA="${PG_CONF}/pg_hba.conf"
DB_NAME="${DB_NAME:-pemira}"
DMZ_IP="10.10.1.4"
DATA_IP="10.10.2.4"
TAG_AWAL="# BEGIN pemira-setup"
TAG_AKHIR="# END pemira-setup"

die()  { echo "GAGAL: $*" >&2; exit 1; }
info() { echo "==> $*"; }

[[ $EUID -eq 0 ]] || die "jalankan dengan sudo: sudo bash setup-postgres.sh"
[[ "$DB_NAME" =~ ^[a-z_][a-z0-9_]*$ ]] || die "DB_NAME tidak valid (huruf kecil, angka, _)"

# Membaca sandi dari prompt bila variabel environment belum diisi.
ambil_sandi() {
  local nama="$1" label="$2" nilai
  if [[ -z "${!nama:-}" ]]; then
    [[ -t 0 ]] || die "$nama kosong dan tidak ada terminal untuk prompt"
    read -rs -p "Sandi untuk ${label} (min. 16, huruf/angka/-/_): " nilai
    echo
    printf -v "$nama" '%s' "$nilai"
  fi
  [[ "${!nama}" =~ ^[A-Za-z0-9_-]{16,}$ ]] \
    || die "$nama tidak valid: min. 16 karakter, hanya huruf, angka, - dan _"
}

ambil_sandi DB_MIGRATE_PASSWORD "pemira_migrate"
ambil_sandi DB_APP_PASSWORD "pemira_app"

# runuser menjalankan psql sebagai OS user postgres, jadi login lewat socket lokal
# (peer). Tidak perlu sandi superuser. Pindah ke /tmp supaya psql tidak
# mengeluh soal folder kerja milik root.
psql_admin() { (cd /tmp && runuser -u postgres -- psql -X "$@"); }

info "Pasang PostgreSQL ${PG_VER} (paket bawaan Ubuntu)"
export DEBIAN_FRONTEND=noninteractive
apt-get update -y
apt-get install -y postgresql
[[ -d "$PG_CONF" ]] || die "folder $PG_CONF tidak ada; versi yang terpasang bukan ${PG_VER}"
systemctl enable --now postgresql

info "Atur listen_addresses"
WANT_LISTEN="localhost,${DATA_IP}"
NOW_LISTEN="$(psql_admin -tAc "SHOW listen_addresses")"
RESTART_PERLU=0
if [[ "$NOW_LISTEN" != "$WANT_LISTEN" ]]; then
  psql_admin -v ON_ERROR_STOP=1 -c "ALTER SYSTEM SET listen_addresses = '${WANT_LISTEN}'"
  RESTART_PERLU=1
fi

info "Atur pg_hba.conf (hanya ${DMZ_IP} ke ${DB_NAME}, dua role)"
[[ -f "${HBA}.bak-pemira" ]] || cp -p "$HBA" "${HBA}.bak-pemira"
TMP="$(mktemp)"
# Buang blok lama milik skrip ini (kalau ada), lalu tulis ulang blok yang sama.
awk -v awal="$TAG_AWAL" -v akhir="$TAG_AKHIR" \
  '$0 == awal { skip = 1 } !skip { print } $0 == akhir { skip = 0 }' "$HBA" > "$TMP"
cat >> "$TMP" <<EOF
${TAG_AWAL}
# Hanya vm-dmz (${DMZ_IP}) yang boleh masuk ke database ${DB_NAME}, hanya dua role ini,
# dan hanya lewat koneksi terenkripsi (hostssl). Sertifikat: setup-db-tls.sh.
hostssl ${DB_NAME}    pemira_app      ${DMZ_IP}/32    scram-sha-256
hostssl ${DB_NAME}    pemira_migrate  ${DMZ_IP}/32    scram-sha-256
${TAG_AKHIR}
EOF
cat "$TMP" > "$HBA"   # isi ditimpa, kepemilikan file tetap milik postgres
rm -f "$TMP"

if [[ $RESTART_PERLU -eq 1 ]]; then
  info "Restart PostgreSQL (listen_addresses berubah)"
  systemctl restart postgresql
else
  info "Muat ulang konfigurasi"
  psql_admin -c "SELECT pg_reload_conf()" >/dev/null
fi

info "Buat role dan database (idempoten, sama seperti deploy/db/00-roles.sh)"
psql_admin -v ON_ERROR_STOP=1 \
  -v dbname="$DB_NAME" \
  -v pw_migrate="$DB_MIGRATE_PASSWORD" \
  -v pw_app="$DB_APP_PASSWORD" <<'EOSQL'
-- Role dibuat hanya jika belum ada, lalu sandi dan atribut disamakan dengan env.
SELECT format('CREATE ROLE pemira_migrate LOGIN PASSWORD %L NOSUPERUSER NOCREATEDB NOCREATEROLE', :'pw_migrate')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pemira_migrate') \gexec
ALTER ROLE pemira_migrate WITH LOGIN PASSWORD :'pw_migrate' NOSUPERUSER NOCREATEDB NOCREATEROLE;

SELECT format('CREATE ROLE pemira_app LOGIN PASSWORD %L NOSUPERUSER NOCREATEDB NOCREATEROLE', :'pw_app')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pemira_app') \gexec
ALTER ROLE pemira_app WITH LOGIN PASSWORD :'pw_app' NOSUPERUSER NOCREATEDB NOCREATEROLE;

SELECT format('CREATE DATABASE %I', :'dbname')
WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = :'dbname') \gexec
EOSQL

# Hak di dalam database (sama dengan 00-roles.sh).
psql_admin -v ON_ERROR_STOP=1 -v dbname="$DB_NAME" --dbname "$DB_NAME" <<'EOSQL'
REVOKE ALL ON DATABASE :"dbname" FROM PUBLIC;
GRANT CONNECT ON DATABASE :"dbname" TO pemira_migrate, pemira_app;
ALTER SCHEMA public OWNER TO pemira_migrate;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO pemira_app;
EOSQL

info "Cek hasil"
ss -ltn | grep -q ":5432 " || die "PostgreSQL tidak mendengarkan di port 5432"
echo "Listen      : $(psql_admin -tAc "SHOW listen_addresses")"
echo "Role        : $(psql_admin -tAc "SELECT string_agg(rolname, ', ' ORDER BY rolname) FROM pg_roles WHERE rolname LIKE 'pemira%'")"
echo "Aturan HBA  :"
sed -n "/^${TAG_AWAL}/,/^${TAG_AKHIR}/p" "$HBA"
echo "Autostart   : $(systemctl is-enabled postgresql)"
echo
info "Selesai. Uji dari vm-dmz (setelah Docker terpasang): lihat docs/DEPLOY-AZURE.md, bagian cek koneksi."
