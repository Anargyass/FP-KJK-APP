#!/usr/bin/env bash
# Sertifikat TLS PostgreSQL di vm-data, supaya backend bisa memakai sslmode=verify-full.
#
# Masalah yang ditutup: sebelumnya koneksi vm-dmz -> vm-data sudah terenkripsi, tetapi
# backend tidak memeriksa sertifikat server. Pihak yang bisa menyamar jadi 10.10.2.4
# di jaringan dalam bisa menyadap sandi database. Dengan verify-full, backend hanya
# mau bicara dengan server yang sertifikatnya ditandatangani CA milik kita DAN
# berisi alamat IP 10.10.2.4.
#
# Yang dilakukan skrip ini:
#   1. buat CA kecil milik sendiri (ca.crt + ca.key), berlaku 825 hari
#   2. buat sertifikat server PostgreSQL dengan subjectAltName IP:10.10.2.4
#   3. arahkan ssl_cert_file / ssl_key_file ke sertifikat baru, ssl = on, lalu reload
#   4. salin ca.crt ke /tmp/db-ca.crt untuk dibawa ke vm-dmz
#
# Cara jalan (di vm-data):
#   sudo bash setup-db-tls.sh
#
# Setelah itu (lihat docs/HARDENING.md, bagian TLS database):
#   - bawa /tmp/db-ca.crt ke vm-dmz: /opt/pemira/certs/db-ca.crt
#   - di /opt/pemira/.env.prod isi: DB_SSL=sslmode=verify-full&sslrootcert=/certs/db-ca.crt
#   - docker compose ... up -d backend
#   - PINDAHKAN ca.key keluar dari vm-data (simpan offline), lalu hapus dari server.
#
# Aman dijalankan ulang: bila sertifikat server sudah ada, skrip berhenti kecuali FORCE=1.

set -euo pipefail

PG_VER=16
PG_CONF="/etc/postgresql/${PG_VER}/main"
TLS_DIR="${PG_CONF}/tls"
DATA_IP="10.10.2.4"
HARI=825

die()  { echo "GAGAL: $*" >&2; exit 1; }
info() { echo "==> $*"; }

[[ $EUID -eq 0 ]] || die "jalankan dengan sudo: sudo bash setup-db-tls.sh"
[[ -d "$PG_CONF" ]] || die "folder $PG_CONF tidak ada"
command -v openssl >/dev/null || die "openssl belum terpasang"

if [[ -f "${TLS_DIR}/server.crt" && "${FORCE:-0}" != "1" ]]; then
  die "sertifikat sudah ada di ${TLS_DIR}. Jalankan dengan FORCE=1 untuk membuat ulang."
fi

install -d -m 700 -o postgres -g postgres "$TLS_DIR"
cd "$TLS_DIR"
umask 077

info "Buat CA (pemira-db-ca)"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days "$HARI" \
  -subj "/CN=pemira-db-ca" -keyout ca.key -out ca.crt

info "Buat sertifikat server untuk IP ${DATA_IP}"
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -subj "/CN=${DATA_IP}" -keyout server.key -out server.csr
printf "subjectAltName=IP:%s\nextendedKeyUsage=serverAuth\n" "$DATA_IP" > server.ext
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -days "$HARI" -extfile server.ext -out server.crt
rm -f server.csr server.ext

chown postgres:postgres server.crt server.key ca.crt
chmod 600 server.key
chmod 644 server.crt ca.crt

info "Cek rantai sertifikat"
openssl verify -CAfile ca.crt server.crt

info "Arahkan PostgreSQL ke sertifikat baru"
(cd /tmp && runuser -u postgres -- psql -X -v ON_ERROR_STOP=1 \
  -c "ALTER SYSTEM SET ssl = 'on'" \
  -c "ALTER SYSTEM SET ssl_cert_file = '${TLS_DIR}/server.crt'" \
  -c "ALTER SYSTEM SET ssl_key_file = '${TLS_DIR}/server.key'" \
  -c "ALTER SYSTEM SET ssl_min_protocol_version = 'TLSv1.2'" \
  -c "SELECT pg_reload_conf()" >/dev/null)

cp ca.crt /tmp/db-ca.crt
chmod 644 /tmp/db-ca.crt

echo
echo "Selesai."
echo "  Sertifikat server : ${TLS_DIR}/server.crt (SAN IP:${DATA_IP})"
echo "  CA untuk vm-dmz   : /tmp/db-ca.crt  -> salin ke /opt/pemira/certs/db-ca.crt"
echo "  PENTING           : pindahkan ${TLS_DIR}/ca.key keluar dari server, lalu hapus."
