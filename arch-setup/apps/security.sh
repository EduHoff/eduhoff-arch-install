#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Time Shift
sudo pacman --needed -S timeshift cronie
sudo systemctl enable --now cronie.service

# Bitwarden
sudo pacman --needed -S bitwarden bitwarden-cli

# ClamAV
sudo pacman --needed -S clamav clamtk
sudo chmod 755 /var/lib/clamav
sudo systemctl stop clamav-freshclam.service 2>/dev/null
sudo freshclam
sudo systemctl enable --now clamav-freshclam.service

# lynis
sudo pacman -S lynis
# Note: sudo lynis audit system
# sudo grep -E "suggestion|warning" /var/log/lynis-report.dat

# arch-audit
sudo pacman --needed -S arch-audit

# audit
sudo pacman --needed -S audit
