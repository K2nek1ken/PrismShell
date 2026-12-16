#!/bin/sh
# nyarc из Немо: окна архиватора жили в старом шелле на Quickshell и пока не перенесены (вернутся вместе с файловым
# менеджером). Работает «распаковать сюда» — напрямую движком nyarc.py; на остальное — подсказка открыть архив как папку
# запуск: nyarc.sh <open|extractHere|extractTo|compress> <файлы или file:// URI…>
# nyarc from Nemo: the archiver's windows lived in the old Quickshell shell and aren't moved over yet (they come back with the
# file manager). "Extract here" works, directly through the nyarc.py engine; for the rest, a hint to open the archive as a folder
# usage: nyarc.sh <open|extractHere|extractTo|compress> <files or file:// URIs…>
here=$(cd "$(dirname "$0")" && pwd)
cmd=$1; shift
[ $# -gt 0 ] || exit 0
case "$cmd" in
    extractHere)
        for f; do
            case "$f" in file://*) f=$(python3 -c 'import sys, urllib.parse; print(urllib.parse.unquote(sys.argv[1][7:]))' "$f") ;; esac
            r=$(python3 "$here/nyarc.py" smart "$f" | tail -n 1)
            case "$r" in *'"ok": true'*) notify-send -a nyarc -i package-x-generic "Распаковано / Extracted" "$(basename "$f")" ;;
                *) notify-send -a nyarc -i package-x-generic "Не распаковалось / Not extracted" "$(basename "$f"): $r" ;; esac
        done ;;
    *) notify-send -a nyarc -i package-x-generic "nyarc" "окна архиватора пока нет — ПКМ → «Открыть как папку» или «Распаковать сюда» / no archiver window yet: right-click → Browse as Folder or Extract Here" ;;
esac
