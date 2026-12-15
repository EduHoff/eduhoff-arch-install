#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

pac qemu-full libvirt virt-manager virtiofsd dnsmasq iptables-nft spice-vdagent
sudo usermod -aG libvirt,kvm "$USER"
sudo systemctl enable --now libvirtd.service
sudo virsh net-autostart default 2>/dev/null || true
sudo virsh net-start default 2>/dev/null || true
