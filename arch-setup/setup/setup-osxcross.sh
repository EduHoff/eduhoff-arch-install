#!/bin/bash
set -euo pipefail

pac() { sudo pacman --needed --noconfirm -S "$@"; }

SDK_VERSION="13.3"
SDK_TARBALL="MacOSX${SDK_VERSION}.sdk.tar.xz"
SDK_URL="https://github.com/joseluisq/macosx-sdks/releases/download/${SDK_VERSION}/${SDK_TARBALL}"
INSTALL_DIR="/opt/osxcross"

echo "==> Installing required Arch Linux dependencies..."
pac base-devel clang cmake git patch libxml2 python zlib xz

echo "==> Preparing installation directory at ${INSTALL_DIR}..."
if [ ! -d "$INSTALL_DIR" ]; then
    sudo git clone https://github.com/tpoechtrager/osxcross.git "$INSTALL_DIR"
fi

sudo chown -R "$USER:" "$INSTALL_DIR"
cd "$INSTALL_DIR"

echo "==> Downloading macOS SDK ${SDK_VERSION}..."
if [ ! -f "tarballs/${SDK_TARBALL}" ]; then
    curl -L -o "tarballs/${SDK_TARBALL}" "$SDK_URL"
fi

echo "==> Compiling OSXCross..."
UNATTENDED=1 ./build.sh

if command -v rustup >/dev/null 2>&1 && rustup show active-toolchain >/dev/null 2>&1; then
    echo "==> Adding Apple cross-compilation targets to Rustup..."
    rustup target add x86_64-apple-darwin
    rustup target add aarch64-apple-darwin
else
    echo "Rustup/toolchain not configured yet, skipping Rust targets..."
fi

echo "==> Adding OSXCross binaries and CC environment variables to ~/.bashrc..."
if [[ ":$PATH:" != *":/opt/osxcross/target/bin:"* ]] && ! grep -q '/opt/osxcross/target/bin' ~/.bashrc; then
    cat << 'EOF' >> ~/.bashrc

export PATH="/opt/osxcross/target/bin:$PATH"
export CC_x86_64_apple_darwin=o64-clang
export CC_aarch64_apple_darwin=oa64-clang
export CXX_x86_64_apple_darwin=o64-clang++
export CXX_aarch64_apple_darwin=oa64-clang++
EOF
else
    echo "OSXCross configuration already present in ~/.bashrc, skipping..."
fi

echo "==> Configuring Cargo target linkers (~/.cargo/config.toml)..."
mkdir -p ~/.cargo

if [ ! -f ~/.cargo/config.toml ] || ! grep -q '\[target.x86_64-apple-darwin\]' ~/.cargo/config.toml; then
    cat << 'EOF' >> ~/.cargo/config.toml

[target.x86_64-apple-darwin]
linker = "o64-clang"

[target.aarch64-apple-darwin]
linker = "oa64-clang"
EOF
    echo "Cargo linkers appended successfully."
else
    echo "Cargo macOS targets already configured in ~/.cargo/config.toml, skipping..."
fi

echo "==> Setup completed successfully!"

