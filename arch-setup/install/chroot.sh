#!/bin/bash
set -euo pipefail

[[ $EUID -eq 0 ]] || { printf '%s: Must be run as root\n' "${0##*/}" >&2; exit 1; }

HOSTNAME="${EDUHOFF_HOST:-eduhoff-arch}"
USERNAME="${EDUHOFF_USER:-eduhoff}"
KEYMAP="${EDUHOFF_KEYMAP:-br-abnt2}"
TIMEZONE="${EDUHOFF_TIMEZONE:-America/Sao_Paulo}"
LOCALE="${EDUHOFF_LOCALE:-en_US.UTF-8}"
PORTABLE="${EDUHOFF_PORTABLE:-false}"
SWAP_MIB="${EDUHOFF_SWAP_MIB:-0}"
USER_PASS="${EDUHOFF_USER_PASS:-}"
ROOT_PASS="${EDUHOFF_ROOT_PASS:-}"

ln -sf "/usr/share/zoneinfo/${TIMEZONE}" /etc/localtime
hwclock --systohc

sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen
sed -i 's/^#pt_BR.UTF-8 UTF-8/pt_BR.UTF-8 UTF-8/' /etc/locale.gen
sed -i "s/^#${LOCALE} UTF-8/${LOCALE} UTF-8/" /etc/locale.gen
locale-gen

echo "LANG=${LOCALE}" > /etc/locale.conf
echo "KEYMAP=${KEYMAP}" > /etc/vconsole.conf

echo "$HOSTNAME" > /etc/hostname
systemctl enable NetworkManager.service
systemctl enable nftables.service

if [[ "$PORTABLE" != "true" ]]; then
    systemctl enable fstrim.timer
fi

echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 0440 /etc/sudoers.d/10-wheel
visudo -cf /etc/sudoers.d/10-wheel

if ! id "$USERNAME" >/dev/null 2>&1; then
    useradd -m -g users -G wheel -s /bin/bash "$USERNAME"
fi

if [[ -n "$ROOT_PASS" ]]; then
    printf 'root:%s\n' "$ROOT_PASS" | chpasswd
else
    echo "==> Defina a senha do root:"
    passwd
fi

if [[ -n "$USER_PASS" ]]; then
    printf '%s:%s\n' "$USERNAME" "$USER_PASS" | chpasswd
else
    echo "==> Defina a senha do usuário $USERNAME:"
    passwd "$USERNAME"
fi

ROOT_FS="$(findmnt -n -o FSTYPE / 2>/dev/null || echo unknown)"
if [[ "$PORTABLE" != "true" && "$SWAP_MIB" -gt 0 && ! -f /swapfile ]]; then
    if [[ "$ROOT_FS" == "btrfs" ]]; then
        pacman --needed --noconfirm -S btrfs-progs
        btrfs filesystem mkswapfile --size "${SWAP_MIB}m" --uuid clear /swapfile
    else
        mkswap -U clear --size "${SWAP_MIB}M" --file /swapfile
    fi
    if ! grep -q '^/swapfile ' /etc/fstab; then
        echo "/swapfile none swap defaults 0 0" >> /etc/fstab
    fi
fi

BOOT_MODE="${EDUHOFF_BOOT_MODE:-auto}"
if [[ "$BOOT_MODE" == "auto" ]]; then
    if [[ -d /sys/firmware/efi/efivars ]]; then
        BOOT_MODE="uefi"
    else
        BOOT_MODE="bios"
    fi
fi

grub_pkgs=(grub)
if [[ "$BOOT_MODE" == "uefi" ]]; then
    grub_pkgs+=(efibootmgr)
fi
if [[ "$ROOT_FS" == "btrfs" ]]; then
    grub_pkgs+=(btrfs-progs grub-btrfs)
fi
pacman --needed --noconfirm -S "${grub_pkgs[@]}"

if [[ "$BOOT_MODE" == "uefi" ]]; then
    if [[ "$PORTABLE" == "true" ]]; then
        grub-install --target=x86_64-efi --efi-directory=/boot/efi --removable --recheck
    else
        grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=Arch --recheck \
            || printf '%s: Warning: failed to register NVRAM entry; relying on UEFI fallback binary\n' "${0##*/}" >&2
        grub-install --target=x86_64-efi --efi-directory=/boot/efi --removable --no-nvram
    fi
else
    BIOS_DISK="${EDUHOFF_BIOS_DISK:-}"
    if [[ -z "$BIOS_DISK" ]]; then
        ROOT_SRC="$(findmnt -n -o SOURCE / | sed 's/\[.*\]//')"
        PARENT_NAME="$(lsblk -no PKNAME "$ROOT_SRC" 2>/dev/null | head -n1 || true)"
        [[ -n "$PARENT_NAME" ]] && BIOS_DISK="/dev/${PARENT_NAME}"
    fi
    [[ -n "$BIOS_DISK" ]] || { printf '%s: Could not determine target disk for BIOS GRUB\n' "${0##*/}" >&2; exit 1; }
    grub-install --target=i386-pc --recheck "$BIOS_DISK"
fi

grub-mkconfig -o /boot/grub/grub.cfg

if [[ "$ROOT_FS" == "btrfs" ]]; then
    systemctl enable grub-btrfsd.service
fi
