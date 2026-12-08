#!/bin/bash

# yay
sudo pacman -S --needed base-devel git
git clone https://aur.archlinux.org/yay.git
cd yay && makepkg -si
cd .. && rm -rf yay

# flatpak
sudo pacman -S flatpak
