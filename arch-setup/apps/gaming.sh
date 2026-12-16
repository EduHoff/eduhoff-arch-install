#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

# Steam
if ! pacman-conf --repo-list 2>/dev/null | grep -qx 'multilib'; then
    sudo sed -i '/^#\[multilib\]/,/^#Include = \/etc\/pacman.d\/mirrorlist/ s/^#//' /etc/pacman.conf
fi
sudo pacman -Sy --noconfirm

gpu_info="$(lspci -nn 2>/dev/null | grep -iE 'VGA|3D|Display' || true)"
vulkan_pkgs=()
if grep -qiE 'AMD|ATI|Radeon' <<< "$gpu_info"; then
    vulkan_pkgs=(vulkan-radeon lib32-vulkan-radeon)
elif grep -qi 'NVIDIA' <<< "$gpu_info"; then
    vulkan_pkgs=(nvidia-utils lib32-nvidia-utils)
elif grep -qi 'Intel' <<< "$gpu_info"; then
    vulkan_pkgs=(vulkan-intel lib32-vulkan-intel)
elif grep -qi 'Virtio' <<< "$gpu_info"; then
    vulkan_pkgs=(vulkan-virtio lib32-vulkan-virtio vulkan-swrast lib32-vulkan-swrast)
else
    vulkan_pkgs=(vulkan-swrast lib32-vulkan-swrast)
fi
pac "${vulkan_pkgs[@]}" steam

# Protonup-qt
aur protonup-qt

# Lutris
pac lutris

# Osu Lazer
aur osu-lazer-bin

# opentabletdriver
aur opentabletdriver
sudo mkinitcpio -P
sudo modprobe -r wacom hid_uclogic 2>/dev/null || true
sudo loginctl enable-linger "$USER"
systemctl --user enable --now opentabletdriver.service || true

# Prismlauncher (Minecraft)
pac prismlauncher glfw-wayland

# Hytale
if ! flatpak list --app --columns=application 2>/dev/null | grep -qi 'hytale'; then
    (
        tmp_dir="$(mktemp -d)"
        trap 'rm -rf -- "$tmp_dir"' EXIT
        if curl -fsSL -o "$tmp_dir/hytale-launcher-latest.flatpak" \
            "https://launcher.hytale.com/builds/release/linux/amd64/hytale-launcher-latest.flatpak"; then
            sudo flatpak install -y --noninteractive "$tmp_dir/hytale-launcher-latest.flatpak"
        else
            printf 'Warning: Failed to download Hytale launcher.\n' >&2
        fi
    )
fi

# Sober (Roblox)
fpk org.vinegarhq.Sober

# libresplit
# Note: https://github.com/LibreSplit/LibreSplit-resources
aur libresplit-git

# theclicker
aur theclicker
sudo usermod -aG input $USER

# Tinytask
# https://github.com/burlone0/TinyTask-Linux

# Anki
pac anki

# battle-cats-rolls-git
aur battle-cats-rolls-git

# battle-cats-normal-rolls-git
aur battle-cats-normal-rolls-git
