#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }

# base-devel
pac base-devel

# C/C++
pac gcc clang make cmake meson ninja bear
#verificar depois se tem mais C/C++ implicito do base-devel

# Rust
pac rustup
rustup default stable
rustup component add rust-analyzer
cargo install cargo-cross
rustup target add aarch64-linux-android
rustup target add x86_64-apple-darwin
rustup target add aarch64-apple-darwin

# Slint-viwer
cargo install slint-viewer --locked

# Python
pac python python-pip ruff python-pytest python-debugpy
# com certeza está faltando código python acima

# npm
pac nodejs npm

# Java
pac jdk-openjdk maven gradle ant
sudo archlinux-java set java-25-openjdk
# sudo pacman -S intellij-idea-oss
# Note: archlinux-java status

# Dot Net
pac dotnet-sdk

# PHP
pac php

# Go
# pac go gopls delve

# Haskell
# pac ghc cabal-install haskell-language-server

# Ruby
# pac ruby ruby-bundler

# Postman
yay -S postman-bin

# Godot
pac godot

# Ollama
pac ollama
sudo systemctl enable --now ollama.service
aur ollama-lab-bin
ollama pull qwen2.5-coder:7b
ollama pull deepseek-r1:8b

# Mariadb

