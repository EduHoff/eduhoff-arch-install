#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

virt="$(systemd-detect-virt --vm 2>/dev/null || true)"
printf '==> Detected VM environment: %s\n' "${virt:-none}"

case "$virt" in
    oracle)
        pac virtualbox-guest-utils
        sudo systemctl enable --now vboxservice.service
        sudo usermod -aG vboxsf "$USER"
        ;;
    vmware)
        pac open-vm-tools xf86-video-vmware gtkmm3
        sudo systemctl enable --now vmtoolsd.service vmware-vmblock-fuse.service
        ;;
    kvm|qemu)
        pac qemu-guest-agent spice-vdagent xf86-video-qxl xorg-xrandr vulkan-virtio \
            wl-clipboard xclip xwayland-satellite

        sudo systemctl enable qemu-guest-agent.service
        sudo systemctl start qemu-guest-agent.service 2>/dev/null || true

        sudo systemctl start spice-vdagentd.socket 2>/dev/null || true
        sudo udevadm trigger --subsystem-match=virtio-ports 2>/dev/null || true

        mkdir -p "$HOME/.local/bin" "$HOME/.config/systemd/user"

        cat <<'EOF' > "$HOME/.local/bin/spice-wl-clip"
#!/bin/bash
set -euo pipefail

[[ -n "${WAYLAND_DISPLAY:-}" && -n "${DISPLAY:-}" ]] || exit 1

pkill -u "$USER" -x spice-vdagent 2>/dev/null || true
GDK_BACKEND=x11 WAYLAND_DISPLAY="" /usr/bin/spice-vdagent -x &
vd_pid=$!
trap 'kill "$vd_pid" 2>/dev/null || true' EXIT

last=""
while kill -0 "$vd_pid" 2>/dev/null; do
    x="$(xclip -o -selection clipboard -t UTF8_STRING 2>/dev/null || xclip -o -selection clipboard 2>/dev/null || true)"
    w="$(wl-paste --type text --no-newline 2>/dev/null || true)"

    if [[ -n "$x" && "$x" != "$last" ]]; then
        printf '%s' "$x" | wl-copy >/dev/null 2>&1 || true
        last="$x"
    elif [[ -n "$w" && "$w" != "$last" ]]; then
        printf '%s' "$w" | xclip -i -selection clipboard >/dev/null 2>&1 || true
        last="$w"
    fi
    sleep 0.5
done
EOF
        chmod +x "$HOME/.local/bin/spice-wl-clip"

        cat <<'EOF' > "$HOME/.config/systemd/user/spice-wl-clip.service"
[Unit]
Description=SPICE Guest Agent and Wayland Clipboard Bridge
After=graphical-session.target
PartOf=graphical-session.target
ConditionEnvironment=WAYLAND_DISPLAY

[Service]
ExecStart=%h/.local/bin/spice-wl-clip
Restart=on-failure
RestartSec=2

[Install]
WantedBy=graphical-session.target
EOF

        systemctl --user daemon-reload
        systemctl --user enable spice-wl-clip.service
        systemctl --user restart spice-wl-clip.service 2>/dev/null || true
        ;;
    ""|none)
        printf '==> Not running inside a VM. Skipping guest tools.\n'
        exit 0
        ;;
    *)
        printf '==> Unsupported VM environment (%s). Skipping guest tools.\n' "$virt"
        exit 0
        ;;
esac

printf '==> VM guest tools installed. Reboot or re-login to activate clipboard and display auto-resize.\n'
