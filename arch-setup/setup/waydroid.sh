#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }

pac waydroid
sudo waydroid init -s GAPPS
sudo systemctl enable --now waydroid-container.service
waydroid prop set persist.waydroid.multi_windows true
sudo systemctl restart waydroid-container.service

# Note: https://www.google.com/android/uncertified
# sudo waydroid shell -- sh -c "sqlite3 /data/data/*/*/gservices.db 'select value from main where name = \"android_id\";'"

