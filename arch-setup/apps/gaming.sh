#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

# Steam
# ver se é possível
pac vulkan-radeon lib32-vulkan-radeon steam

'''
:: There are 13 providers available for lib32-vulkan-driver:
:: Repository multilib
   1) lib32-nvidia-utils
   2) lib32-vulkan-asahi
   3) lib32-vulkan-broadcom
   4) lib32-vulkan-dzn
   5) lib32-vulkan-freedreno
   6) lib32-vulkan-gfxstream
   7) lib32-vulkan-intel
   8) lib32-vulkan-nouveau
   9) lib32-vulkan-panfrost
   10) lib32-vulkan-powervr
   11) lib32-vulkan-radeon
   12) lib32-vulkan-swrast
   13) lib32-vulkan-virtio
'''

# Protonup-qt
aur protonup-qt

# Lutris
pac lutris

# Osu Lazer
aur osu-lazer-bin

# opentabletdriver
aur opentabletdriver
sudo mkinitcpio -P
sudo rmmod wacom hid_uclogic
systemctl --user enable --now opentabletdriver.service
sudo loginctl enable-linger eduhoff #Não lembro porque esse comando é importante ou porque precisa ficar separado

# Prismlauncher (Minecraft)
pac prismlauncher glfw-wayland

# Hytale
# primeiro preciso verificar se o hytale já está intsaldo e o comando manual para instalar um flatpak e depois remover o flatpak para não ficar lixo
curl -LO https://launcher.hytale.com/builds/release/linux/amd64/hytale-launcher-latest.flatpak
fpk hytale-launcher-latest.flatpak

# Sober (Roblox)
fpk install flathub org.vinegarhq.Sober

# libresplit
# Note: https://github.com/LibreSplit/LibreSplit-resources
aur libresplit-git

# theclicker
aur theclicker
sudo usermod -aG input $USER

# Tinytask
https://github.com/burlone0/TinyTask-Linux
# PRECISO AINDA VERIFICAR COMO EU INSTALEI ISSO E AUTOMATIZAR

# Anki
pac anki

# battle-cats-rolls-git
aur battle-cats-rolls-git

# battle-cats-normal-rolls-git
aur battle-cats-normal-rolls-git
