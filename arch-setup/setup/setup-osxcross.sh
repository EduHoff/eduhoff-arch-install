#!/bin/bash
set -euo pipefail

[[ $EUID -ne 0 ]] || { printf '%s: Cannot be root\n' "${0##*/}" >&2; exit 1; }

pac() { sudo pacman --needed --noconfirm -S "$@"; }
aur() { yay --needed --noconfirm -S "$@"; }
fpk() { flatpak install -y flathub "$@"; }

yay --noconfirm -Syu
flatpak update -y

SDK_VERSION="13.3"
SDK_TARBALL="MacOSX${SDK_VERSION}.sdk.tar.xz"
SDK_URL="https://github.com/joseluisq/macosx-sdks/releases/download/${SDK_VERSION}/${SDK_TARBALL}"
INSTALL_DIR="/opt/osxcross"

echo "==> Installing required Arch Linux dependencies..."
pac base-devel clang cmake git patch libxml2 python zlib xz curl

echo "==> Preparing installation directory at ${INSTALL_DIR}..."
if [[ ! -d "$INSTALL_DIR/.git" ]]; then
    sudo git clone https://github.com/tpoechtrager/osxcross.git "$INSTALL_DIR"
fi

sudo chown -R "$USER:" "$INSTALL_DIR"
cd "$INSTALL_DIR"

echo "==> Downloading macOS SDK ${SDK_VERSION}..."
if [[ ! -f "tarballs/${SDK_TARBALL}" ]]; then
    curl -fsSL -o "tarballs/${SDK_TARBALL}" "$SDK_URL"
fi

if [[ ! -x "$INSTALL_DIR/target/bin/o64-clang" ]]; then
    echo "==> Compiling OSXCross..."
    UNATTENDED=1 ./build.sh
else
    echo "==> OSXCross already built, skipping compilation."
fi

echo "==> Checking Rust / Rustup installation..."
if command -v rustup >/dev/null 2>&1; then
    if ! rustup show active-toolchain >/dev/null 2>&1; then
        echo "==> Setting default Rust toolchain to stable..."
        rustup default stable
    fi
    echo "==> Adding Apple cross-compilation targets to Rustup..."
    rustup target add x86_64-apple-darwin
    rustup target add aarch64-apple-darwin

    echo "==> Configuring Cargo target linkers (~/.cargo/config.toml)..."
    mkdir -p "$HOME/.cargo"
    touch "$HOME/.cargo/config.toml"
    if ! grep -q '\[target\.x86_64-apple-darwin\]' "$HOME/.cargo/config.toml"; then
        cat << 'EOF' >> "$HOME/.cargo/config.toml"

[target.x86_64-apple-darwin]
linker = "o64-clang"

[target.aarch64-apple-darwin]
linker = "oa64-clang"
EOF
    fi
else
    echo "==> Rustup is not installed; skipping Rust targets and ~/.cargo/config.toml."
fi

echo "==> Adding OSXCross binaries and CC environment variables to ~/.bashrc..."
touch "$HOME/.bashrc"
if ! grep -q '/opt/osxcross/target/bin' "$HOME/.bashrc"; then
    cat << 'EOF' >> "$HOME/.bashrc"

export PATH="/opt/osxcross/target/bin:$PATH"
export CC_x86_64_apple_darwin=o64-clang
export CC_aarch64_apple_darwin=oa64-clang
export CXX_x86_64_apple_darwin=o64-clang++
export CXX_aarch64_apple_darwin=oa64-clang++
EOF
fi

echo "==> OSXCross setup completed!"
