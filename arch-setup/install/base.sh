#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# Extra pacman utility
sudo pacman --needed -S pacman-contrib

# yay
git clone https://aur.archlinux.org/yay.git
cd yay && makepkg -si
cd .. && rm -rf yay

# Flatpak
sudo pacman --needed -S flatpak

# Git
sudo pacman --needed -S git
ssh-keygen -t ed25519 -C "ehcs.business@tutamail.com" -f ~/.ssh/id_ed25519 # Verificar se já existi
git config --global user.name "EduHoff" && git config --global user.email ehcs.business@tutamail.com && git config --global init.default branch main
git config --global push.autoSetupRemote true
git config --global gpg.format ssh && git config --global user.signingkey ~/.ssh/id_ed25519.pub && git config --global commit.gpgsign true

# Curl
sudo pacman --needed -S curl

# Wget
sudo pacman --needed -S wget

# SSH
sudo pacman --needed -S openssh
sudo systemctl enable --now sshd

# Mirrors
sudo pacman --needed -S reflector
sudo cp /etc/pacman.d/mirrorlist /etc/pacman.d/mirrorlist.bak
sudo reflector --country Brazil --age 12 --protocol https --sort rate --save /etc/pacman.d/mirrorlist

# GNU Stow
sudo pacman -S stow
mkdir -p ~/.dotfiles/
git clone https://github.com/EduHoff/eduhoff-dotfiles.git

# Arch-install
sudo pacman --needed -S arch-install-scripts


