#!/bin/sh
# Installs the latest oboe release into ~/.local/bin (or $OBOE_INSTALL_DIR).
# Usage: curl -fsSL https://raw.githubusercontent.com/chaewonkong/oboe/main/install.sh | sh
set -eu

REPO="chaewonkong/oboe"
INSTALL_DIR="${OBOE_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${OBOE_VERSION:-latest}"

fail() { echo "install.sh: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "$1 is required"; }

need curl
need tar

os=$(uname -s)
arch=$(uname -m)

case "$os" in
  Darwin) os_part="apple-darwin" ;;
  Linux)  os_part="unknown-linux-musl" ;;
  *)      fail "unsupported OS: $os (macOS and Linux only)" ;;
esac

case "$arch" in
  arm64|aarch64) arch_part="aarch64" ;;
  x86_64|amd64)  arch_part="x86_64" ;;
  *)             fail "unsupported architecture: $arch" ;;
esac

target="${arch_part}-${os_part}"
asset="oboe-${target}.tar.gz"

if [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
else
  base="https://github.com/${REPO}/releases/download/${VERSION}"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "downloading ${asset} (${VERSION})"
curl -fsSL "${base}/${asset}" -o "${tmp}/${asset}"
curl -fsSL "${base}/checksums.txt" -o "${tmp}/checksums.txt"

expected=$(grep " ${asset}\$" "${tmp}/checksums.txt" | cut -d' ' -f1)
[ -n "$expected" ] || fail "no checksum for ${asset}"

if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "${tmp}/${asset}" | cut -d' ' -f1)
else
  actual=$(shasum -a 256 "${tmp}/${asset}" | cut -d' ' -f1)
fi
[ "$expected" = "$actual" ] || fail "checksum mismatch for ${asset}"

tar -xzf "${tmp}/${asset}" -C "$tmp"
mkdir -p "$INSTALL_DIR"
install -m 755 "${tmp}/oboe" "${INSTALL_DIR}/oboe"

echo "installed ${INSTALL_DIR}/oboe"
case ":$PATH:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "add to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac
