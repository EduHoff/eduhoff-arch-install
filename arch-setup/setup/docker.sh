#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }

pac docker docker-compose docker-buildx
sudo usermod -aG docker "$USER"
sudo systemctl enable --now docker.service
