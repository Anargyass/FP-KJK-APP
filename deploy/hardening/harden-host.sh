#!/usr/bin/env bash
# Hardening host & deteksi intrusi dasar (SSH + auditd) untuk vm-dmz dan vm-data (Ubuntu 24.04).
#
# Yang dilakukan skrip ini (idempoten, aman dijalankan ulang):
#   1. Hardening SSH lewat /etc/ssh/sshd_config.d/00-pemira-hardening.conf:
#      - PermitRootLogin no
#      - PasswordAuthentication no
#      - KbdInteractiveAuthentication no
#      - PubkeyAuthentication yes
#      - MaxAuthTries 3
#   2. Pasang auditd + audispd-plugins, aktifkan saat boot, dan aktifkan audisp-syslog
#      (/etc/audit/plugins.d/syslog.conf -> active = yes) agar log masuk Syslog
#   3. Pasang aturan auditd permanen di /etc/audit/rules.d/99-pemira-audit.rules:
#      - key cron_mod      : pantau perubahan /etc/crontab, /etc/cron.*, /var/spool/cron/crontabs
#      - key tool_download : pantau eksekusi /usr/bin/curl dan /usr/bin/wget di host
#
# Cara jalan (di vm-dmz atau vm-data, dengan user yang punya sudo):
#   sudo bash harden-host.sh
#
# Catatan penting:
#   - Skrip ini TIDAK menyentuh PostgreSQL, Docker, .env.prod, maupun aturan firewall (ufw/NSG).
#   - Pembatasan koneksi keluar (egress / NSG outbound) dipasang paling terakhir
#     setelah pemasangan Azure Monitor Agent (Anggota E) dan update OS selesai.
#   - Pastikan kunci SSH anggota tim sudah ada di ~/.ssh/authorized_keys sebelum menjalankan.

set -euo pipefail

SSH_CONF="/etc/ssh/sshd_config.d/00-pemira-hardening.conf"
AUDIT_RULES="/etc/audit/rules.d/99-pemira-audit.rules"
AUDISP_SYSLOG="/etc/audit/plugins.d/syslog.conf"

die()  { echo "GAGAL: $*" >&2; exit 1; }
info() { echo "==> $*"; }

[[ $EUID -eq 0 ]] || die "jalankan dengan sudo: sudo bash harden-host.sh"

# shellcheck source=/dev/null
. /etc/os-release
[[ "${ID:-}" == "ubuntu" ]] || die "skrip ini untuk Ubuntu, sistem ini: ${ID:-tidak diketahui}"

# Pengaman: pastikan user non-root yang menjalankan sudo sudah punya authorized_keys
# supaya mematikan login password tidak mengunci akses SSH ke VM.
TARGET_USER="${SUDO_USER:-azureuser}"
TARGET_HOME="$(getent passwd "$TARGET_USER" | cut -d: -f6 || true)"
AUTH_KEYS="${TARGET_HOME}/.ssh/authorized_keys"
[[ -n "$TARGET_HOME" && -s "$AUTH_KEYS" ]] \
  || die "file $AUTH_KEYS tidak ditemukan atau kosong; daftarkan kunci SSH dulu sebelum hardening"

info "1/4 Hardening konfigurasi SSH (${SSH_CONF})"
cat > "$SSH_CONF" <<'EOF'
PermitRootLogin no
PasswordAuthentication no
KbdInteractiveAuthentication no
PubkeyAuthentication yes
MaxAuthTries 3
EOF
chmod 0644 "$SSH_CONF"

sshd -t || die "konfigurasi sshd tidak valid; periksa $SSH_CONF"
systemctl reload ssh || systemctl restart ssh
info "SSH berhasil dimuat ulang"

info "2/4 Pasang dan aktifkan auditd + audispd-plugins"
export DEBIAN_FRONTEND=noninteractive
apt-get update -y
apt-get install -y auditd audispd-plugins
systemctl enable --now auditd

info "3/4 Pasang aturan auditd permanen (${AUDIT_RULES})"
cat > "$AUDIT_RULES" <<'EOF'
# Kartu: New cron job - pantau perubahan cron di sistem & user
-w /etc/crontab -p wa -k cron_mod
-w /etc/cron.d -p wa -k cron_mod
-w /etc/cron.daily -p wa -k cron_mod
-w /etc/cron.hourly -p wa -k cron_mod
-w /etc/cron.weekly -p wa -k cron_mod
-w /etc/cron.monthly -p wa -k cron_mod
-w /var/spool/cron/crontabs -p wa -k cron_mod

# Kartu: Tool download - pantau eksekusi curl dan wget di host
-w /usr/bin/curl -p x -k tool_download
-w /usr/bin/wget -p x -k tool_download
EOF
chmod 0640 "$AUDIT_RULES"

augenrules --load

info "4/4 Aktifkan audisp-syslog agar log auditd diteruskan ke Syslog (${AUDISP_SYSLOG})"
[[ -f "$AUDISP_SYSLOG" ]] || die "berkas $AUDISP_SYSLOG tidak ditemukan (pastikan audispd-plugins terpasang)"
sed -i 's/^active[[:space:]]*=.*/active = yes/' "$AUDISP_SYSLOG"
# Ubuntu 24.04 memasang RefuseManualStop=yes pada auditd.service; gunakan service restart.
service auditd restart
sleep 2

info "Ringkasan hasil verifikasi ($(hostname))"
echo "--- SSH efektif ---"
sshd -T | grep -E 'permitrootlogin|passwordauthentication|kbdinteractiveauthentication|pubkeyauthentication|maxauthtries'
echo "--- Status layanan ---"
echo "auditd     : $(systemctl is-active auditd)"
if systemctl list-unit-files postgresql.service >/dev/null 2>&1 && systemctl is-enabled postgresql >/dev/null 2>&1; then
  echo "postgresql : $(systemctl is-active postgresql)"
fi
echo "--- audisp-syslog ---"
grep -E '^(active|path|args)' "$AUDISP_SYSLOG"
echo "--- Aturan auditd aktif ---"
auditctl -l
echo
info "Selesai. Lanjutkan pengujian sesuai docs/HARDENING.md (jangan tutup sesi SSH lama sebelum tes login baru berhasil)."
