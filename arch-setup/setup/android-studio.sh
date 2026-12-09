#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

aur() { yay --needed --noconfirm -S "$@"; }

aur android-studio

#SDK Tools:
#NDK (Side by side)
#CMake
#Android SDK Command-line Tools

#Android API 35 (VanillaIceCream / Android 15)
#/home/eduhoff/Android/Sdk
