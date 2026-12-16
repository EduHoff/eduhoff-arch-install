#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

# Time Shift
pac timeshift cronie
sudo systemctl enable --now cronie.service

# Bitwarden
if pacman -Qi nodejs >/dev/null 2>&1; then
    sudo pacman --noconfirm -Rdd nodejs
fi
pac bitwarden bitwarden-cli

# ClamAV
pac clamav clamtk
sudo chmod 755 /var/lib/clamav
sudo systemctl stop clamav-freshclam.service 2>/dev/null || true
sudo freshclam
sudo systemctl enable --now clamav-freshclam.service

# KDE Connect
pac kdeconnect sshfs
systemctl is-active --quiet nftables && sudo systemctl restart nftables || true

# lynis
pac lynis
# Note: sudo lynis audit system
# sudo grep -E "suggestion|warning" /var/log/lynis-report.dat

# arch-audit
pac arch-audit

# audit
pac audit
