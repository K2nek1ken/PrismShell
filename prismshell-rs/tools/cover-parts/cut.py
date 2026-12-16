# вырезает детали для своих обложек: фон прочь (и белый, и нарисованная «шахматка»), линии — серебром на прозрачном
import sys, os, glob
import numpy as np
from PIL import Image
from scipy import ndimage

src, dst = sys.argv[1], sys.argv[2]
# третий аргумент — свой план JSON {"номер": ["вид", "способ"]}, четвёртый — приставка имён (чтобы наборы не перезаписали
# друг друга) / the third argument is a JSON plan of our own, the fourth a name prefix (so sets don't overwrite each other)
import json
PREFIX = sys.argv[4] if len(sys.argv) > 4 else 'p'

# номер на листе -> (вид, способ); None — пропустить
PLAN = {
 2:('vertical','light'), 3:('vertical','alpha'), 4:('vertical','alpha'), 5:('corner','alpha'), 6:('vertical','alpha'),
 7:('vertical','alpha'), 8:('corner','alpha'), 10:('vertical','light'), 11:('wings','dark'), 12:('ring','chrome'),
 13:('sparkle','light'), 14:('corner','light'), 17:('ring','chrome'), 18:('band','chrome'), 19:('ring','dark'),
 20:('vertical','chrome'), 21:('shard','chrome'), 22:('shard','chrome'), 23:('shard','chrome'), 24:('band','chrome'),
 25:('vertical','dark'), 26:('vertical','light'), 27:('ring','chrome'), 28:('ring','chrome'), 29:('wings','dark'),
 30:('band','dark'), 31:('band','dark'), 32:('vertical','alpha'),
}
if len(sys.argv) > 3:
    PLAN = {int(k): tuple(v) for k, v in json.loads(sys.argv[3]).items()}
fs = sorted(glob.glob(os.path.join(src, '*')))
for i, f in enumerate(fs):
    if i not in PLAN: continue
    kind, how = PLAN[i]
    im = Image.open(f); im.load()
    if how == 'alpha':
        a = np.asarray(im.convert('RGBA')).astype(np.float32)
        lum = a[..., :3].mean(-1)
        alpha = a[..., 3] / 255.0
        # тёмные линии на прозрачном: чем темнее, тем гуще; цвет — светлое серебро
        ink = np.clip((255 - lum) / 200.0, 0.25, 1.0) * alpha
        val = np.clip(255 - lum * 0.35, 170, 255)
        out_a, out_v = ink, val
    else:
        g = np.asarray(im.convert('L')).astype(np.float32)
        rgb = np.asarray(im.convert('RGB')).astype(np.float32)
        sat = rgb.max(-1) - rgb.min(-1)
        if how == 'light':
            out_a = np.clip((g - 30) / 170.0, 0, 1)
            out_v = np.full_like(g, 245.0)
        elif how == 'dark':
            out_a = np.clip((210 - g) / 150.0, 0, 1)
            out_v = np.full_like(g, 245.0)
        else:  # chrome: фон — светлое малонасыщенное, связанное с краем; внутри — серебро наоборот
            bgish = (g > 185) & (sat < 30)
            lab, n = ndimage.label(bgish)
            edge = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))) - {0}
            # внутренние куски нарисованной «шахматки»: и белые, и серые клетки вперемешку, кусок не крошечный
            # inner bits of a drawn checkerboard: white and grey cells mixed, the piece isn't tiny
            sizes = ndimage.sum(np.ones_like(g), lab, range(1, n + 1))
            whites = ndimage.sum(g > 245, lab, range(1, n + 1))
            greys = ndimage.sum((g > 230) & (g < 245), lab, range(1, n + 1))
            area = g.size
            for k in range(1, n + 1):
                if sizes[k-1] > area * 0.002 and whites[k-1] > sizes[k-1] * 0.15 and greys[k-1] > sizes[k-1] * 0.15:
                    edge.add(k)
            bg = np.isin(lab, list(edge))
            obj = ~bg
            obj = ndimage.binary_opening(obj, iterations=1)
            soft = ndimage.gaussian_filter(obj.astype(np.float32), 0.8)
            out_a = soft
            out_v = np.clip(255 - g * 0.8, 120, 255)
    # рамка картинки в 3 px — прочь (у некоторых по краю линия) / a 3 px picture border goes (some have a line along the edge)
    out_a = out_a.copy(); out_a[:3] = 0; out_a[-3:] = 0; out_a[:, :3] = 0; out_a[:, -3:] = 0
    m = out_a > 0.06
    if not m.any(): continue
    ys, xs = np.where(m)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgba = np.zeros((y1 - y0, x1 - x0, 4), np.uint8)
    v = out_v[y0:y1, x0:x1]
    rgba[..., 0] = v; rgba[..., 1] = v; rgba[..., 2] = np.clip(v + 4, 0, 255)
    rgba[..., 3] = (np.clip(out_a[y0:y1, x0:x1], 0, 1) * 255).astype(np.uint8)
    o = Image.fromarray(rgba, 'RGBA')
    o.thumbnail((900, 900), Image.LANCZOS)
    os.makedirs(os.path.join(dst, kind), exist_ok=True)
    o.save(os.path.join(dst, kind, f'{PREFIX}{i:02d}.png'))
    print(i, kind, how, o.size)
