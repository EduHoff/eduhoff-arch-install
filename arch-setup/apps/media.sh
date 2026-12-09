#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

# Firefox
pac firefox

# Tor
pac torbrowser-launcher

# Librewolf:
aur librewolf-bin

# Vivaldi
pac vivaldi

# Brave Origin
aur brave-origin-bin

# kwrite
pac kwrite

# Libreoffice
pac libreoffice-fresh libreoffice-fresh-pt-br
aur hunspell-pt-br

# Loupe (images)
pac loupe

# Okular (PDF)
pac okular

# Apostrophe (Markdown)
pac apostrophe

# Qbittorrent
pac qbittorrent

# Gimp
pac gimp

# Krita
pac krita

# Audacity
pac audacity

# Kdenlive
pac kdenlive

# OBS
pac obs-studio

# LMMS
pac lmms

# Calculator
pac qalculate-gtk

# kclock
pac kclock

# Ventoy
aur ventoy-bin

# ISO Image Writer
pac isoimagewriter

# GParted
pac gparted

# Hardinfo
pac hardinfo2

# Flatseal
fpk com.github.tchx84.Flatseal

# VLC
fpk org.videolan.VLC
fpk org.videolan.VLC.Plugin.makemkv
fpk org.videolan.VLC.Plugin.fdkaac
fpk org.videolan.VLC.Plugin.bdj
fpk org.videolan.VLC.Plugin.pause_click

# Spotify
fpk com.spotify.Client

# Discord
fpk com.discordapp.Discord

# Bottlos
fpk com.usebottles.bottles


