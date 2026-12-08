#!/bin/bash


pacstrap -K /mnt base base-devel linux linux-lts linux-firmware amd-ucode networkmanager nano neovim git sudo



pacstrap -K /mnt base base-devel linux linux-lts linux-firmware intel-ucode networkmanager nano neovim git sudo



pacstrap que funciona que eu usava para o pendrive
sudo pacstrap -K /mnt base linux linux-lts linux-firmware amd-ucode intel-ucode networkmanager nano neovim git mesa xf86-video-amdgpu xf86-video-ati xf86-video-intel xf86-video-nouveau exfatprogs sudo


echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 0440 /etc/sudoers.d/10-wheel
visudo -cf /etc/sudoers.d/10-wheel
