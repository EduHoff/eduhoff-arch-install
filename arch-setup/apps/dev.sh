#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

# base-devel
sudo pacman --needed -S base-devel

# C/C++
sudo pacman --needed -S gcc clang make cmake meson ninja bear
#verificar depois se tem mais C/C++ implicito do base-devel

# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo install cargo-cross

# Slint-viwer
cargo install slint-viewer --locked

# Python
sudo pacman --needed -S python python-pip ruff python-pytest python-debugpy
# com certeza está faltando código python acima

# npm
sudo pacman --needed -S nodejs npm

# Java
sudo pacman --needed -S jdk-openjdk maven gradle ant
sudo archlinux-java set java-25-openjdk
# sudo pacman -S intellij-idea-oss
# Note: archlinux-java status

# Dot Net
sudo pacman --needed -S dotnet-sdk

# PHP
sudo pacman --needed -S php

# Go
# sudo pacman --needed -S go gopls delve

# Haskell
# sudo pacman --needed -S ghc cabal-install haskell-language-server

# Ruby
# sudo pacman --needed -S ruby ruby-bundler

# Postman
yay -S postman-bin

# Godot
sudo pacman --needed -S godot

# Ollama
sudo pacman --needed -S ollama
sudo systemctl enable --now ollama.service
yay --needed -S ollama-lab-bin
ollama pull qwen2.5-coder:7b
ollama pull deepseek-r1:8b

# Mariadb

