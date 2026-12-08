#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# nftables
sudo pacman --needed -S nftables
sudo systemctl enable --now nftables.service

# baixar dotfiles e colocar os arquivos lá
