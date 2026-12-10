#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }

pac nftables
if [[ -f /etc/nftables.conf ]]; then
    sudo nft -c -f /etc/nftables.conf
fi
sudo systemctl enable --now nftables.service
