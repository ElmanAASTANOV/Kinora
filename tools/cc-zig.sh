#!/bin/sh
# The C compiler for Linux and the Raspberry Pi: turns SQLite and WebP into code for them, with the help of zig.
# Only compiles. Rust links, because the memory manager that zig 0.17 links in keeps a little for every finished thread.
case "$TARGET" in # cargo sets it
  arm-*) on=arm-linux-musleabihf cpu=arm1176jzf_s ;;
  armv7-*) on=arm-linux-musleabihf cpu=baseline ;;
  aarch64-*) on=aarch64-linux-musl cpu=baseline ;;
  x86_64-*) on=x86_64-linux-musl cpu=baseline ;;
  *) echo "cc-zig.sh doesn't know the target '$TARGET'" >&2; exit 1 ;;
esac
n=$#
while [ "$n" -gt 0 ]; do
  a=$1; shift; n=$((n - 1))
  # zig has other names for these
  case "$a" in --target=* | -march=* | -mcpu=* | -mfpu=* | -mfloat-abi=* | -m64) ;; *) set -- "$@" "$a" ;; esac
done
exec zig cc -target "$on" -mcpu="$cpu" -fno-sanitize=all "$@"
