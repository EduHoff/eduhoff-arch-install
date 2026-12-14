#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }

virt="$(systemd-detect-virt --vm 2>/dev/null || true)"
printf '==> Detected VM environment: %s\n' "${virt:-none}"

case "$virt" in
    oracle)
        pac virtualbox-guest-utils
        sudo systemctl enable --now vboxservice.service
        sudo usermod -aG vboxsf "$USER"
        ;;
    vmware)
        pac open-vm-tools xf86-video-vmware gtkmm3
        sudo systemctl enable --now vmtoolsd.service vmware-vmblock-fuse.service
        ;;
    kvm|qemu)
        pac qemu-guest-agent spice-vdagent xf86-video-qxl xorg-xrandr vulkan-virtio

        sudo systemctl enable qemu-guest-agent.service
        sudo systemctl start qemu-guest-agent.service 2>/dev/null || true

        sudo systemctl start spice-vdagentd.socket 2>/dev/null || true
        sudo udevadm trigger --subsystem-match=virtio-ports 2>/dev/null || true

        systemctl --user start spice-vdagent.service 2>/dev/null || true
        ;;
    ""|none)
        printf '==> Not running inside a VM. Skipping guest tools.\n'
        exit 0
        ;;
    *)
        printf '==> Unsupported VM environment (%s). Skipping guest tools.\n' "$virt"
        exit 0
        ;;
esac

printf '==> VM guest tools installed. Reboot or re-login to activate clipboard and display auto-resize.\n'
