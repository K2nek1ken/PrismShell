# разбор своих путей svg в многоугольники и вырезание полосы под перечёркивание — без масок, чистыми контурами
# reading our own svg paths into polygons and cutting a band for the slash: no masks, plain outlines
import math, re

def _arc_points(x0, y0, rx, ry, phi, large, sweep, x1, y1, steps_per_rad=10):
    # дуга svg (по концам) → точки / an svg arc (by end points) → points
    if rx == 0 or ry == 0:
        return [(x1, y1)]
    phi = math.radians(phi)
    c, s = math.cos(phi), math.sin(phi)
    dx, dy = (x0 - x1) / 2, (y0 - y1) / 2
    x1p, y1p = c*dx + s*dy, -s*dx + c*dy
    lam = (x1p**2)/(rx**2) + (y1p**2)/(ry**2)
    if lam > 1:
        rx *= math.sqrt(lam); ry *= math.sqrt(lam)
    num = rx*rx*ry*ry - rx*rx*y1p*y1p - ry*ry*x1p*x1p
    den = rx*rx*y1p*y1p + ry*ry*x1p*x1p
    co = math.sqrt(max(num/den, 0)) if den else 0
    if large == sweep:
        co = -co
    cxp, cyp = co*rx*y1p/ry, -co*ry*x1p/rx
    cx = c*cxp - s*cyp + (x0 + x1)/2
    cy = s*cxp + c*cyp + (y0 + y1)/2
    def ang(ux, uy, vx, vy):
        a = math.atan2(ux*vy - uy*vx, ux*vx + uy*vy)
        return a
    t1 = ang(1, 0, (x1p - cxp)/rx, (y1p - cyp)/ry)
    dt = ang((x1p - cxp)/rx, (y1p - cyp)/ry, (-x1p - cxp)/rx, (-y1p - cyp)/ry)
    if not sweep and dt > 0: dt -= 2*math.pi
    if sweep and dt < 0: dt += 2*math.pi
    n = max(2, int(abs(dt) * steps_per_rad))
    pts = []
    for i in range(1, n + 1):
        t = t1 + dt * i / n
        x, y = rx*math.cos(t), ry*math.sin(t)
        pts.append((c*x - s*y + cx, s*x + c*y + cy))
    return pts

def _cubic(p0, p1, p2, p3, n=16):
    out = []
    for i in range(1, n + 1):
        t = i / n; u = 1 - t
        out.append((u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0],
                    u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]))
    return out

def flatten(d):
    # путь → список контуров (каждый — список точек) и признак замкнутости / a path → contours and whether each is closed
    toks = re.findall(r"[MmLlHhVvAaCcZz]|-?\d*\.?\d+(?:e-?\d+)?", d)
    i = 0; cmd = None; x = y = 0.0; sx = sy = 0.0
    contours = []; cur = []
    def num():
        nonlocal i
        v = float(toks[i]); i += 1; return v
    while i < len(toks):
        t = toks[i]
        if re.match(r"[A-Za-z]", t):
            cmd = t; i += 1
            if cmd in "Zz":
                if cur: contours.append((cur, True)); cur = []
                x, y = sx, sy
                continue
        rel = cmd.islower(); C = cmd.upper()
        if C == "M":
            nx, ny = num(), num()
            if rel: nx += x; ny += y
            if cur: contours.append((cur, False))
            cur = [(nx, ny)]; x, y = nx, ny; sx, sy = nx, ny
            cmd = "l" if rel else "L"
        elif C == "L":
            nx, ny = num(), num()
            if rel: nx += x; ny += y
            cur.append((nx, ny)); x, y = nx, ny
        elif C == "H":
            nx = num(); nx = nx + x if rel else nx
            cur.append((nx, y)); x = nx
        elif C == "V":
            ny = num(); ny = ny + y if rel else ny
            cur.append((x, ny)); y = ny
        elif C == "A":
            rx, ry, phi, la, sw, nx, ny = num(), num(), num(), num(), num(), num(), num()
            if rel: nx += x; ny += y
            cur += _arc_points(x, y, rx, ry, phi, int(la), int(sw), nx, ny); x, y = nx, ny
        elif C == "C":
            a1, b1, a2, b2, nx, ny = num(), num(), num(), num(), num(), num()
            if rel: a1 += x; b1 += y; a2 += x; b2 += y; nx += x; ny += y
            cur += _cubic((x, y), (a1, b1), (a2, b2), (nx, ny)); x, y = nx, ny
    if cur:
        contours.append((cur, False))
    return contours

def _area(p):
    return sum(p[i-1][0]*p[i][1] - p[i][0]*p[i-1][1] for i in range(len(p))) / 2

def _circle_pts(cx, cy, r, n=24):
    return [(cx + r*math.cos(2*math.pi*k/n), cy + r*math.sin(2*math.pi*k/n)) for k in range(n)]

def stroke_polys(pts, w):
    # обводка ломаной с круглыми концами и стыками: по прямоугольнику на отрезок и кружку на вершину (все — по часовой)
    # a polyline's stroke with round caps and joins: a rectangle per segment and a disc per vertex (all clockwise)
    h = w / 2; out = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        L = math.hypot(x1 - x0, y1 - y0)
        if L < 1e-6: continue
        nx, ny = -(y1 - y0)/L*h, (x1 - x0)/L*h
        q = [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)]
        if _area(q) < 0: q = q[::-1]
        out.append(q)
    for (x, y) in pts:
        out.append(_circle_pts(x, y, h))
    return out

def clip_half(poly, n, c):
    # Сазерленд — Ходжман по полуплоскости n·p >= c / Sutherland–Hodgman against the half-plane n·p >= c
    out = []
    L = len(poly)
    for i in range(L):
        a, b = poly[i-1], poly[i]
        da = n[0]*a[0] + n[1]*a[1] - c; db = n[0]*b[0] + n[1]*b[1] - c
        if db >= 0:
            if da < 0:
                t = da / (da - db); out.append((a[0] + (b[0]-a[0])*t, a[1] + (b[1]-a[1])*t))
            out.append(b)
        elif da >= 0:
            t = da / (da - db); out.append((a[0] + (b[0]-a[0])*t, a[1] + (b[1]-a[1])*t))
    return out

def poly_d(p):
    return "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in p) + "Z"

def cut_band(fills, lines, a, b, half):
    # всё, кроме полосы шириной 2·half вдоль отрезка a→b / everything except a band of width 2·half along a→b
    L = math.hypot(b[0]-a[0], b[1]-a[1]); ux, uy = (b[0]-a[0])/L, (b[1]-a[1])/L
    n = (-uy, ux); c0 = n[0]*a[0] + n[1]*a[1]
    polys = []
    for d in fills:
        for pts, closed in flatten(d):
            polys.append(pts)
    for d, w in lines:
        for pts, closed in flatten(d):
            if closed: pts = pts + [pts[0]]
            polys += stroke_polys(pts, w)
    out = []
    for p in polys:
        for side in (1, -1):
            q = clip_half(p, (n[0]*side, n[1]*side), side*c0 + half)
            if len(q) >= 3 and abs(_area(q)) > 0.05:
                out.append(poly_d(q))
    return out

def _offset_convex(q, gap):
    # выпуклый многоугольник (по часовой), раздутый на gap: рёбра сдвигаются наружу / a convex polygon grown by gap
    if _area(q) < 0: q = q[::-1]
    n = len(q); lines = []
    cx = sum(p[0] for p in q)/n; cy = sum(p[1] for p in q)/n
    for i in range(n):
        a, b = q[i], q[(i+1) % n]
        dx, dy = b[0]-a[0], b[1]-a[1]; L = math.hypot(dx, dy)
        if L < 1e-9: continue
        nx, ny = dy/L, -dx/L
        if nx*(cx-a[0]) + ny*(cy-a[1]) > 0: nx, ny = -nx, -ny
        lines.append((nx, ny, nx*a[0] + ny*a[1] + gap))
    return lines

def to_polys(fills, lines):
    polys = []
    for d in fills:
        for pts, closed in flatten(d):
            polys.append(pts)
    for d, w in lines:
        for pts, closed in flatten(d):
            if closed: pts = pts + [pts[0]]
            polys += stroke_polys(pts, w)
    return polys

def knock(polys, q, gap):
    # всё содержимое минус выпуклый q, раздутый на gap / all content minus convex q grown by gap
    hp = _offset_convex(q, gap)
    out = []
    for p in polys:
        for i in range(len(hp)):
            r = p
            nx, ny, c = hp[i]
            r = clip_half(r, (nx, ny), c)            # снаружи ребра i / outside edge i
            for j in range(i):
                if len(r) < 3: break
                mx, my, cj = hp[j]
                r = clip_half(r, (-mx, -my), -cj)    # внутри рёбер до i / inside the edges before i
            if len(r) >= 3 and abs(_area(r)) > 0.02:
                out.append(r)
    return out
