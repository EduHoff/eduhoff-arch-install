#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

# Terminal
pac kitty

# Niri
pac niri

# Noctalia
pac noctalia

# XFCE Essencial (x11)
pac xfce4 xorg-server xorg-xinit

# File Manager (Thunar)
pac thunar thunar-archive-plugin thunar-volman file-roller gvfs gvfs-mtp tumbler ffmpegthumbnailer udisks2
sudo systemctl enable --now udisks2.service

# Display Manager
pac greetd greetd-tuigreet

sudo mkdir -p /var/cache/tuigreet
sudo chown greeter:greeter /var/cache/tuigreet
sudo chmod 0755 /var/cache/tuigreet

sudo usermod -aG video,input greeter
sudo systemctl enable greetd

# App Launcher
pac wofi

# Text Font
pac noto-fonts
pac ttf-dejavu
pac ttf-jetbrains-mono-nerd
pac ttf-font-awesome
pac ttf-liberation
pac noto-fonts-cjk
pac adobe-source-han-sans-otc-fonts
pac adobe-source-han-serif-otc-fonts
pac noto-fonts-emoji
aur ttf-ms-aptos-core

# Home Folder
# Note: the command "xdg-user-dirs-update" creates directories in the home folder
pac xdg-user-dirs

# Theming (GTK)
pac nwg-look gsettings-desktop-schemas

if command -v gsettings >/dev/null 2>&1 && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    schemas="$(gsettings list-schemas 2>/dev/null || true)"
    if grep -qx 'org.gnome.desktop.interface' <<< "$schemas"; then
        gsettings set org.gnome.desktop.interface gtk-theme 'Adwaita-dark'
        gsettings set org.gnome.desktop.interface color-scheme 'prefer-dark'
    fi
    if grep -qx 'org.gnome.desktop.default-applications.terminal' <<< "$schemas"; then
        gsettings set org.gnome.desktop.default-applications.terminal exec 'kitty'
    fi
fi

mkdir -p "$HOME/.config/xfce4"
printf 'TerminalEmulator=kitty\n' > "$HOME/.config/xfce4/helpers.rc"

# Qt Wayland Support
pac qt5-wayland qt6-wayland

# Xhost
pac xorg-xhost

# XWayland
pac xwayland-satellite

# XDG Desktop Portal
pac xdg-desktop-portal-gnome xdg-desktop-portal-gtk flatpak-xdg-utils xdg-utils

# Brightnessctl
pac wlsunset brightnessctl

# Network
pac networkmanager network-manager-applet

# Bluetooth
pac bluez bluez-utils blueman
sudo systemctl enable --now bluetooth.service

# Lock
pac swaylock

# Screenshot
pac grim slurp satty
pac xfce4-screenshooter

# Audio
if pacman -Qi jack2 >/dev/null 2>&1; then
    sudo pacman --noconfirm -Rdd jack2
fi

pac pipewire wireplumber pipewire-pulse pipewire-alsa pipewire-jack rtkit pavucontrol
systemctl --user enable --now pipewire.service pipewire-pulse.service wireplumber.service
sudo systemctl enable --now rtkit-daemon.service
