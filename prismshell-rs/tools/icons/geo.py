# генератор минималистичных значков prismshell: простые плоские формы на сетке 24×24
# a generator of prismshell's minimalist icons: simple flat forms on a 24×24 grid
# Сплошные формы — по часовой, вырезы — против (правило nonzero: Аманэ сливает всё в один контур для поворотов),
# линии — толстые штрихи с круглыми концами. Вариант A — заливка, B — те же формы контуром.
import math

SW = 2.2  # толщина линий / line weight

def f(x): return f"{x:.2f}".rstrip("0").rstrip(".")

def circle(cx, cy, r, hole=False):
    s = 0 if hole else 1
    return f"M{f(cx-r)} {f(cy)}A{f(r)} {f(r)} 0 1 {s} {f(cx+r)} {f(cy)}A{f(r)} {f(r)} 0 1 {s} {f(cx-r)} {f(cy)}Z"

def rrect(x, y, w, h, r, hole=False):
    r = min(r, w/2, h/2)
    if not hole:
        return (f"M{f(x+r)} {f(y)}H{f(x+w-r)}A{f(r)} {f(r)} 0 0 1 {f(x+w)} {f(y+r)}V{f(y+h-r)}A{f(r)} {f(r)} 0 0 1 {f(x+w-r)} {f(y+h)}"
                f"H{f(x+r)}A{f(r)} {f(r)} 0 0 1 {f(x)} {f(y+h-r)}V{f(y+r)}A{f(r)} {f(r)} 0 0 1 {f(x+r)} {f(y)}Z")
    return (f"M{f(x+r)} {f(y)}A{f(r)} {f(r)} 0 0 0 {f(x)} {f(y+r)}V{f(y+h-r)}A{f(r)} {f(r)} 0 0 0 {f(x+r)} {f(y+h)}H{f(x+w-r)}"
            f"A{f(r)} {f(r)} 0 0 0 {f(x+w)} {f(y+h-r)}V{f(y+r)}A{f(r)} {f(r)} 0 0 0 {f(x+w-r)} {f(y)}Z")

def ring(cx, cy, r, w):
    return circle(cx, cy, r) + circle(cx, cy, r - w, hole=True)

def poly(pts, r=1.2, hole=False):
    # многоугольник со скруглёнными углами / a polygon with rounded corners
    n = len(pts)
    # направление: сплошное — по часовой (как остальные формы), дыра — против / orientation: a solid clockwise like the
    # other forms, a hole counter-clockwise
    area = sum(pts[i-1][0]*pts[i][1] - pts[i][0]*pts[i-1][1] for i in range(n))
    if (area < 0) != hole:
        pts = pts[::-1]
        if isinstance(r, (list, tuple)): r = list(r)[::-1]
    out = []
    for i in range(n):
        p0, p1, p2 = pts[i-1], pts[i], pts[(i+1) % n]
        v1 = (p0[0]-p1[0], p0[1]-p1[1]); v2 = (p2[0]-p1[0], p2[1]-p1[1])
        l1 = math.hypot(*v1); l2 = math.hypot(*v2)
        ang = math.acos(max(-1, min(1, (v1[0]*v2[0]+v1[1]*v2[1])/(l1*l2))))
        ri = r[i] if isinstance(r, (list, tuple)) else r
        d = min(ri / math.tan(ang/2), l1/2, l2/2)
        a = (p1[0]+v1[0]/l1*d, p1[1]+v1[1]/l1*d); b = (p1[0]+v2[0]/l2*d, p1[1]+v2[1]/l2*d)
        rr = d * math.tan(ang/2)
        cross = v1[0]*v2[1]-v1[1]*v2[0]
        sweep = 1 if cross < 0 else 0
        out.append(("L" if out else "M") + f"{f(a[0])} {f(a[1])}" + f"A{f(rr)} {f(rr)} 0 0 {sweep} {f(b[0])} {f(b[1])}")
    return "".join(out) + "Z"

def arc_pts(cx, cy, r, a0, a1):
    # дуга от угла a0 до a1 (градусы, 0 — вправо, по часовой) / an arc from a0 to a1 degrees
    x0, y0 = cx + r*math.cos(math.radians(a0)), cy + r*math.sin(math.radians(a0))
    x1, y1 = cx + r*math.cos(math.radians(a1)), cy + r*math.sin(math.radians(a1))
    large = 1 if (a1 - a0) % 360 > 180 else 0
    return f"M{f(x0)} {f(y0)}A{f(r)} {f(r)} 0 {large} 1 {f(x1)} {f(y1)}"

class Icon:
    def __init__(self): self.fills = []; self.lines = []
    def fill(self, d): self.fills.append(d); return self
    def line(self, d, w=SW): self.lines.append((d, w)); return self
    def svg(self, variant="A"):
        body = []
        if variant == "A":
            if self.fills: body.append(f'<path d="{"".join(self.fills)}"/>')
        else:
            # контур: сплошные формы — обводкой (вырезы остаются линиями) / outlined: solids as strokes
            for d in self.fills:
                body.append(f'<path d="{d}" fill="none" stroke="#000" stroke-width="1.8" stroke-linejoin="round"/>')
        for d, w in self.lines:
            body.append(f'<path d="{d}" fill="none" stroke="#000" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>')
        return f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{"".join(body)}</svg>\n'

def cut_slash(icon, a=(4.5, 4.5), b=(19.5, 19.5)):
    # перечёркивание с просветом (маска; при повороте просвет пропадает, перечёркивание остаётся)
    # a slash with a gap (a mask; when turned the gap disappears, the slash stays)
    icon.slash = (a, b)
    return icon

def crescent(cx, cy, r, ox, oy, r2):
    # полумесяц: круг r без круга r2, сдвинутого на (ox, oy) / a crescent: circle r minus circle r2 shifted by (ox, oy)
    d = math.hypot(ox, oy)
    a = (r*r - r2*r2 + d*d) / (2*d)
    h = math.sqrt(max(r*r - a*a, 0))
    ux, uy = ox/d, oy/d
    px, py = cx + ux*a, cy + uy*a
    p1 = (px - uy*h, py + ux*h); p2 = (px + uy*h, py - ux*h)
    return (f"M{f(p1[0])} {f(p1[1])}A{f(r)} {f(r)} 0 1 1 {f(p2[0])} {f(p2[1])}"
            f"A{f(r2)} {f(r2)} 0 0 0 {f(p1[0])} {f(p1[1])}Z")

_orig_svg = Icon.svg
def _svg(self, variant="A"):
    sl = getattr(self, "slash", None)
    if not sl:
        return _orig_svg(self, variant)
    from clip import cut_band
    (ax, ay), (bx, by) = sl
    polys = cut_band(self.fills, self.lines, (ax, ay), (bx, by), SW/2 + 1.5)
    line = f"M{f(ax)} {f(ay)}L{f(bx)} {f(by)}"
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{"".join(polys)}"/>'
            f'<path d="{line}" fill="none" stroke="#000" stroke-width="{SW}" stroke-linecap="round"/></svg>\n')
Icon.svg = _svg

# кольцо и рамка, которые в контурном варианте рисуются одной линией по середине
# a ring and a frame that the outlined variant draws as one line down the middle
def _ring(self, cx, cy, r, w):
    self.fills.append(ring(cx, cy, r, w))
    self.b_lines = getattr(self, "b_lines", []) + [(circle(cx, cy, r - w/2), 1.8)]
    self.b_skip = getattr(self, "b_skip", 0) + 1
    return self
def _frame(self, x, y, w, h, r, t):
    self.fills.append(rrect(x, y, w, h, r) + rrect(x+t, y+t, w-2*t, h-2*t, max(r-t, 0.8), hole=True))
    self.b_lines = getattr(self, "b_lines", []) + [(rrect(x+t/2, y+t/2, w-t, h-t, max(r-t/2, 1)), 1.8)]
    return self
Icon.ring = _ring
Icon.frame = _frame

_svg2 = Icon.svg
def _svg3(self, variant="A"):
    if variant == "B" and getattr(self, "b_lines", None):
        # кольца и рамки — линиями, остальное как было / rings and frames as lines, the rest as before
        keep = [d for d in self.fills if not any(d.startswith(x[0][:12]) for x in [])]
        saved_f, saved_l = self.fills, self.lines
        ringset = {ring_d for ring_d in getattr(self, "_ring_ds", [])}
        self.fills = [d for d in self.fills if d not in ringset]
        self.lines = self.lines + self.b_lines
        out = _svg2(self, variant)
        self.fills, self.lines = saved_f, saved_l
        return out
    return _svg2(self, variant)
Icon.svg = _svg3

def _track(fn):
    def w(self, *a):
        before = list(self.fills)
        fn(self, *a)
        self._ring_ds = getattr(self, "_ring_ds", []) + [d for d in self.fills if d not in before]
        return self
    return w
Icon.ring = _track(_ring)
Icon.frame = _track(_frame)

# ─── выбивка: место под деталь с просветом / knocking out: room for a detail, with a gap ───
def _knock(self, q, gap=1.3):
    from clip import to_polys, knock, poly_d
    polys = to_polys(self.fills, self.lines)
    self.fills = [poly_d(p) for p in knock(polys, q, gap)]
    self.lines = []
    return self
Icon.knock = _knock

def circ_pts(cx, cy, r, n=28):
    return [(cx + r*math.cos(2*math.pi*k/n), cy + r*math.sin(2*math.pi*k/n)) for k in range(n)]

def rect_pts(x, y, w, h):
    return [(x, y), (x+w, y), (x+w, y+h), (x, y+h)]

def arrow_head(tip, d, size=4.2, r=0.6):
    # треугольник-наконечник с вершиной tip, смотрит по направлению d / an arrowhead with its tip at tip, facing d
    L = math.hypot(*d); ux, uy = d[0]/L, d[1]/L
    bx, by = tip[0] - ux*size, tip[1] - uy*size
    px, py = -uy*size*0.62, ux*size*0.62
    return poly([tip, (bx + px, by + py), (bx - px, by - py)], r)

def star_pts(cx, cy, R, r, n=5, rot=-90):
    pts = []
    for k in range(2*n):
        rad = R if k % 2 == 0 else r
        a = math.radians(rot + k*180/n)
        pts.append((cx + rad*math.cos(a), cy + rad*math.sin(a)))
    return pts

_svg_prev = Icon.svg
def _svg_rot(self, variant="A"):
    s = _svg_prev(self, variant)
    rot = getattr(self, "rotate", None)
    if not rot:
        return s
    head, body = s.split(">", 1)
    body = body.rsplit("</svg>", 1)[0]
    return f'{head}><g transform="rotate({rot} 12 12)">{body}</g></svg>\n'
Icon.svg = _svg_rot

def rrect_pts(x, y, w, h, r, n=6):
    # скруглённый прямоугольник точками — для выбивки / a rounded rectangle as points, for knocking out
    r = min(r, w/2, h/2); pts = []
    for (cx, cy, a0) in ((x+w-r, y+r, -90), (x+w-r, y+h-r, 0), (x+r, y+h-r, 90), (x+r, y+r, 180)):
        for k in range(n + 1):
            a = math.radians(a0 + 90*k/n)
            pts.append((cx + r*math.cos(a), cy + r*math.sin(a)))
    return pts

def ellipse(cx, cy, rx, ry, rot=0.0):
    # эллипс, повёрнутый на rot градусов, по часовой / an ellipse turned by rot degrees, clockwise
    a = math.radians(rot)
    p0 = (cx + rx*math.cos(a), cy + rx*math.sin(a)); p1 = (cx - rx*math.cos(a), cy - rx*math.sin(a))
    return (f"M{f(p0[0])} {f(p0[1])}A{f(rx)} {f(ry)} {f(rot)} 1 1 {f(p1[0])} {f(p1[1])}"
            f"A{f(rx)} {f(ry)} {f(rot)} 1 1 {f(p0[0])} {f(p0[1])}Z")

def along(c, u, n, s, h):
    return (c[0] + u[0]*s + n[0]*h, c[1] + u[1]*s + n[1]*h)
