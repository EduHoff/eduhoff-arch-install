#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Fastfetch
sudo pacman --needed -S fastfetch

# Man
sudo pacman --needed -S man-db

# Less
sudo pacman --needed -S less

# Clip
sudo pacman -S --needed wl-clipboard xclip

# Compression
sudo pacman -S --needed unzip zip p7zip unrar unarchiver lzop lrzip

# Tree
sudo pacman --needed -S tree

# Htop
sudo pacman --needed -S htop

# Yazi
sudo pacman --needed -S yazi

# Ripgrep
sudo pacman --needed -S ripgrep

# fd
sudo pacman --needed -S fd

# Tmux
sudo pacman --needed -S tmux
yay --needed -S tmux-continuum-git

# Nano
sudo pacman --needed -S nano

# Neovim
# Note: in case of problem with asm-lsp runs PKG_CONFIG_PATH=/usr/lib/openssl-3/pkgconfig nvim -c "MasonInstall asm-lsp"
sudo pacman --needed -S neovim
sudo pacman --needed -S tree-sitter-cli
git clone https://github.com/EduHoff/eduhoff-neovim.git

# Emacas
sudo pacman --needed -S emacs

# ydotool
sudo pacman --needed -S ydotool
systemctl --user enable --now ydotool.service
sudo usermod -aG input "$USER"

# Locate
sudo pacman --needed -S plocate

# Partition
sudo pacman --needed -S dosfstools
sudo pacman --needed -S ntfsprogs
sudo pacman --needed -S exfatprogs
sudo pacman --needed -S f2fs-tools
sudo pacman --needed -S mtools btrfs-progs
sudo pacman --needed -S e2fsprogs
sudo pacman --needed -S jfsutils
sudo pacman --needed -S xfsprogs
sudo pacman --needed -S nilfs-utils
#yay -S hfsprogs

# Makrdown (Neovim)
yay --needed -S python-grip

# IRC
sudo pacman --needed -S weechat

# Inxi
sudo pacman --needed -S inxi
# Note: inxi -Fz | copy




