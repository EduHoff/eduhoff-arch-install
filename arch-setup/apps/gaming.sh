#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Steam
sudo pacman --needed -S steam

# Protonup-qt
yay --needed -S protonup-qt

# Lutris
sudo pacman --needed -S lutris

# Osu Lazer
yay --needed -S osu-lazer-bin

# opentabletdriver
yay --needed -S opentabletdriver
sudo mkinitcpio -P
sudo rmmod wacom hid_uclogic
systemctl --user enable --now opentabletdriver.service
sudo loginctl enable-linger eduhoff #Não lembro porque esse comando é importante ou porque precisa ficar separado

# Prismlauncher (Minecraft)
sudo pacman --needed -S prismlauncher glfw-wayland --needed

# Hytale
# primeiro preciso verificar se o hytale já está intsaldo e o comando manual para instalar um flatpak e depois remover o flatpak para não ficar lixo
curl -LO https://launcher.hytale.com/builds/release/linux/amd64/hytale-launcher-latest.flatpak
flatpak hytale-launcher-latest.flatpak

# Sober (Roblox)
flatpak install flathub org.vinegarhq.Sober

# libresplit
# Note: https://github.com/LibreSplit/LibreSplit-resources
yay -S libresplit-git

# theclicker
yay -S  theclicker
sudo usermod -aG input $USER

# Tinytask
https://github.com/burlone0/TinyTask-Linux
# PRECISO AINDA VERIFICAR COMO EU INSTALEI ISSO E AUTOMATIZAR

# Anki
sudo pacman --needed -S anki

# battle-cats-rolls-git
yay -S battle-cats-rolls-git

# battle-cats-normal-rolls-git
yay -S battle-cats-normal-rolls-git
