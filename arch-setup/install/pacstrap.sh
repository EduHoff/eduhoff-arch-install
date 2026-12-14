#!/bin/bash
set -euo pipefail

[[ $EUID -eq 0 ]] || { printf '%s: Must be run as root\n' "${0##*/}" >&2; exit 1; }

TARGET="/mnt"
CPU="auto"
GPU="auto"
PORTABLE=false

for arg in "$@"; do
    case "$arg" in
        --cpu=*)    CPU="${arg#*=}" ;;
        --gpu=*)    GPU="${arg#*=}" ;;
        --target=*) TARGET="${arg#*=}" ;;
        --portable) CPU="all"; GPU="all"; PORTABLE=true ;;
        *)
            printf 'Usage: %s [--cpu=auto|amd|intel|all] [--gpu=auto|amd|intel|nvidia|all] [--portable] [--target=/mnt]\n' "${0##*/}" >&2
            exit 1
            ;;
    esac
done

if [[ "$CPU" == "auto" ]]; then
    if grep -qi "AuthenticAMD" /proc/cpuinfo; then
        CPU="amd"
    elif grep -qi "GenuineIntel" /proc/cpuinfo; then
        CPU="intel"
    else
        CPU="all"
    fi
fi

if [[ "$GPU" == "auto" ]]; then
    gpu_info="$(lspci -nn 2>/dev/null | grep -iE 'VGA|3D|Display' || true)"
    if grep -qiE 'AMD|ATI|Radeon' <<< "$gpu_info"; then
        GPU="amd"
    elif grep -qi 'Intel' <<< "$gpu_info"; then
        GPU="intel"
    elif grep -qi 'NVIDIA' <<< "$gpu_info"; then
        GPU="nvidia"
    else
        GPU="all"
    fi
fi

pkgs=(
    base
    base-devel
    linux
    linux-lts
    linux-firmware
    networkmanager
    nftables
    nano
    neovim
    git
    sudo
    mesa
    man-db
    less
    bash-completion
)

case "$CPU" in
    amd)   pkgs+=(amd-ucode) ;;
    intel) pkgs+=(intel-ucode) ;;
    all)   pkgs+=(amd-ucode intel-ucode) ;;
    *)     printf 'Invalid CPU option: %s\n' "$CPU" >&2; exit 1 ;;
esac

case "$GPU" in
    amd)    pkgs+=(vulkan-radeon xf86-video-amdgpu) ;;
    intel)  pkgs+=(vulkan-intel intel-media-driver) ;;
    nvidia) pkgs+=(nvidia-open nvidia-utils) ;;
    all)    pkgs+=(xf86-video-amdgpu xf86-video-ati xf86-video-intel xf86-video-nouveau) ;;
    *)      printf 'Invalid GPU option: %s\n' "$GPU" >&2; exit 1 ;;
esac

if [[ "$PORTABLE" == true ]]; then
    pkgs+=(exfatprogs)
fi

printf '==> Target: %s | CPU: %s | GPU: %s | Portable: %s\n' "$TARGET" "$CPU" "$GPU" "$PORTABLE"
pacstrap -K "$TARGET" "${pkgs[@]}"

genfstab -U "$TARGET" >> "$TARGET/etc/fstab"
