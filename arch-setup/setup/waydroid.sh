#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

pac waydroid

if [[ ! -f /var/lib/waydroid/waydroid.cfg ]]; then
    sudo waydroid init -s GAPPS
fi

sudo systemctl enable --now waydroid-container.service
sleep 2
waydroid prop set persist.waydroid.multi_windows true || true
sudo systemctl restart waydroid-container.service

# Note: https://www.google.com/android/uncertified
# sudo waydroid shell -- sh -c "sqlite3 /data/data/*/*/gservices.db 'select value from main where name = \"android_id\";'"
