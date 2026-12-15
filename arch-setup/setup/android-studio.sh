#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

pac android-tools
aur android-studio

SDK_DIR="$HOME/Android/Sdk"
mkdir -p "$SDK_DIR"

touch "$HOME/.bashrc"
if ! grep -q 'ANDROID_HOME' "$HOME/.bashrc"; then
    cat << 'EOF' >> "$HOME/.bashrc"

export ANDROID_HOME="$HOME/Android/Sdk"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
EOF
fi

SDKMANAGER="$SDK_DIR/cmdline-tools/latest/bin/sdkmanager"
if [[ -x "$SDKMANAGER" ]]; then
    yes | "$SDKMANAGER" --licenses >/dev/null || true
    "$SDKMANAGER" \
        "platform-tools" \
        "platforms;android-35" \
        "build-tools;35.0.0" \
        "cmake;3.22.1" \
        "ndk-bundle"
else
    printf 'Note: Open Android Studio once to install SDK Tools (NDK, CMake, cmdline-tools, API 35) into %s.\n' "$SDK_DIR"
fi
