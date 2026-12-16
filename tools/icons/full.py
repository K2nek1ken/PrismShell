# все значки prismshell в стиле «плоские простые формы» (A) / all prismshell icons in the "flat simple forms" style (A)
import math, sys, os
sys.path.insert(0, ".")
from geo import *
import pilot
I = dict(pilot.I)
def new(name): I[name] = Icon(); return I[name]
W = 2.4  # толщина «стрелочных» линий / the weight of arrow-like lines

SPK = [(3.5, 9), (7.5, 9), (12.5, 5), (12.5, 19), (7.5, 15), (3.5, 15)]

def cloud(ic, dy=0.0, k=1.0):
    # облако: основание-пилюля и два бугра / a cloud: a pill base and two bumps
    ic.fill(rrect(2.5, 12.5*k + dy, 19, 7*k, 3.5*k)); ic.fill(circle(8.5, 12.5*k + dy, 4.3*k)); ic.fill(circle(14.5, 10.5*k + dy, 5.5*k))
    return ic

def cross_knock(ic, cx, cy, arm, hw):
    ic.knock(rect_pts(cx - arm, cy - hw, 2*arm, 2*hw), 0.0); ic.knock(rect_pts(cx - hw, cy - arm, 2*hw, 2*arm), 0.0)

# ─── стрелки и шевроны / arrows and chevrons ───
new("arrow_down").line("M12 4.5V19.2M6.3 13.5L12 19.2L17.7 13.5", W)
new("arrow_up").line("M12 19.5V4.8M6.3 10.5L12 4.8L17.7 10.5", W)
new("arrow_right").line("M4.5 12H19.2M13.5 6.3L19.2 12L13.5 17.7", W)
new("chevron_down").line("M6 9.5L12 15.5L18 9.5", W)
new("chevron_up").line("M6 14.5L12 8.5L18 14.5", W)
new("chevron_left").line("M14.5 6L8.5 12L14.5 18", W)
new("chevron_right").line("M9.5 6L15.5 12L9.5 18", W)
new("minus").line("M5 12H19", 2.6)
new("minimize").line("M6 18H18", 2.6)
new("code").line("M8.5 7L3.5 12L8.5 17M15.5 7L20.5 12L15.5 17", W)
new("fullscreen").line("M4 9V4H9M15 4H20V9M20 15V20H15M9 20H4V15", W)
new("open_in_full").line("M14 4H20V10M20 4L13.5 10.5M10 20H4V14M4 20L10.5 13.5", W)

# ─── батарея (кроме рисунков неко) / battery (except neko's drawings) ───
ic = new("battery_full"); ic.fill(rrect(9.5, 2, 5, 3, 1)); ic.fill(rrect(6.5, 4, 11, 18, 2.6))
ic = new("battery_3"); ic.fill(rrect(9.5, 2, 5, 3, 1)); ic.frame(6.5, 4, 11, 18, 2.6, 2.2); ic.fill(rrect(9, 12.5, 6, 7, 1))
ic = new("battery_alert"); ic.fill(rrect(9.5, 2, 5, 3, 1)); ic.frame(6.5, 4, 11, 18, 2.6, 2.2); ic.line("M12 8.5V13.3", W); ic.fill(circle(12, 17, 1.3))

# ─── связь / connectivity ───
ic = new("cell")
for i, h in enumerate((4, 8, 12, 16)):
    ic.fill(rrect(3.5 + i*4.8, 20 - h, 3.2, h, 1.6))
ic = new("ethernet"); ic.fill(rrect(9, 2.5, 6, 5.5, 1.6)); ic.fill(rrect(3, 16, 6, 5.5, 1.6)); ic.fill(rrect(15, 16, 6, 5.5, 1.6))
ic.line("M12 8V12M6 16V12H18V16", 2.2)
ic = new("public"); ic.ring(12, 12, 9.5, 2.2); ic.line("M12 2.8C8.6 6.3 8.6 17.7 12 21.2C15.4 17.7 15.4 6.3 12 2.8", 1.9); ic.line("M3 12H21", 1.9)
ic = new("vpn"); ic.fill("M12 2.5L19.5 5.4V11C19.5 15.8 16.4 19.7 12 21.5C7.6 19.7 4.5 15.8 4.5 11V5.4Z")
ic = new("usb"); ic.fill(rrect(8.3, 2, 7.4, 3.7, 0.4)); ic.knock(rrect_pts(9.9, 2.75, 1.25, 2.1, 0.62), 0); ic.knock(rrect_pts(12.85, 2.75, 1.25, 2.1, 0.62), 0)
ic.fill("M7.2 6.2H16.8V12.4A2.4 2.4 0 0 1 14.4 14.8H9.6A2.4 2.4 0 0 1 7.2 12.4Z"); ic.fill(rrect(10.75, 13.5, 2.5, 8.8, 1.25))

# ─── звук / sound ───
ic = new("vol_down"); ic.fill(poly(SPK, 1.3)); ic.line(arc_pts(12.5, 12, 3.8, -45, 45))
ic = new("headphones"); ic.line(arc_pts(12, 13.5, 8, 180, 360), W); ic.fill(rrect(3, 12.5, 5.2, 8.5, 2.6)); ic.fill(rrect(15.8, 12.5, 5.2, 8.5, 2.6))
ic = new("mic_off"); ic.fill(rrect(8.5, 2.8, 7, 12, 3.5)); ic.line("M5.5 11.5a6.5 6.5 0 0 0 13 0"); ic.line("M12 18.2V21"); cut_slash(ic, (3.5, 3.5), (20.5, 20.5))
ic = new("queue"); ic.line("M4 6H15M4 11H15M4 16H10", W); ic.fill(circle(16.6, 18.2, 2.6)); ic.line("M19.1 18V8.5H21.2", 2.2)
ic = new("playlist_add"); ic.line("M4 6H15M4 11H15M4 16H10", W); ic.line("M17.5 12.5V20.5M13.5 16.5H21.5", W)
ic = new("skip_previous"); ic.fill(poly([(19.5, 5.5), (9.5, 12), (19.5, 18.5)], 1.8)); ic.fill(rrect(4.6, 5.5, 3.4, 13, 1.7))
ic = new("shuffle"); ic.line("M3.5 7H7.3L15.2 17H16.4M3.5 17H7.3L9.6 14.3M13.9 9.7L15.2 7H16.4", 2.2)
ic.fill(arrow_head((21.8, 7), (1, 0), 5.6, 0.6)); ic.fill(arrow_head((21.8, 17), (1, 0), 5.6, 0.6))
ic = new("repeat"); ic.line("M4.5 11V10a3 3 0 0 1 3-3H16.3M19.5 13V14a3 3 0 0 1-3 3H7.7", 2.2)
ic.fill(arrow_head((21.3, 7), (1, 0), 5.2, 0.6)); ic.fill(arrow_head((2.7, 17), (-1, 0), 5.2, 0.6))
ic = new("repeat_one"); ic.line("M4.5 11V10a3 3 0 0 1 3-3H16.3M19.5 13V14a3 3 0 0 1-3 3H7.7", 2.2)
ic.fill(arrow_head((21.3, 7), (1, 0), 5.2, 0.6)); ic.fill(arrow_head((2.7, 17), (-1, 0), 5.2, 0.6)); ic.fill(circle(12, 12, 1.9))
ic = new("movie"); ic.fill(rrect(3, 9.2, 18, 11.3, 2.4)); ic.fill(rrect(3, 3.8, 18, 3.8, 1.4))
ic.knock([(8.2, 3.5), (10.4, 3.5), (8.6, 8), (6.4, 8)], 0); ic.knock([(14.2, 3.5), (16.4, 3.5), (14.6, 8), (12.4, 8)], 0)
ic = new("videocam"); ic.fill(rrect(2.5, 6, 13, 12, 2.6)); ic.fill(poly([(16.8, 10), (21.5, 7), (21.5, 17), (16.8, 14)], 1))
ic = new("tv"); ic.fill(rrect(2.5, 4, 19, 13.5, 2.6)); ic.line("M8 20.5H16", W)

# ─── устройства / devices ───
ic = new("laptop"); ic.fill(rrect(4.5, 4.5, 15, 11, 2)); ic.fill(rrect(2, 17, 20, 2.8, 1.4))
ic = new("phone"); ic.fill(rrect(6, 2.5, 12, 19, 3)); ic.knock(rrect_pts(10, 4.8, 4, 1.4, 0.7), 0); ic.knock(circ_pts(12, 18.3, 1.25), 0)
ic = new("mouse"); ic.fill(rrect(6, 3, 12, 18, 6)); ic.knock(rrect_pts(11.1, 6.2, 1.8, 4.6, 0.9), 0)
ic = new("keyboard"); ic.fill(rrect(2, 5.5, 20, 13, 3))
for row, y in enumerate((8.6, 11.6)):
    for k in range(5):
        ic.knock(rrect_pts(4.6 + k*3.2, y, 2, 2, 0.6), 0)
ic.knock(rrect_pts(7.5, 14.7, 9, 1.9, 0.9), 0)
ic = new("hdd"); ic.fill(poly([(5.6, 3.8), (18.4, 3.8), (21.5, 10.3), (2.5, 10.3)], 1.4)); ic.fill(rrect(2.5, 11.6, 19, 8.6, 2.4))
ic.knock(circ_pts(17.3, 15.9, 1.45), 0); ic.knock(rrect_pts(5.5, 15.1, 6.5, 1.6, 0.8), 0)
def chip(ic, pins=2):
    ic.fill(rrect(6, 6, 12, 12, 2.6))
    xs = (9.5, 14.5) if pins == 2 else (8.5, 12, 15.5)
    d = "".join(f"M{x} 2.8V6M{x} 18V21.2M2.8 {x}H6M18 {x}H21.2" for x in xs)
    ic.line(d, 2)
    return ic
ic = chip(new("memory")); ic.knock(rrect_pts(9.5, 9.5, 5, 5, 1.2), 0)
ic = new("microchip"); ic.fill(rrect(3, 7.5, 18, 9, 2)); ic.knock(circ_pts(3, 12, 2), 0)
ic.line("M7.5 4V7.5M12 4V7.5M16.5 4V7.5M7.5 16.5V20M12 16.5V20M16.5 16.5V20", 2)
ic = new("ram"); ic.fill(rrect(2.5, 6.5, 19, 9, 2)); ic.line("M6 15.5V18.5M10 15.5V18.5M14 15.5V18.5M18 15.5V18.5", 2)
for k in range(4):
    ic.knock(rrect_pts(4.6 + k*4, 9, 2.8, 4, 0.7), 0)
ic = new("gamepad"); ic.fill(rrect(2, 6.5, 20, 11.5, 5.75)); cross_knock(ic, 7.6, 12.2, 2.7, 0.95)
ic.knock(circ_pts(15.6, 10.8, 1.35), 0); ic.knock(circ_pts(18.1, 13.4, 1.35), 0)
ic = new("sports_esports"); ic.fill(rrect(3.5, 6, 17, 9, 4.5)); ic.fill(ellipse(6.6, 15, 4.3, 2.7, 62)); ic.fill(ellipse(17.4, 15, 4.3, 2.7, -62))
cross_knock(ic, 8, 10.6, 2.3, 0.9); ic.knock(circ_pts(15.4, 9.6, 1.2), 0); ic.knock(circ_pts(17.6, 11.8, 1.2), 0)
ic = new("plug"); ic.line("M9 3V7.5M15 3V7.5", W); ic.fill(rrect(6, 7, 12, 7, 2.5)); ic.fill(poly([(7, 12), (17, 12), (14, 17.5), (10, 17.5)], 1.2)); ic.line("M12 17V21.5", W)

# ─── файлы и окна / files and windows ───
PAGE = [(5, 2.5), (13.8, 2.5), (19, 7.7), (19, 21.5), (5, 21.5)]
new("file").fill(poly(PAGE, 2))
ic = new("description"); ic.fill(poly(PAGE, 2)); ic.knock(rrect_pts(8, 11.4, 8, 2, 1), 0); ic.knock(rrect_pts(8, 15.4, 5.5, 2, 1), 0)
ic = new("note_add"); ic.fill(poly(PAGE, 2)); cross_knock(ic, 12, 14.3, 3.6, 1.1)
ic = new("clipboard"); ic.frame(4.5, 4.5, 15, 17, 2.6, 2.2); ic.fill(rrect(8.3, 2.5, 7.4, 4.6, 1.8))
ic = new("archive"); ic.fill(rrect(3, 3.5, 18, 5, 2)); ic.fill(rrect(4.5, 9.8, 15, 10.7, 2.4)); ic.knock(rrect_pts(9.3, 12.6, 5.4, 2.2, 1.1), 0)
ic = new("folder_open"); ic.fill(rrect(2.5, 4, 8.5, 5, 2)); ic.fill(rrect(2.5, 6.5, 17, 14, 2.4))
FRONT = [(6.2, 10.6), (22, 10.6), (19, 20.5), (2.6, 20.5)]
ic.knock(FRONT, 1.3); ic.fill(poly(FRONT, 1.5))
ic = new("window"); ic.fill(rrect(3, 4, 18, 16, 2.6)); ic.knock(rrect_pts(5.2, 9.2, 13.6, 8.6, 1), 0)
ic = new("l_float"); ic.fill(rrect(3, 3, 13, 11, 2.5)); ic.knock(rrect_pts(8, 9, 13, 11, 2.5), 1.3); ic.fill(rrect(8, 9, 13, 11, 2.5))
ic = new("l_grid")
for x, y in ((3, 3), (13, 3), (3, 13), (13, 13)):
    ic.fill(rrect(x, y, 8, 8, 2))
ic = new("l_scroller"); ic.fill(rrect(2.5, 5.5, 5, 13, 2)); ic.fill(rrect(9.5, 3.5, 5, 17, 2)); ic.fill(rrect(16.5, 5.5, 5, 13, 2))
# стопка — лента, повёрнутая набок: три полосы во всю ширину, средняя шире / the stack: the strip turned on its side, three
# full-width bars, the middle one wider
ic = new("l_stack"); ic.fill(rrect(5.5, 2.5, 13, 5, 2)); ic.fill(rrect(3.5, 9.5, 17, 5, 2)); ic.fill(rrect(5.5, 16.5, 13, 5, 2))
ic = new("l_tile"); ic.fill(rrect(3, 3, 9.5, 18, 2.5)); ic.fill(rrect(14.5, 3, 6.5, 8, 2.2)); ic.fill(rrect(14.5, 13, 6.5, 8, 2.2))
ic = new("dashboard"); ic.fill(rrect(3.5, 3.5, 7.5, 10, 2)); ic.fill(rrect(13, 3.5, 7.5, 6, 2)); ic.fill(rrect(3.5, 15.5, 7.5, 5, 2)); ic.fill(rrect(13, 11.5, 7.5, 9, 2))
ic = new("open_in_browser"); ic.fill(rrect(3, 4, 18, 5.5, 2.6)); ic.frame(3, 4, 18, 16, 2.6, 2.2); ic.line("M12 17.5V12.2M9.2 14.6L12 11.8L14.8 14.6", 2.2)
ic = new("logout"); ic.line("M10 4H6.5a2 2 0 0 0-2 2V18a2 2 0 0 0 2 2H10", 2.2); ic.line("M10 12H19.5M16 8.5L19.5 12L16 15.5", W)
ic = new("wallpaper"); ic.line("M4 8.5V4H8.5M15.5 4H20V8.5M20 15.5V20H15.5M8.5 20H4V15.5", 2.2)
ic.fill(poly([(7, 16.5), (10.5, 11.5), (13.2, 14.6), (14.8, 12.8), (17, 16.5)], 0.7)); ic.fill(circle(15, 8.8, 1.5))
new("list").line("M9.5 7H20M9.5 12H20M9.5 17H20", W).fill(circle(5, 7, 1.5)).fill(circle(5, 12, 1.5)).fill(circle(5, 17, 1.5))
ic = new("more_vert"); ic.fill(circle(12, 5.5, 2)); ic.fill(circle(12, 12, 2)); ic.fill(circle(12, 18.5, 2))
ic = new("info"); ic.fill(circle(12, 12, 9.5)); ic.knock(rrect_pts(10.9, 10.3, 2.2, 7.2, 1.1), 0); ic.knock(circ_pts(12, 7.4, 1.45), 0)
ic = new("sliders"); ic.line("M4 7H20M4 12H20M4 17H20", 2.2)
for x, y in ((15, 7), (8.5, 12), (13, 17)):
    ic.knock(circ_pts(x, y, 2.7), 1.2)
for x, y in ((15, 7), (8.5, 12), (13, 17)):
    ic.fill(circle(x, y, 2.7))

# ─── вещи / things ───
ic = new("key"); ic.fill(circle(7, 12, 5)); ic.knock(circ_pts(7, 12, 2.1), 0); ic.fill(rrect(10.6, 9.9, 11, 4.2, 1.2))
ic.knock(rect_pts(14.8, 12.3, 1.7, 2.4), 0); ic.knock(rect_pts(18.2, 12.3, 1.7, 2.4), 0)
# трубный ключ (неко: «мне он всегда больше нравился»): ручка вниз-вправо с отверстием, корпус, крюк сверху и нижняя губка —
# между ними зев / a pipe wrench (neko: "I always liked it more"): the handle down-right with a hole, the body, the hook on top and
# the lower jaw, the mouth between them
ic = new("wrench"); _c = (12, 12); _u = (0.7071, -0.7071); _v = (0.7071, 0.7071)
P = lambda s_, h_: along(_c, _u, _v, s_, h_)
ic.fill(poly([P(-8.8, -1.6), P(1.4, -2.2), P(1.4, 1.8), P(-8.8, 1.2)], 0.6)); ic.fill(ellipse(*P(-9.2, -0.2), 2.8, 2.3, -45))
ic.fill(poly([P(0.6, -1.9), P(4.2, -1.9), P(4.2, -4.3), P(6.4, -4.3), P(6.4, 0.5), P(8.4, 0.5), P(8.4, -4.3), P(10.8, -4.3), P(10.8, 3.0), P(0.6, 3.0)], [1.0, 0.5, 0.8, 0.6, 0.6, 0.6, 0.8, 1.9, 3.0, 1.2]))
ic.fill(poly([P(2.8, 4.1), P(6.0, 4.1), P(6.0, 6.7), P(2.8, 6.7)], 0.8))
ic.line("M%.2f %.2fL%.2f %.2f" % (*P(2.4, 5.4), *P(-2.8, 5.4)), 1.9)
ic = new("build"); _c = (15.4, 8.6); _a = (0.7071, 0.7071); _b = (-0.7071, 0.7071)
ic.fill(poly([(_c[0] + _a[0]*sa*5.4 + _b[0]*sb*2.7, _c[1] + _a[1]*sa*5.4 + _b[1]*sb*2.7) for sa, sb in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1.3))
ic.line("M14 10L4.8 19.2", 3.1)
ic = new("colorize"); _c = (16.4, 7.6); _u = (-0.7071, 0.7071); _n = (0.7071, 0.7071)
ic.fill(ellipse(*along(_c, _u, _n, -1.2, 0), 3.5, 2.7, 135)); ic.line("M%.2f %.2fL%.2f %.2f" % (*along(_c, _u, _n, 3.2, -3.4), *along(_c, _u, _n, 3.2, 3.4)), 2.4)
ic.fill(poly([along(_c, _u, _n, 4.4, -1.6), along(_c, _u, _n, 4.4, 1.6), along(_c, _u, _n, 13.6, 0.5), along(_c, _u, _n, 15.2, 0), along(_c, _u, _n, 13.6, -0.5)], 0.5))
ic = new("palette"); ic.fill(circle(12, 12, 9.5))
for x, y in ((7.3, 11.2), (9.6, 7), (14.4, 7), (16.8, 11.2)):
    ic.knock(circ_pts(x, y, 1.6), 0)
ic.knock(circ_pts(18.4, 17.8, 3.6), 0)
from clip import flatten as _flat
def paw(ic, t=1.5):
    # контур лапки: у каждой части своё кольцо (внешний контур по часовой, дыра против); пальцы стоят так, чтобы кольца
    # сливались, но не заходили внутрь соседа — дыры остаются чистыми / the paw's outline: each part its own ring (the outer
    # contour clockwise, the hole counter-clockwise); the toes stand so the rings merge but never enter a neighbour, so the
    # holes stay clean
    from clip import _offset_convex
    tri = [(9.2, 11.2), (14.8, 11.2), (17.6, 18.0), (6.4, 18.0)]
    inner = poly(tri, 3.2)
    pts = _flat(inner)[0][0]
    def dist(x, y):
        best = 1e9
        for (x1, y1), (x2, y2) in zip(pts, pts[1:] + pts[:1]):
            dx, dy = x2 - x1, y2 - y1; L2 = dx*dx + dy*dy or 1e-9
            k = max(0, min(1, ((x - x1)*dx + (y - y1)*dy)/L2))
            best = min(best, math.hypot(x - x1 - k*dx, y - y1 - k*dy))
        return best
    toes = []
    for ang, r in ((-111, 2.0), (-69, 2.0), (-150, 1.8), (-30, 1.8)):
        a = math.radians(ang); lo, hi = 0.0, 14.0
        for _ in range(40):
            mid = (lo + hi)/2; x, y = 12 + mid*math.cos(a), 14.8 + mid*math.sin(a)
            if mid < 2.5 or dist(x, y) < r + 1.55*t: lo = mid
            else: hi = mid
        toes.append((12 + hi*math.cos(a), 14.8 + hi*math.sin(a), r))
    L = _offset_convex(tri, t); big = []
    for i in range(len(L)):
        (a1, b1, c1), (a2, b2, c2) = L[i-1], L[i]
        det = a1*b2 - a2*b1
        big.append(((c1*b2 - c2*b1)/det, (a1*c2 - a2*c1)/det))
    ic.fill(poly(big, 3.2 + t) + poly(tri, 3.2, hole=True))
    for x, y, r in toes:
        ic.fill(circle(x, y, r + t) + circle(x, y, r, hole=True))
    # там, где сходятся три кольца, остаётся крошечная дырочка — заливаем её кружком, не задевая дыр частей
    # where three rings meet a tiny hole remains: fill it with a disc that doesn't touch the parts' holes
    def ring_cov(x, y):
        d = dist(x, y); inpad = _inside(pts, x, y)
        if not inpad and d <= t: return "ring"
        if inpad: return "hole"
        for cx, cy, r in toes:
            e = math.hypot(x - cx, y - cy)
            if e < r: return "hole"
            if e <= r + t: return "ring"
        return "out"
    gaps = []
    for gx in range(30, 190):
        for gy in range(30, 190):
            x, y = gx*0.1, gy*0.1
            if ring_cov(x, y) != "out": continue
            # внутри, а не снаружи: со всех четырёх сторон рядом есть кольцо / inside, not outside: a ring is near on all four sides
            near = 0
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                for k in range(1, 12):
                    if ring_cov(x + dx*k*0.1, y + dy*k*0.1) == "ring": near += 1; break
            if near == 4: gaps.append((x, y))
    clusters = []
    for p_ in gaps:
        for c in clusters:
            if math.hypot(p_[0] - c[0][0], p_[1] - c[0][1]) < 1.2: c.append(p_); break
        else: clusters.append([p_])
    for c in clusters:
        cx = sum(q[0] for q in c)/len(c); cy = sum(q[1] for q in c)/len(c)
        rr = max(math.hypot(q[0] - cx, q[1] - cy) for q in c) + 0.35
        room = min([dist(cx, cy)] + [math.hypot(cx - x, cy - y) - r for x, y, r in toes]) - 0.05
        ic.fill(circle(cx, cy, min(rr, room)))
    ic.toes = toes
    return ic

def _inside(poly_pts, x, y):
    c = False
    for i in range(len(poly_pts)):
        (x1, y1), (x2, y2) = poly_pts[i-1], poly_pts[i]
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1)*(x2 - x1)/(y2 - y1): c = not c
    return c
paw(new("pets"))
# сплошной вариант для сравнения (первый образец) / the solid variant for comparison (the first example)
ic = Icon(); I_extra = {"pets_solid": ic}
ic.fill("M12 10.6C16.4 10.6 19.6 15.4 19.6 18.9C19.6 20.8 18.2 21.4 16.6 21.1C15 20.8 13.5 20.5 12 20.5C10.5 20.5 9 20.8 7.4 21.1C5.8 21.4 4.4 20.8 4.4 18.9C4.4 15.4 7.6 10.6 12 10.6Z")
for x, y, rx, ry, rot in ((9.4, 5.6, 2.3, 3.2, 0), (14.6, 5.6, 2.3, 3.2, 0), (4.6, 10.6, 2.1, 2.8, -18), (19.4, 10.6, 2.1, 2.8, 18)):
    ic.fill(ellipse(x, y, ry, rx, rot + 90))
ic = new("eco"); ic.fill("M19.5 4.5C19.5 13.8 14.2 18.4 6.4 18.4C6 17.5 5.8 16.4 5.8 15.2C5.8 8.8 10.5 4.5 19.5 4.5Z"); ic.line("M4 20.5L12.2 12.3", 2.1)
ic = new("hand_pointer"); ic.fill("M17.745 18.949L17.745 18.949A4.555 4.555 0 0 0 16.000 19.945L14.001 21.772A3.012 3.012 0 0 1 8.957 19.519L8.987 16.551C9.034 11.846 9.058 9.493 10.600 8.600L10.600 8.600A3.129 3.129 0 0 0 10.600 8.600L10.600 8.600C12.142 7.707 14.195 8.856 18.300 11.155L20.837 12.575A3.070 3.070 0 0 1 20.233 18.191Z"); ic.line("M10.6 5.4V3M7.4 8.6H5M8.3 6.3L6.6 4.6", 2.1)
ic = new("place"); ic.fill("M12 21.5C8 17 5 13.4 5 9.5A7 7 0 0 1 19 9.5C19 13.4 16 17 12 21.5Z"); ic.knock(circ_pts(12, 9.5, 2.6), 0)
def pin(ic):
    ic.fill(rrect(7.5, 2.5, 9, 3.2, 1.3)); ic.fill(poly([(9, 5.2), (15, 5.2), (16.6, 12.6), (7.4, 12.6)], 1)); ic.fill(rrect(5.5, 12, 13, 2.8, 1.4)); ic.line("M12 15V21.2", 2.2)
    return ic
pin(new("pin"))
ic = pin(new("pushpin")); ic.rotate = 40
ic = new("star"); ic.fill(poly(star_pts(12, 12.6, 9.6, 4.2), 1.4))
ic = new("snowflake"); d = ""
for k in range(6):
    a = math.radians(k*60 - 90); x, y = 12 + 8.3*math.cos(a), 12 + 8.3*math.sin(a)
    d += f"M12 12L{f(x)} {f(y)}"
ic.line(d, 2.2); ic.fill(circle(12, 12, 2.4))
new("newest").fill(poly([(12, 2.5), (14.3, 9.7), (21.5, 12), (14.3, 14.3), (12, 21.5), (9.7, 14.3), (2.5, 12), (9.7, 9.7)], 0.9))
ic = new("sparkle"); ic.fill(poly([(10, 4.5), (11.9, 11.1), (18.5, 13), (11.9, 14.9), (10, 21.5), (8.1, 14.9), (1.5, 13), (8.1, 11.1)], 0.8))
ic.fill(poly([(18.5, 2), (19.4, 4.6), (22, 5.5), (19.4, 6.4), (18.5, 9), (17.6, 6.4), (15, 5.5), (17.6, 4.6)], 0.4))
ic = new("oldest"); ic.fill(rrect(5, 2.5, 14, 2.8, 1.4)); ic.fill(rrect(5, 18.7, 14, 2.8, 1.4))
ic.fill(poly([(6.8, 4.5), (17.2, 4.5), (12, 11.6)], 1.2)); ic.fill(poly([(12, 12.4), (17.2, 19.5), (6.8, 19.5)], 1.2))
ic = new("chat"); ic.fill(rrect(3, 3.5, 18, 13.5, 4)); ic.fill(poly([(6.5, 14.5), (12, 14.5), (6.5, 20.8)], 0.8))
for x in (8, 12, 16):
    ic.knock(circ_pts(x, 10.2, 1.4), 0)

# ─── действия / actions ───
def loop_arrow(ic, a0, sweep, R=7.4, size=6.6):
    a1 = a0 + sweep
    ic.line(arc_pts(12, 12, R, a0, a1) if sweep > 0 else arc_pts(12, 12, R, a1, a0), 2.4)
    sgn = 1 if sweep > 0 else -1
    end = (12 + R*math.cos(math.radians(a1)), 12 + R*math.sin(math.radians(a1)))
    at = math.radians(a1) + sgn*size/R
    tip = (12 + R*math.cos(at), 12 + R*math.sin(at))
    ic.fill(arrow_head(tip, (tip[0] - end[0], tip[1] - end[1]), size, 0.7))
    return ic
loop_arrow(new("refresh"), 60, 230)
loop_arrow(new("restart"), 120, -230)
loop_arrow(new("restart_alt"), 90, -235)
ic = new("power_settings_new"); ic.line(arc_pts(12, 13, 7.5, -50, 230)); ic.line("M12 3.5V11")

# ─── погода / weather ───
cloud(new("w_cloudy"))
new("w_drop").fill("M12 2.5C8 7.5 5.5 11 5.5 14.5A6.5 6.5 0 0 0 18.5 14.5C18.5 11 16 7.5 12 2.5Z")
ic = new("w_sunny"); ic.fill(circle(12, 12, 4.6)); d = ""
for k in range(8):
    a = math.radians(k*45); d += f"M{f(12+7.4*math.cos(a))} {f(12+7.4*math.sin(a))}L{f(12+9.4*math.cos(a))} {f(12+9.4*math.sin(a))}"
ic.line(d, 2.2)
def upper_cloud(ic):
    ic.fill(rrect(3, 9, 18, 6, 3)); ic.fill(circle(8.7, 9.2, 3.8)); ic.fill(circle(14.6, 7.6, 4.8))
    return ic
ic = upper_cloud(new("w_rain")); ic.line("M8.2 17.8L7 20.8M12.2 17.8L11 20.8M16.2 17.8L15 20.8", 2.2)
ic = upper_cloud(new("w_snow")); ic.fill(circle(7.8, 19, 1.4)); ic.fill(circle(12, 20.4, 1.4)); ic.fill(circle(16.2, 19, 1.4))
ic = upper_cloud(new("w_fog")); ic.line("M4 18.2H20M7.5 21.6H16.5", 2.2)
ic = upper_cloud(new("w_thunder")); ic.fill(poly([(12.8, 15.8), (9, 20.2), (11.6, 20.2), (10.8, 23.2), (15, 18.6), (12.4, 18.6), (13.4, 15.8)], 0.35))
ic = new("w_night"); ic.fill(crescent(11, 13, 8, 4.8, -4, 6.4)); ic.fill(poly([(18.5, 2.5), (19.3, 4.7), (21.5, 5.5), (19.3, 6.3), (18.5, 8.5), (17.7, 6.3), (15.5, 5.5), (17.7, 4.7)], 0.3))
ic = new("w_partly"); ic.fill(circle(8.5, 8.5, 3.8)); d = ""
for k in (3, 4, 5, 6, 7):
    a = math.radians(k*45); d += f"M{f(8.5+6*math.cos(a))} {f(8.5+6*math.sin(a))}L{f(8.5+7.8*math.cos(a))} {f(8.5+7.8*math.sin(a))}"
ic.line(d, 2)
for q in (rrect_pts(5, 13.5, 17, 7, 3.5), circ_pts(10.5, 13.6, 3.8), circ_pts(16, 12, 4.8)):
    ic.knock(q, 1.3)
ic.fill(rrect(5, 13.5, 17, 7, 3.5)); ic.fill(circle(10.5, 13.6, 3.8)); ic.fill(circle(16, 12, 4.8))
new("w_wind").line("M3 8.5H13.5a2.8 2.8 0 1 0-2.8-2.8M3 12.5H18a2.8 2.8 0 1 1-2.8 2.8M3 16.5H9", 2.2)

EYE = "M2.5 12C5 7 8.5 5 12 5C15.5 5 19 7 21.5 12C19 17 15.5 19 12 19C8.5 19 5 17 2.5 12Z"
ic = new("eye"); ic.fill(EYE); ic.knock(circ_pts(12, 12, 3.7), 0); ic.fill(circle(12, 12, 1.9))
ic = new("eye_off"); ic.fill(EYE); ic.knock(circ_pts(12, 12, 3.7), 0); ic.fill(circle(12, 12, 1.9)); cut_slash(ic, (3.5, 3.5), (20.5, 20.5))

KEEP = {"bat_bolt", "bat_eye", "bat_face", "bat_plug", "thermo", "thermo_a", "thermo_b", "start_gear", "settings", "edit", "marker", "counter"}

if __name__ == "__main__":
    os.makedirs("final", exist_ok=True)
    for n, ic in I_extra.items():
        open(f"final/{n}.svg", "w").write(ic.svg("A"))
    for n, ic in I.items():
        open(f"final/{n}.svg", "w").write(ic.svg("A"))
    allnames = open("all.txt").read().strip().split(",")
    missing = [n for n in allnames if n not in I and n not in KEEP]
    extra = [n for n in I if n not in allnames]
    print(len(I), "drawn; missing:", missing, "extra:", extra)
