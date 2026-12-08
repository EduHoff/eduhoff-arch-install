#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Terminal
sudo pacman --needed -S kitty

# Niri
sudo pacman --needed -S niri

# Noctalia
sudo pacman --needed -S noctalia

# Cinnamon Essencial (x11)
sudo pacman --needed -S cinnamon xorg-server xorg-xinit

# File Manager
sudo pacman --needed -S nemo nemo-fileroller nemo-preview file-roller gvfs tumbler  udisks2 ffmpegthumbs
sudo systemctl enable --now udisks2.service

if command -v gsettings >/dev/null 2>&1 && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    gsettings set org.cinnamon.desktop.default-applications.terminal exec 'kitty'
    gsettings set org.gnome.desktop.default-applications.terminal exec 'kitty'
fi

# Display Manager
sudo pacman --needed -S greetd greetd-tuigreet

# NOTA: Essa parte vai ser necessário copiar os dotfiles do ~/.dotfiles
# Certamente esses comandos vão ser modificados

sudo mkdir -p /var/cache/tuigreet
sudo chown greeter:greeter /var/cache/tuigreet
sudo chmod 0755 /var/cache/tuigreet

sudo usermod -aG video,input greeter
sudo systemctl enable --now greetd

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
sudo pacman --needed -S qt5-wayland qt6-wayland --needed

# Xhost
sudo pacman --needed -S xorg-xhost

# XWayland
sudo pacman --needed -S xwayland-satellite

# XDG Desktop Portal
sudo pacman --needed -S xdg-desktop-portal-gnome xdg-desktop-portal-gtk flatpak-xdg-utils xdg-utils

# Brightnessctl
sudo pacman --needed -S wlsunset brightnessctl

# Network
sudo pacman --needed -S networkmanager network-manager-applet

# Bluetooth
sudo pacman --needed -S bluez bluez-utils blueman
sudo systemctl enable --now bluetooth.service

# Lock
sudo pacman --needed -S swaylock

# Screenshot
sudo pacman --needed -S grim slurp satty
sudo pacman --needed -S gnome-screenshot

# Audio
sudo pacman --needed -S pipewire wireplumber pipewire-pulse pipewire-alsa pipewire-jack rtkit pavucontrol
systemctl --user enable --now pipewire.service pipewire-pulse.service wireplumber.service
sudo systemctl enable --now rtkit-daemon.service















