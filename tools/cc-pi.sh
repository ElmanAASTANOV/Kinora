#!/bin/sh
# The C compiler for the Raspberry Pi: turns SQLite and WebP into code for it, with the help of zig.
# Only compiles. Rust links, because the memory manager that zig 0.17 links in keeps a little for every finished thread.
case "$0" in *64.sh) on="aarch64-linux-musl" cpu="generic" ;; *) on="arm-linux-musleabihf" cpu="arm1176jzf_s" ;; esac
n=$#
while [ "$n" -gt 0 ]; do
  a=$1; shift; n=$((n - 1))
  # zig has other names for these
  case "$a" in --target=* | -march=* | -mcpu=* | -mfpu=* | -mfloat-abi=*) ;; *) set -- "$@" "$a" ;; esac
done
exec zig cc -target "$on" -mcpu="$cpu" -fno-sanitize=all "$@"
