#!/bin/sh
# поставить nyacoins в ~/.local/share/icons: свои значки файлов и папки базовой темы в цветах палитры; нужен Zafiro
# (yay -S zafiro-icon-theme или папка Dark из github.com/zayronxio/Zafiro-icons в ~/.local/share/icons/Zafiro-icons-Dark),
# без него — Qogir
# install nyacoins into ~/.local/share/icons: our file icons and the base theme's folders in the palette's colours; needs
# Zafiro (or Qogir without it)
#   sh install.sh [#accent]     (без акцента — из палитры nyashell / without an accent: from the nyashell palette)
set -e
here=$(cd "$(dirname "$0")" && pwd)
dest="$HOME/.local/share/icons/nyacoins"
mkdir -p "$dest"
cp "$here/index.theme" "$here/LICENSE" "$dest/"
mkdir -p "$dest/scalable"
rm -rf "$dest/scalable/mimetypes"
cp -r "$here/scalable/mimetypes" "$dest/scalable/"
# чистые копии с цветами-заглушками: из них шелл перекрашивает файлы при каждой смене палитры
# clean copies with the stand-in colours: the shell repaints the files from them on every palette change
rm -rf "$dest/.nyashell"
mkdir -p "$dest/.nyashell"
cp -r "$here/scalable/mimetypes" "$dest/.nyashell/"
# кэш значков не делаем: шелл перекрашивает значки на ходу, а старый кэш прятал бы новые файлы
# no icon cache: the shell repaints icons on the fly, and a stale cache would hide new files
rm -f "$dest/icon-theme.cache"
if command -v python3 >/dev/null; then
  python3 "$here/tools/paint.py" "$dest" "$1"
else
  echo "python3 нет — значки перекрасит nyashell при запуске / no python3: nyashell will repaint the icons at start"
fi
echo "готово / done: $dest"
echo "включить / turn on: gsettings set org.gnome.desktop.interface icon-theme nyacoins  (или nwg-look / or nwg-look)"
