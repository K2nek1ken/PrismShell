#!/bin/sh
# переключение трека с плавным переходом: громкость mpd плавно вниз → next/prev → плавно вверх.
# (сам MPD делает кроссфейд только когда трек доигрывает до конца; на ручное переключение — этот скрипт)
# Частые нажатия (неко, 15.12: «при частом переключении звук перестаёт идти»): раньше каждый запуск брал за «настоящую»
# громкость ту, что уже притушил предыдущий, и громкость с каждым нажатием проваливалась почти в ноль. Теперь настоящая
# громкость запоминается один раз на серию нажатий, а новый запуск отменяет старый: громкость возвращает последний
# mpd-skip.sh next|prev|play N
# track change with a smooth transition: mpd volume fades down → next/prev → fades up.
# (MPD itself only crossfades when a track plays to the end; manual skipping uses this script)
# Fast presses (neko, 15 Dec: "the sound stops when switching tracks often"): each run used to take the volume the previous
# one had already lowered as the "real" one, and the volume sank towards zero with every press. Now the real volume is
# remembered once per burst of presses, and a new run cancels the old: the last one brings the volume back
# mpd-skip.sh next|prev|play N
dir=${XDG_RUNTIME_DIR:-/tmp}
vf="$dir/prismshell-skip.vol"
tf="$dir/prismshell-skip.tok"
me=$$
echo "$me" > "$tf"
mine() { [ "$(cat "$tf" 2>/dev/null)" = "$me" ]; }
go() { if [ "$1" = play ]; then mpc -q play "$2"; else mpc -q "$1"; fi; }

# старше 10 с — это не серия, а забытый файл (скрипт убили на полпути) / older than 10 s it's no burst but a forgotten file
[ -f "$vf" ] && [ -n "$(find "$vf" -mmin -0.17 2>/dev/null)" ] || rm -f "$vf"
v=$(cat "$vf" 2>/dev/null)
if [ -z "$v" ]; then
    v=$(mpc volume 2>/dev/null | sed -n 's/.*volume: *\([0-9]*\)%.*/\1/p')
    [ -n "$v" ] && echo "$v" > "$vf"
fi
[ -f "$vf" ] && touch "$vf"
playing=$(mpc status 2>/dev/null | grep -c '^\[playing\]')
if [ -z "$v" ] || [ "$playing" = 0 ]; then
    go "$@"
    [ -n "$v" ] && mpc -q volume "$v"
    rm -f "$vf"
    exit 0
fi
for k in 85 70 55 40 25 10; do mine || exit 0; mpc -q volume $((v * k / 100)); sleep 0.035; done
mine || exit 0
go "$@"
for k in 10 25 40 55 70 85; do mine || exit 0; mpc -q volume $((v * k / 100)); sleep 0.035; done
mine || exit 0
mpc -q volume "$v"
rm -f "$vf"
