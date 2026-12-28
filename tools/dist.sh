#!/bin/sh
# Builds the programs in dist/, one for each kind of computer. Each has the name that `uname -s` and `uname -m` give there.
# Needs a Mac, Rust from rustup, and zig. Use: tools/dist.sh     To build only some: tools/dist.sh Linux-armv6l Darwin-arm64
set -eu
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || set -- Linux-armv6l Linux-armv7l Linux-aarch64 Linux-x86_64 Darwin-arm64
mkdir -p dist
for name in "$@"; do
  case "$name" in
    Linux-armv6l) target=arm-unknown-linux-musleabihf ;;
    Linux-armv7l) target=armv7-unknown-linux-musleabihf ;;
    Linux-aarch64) target=aarch64-unknown-linux-musl ;;
    Linux-x86_64) target=x86_64-unknown-linux-musl ;;
    Darwin-arm64) target=aarch64-apple-darwin ;;
    *) echo "unknown: $name"; exit 1 ;;
  esac
  rustup target add "$target" 2>/dev/null
  # without the last part, the programs would name the folders of whoever built them
  cargo build --release --locked --target "$target" \
    --config "target.$target.rustflags=['--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo', '--remap-path-prefix=$PWD=kinora']"
  cp "target/$target/release/kinora" "dist/kinora-$name"
  # a Mac starts only signed programs, and strip breaks the signature
  case "$name" in Darwin-*) strip -x "dist/kinora-$name"; codesign -f -s - "dist/kinora-$name" ;; esac
done
cd dist
shasum -a 256 kinora-* > SHA256SUMS
ls -l kinora-*
