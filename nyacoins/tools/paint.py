#!/usr/bin/env python3
# nyacoins в цвета палитры — то же, что делает nyashell при каждой смене палитры (src/nyacoins.rs); этот скрипт — для
# установки и для тех, у кого шелла нет. Папки базовой темы (Zafiro, иначе Qogir) перекрашиваются акцентом, свои значки
# файлов — из чистых копий (THEME_DIR/.nyashell/mimetypes) тонами трёх акцентов вместо заглушек build.py.
# nyacoins in the palette's colours, the same thing nyashell does on every palette change (src/nyacoins.rs); this script is for
# installing and for those without the shell. The base theme's folders (Zafiro, else Qogir) get the accent, our own file icons
# get the three accents' tones from the clean copies (THEME_DIR/.nyashell/mimetypes) instead of build.py's stand-ins.
# usage: paint.py THEME_DIR [#accent]   (без акцента — палитра nyashell, иначе цвета-заглушки / without an accent: the
#                                        nyashell palette, else the stand-in colours)
import colorsys, json, os, re, shutil, sys

theme = sys.argv[1]
pal = {}
try:
    pal = json.load(open(os.path.expanduser('~/.config/quickshell/nyashell/palette.json')))
except Exception:
    pass
if len(sys.argv) > 2 and sys.argv[2]:
    pal = {'accent': sys.argv[2]}
if not pal.get('accent'):
    print('нет палитры nyashell и цвета — значки остаются в заглушках / no nyashell palette or colour: icons keep the stand-ins')
    sys.exit(0)


def rgb(h):
    h = h.strip().lstrip('#')
    h = h[2:] if len(h) == 8 else h  # «#aarrggbb», как пишет Qt / "#aarrggbb" as Qt writes it
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def hsl(c):
    h, l, s = colorsys.rgb_to_hls(*c)
    return h * 360, s, l


def hexof(h, s, l):
    r, g, b = colorsys.hls_to_rgb((h % 360) / 360, max(0, min(1, l)), max(0, min(1, s)))
    return '#%02x%02x%02x' % (round(r * 255), round(g * 255), round(b * 255))


def tone(c, l, k):
    h, s, _ = hsl(c)
    return hexof(h, min(s * k, 0.95), l)


a1 = rgb(pal['accent'])
a2 = rgb(pal.get('accent2') or pal['accent'])
# третий акцент — как его выводит тема шелла (theme.rs, Roles::derive) / the third accent the way the shell's theme derives it
ah, asat, al = hsl(a1)
a2h, a2s, _ = hsl(a2)
dist = lambda a, b: min((a - b) % 360, 360 - (a - b) % 360)
a3h = max([ah + 60, ah - 60], key=lambda x: min(dist(x, ah), dist(x, a2h)))
a3s = asat if asat < 0.05 else max(0.25, min(0.55, max(asat, a2s) * 0.8))
a3 = rgb(hexof(a3h, a3s, max(0.7, min(0.82, al))))
accents = [a1, a2, a3]


def swap(svg, table, mark):
    """заменить цвета; None — ни одного из первых mark цветов нет / swap the colours; None when none of the first mark are there"""
    keys = list(table)
    if not re.search('#(' + '|'.join(keys[:mark]) + ')', svg, re.I):
        return None
    return re.sub('#(' + '|'.join(keys) + ')', lambda m: table[m.group(1).lower()], svg, flags=re.I)


def find_base():
    roots = [os.path.expanduser('~/.local/share/icons'), os.path.expanduser('~/.icons'), '/usr/share/icons']
    for name in ('Zafiro-icons-Dark', 'Zafiro-icons-Light', 'Zafiro-icons', 'zafiro-icon-theme'):
        for r in roots:
            d = os.path.join(r, name)
            if os.path.exists(os.path.join(d, 'index.theme')) and os.path.isdir(os.path.join(d, 'places', '48')):
                return 'zafiro', d
    for r in roots:
        d = os.path.join(r, 'Qogir')
        if os.path.exists(os.path.join(d, 'index.theme')):
            return 'qogir', d
    return None, None


SIZES = ('16', '22', '24', '32', '48', '96', '128', 'scalable')
kind, src = find_base()
folders = 0
if kind == 'zafiro':
    # мелкие папки Qogir от прошлой установки перебили бы новые / small Qogir folders from an older install would beat the new ones
    for size in SIZES[:-1]:
        shutil.rmtree(os.path.join(theme, size, 'places'), ignore_errors=True)
    out = os.path.join(theme, 'scalable', 'places')
    os.makedirs(out, exist_ok=True)
    table = {'6f8a91': tone(a1, 0.44, 0.75), 'd8d8d8': tone(a1, 0.85, 0.45)}
    d = os.path.join(src, 'places', '48')
    for name in os.listdir(d):
        if name.endswith('.svg'):
            try:
                new = swap(open(os.path.join(d, name), encoding='utf-8').read(), table, 1)
            except OSError:
                continue
            if new:
                open(os.path.join(out, name), 'w', encoding='utf-8').write(new)
                folders += 1
elif kind == 'qogir':
    h, s, _ = hsl(a1)
    outline = hexof(h, min(1.0, s * 1.15), 0.24)
    acc = hexof(*hsl(a1))
    table = {'6ba4e7': acc, '5294e2': acc, '003579': outline, '003479': outline}
    for size in SIZES:
        d = os.path.join(src, size, 'places')
        if not os.path.isdir(d):
            continue
        out = os.path.join(theme, size, 'places')
        os.makedirs(out, exist_ok=True)
        for name in os.listdir(d):
            if name.endswith('.svg'):
                try:
                    new = swap(open(os.path.join(d, name), encoding='utf-8').read(), table, 2)
                except OSError:
                    continue
                if new:
                    open(os.path.join(out, name), 'w', encoding='utf-8').write(new)
                    folders += 1
else:
    print('ни Zafiro, ни Qogir не найдены — папки не перекрашены / neither Zafiro nor Qogir found: folders not repainted')

# заглушки build.py (TONES) → тона акцентов / build.py's stand-ins (TONES) → the accents' tones
STAND_INS = [('5b6a8c', 'e6e9f2'), ('5e7a67', 'e5efe8'), ('6e5a72', 'efe6f0')]
table = {}
for (b, l), c in zip(STAND_INS, accents):
    table[b] = tone(c, 0.44, 0.75)
    table[l] = tone(c, 0.93, 0.5)
clean = os.path.join(theme, '.nyashell', 'mimetypes')
out = os.path.join(theme, 'scalable', 'mimetypes')
files = 0
if os.path.isdir(clean):
    os.makedirs(out, exist_ok=True)
    for name in os.listdir(clean):
        new = swap(open(os.path.join(clean, name), encoding='utf-8').read(), table, len(table))
        if new:
            open(os.path.join(out, name), 'w', encoding='utf-8').write(new)
            files += 1
print(f'{folders} папок, {files} файлов / folders, files: {hexof(*hsl(a1))}')
