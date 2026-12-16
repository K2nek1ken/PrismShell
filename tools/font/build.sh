#!/bin/sh
# собрать Prismspace Type из Iosevka Slab Extended (OFL): буквы — обычные, знаки — из жирного, лишнее вырезано
# build Prismspace Type from Iosevka Slab Extended (OFL): regular letters, symbols from the bold weight, the rest cut out
#   NF=SymbolsNerdFontMono-Regular.ttf sh tools/font/build.sh IosevkaSlab-Extended.ttf IosevkaSlab-ExtendedBold.ttf [IosevkaSlab-ExtendedHeavy.ttf]
# (третий файл — откуда брать знаки для жирного начертания; NF — значки Nerd Fonts, из NerdFontsSymbolsOnly.zip)
# (the third file is where the bold weight takes its symbols from; NF is the Nerd Fonts icons, from NerdFontsSymbolsOnly.zip)
# нужны fonttools (pip install fonttools) / needs fonttools
set -e
here=$(dirname "$0")
out=${OUT:-assets/fonts}
tmp=$(mktemp -d)
python3 "$here/merge.py" "$1" "$2" "$tmp/r.ttf" "Prismspace Type"
python3 "$here/merge.py" "$2" "${3:-$2}" "$tmp/b.ttf" "Prismspace Type"
# все символы шрифта (каомодзи тоже), но без лигатур и тысяч запасных начертаний букв: -> остаётся двумя знаками
# every character of the font (kaomoji too), but without ligatures and thousands of alternate letter shapes: -> stays two characters
for w in r b; do
  pyftsubset "$tmp/$w.ttf" --unicodes='*' --layout-features='ccmp,locl,mark,mkmk,kern' --output-file="$tmp/$w-sub.ttf"
done
# значки Nerd Fonts (кроме эмодзи) и убрать символы, которые должны рисоваться эмодзи
# the Nerd Fonts icons (except emoji) and drop the characters that should be drawn as emoji
if [ -n "$NF" ]; then
  python3 "$here/icons.py" "$tmp/r-sub.ttf" "$NF" "$out/PrismspaceType-Regular.ttf"
  python3 "$here/icons.py" "$tmp/b-sub.ttf" "$NF" "$out/PrismspaceType-Bold.ttf"
else
  cp "$tmp/r-sub.ttf" "$out/PrismspaceType-Regular.ttf"
  cp "$tmp/b-sub.ttf" "$out/PrismspaceType-Bold.ttf"
fi
# вариант для телефона: без значков Nerd и без символов с эмодзи-видом (см. phone.py)
# the phone variant: without the Nerd icons and characters with an emoji form (see phone.py)
mkdir -p "$out/phone"
python3 "$here/phone.py" "$out/PrismspaceType-Regular.ttf" "$out/phone/PrismspaceType-Phone-Regular.ttf"
python3 "$here/phone.py" "$out/PrismspaceType-Bold.ttf" "$out/phone/PrismspaceType-Phone-Bold.ttf"
rm -r "$tmp"
echo "готово / done: $out"
