#!/usr/bin/env bash
# Pasang Docker Engine + plugin compose dari repo apt resmi Docker di vm-dmz (Ubuntu 24.04).
#
# Yang dilakukan (aman dijalankan ulang):
#   1. tambah repo apt resmi Docker dan kuncinya
#   2. pasang docker-ce, docker-compose-plugin, dan plugin buildx
#   3. nyalakan service docker saat boot
#   4. masukkan user yang memanggil sudo ke grup docker
#
# Cara jalan (di vm-dmz):
#   sudo bash setup-docker.sh
# Setelah itu logout lalu login lagi (supaya grup docker berlaku), lalu cek:
#   docker run --rm hello-world
#
# Skrip ini TIDAK mengubah SSH dan TIDAK mengubah firewall.
#
# Catatan keamanan: anggota grup docker setara root di mesin ini.
# Hanya masukkan user yang memang mengelola VM.

set -euo pipefail

die()  { echo "GAGAL: $*" >&2; exit 1; }
info() { echo "==> $*"; }

[[ $EUID -eq 0 ]] || die "jalankan dengan sudo: sudo bash setup-docker.sh"

# shellcheck source=/dev/null
. /etc/os-release
[[ "${ID:-}" == "ubuntu" ]] || die "skrip ini untuk Ubuntu, sistem ini: ${ID:-tidak diketahui}"
CODENAME="${UBUNTU_CODENAME:-${VERSION_CODENAME:-}}"
[[ -n "$CODENAME" ]] || die "nama rilis Ubuntu tidak terbaca dari /etc/os-release"

export DEBIAN_FRONTEND=noninteractive

info "Siapkan kunci dan repo apt Docker (${CODENAME})"
apt-get update -y
apt-get install -y ca-certificates curl
install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod a+r /etc/apt/keyrings/docker.asc

cat > /etc/apt/sources.list.d/docker.sources <<EOF
Types: deb
URIs: https://download.docker.com/linux/ubuntu
Suites: ${CODENAME}
Components: stable
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/docker.asc
EOF

info "Pasang Docker Engine dan plugin compose"
apt-get update -y
apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin

info "Nyalakan Docker saat boot"
systemctl enable --now docker

if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != "root" ]]; then
  info "Masukkan ${SUDO_USER} ke grup docker"
  usermod -aG docker "$SUDO_USER"
else
  echo "Catatan: tidak ada user sudo yang terdeteksi. Tambahkan user manual: sudo usermod -aG docker <user>"
fi

info "Cek versi"
docker --version
docker compose version
echo
info "Selesai. Logout lalu login lagi, lalu jalankan: docker run --rm hello-world"
