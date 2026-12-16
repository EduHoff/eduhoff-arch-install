#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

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
if ! command -v node >/dev/null 2>&1; then
    pac nodejs
fi
pac nodejs npm

# Java
pac jdk-openjdk maven gradle ant
pac jdk25-openjdk jdk21-openjdk jdk17-openjdk jre8-openjdk
sudo archlinux-java set java-25-openjdk
# pac intellij-idea-oss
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

# Bruno API
fpk com.usebruno.Bruno

# Godot
pac godot

# Ollama
pac ollama
sudo systemctl enable --now ollama.service
aur ollama-lab-bin
#ollama pull qwen2.5-coder:7b
#ollama pull deepseek-r1:8b

# DBeaver
pac dbeaver

# Mariadb
pac mariadb
if [[ ! -d /var/lib/mysql/mysql ]]; then
    sudo mariadb-install-db --user=mysql --basedir=/usr --datadir=/var/lib/mysql
fi
sudo systemctl enable --now mariadb.service

printf '\n==> MariaDB root password (leave empty to keep default unix_socket auth): '
read -rsp '' db_pass
printf '\n'
if [[ -n "$db_pass" ]]; then
    db_pass_escaped="${db_pass//\'/\'\'}"
    sudo mariadb <<EOF
ALTER USER 'root'@'localhost' IDENTIFIED VIA mysql_native_password USING PASSWORD('${db_pass_escaped}');
FLUSH PRIVILEGES;
EOF
    printf 'MariaDB root password updated.\n'
fi
