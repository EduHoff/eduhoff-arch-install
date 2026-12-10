#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }

# Fastfetch
pac fastfetch

# Man
pac man-db

# Less
pac less

# Clip
pac wl-clipboard xclip

# Compression
pac unzip zip p7zip unrar unarchiver lzop lrzip

# Tree
pac tree

# Htop
pac htop

# Yazi
pac yazi

# Ripgrep
pac ripgrep

# fd
pac fd

# Tmux
pac tmux
aur tmux-continuum-git

# Nano
pac nano

# Neovim
# Note: in case of problem with asm-lsp runs PKG_CONFIG_PATH=/usr/lib/openssl-3/pkgconfig nvim -c "MasonInstall asm-lsp"
pac neovim
pac tree-sitter-cli
NVIM_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/nvim"
if [[ -d "$NVIM_DIR/.git" ]]; then
    git -C "$NVIM_DIR" pull --ff-only
elif [[ ! -e "$NVIM_DIR" ]]; then
    mkdir -p "$(dirname "$NVIM_DIR")"
    git clone https://github.com/EduHoff/eduhoff-neovim.git "$NVIM_DIR"
fi

# Emacas
pac emacs
EMACS_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/emacs"
if [[ -d "$EMACS_DIR/.git" ]]; then
    git -C "$EMACS_DIR" pull --ff-only
elif [[ ! -e "$EMACS_DIR" ]]; then
    mkdir -p "$(dirname "$EMACS_DIR")"
    git clone https://github.com/EduHoff/eduhoff-emacs.git "$EMACS_DIR"
fi

# ydotool
pac ydotool
systemctl --user enable --now ydotool.service
sudo usermod -aG input "$USER"

# Locate
pac plocate

# Partition
pac dosfstools
pac ntfsprogs
pac exfatprogs
pac f2fs-tools
pac mtools btrfs-progs
pac e2fsprogs
pac jfsutils
pac xfsprogs
pac nilfs-utils
#aur hfsprogs

# Makrdown (Neovim)
aur python-grip

# IRC
pac weechat

# Inxi
pac inxi
# Note: inxi -Fz | copy




