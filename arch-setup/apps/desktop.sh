#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Niri
sudo pacman --needed -S niri

# Terminal
sudo pacman --needed -S kitty

# Noctalia
sudo pacman --needed -S noctalia

# App Launcher
sudo pacman --needed -S wofi

# Text Font
sudo pacman --needed -S noto-fonts
sudo pacman --needed -S ttf-dejavu
sudo pacman --needed -S ttf-jetbrains-mono-nerd
sudo pacman --needed -S ttf-font-awesome
sudo pacman --needed -S ttf-liberation
sudo pacman --needed -S noto-fonts-cjk
sudo pacman --needed -S adobe-source-han-sans-otc-fonts
sudo pacman --needed -S adobe-source-han-serif-otc-fonts
sudo pacman --needed -S noto-fonts-emoji
yay -S ttf-ms-aptos-core

# Home Folder
# Note: the command "xdg-user-dirs-update" creates directories in the home folder
sudo pacman --needed -S xdg-user-dirs

# Theming (GTK)
sudo pacman --needed -S nwg-look

# Qt Wayland Support
sudo pacman -S qt5-wayland qt6-wayland --needed

# XWayland
sudo pacman --needed -S xwayland-satellite

# XDG Desktop Portal
sudo pacman --needed -S xdg-desktop-portal-gnome xdg-desktop-portal-gtk flatpak-xdg-utils xdg-utils


# Cinnamon Essencial (x11)
sudo pacman --needed -S cinnamon xorg-server xorg-xinit

# File Manager
sudo pacman --needed -S nemo nemo-fileroller nemo-preview file-roller gvfs tumbler  udisks2 ffmpegthumbs
sudo systemctl enable --now udisks2.service

if command -v gsettings >/dev/null 2>&1 && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    gsettings set org.cinnamon.desktop.default-applications.terminal exec 'kitty'
    gsettings set org.gnome.desktop.default-applications.terminal exec 'kitty'
fi
