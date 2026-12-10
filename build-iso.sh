#!/bin/bash
set -euo pipefail

IMAGE_NAME="eduhoff-archiso"

build_inside_container() {
    local profile_dir="/tmp/archiso-profile"
    local work_dir="/tmp/archiso-work"
    local out_dir="/out"

    rm -rf "$profile_dir" "$work_dir"
    mkdir -p "$out_dir"

    cp -r /usr/share/archiso/configs/releng "$profile_dir"

    sed -i 's/^iso_name="archlinux"/iso_name="eduhoff-arch"/' "$profile_dir/profiledef.sh"
    sed -i '/^file_permissions=(/a \  ["/usr/local/bin/eduhoff-arch-install"]="0:0:755"' "$profile_dir/profiledef.sh"

    local extra_pkgs=(
        yazi
        neovim
        git
        parted
        gptfdisk
        btrfs-progs
        dosfstools
        exfatprogs
        f2fs-tools
        ntfs-3g
        xfsprogs
    )

    local pkg
    for pkg in "${extra_pkgs[@]}"; do
        if ! grep -qx "$pkg" "$profile_dir/packages.x86_64"; then
            echo "$pkg" >> "$profile_dir/packages.x86_64"
        fi
    done

    install -Dm755 /payload/eduhoff-arch-install "$profile_dir/airootfs/usr/local/bin/eduhoff-arch-install"
    mkdir -p "$profile_dir/airootfs/usr/local/share"
    cp -r /payload/arch-setup "$profile_dir/airootfs/usr/local/share/arch-setup"
    find "$profile_dir/airootfs/usr/local/share/arch-setup" -type f -name '*.sh' -exec chmod 755 {} +

    cat << 'EOF' >> "$profile_dir/airootfs/root/.zlogin"

if [[ "$(tty)" == "/dev/tty1" && -z "${EDUHOFF_ISO_RAN:-}" ]]; then
    export EDUHOFF_ISO_RAN=1
    /usr/local/bin/eduhoff-arch-install
fi
EOF

    mkarchiso -v -w "$work_dir" -o "$out_dir" "$profile_dir"

    if [[ -n "${HOST_UID:-}" && -n "${HOST_GID:-}" ]]; then
        chown -R "${HOST_UID}:${HOST_GID}" "$out_dir"
    fi
}

run_on_host() {
    local root_dir iso_dir
    root_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
    iso_dir="$root_dir/iso"

    command -v docker >/dev/null 2>&1 || {
        printf 'Error: docker is not installed or not in PATH.\n' >&2
        exit 1
    }

    mkdir -p "$iso_dir"

    printf '==> Building Docker image (%s)...\n' "$IMAGE_NAME"
    docker build --progress=plain -t "$IMAGE_NAME" "$root_dir"

    printf '==> Generating ArchISO into %s...\n' "$iso_dir"
    docker run --rm --privileged \
        -e HOST_UID="$(id -u)" \
        -e HOST_GID="$(id -g)" \
        -v "$iso_dir:/out" \
        "$IMAGE_NAME"

    printf '\n==> Done! Generated ISO(s):\n'
    ls -lh "$iso_dir"/*.iso
}

if [[ "${1:-}" == "--in-docker" ]]; then
    build_inside_container
else
    run_on_host
fi
