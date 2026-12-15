#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

# Firefox
pac firefox

# Tor
pac torbrowser-launcher

# Librewolf:
pac librewolf

# Vivaldi
pac vivaldi

# Brave Origin
aur brave-origin-bin

# kwrite
pac kwrite

# Emacas
pac emacs
EMACS_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/emacs"
if [[ -d "$EMACS_DIR/.git" ]]; then
    git -C "$EMACS_DIR" pull --ff-only
elif [[ ! -e "$EMACS_DIR" ]]; then
    mkdir -p "$(dirname "$EMACS_DIR")"
    git clone https://github.com/EduHoff/eduhoff-emacs.git "$EMACS_DIR"
fi

# Pandoc-cli
# Note: pandoc book.odt -t plain --wrap=none -o book.org
pac pandoc-cli

# Latex
# Note: C-c C-e
pac texlive-latexrecommended texlive-latexextra texlive-fontsrecommended texlive-plaingeneric texlive-langportuguese

# Libreoffice e Hunspell
pac libreoffice-fresh libreoffice-fresh-pt-br hunspell hunspell-en_us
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


