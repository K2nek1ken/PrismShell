#!/usr/bin/env python3
# Prismspace Type: буквы и цифры из обычного начертания, знаки (пунктуация, скобки, стрелки, математика) — из жирного.
# Prismspace Type: letters and digits from the regular weight, symbols (punctuation, brackets, arrows, maths) from the bold one.
# usage: merge.py REGULAR.ttf BOLD.ttf OUT.ttf "Family Name"
import sys, unicodedata
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen

reg_path, bold_path, out_path, family = sys.argv[1:5]
reg, bold = TTFont(reg_path), TTFont(bold_path)

def is_symbol(cp):
    cat = unicodedata.category(chr(cp))
    return cat[0] in 'PS' and cp < 0x2E80  # знаки и символы, без CJK / punctuation and symbols, without CJK

rcmap, bcmap = reg.getBestCmap(), bold.getBestCmap()
rglyf, bglyf = reg['glyf'], bold['glyf']
bset = bold.getGlyphSet()
moved = 0
for cp, rname in rcmap.items():
    bname = bcmap.get(cp)
    if not bname or not is_symbol(cp):
        continue
    if reg['hmtx'][rname][0] != bold['hmtx'][bname][0]:
        continue  # ширина не совпала — не трогаем / the width differs: leave it
    pen = TTGlyphPen(bset)
    bset[bname].draw(pen)  # составные глифы раскладываются в контуры / composite glyphs are decomposed into outlines
    rglyf[rname] = pen.glyph()
    reg['hmtx'][rname] = bold['hmtx'][bname]
    moved += 1

# хинтинг от старых контуров к новым не подходит — убираем, экраны сглаживают и без него
# hinting made for the old outlines doesn't fit the new ones: drop it, screens antialias fine without it
for tag in ('fpgm', 'prep', 'cvt ', 'hdmx', 'LTSH', 'VDMX', 'DSIG'):
    if tag in reg:
        del reg[tag]
for name in rglyf.keys():
    g = rglyf[name]
    if hasattr(g, 'program'):
        from fontTools.ttLib.tables import ttProgram
        g.program = ttProgram.Program(); g.program.fromBytecode(b'')
reg['maxp'].maxSizeOfInstructions = 0

style = reg['name'].getDebugName(2) or 'Regular'
for rec in reg['name'].names:
    if rec.nameID in (1, 16):
        rec.string = family
    elif rec.nameID == 4:
        rec.string = f'{family} {style}'
    elif rec.nameID == 6:
        rec.string = f'{family.replace(" ", "")}-{style.replace(" ", "")}'
reg.save(out_path)
print(f'{out_path}: {moved} symbols from the bold weight')
