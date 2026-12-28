#!/bin/sh
# How fast can the Pi really send? Reads the largest movie as one, two and three viewers at once, as fast as it goes.
# Use: tools/measure.sh http://raspberrypi.local:4700     It takes about a minute. Nobody else should watch meanwhile.
set -eu
at="${1:-http://localhost:4700}"
seconds="${2:-15}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsS --compressed -m 20 "$at/api/movies" > "$work/list" || { echo "Kinora doesn't answer at $at"; exit 1; }
# the id and the size of the largest movie
set -- $(tr '{' '\n' < "$work/list" | sed -n 's/.*"id":\([0-9]*\).*"size":\([0-9]*\).*/\1 \2/p' | sort -k2 -n | tail -1)
[ $# = 2 ] || { echo "There is no movie to send yet"; exit 1; }
id=$1 size=$2

value() { sed -n "s/.*\"$1\":\([0-9]*\).*/\1/p" "$work/$2"; }
status() { curl -fsS -m 10 "$at/api/status" > "$work/$1"; }

status idle
echo "Movie $id, $((size / 1000000)) MB. Memory in idle: $(value memory_kb idle) KB, of that its own $(value own_memory_kb idle) KB."
printf '%-8s %12s %14s %14s %12s\n' viewers "Mbit/s all" "Mbit/s each" "processor" "memory KB"
for n in 1 2 3; do
  status before
  i=0
  while [ $i -lt $n ]; do
    # each one reads another part, so the disk has to work as it does with real viewers
    (curl -s -o /dev/null -m "$seconds" -w '%{size_download} %{time_total}\n' -r "$((size / 3 * i))-" "$at/video/$id" > "$work/v$i" || true) &
    i=$((i + 1))
  done
  sleep "$((seconds / 2))"
  status during
  wait
  status after
  cat "$work"/v* | awk -v n=$n -v t="$(($(value ticks after) - $(value ticks before)))" -v idle="$(($(value idle_ticks after) - $(value idle_ticks before)))" -v kb="$(value memory_kb during)" '
    { all += $1 * 8 / $2 / 1e6 }
    END { printf "%-8d %12.1f %14.1f %13s%% %12d\n", n, all, all / n, (t > 0 ? int(100 - 100 * idle / t) : "?"), kb }'
  rm -f "$work"/v*
done
