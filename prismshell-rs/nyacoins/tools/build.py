#!/usr/bin/env python3
# nyacoins: значки файлов в языке Zafiro (плоский прямоугольник-лист с треугольным бликом в углу и белым символом), только
# символы — наши, ретро: аудио — кассета, видео — старая кинокамера, программы — дискета; внизу листа — формат шрифтом шелла
# Prismspace Type (буквы превращаются в контуры, шрифт ставить не нужно). Игры (ROM) — не лист, а сам картридж, плоский.
# Цвета — заглушки трёх акцентов (B1/L1, B2/L2, B3/L3 ниже): nyashell меняет их на тона своей палитры при каждой смене обоев
# (src/nyacoins.rs), без шелла значки остаются в спокойных цветах заглушек.
# Пишет scalable/mimetypes/*.svg — по файлу на каждое имя типа (без ссылок: архив их не везде хранит).
# nyacoins: file icons in Zafiro's language (a flat sheet with a triangular glint in the corner and a white symbol), only the
# symbols are ours, retro: audio is a cassette, video an old film camera, programs a floppy; the format sits at the bottom of
# the sheet in the shell's font Prismspace Type (letters become outlines, so the font needn't be installed). Games (ROMs) are not a
# sheet but the cartridge itself, flat. The colours are stand-ins for three accents (B1/L1, B2/L2, B3/L3 below): nyashell swaps
# them for its palette's tones on every wallpaper change (src/nyacoins.rs); without the shell the icons keep the stand-ins' calm
# colours.
# Writes scalable/mimetypes/*.svg, a file per type name (no links: not every archive keeps them).
# usage: build.py PrismspaceType-Bold.ttf OUT_DIR
import os
import sys

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

FONT_PATH, OUT = sys.argv[1:3]
FONT = TTFont(FONT_PATH)
GLYPHS = FONT.getGlyphSet()
CMAP = FONT.getBestCmap()
UPM = FONT['head'].unitsPerEm
CAP = FONT['OS/2'].sCapHeight
ADV = FONT['hmtx'][CMAP[ord('A')]][0]

# заглушки цветов: тело и светлый символ для первого, второго и третьего акцента. Их же ищет шелл — менять только вместе с
# src/nyacoins.rs (STAND_INS) / the colour stand-ins: the body and the light symbol for the first, second and third accent. The
# shell looks for exactly these: change them only together with src/nyacoins.rs (STAND_INS)
TONES = {1: ('#5b6a8c', '#e6e9f2'), 2: ('#5e7a67', '#e5efe8'), 3: ('#6e5a72', '#efe6f0')}


def text(s, cx, cy, cap_h, color, max_w=None):
    """надпись по центру (cx, cy) с высотой прописных cap_h / writing centred on (cx, cy), capitals cap_h high"""
    k = cap_h / CAP
    w = len(s) * ADV * k
    if max_w and w > max_w:
        k *= max_w / w
        w = max_w
    x0 = cx - w / 2
    base = cy + CAP * k / 2
    out = []
    for i, ch in enumerate(s):
        name = CMAP.get(ord(ch))
        if not name:
            continue
        pen = SVGPathPen(GLYPHS)
        GLYPHS[name].draw(TransformPen(pen, (k, 0, 0, -k, x0 + i * ADV * k, base)))
        d = pen.getCommands()
        if d:
            out.append(d)
    return f'<path fill="{color}" d="{" ".join(out)}"/>' if out else ''


def svg(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">{body}</svg>\n'


# ─── символы: рисуются светлым l поверх тела b, «дырки» — цветом тела; (dx, dy) — сдвиг ───
# ─── the symbols: drawn in the light l over the body b, the "holes" in the body's colour; (dx, dy) is a shift ───
def cassette(b, l, dy):
    # корпус, окошко с двумя ступицами, нижняя трапеция / the body, a window with two hubs, the bottom trapezoid
    return (f'<g transform="translate(0 {dy})"><rect x="18" y="22" width="28" height="18" rx="3" fill="{l}"/>'
            f'<rect x="23" y="26" width="18" height="6.5" rx="3.25" fill="{b}"/>'
            f'<circle cx="26.5" cy="29.25" r="1.7" fill="{l}"/><circle cx="37.5" cy="29.25" r="1.7" fill="{l}"/>'
            f'<path d="M24 40l2-4h12l2 4z" fill="{b}"/></g>')


def camera(b, l, dy):
    # старая кинокамера: две бобины сверху, корпус, объектив раструбом / an old film camera: two reels on top, the body, a flared lens
    return (f'<g transform="translate(0 {dy})"><circle cx="24" cy="22.5" r="5" fill="{l}"/><circle cx="34.5" cy="23.5" r="4" fill="{l}"/>'
            f'<circle cx="24" cy="22.5" r="1.5" fill="{b}"/><circle cx="34.5" cy="23.5" r="1.2" fill="{b}"/>'
            f'<rect x="17" y="28" width="22" height="13" rx="2.5" fill="{l}"/>'
            f'<path d="M40 32.5l7-3.5v11l-7-3.5z" fill="{l}" stroke="{l}" stroke-width="1.2" stroke-linejoin="round"/></g>')


def floppy(b, l, dy):
    # корпус со срезанным углом, шторка с окошком, наклейка / the body with a cut corner, the shutter with its window, the label
    return (f'<g transform="translate(0 {dy})"><path d="M21 21h18l5 5v15.5a2.5 2.5 0 0 1-2.5 2.5h-19a2.5 2.5 0 0 1-2.5-2.5V23.5'
            f'a2.5 2.5 0 0 1 2.5-2.5z" fill="{l}"/>'
            f'<rect x="25" y="21" width="12" height="7" fill="{b}"/><rect x="32" y="22.5" width="2.5" height="4" rx=".6" fill="{l}"/>'
            f'<rect x="24.5" y="33" width="15" height="8" rx="1.5" fill="{b}"/></g>')


# ─── лист Zafiro / Zafiro's sheet ───
def sheet(symbol, label, tone):
    b, l = TONES[tone]
    parts = [f'<rect x="10" y="3.5" width="44" height="57" rx="2.5" fill="{b}"/>',
             '<path d="M13 7h14L13 21z" fill="#fff" fill-opacity=".24"/>']
    if label:
        parts.append(symbol(b, l, -1))
        parts.append(text(label, 32, 51.5, 5.4, l, 30))
    else:
        # без формата — символ ровно посередине / without a format the symbol sits right in the middle
        parts.append(symbol(b, l, 2))
    return svg(''.join(parts))


# ─── картридж: сам предмет, без листа / the cartridge: the object itself, no sheet ───
def cartridge(label, tone):
    b, l = TONES[tone]
    parts = [f'<path d="M14 6h36a3 3 0 0 1 3 3v42l-4.5 7h-33L11 51V9a3 3 0 0 1 3-3z" fill="{b}"/>',
             f'<path d="M19 10.5h26M19 13.5h26" stroke="{l}" stroke-opacity=".35" stroke-width="1.3" stroke-linecap="round"/>',
             f'<rect x="16" y="18" width="32" height="26" rx="3" fill="{l}"/>',
             text(label, 32, 31, 8, b, 26),
             f'<rect x="21" y="49" width="22" height="4" rx="1.5" fill="{l}" fill-opacity=".35"/>']
    return svg(''.join(parts))


# ─── какие типы чем рисуются / which types get which drawing ───
AUDIO = {
    'audio-x-generic': '', 'audio-x-tg': '', 'audio-x-adpcm': '', 'audio-x-ms-wax': '',
    'audio-mp3': 'MP3', 'audio-mpeg': 'MP3', 'audio-x-mpeg': 'MP3', 'audio-mp2': 'MP2', 'audio-x-mp2': 'MP2',
    'audio-flac': 'FLAC', 'audio-x-flac': 'FLAC', 'audio-x-flac+ogg': 'FLAC',
    'audio-ogg': 'OGG', 'audio-x-vorbis+ogg': 'OGG', 'audio-x-opus+ogg': 'OPUS', 'audio-x-speex+ogg': 'SPX',
    'audio-x-wav': 'WAV', 'audio-vnd.wave': 'WAV', 'audio-x-aiff': 'AIFF', 'audio-x-caf': 'CAF',
    'audio-m4a': 'M4A', 'audio-x-m4a': 'M4A', 'audio-mp4': 'M4A', 'audio-aac': 'AAC', 'audio-ac3': 'AC3',
    'audio-x-ms-wma': 'WMA', 'audio-midi': 'MIDI', 'audio-x-midi': 'MIDI',
    'audio-x-monkey': 'APE', 'audio-x-monkeys-audio': 'APE', 'audio-x-tta': 'TTA', 'audio-x-ofr': 'OFR', 'audio-shn': 'SHN',
    'audio-x-it': 'IT', 'audio-x-xm': 'XM', 'audio-x-xi': 'XI', 'audio-prs.sid': 'SID',
    'audio-x-pn-realaudio': 'RA', 'audio-vn.rn-realmedia': 'RA', 'audio-vnd.rn-realmedia': 'RA',
    'audio-x-mpegurl': 'M3U', 'audio-x-mp3-playlist': 'M3U', 'audio-x-playlist': 'M3U', 'audio-x-scpls': 'PLS',
}
VIDEO = {
    'video-x-generic': '', 'video-mlt-playlist': '', 'video-vivo': '', 'video-wavelet': '', 'video-x-anim': '',
    'video-x-flic': '', 'video-x-mng': '', 'video-x-nsv': '', 'video-x-sgi-movie': '', 'video-x-javafx': '',
    'video-x-google-vlc-plugin': '', 'video-x-ms-asf-plugin': '', 'video-x-ms-wmp': '',
    'video-mp4': 'MP4', 'video-x-matroska': 'MKV', 'video-webm': 'WEBM', 'video-x-msvideo': 'AVI', 'video-quicktime': 'MOV',
    'video-x-flv': 'FLV', 'video-x-ms-wmv': 'WMV', 'video-x-wmv': 'WMV', 'video-mp2t': 'TS', 'video-x-ogm+ogg': 'OGV',
    'video-x-theora+ogg': 'OGV', 'video-x-ms-asf': 'ASF', 'video-vnd.rn-realvideo': 'RV', 'audio-vnd.rn-realvideo': 'RV',
}
PROGRAMS = {
    'application-x-executable': '', 'exec': '', 'gnome-fs-executable': '',
    'gnome-mime-application-x-executable': '',
    'application-x-ms-dos-executable': 'EXE', 'application-x-msdownload': 'EXE',
    'gnome-mime-application-x-ms-dos-executable': 'EXE', 'gnome-exe-thumbnailer-generic': 'EXE',
    'gnome-exe-thumbnailer-generic-x': 'EXE', 'gnome-exe-thumbnailer-template': 'EXE',
    'application-x-msi': 'MSI',
    'application-vnd.android.package-archive': 'APK', 'android-package-archive': 'APK',
    'application-vnd.appimage': 'APP', 'application-x-appimage': 'APP',
    'application-x-iso9660-appimage': 'APP',
    'application-x-raw-floppy-disk-image': 'IMG',
}
GAMES = {
    'application-x-nes-rom': 'NES',
    'application-vnd.nintendo.snes.rom': 'SNES', 'application-x-snes-rom': 'SNES',
    'application-x-gameboy-rom': 'GB', 'application-x-gameboy-color-rom': 'GBC',
    'application-x-gba-rom': 'GBA', 'application-x-n64-rom': 'N64',
    'application-x-genesis-rom': 'MD', 'application-x-genesis-32x-rom': '32X',
    'application-x-nintendo-ds-rom': 'NDS', 'application-x-sms-rom': 'SMS',
    'application-x-gamegear-rom': 'GG', 'application-x-pc-engine-rom': 'PCE',
}

dest = os.path.join(OUT, 'scalable', 'mimetypes')
os.makedirs(dest, exist_ok=True)
made = 0


# какой из трёх акцентов у картриджа — по хэшу надписи, чтобы полка была пёстрой, как настоящая
# which of the three accents a cartridge gets: by the label's hash, so the shelf is varied like a real one
def tone_of(label):
    return sum(map(ord, label)) % 3 + 1


# аудио — первым акцентом (как плеер), программы — вторым (как система), видео — третьим
# audio in the first accent (like the player), programs in the second (like the system), video in the third
for name, label in AUDIO.items():
    open(os.path.join(dest, name + '.svg'), 'w').write(sheet(cassette, label, 1))
    made += 1
for name, label in VIDEO.items():
    open(os.path.join(dest, name + '.svg'), 'w').write(sheet(camera, label, 3))
    made += 1
for name, label in PROGRAMS.items():
    open(os.path.join(dest, name + '.svg'), 'w').write(sheet(floppy, label, 2))
    made += 1
for name, label in GAMES.items():
    open(os.path.join(dest, name + '.svg'), 'w').write(cartridge(label, tone_of(label)))
    made += 1
print(f'{dest}: {made} icons')
