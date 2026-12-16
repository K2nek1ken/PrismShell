#!/bin/sh
# стенд для частиц mango (prism/particles.c) без самого mango: подставная сцена записывает каждый вызов, cairo складывает кадры.
# Проверяет: место в слоях, обрезку на краях мониторов (и HiDPI), паузу под окнами, выключение, цену кадра.
# a stand for mango's particles without mango itself: a fake scene records every call, cairo puts frames together.
# usage: sh run.sh ~/mango [petals|snow|stars|bubbles]   (кадры — в /tmp/prism-stand / frames go to /tmp/prism-stand)
set -e
M=${1:-$HOME/mango}; K=${2:-petals}; D=$(cd "$(dirname "$0")" && pwd); O=/tmp/prism-stand
mkdir -p "$O"
gcc -O2 -std=gnu11 -I"$D/include" -I"$M/include" $(pkg-config --cflags cairo) -Dclock_gettime=fake_clock_gettime \
    -c "$M/src/prism/particles.c" -o "$O/particles.o"
gcc -O2 -std=gnu11 -I"$D/include" -I"$M/include" $(pkg-config --cflags cairo) "$D/harness.c" "$O/particles.o" -o "$O/stand" \
    $(pkg-config --libs cairo) -lwayland-server -lm
"$O/stand" "$K" "$O"
