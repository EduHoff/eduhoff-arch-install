#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Firefox
sudo pacman --needed -S firefox

# Tor
sudo pacman --needed -S torbrowser-launcher

# Librewolf:
yay --needed -S librewolf-bin

# Vivaldi
pacman --needed -S vivaldi

# Brave Origin
yay --needed -S brave-origin-bin

# kwrite
sudo pacman --needed -S kwrite

# Libreoffice
sudo pacman --needed -S libreoffice-fresh libreoffice-fresh-pt-br
yay --needed -S hunspell-pt-br

# Loupe (images)
sudo pacman --needed -S loupe

# Okular (PDF)
sudo pacman --needed -S okular

# Apostrophe (Markdown)
sudo pacman --needed -S apostrophe

# Qbittorrent
sudo pacman --needed -S qbittorrent

# Gimp
sudo pacman --needed -S gimp

# Krita
sudo pacman --needed -S krita

# Audacity
sudo pacman --needed -S audacity

# Kdenlive
sudo pacman --needed -S kdenlive

# OBS
sudo pacman --needed -S obs-stu

# LMMS
sudo pacman --needed -S lmms

# Calculator
sudo pacman --needed -S qalculate-gtk

# kclock
sudo pacman --needed -S kclock

# Ventoy
yay --needed -S ventoy-bin

# ISO Image Writer
sudo pacman --needed -S isoimagewriter

# GParted
sudo pacman --needed -S gparted

# Hardinfo
sudo pacman --needed -S hardinfo2

# Flatseal
flatpak install flathub com.github.tchx84.Flatseal

# VLC
flatpak install flathub org.videolan.VLC
flatpak install flathub org.videolan.VLC.Plugin.makemkv
flatpak install flathub org.videolan.VLC.Plugin.fdkaac
flatpak install flathub org.videolan.VLC.Plugin.bdj
flatpak install flathub org.videolan.VLC.Plugin.pause_click

# Spotify
flatpak install flathub com.spotify.Client

# Discord
flatpak install flathub com.discordapp.Discord

# Bottlos
flatpak install flathub com.usebottles.bottles


