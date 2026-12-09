#!/bin/bash
set -euo pipefail

[[ $EUID -eq 0 ]] || { printf '%s: Must be run as root\n' "${0##*/}" >&2; exit 1; }

# ISSO TUDO AINDA VAI MUDAR, afinal de contas, O Rust que vai deixar você escolher e injetar as opções aqui dentro (eu acho pelo menos)

HOSTNAME="eduhoff-arch"
USERNAME="eduhoff"

# Timezone
ln -sf /usr/share/zoneinfo/America/Sao_Paulo /etc/localtime
hwclock --systohc

# Locale e teclado
sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen
sed -i 's/^#pt_BR.UTF-8 UTF-8/pt_BR.UTF-8 UTF-8/' /etc/locale.gen
locale-gen

echo "LANG=en_US.UTF-8" > /etc/locale.conf
echo "KEYMAP=br-abnt2" > /etc/vconsole.conf

# Hostname e rede
echo "$HOSTNAME" > /etc/hostname
systemctl enable NetworkManager.service

# SSD trim (sem --now porque systemd não roda como PID 1 no chroot)
systemctl enable fstrim.timer

# Sudo (grupo wheel)
echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 0440 /etc/sudoers.d/10-wheel
visudo -cf /etc/sudoers.d/10-wheel

# Usuário
if ! id "$USERNAME" >/dev/null 2>&1; then
    useradd -m -g users -G wheel -s /bin/bash "$USERNAME"
fi

# Senhas (interativo)
echo "==> Defina a senha do root:"
passwd
echo "==> Defina a senha do usuário $USERNAME:"
passwd "$USERNAME"

# Bootloader (GRUB UEFI + suporte BTRFS)
pacman --needed --noconfirm -S grub efibootmgr btrfs-progs grub-btrfs
grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=Arch --recheck
grub-mkconfig -o /boot/grub/grub.cfg
systemctl enable grub-btrfsd.service
