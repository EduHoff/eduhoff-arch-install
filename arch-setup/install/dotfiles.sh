#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

DOTFILES="$HOME/.dotfiles"
REPO_URL="${EDUHOFF_DOTFILES_URL:-https://github.com/EduHoff/eduhoff-dotfiles.git}"

pac git stow nftables

if [[ ! -d "$DOTFILES/.git" ]]; then
    git clone "$REPO_URL" "$DOTFILES"
fi

stow_pkg() {
    local pkg="$1"
    local pkg_dir="$DOTFILES/$pkg"
    local src rel dst

    while IFS= read -r -d '' src; do
        rel="${src#"$pkg_dir/"}"
        dst="$HOME/$rel"
        if [[ -f "$dst" && ! -L "$dst" ]]; then
            mv "$dst" "${dst}.bak"
        fi
    done < <(find "$pkg_dir" -type f -print0)

    stow -v -R -d "$DOTFILES" -t "$HOME" --no-folding "$pkg"
}

install_sysfile() {
    local rel_path="$1"
    local src="$DOTFILES/_system/$rel_path"
    local dst="/$rel_path"

    if [[ -f "$src" ]]; then
        sudo install -Dm644 "$src" "$dst"
    else
        printf '%s: Missing system file: %s\n' "${0##*/}" "$src" >&2
    fi
}

# Niri
stow_pkg niri

# XFCE
stow_pkg xfce

# Bash
stow_pkg bash

# Tmux
stow_pkg tmux

# XDG
stow_pkg xdg

# Scripts (~/.local/bin)
stow_pkg scripts

# Noctalia
stow_pkg noctalia

# Fuzzel
stow_pkg fuzzel

# GTK (nwg-look)
stow_pkg gtk

# Greetd
install_sysfile etc/greetd/config.toml

# X11 Keyboard (ABNT2)
install_sysfile etc/X11/xorg.conf.d/00-keyboard.conf

# Firewall (nftables)
install_sysfile etc/nftables.conf
if [[ -f /etc/nftables.conf ]]; then
    sudo nft -c -f /etc/nftables.conf
    if ! systemd-detect-virt --chroot >/dev/null 2>&1; then
        sudo systemctl enable nftables.service
        sudo systemctl restart nftables.service
    fi
fi

# Docker
install_sysfile etc/docker/daemon.json

# Gaming sysctl
install_sysfile etc/sysctl.d/80-game-modifications.conf

# Swappiness sysctl
install_sysfile etc/sysctl.d/99-swappiness.conf

# MariaDB
install_sysfile etc/my.cnf.d/server.cnf

# Pacman
install_sysfile etc/pacman.conf
sudo pacman -Syu --noconfirm

# GRUB
# Note: regenerate with "sudo grub-mkconfig -o /boot/grub/grub.cfg" after changes
install_sysfile etc/default/grub
if [[ -f /boot/grub/grub.cfg ]]; then
    sudo grub-mkconfig -o /boot/grub/grub.cfg
fi

if ! systemd-detect-virt --chroot >/dev/null 2>&1; then
    sudo sysctl -e --system >/dev/null || true
fi
