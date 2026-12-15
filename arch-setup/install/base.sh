#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }

# Mirrors (Brazil)
sudo pacman -Syu --noconfirm reflector
if [[ ! -f /etc/pacman.d/mirrorlist.bak ]]; then
    sudo cp /etc/pacman.d/mirrorlist /etc/pacman.d/mirrorlist.bak
fi
sudo reflector --country Brazil --age 12 --protocol https --sort rate --save /etc/pacman.d/mirrorlist
sudo pacman -Syyu --noconfirm

# Extra pacman utility
pac pacman-contrib

# yay
if ! command -v yay >/dev/null 2>&1; then
    tmp_dir="$(mktemp -d)"
    git clone https://aur.archlinux.org/yay.git "$tmp_dir/yay"
    (cd "$tmp_dir/yay" && makepkg -si --noconfirm)
    rm -rf "$tmp_dir"
fi

# Flatpak
pac flatpak
flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo

# Curl
pac curl

# Wget
pac wget

# SSH
pac openssh
sudo systemctl enable --now sshd

mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"

if [[ ! -f "$HOME/.ssh/id_ed25519" ]]; then
    ssh-keygen -t ed25519 -C "ehcs.business@tutamail.com" -f "$HOME/.ssh/id_ed25519"
fi

# Git
git config --global user.name "EduHoff"
git config --global user.email "ehcs.business@tutamail.com"
git config --global init.defaultBranch main
git config --global push.autoSetupRemote true
git config --global gpg.format ssh
git config --global user.signingkey "$HOME/.ssh/id_ed25519.pub"
git config --global commit.gpgsign true

# GNU Stow
pac stow
if [[ -n "${EDUHOFF_DOTFILES_URL:-}" && ! -d "$HOME/.dotfiles/.git" ]]; then
    git clone "$EDUHOFF_DOTFILES_URL" "$HOME/.dotfiles"
fi

# Arch-install
pac arch-install-scripts
