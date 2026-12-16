# правка направления обхода в чужом (своём, неко) svg с evenodd: дыры — против часовой, чтобы при повороте значок
# заливался так же (nonzero). Только абсолютные M/L/C/Z / fixing the winding in an evenodd svg: holes counter-clockwise, so a
# turned icon fills the same (nonzero). Absolute M/L/C/Z only
import re, sys
sys.path.insert(0, ".")
from clip import flatten, _area

def subpaths(d):
    toks = re.findall(r"[MLCZ]|-?\d*\.?\d+", d)
    i = 0; subs = []; cur = None; cmd = None; pos = None
    def n():
        nonlocal i; v = float(toks[i]); i += 1; return v
    while i < len(toks):
        t = toks[i]
        if t in "MLCZ":
            cmd = t; i += 1
            if cmd == "Z":
                subs.append(cur); cur = None
            continue
        if cmd == "M":
            pos = (n(), n()); cur = {"start": pos, "segs": []}; cmd = "L"
        elif cmd == "L":
            p = (n(), n()); cur["segs"].append(("L", pos, p)); pos = p
        elif cmd == "C":
            a, b, p = (n(), n()), (n(), n()), (n(), n()); cur["segs"].append(("C", pos, a, b, p)); pos = p
    if cur: subs.append(cur)
    return subs

def write(sub):
    s = sub["segs"]
    out = f"M{sub['start'][0]:.2f} {sub['start'][1]:.2f}"
    for g in s:
        if g[0] == "L": out += f"L{g[2][0]:.2f} {g[2][1]:.2f}"
        else: out += f"C{g[2][0]:.2f} {g[2][1]:.2f} {g[3][0]:.2f} {g[3][1]:.2f} {g[4][0]:.2f} {g[4][1]:.2f}"
    return out + "Z"

def reverse(sub):
    segs = list(sub["segs"])
    last = segs[-1][-1] if segs else sub["start"]
    if last != sub["start"]:
        segs.append(("L", last, sub["start"]))
    rev = []
    for g in reversed(segs):
        if g[0] == "L": rev.append(("L", g[2], g[1]))
        else: rev.append(("C", g[4], g[3], g[2], g[1]))
    return {"start": sub["start"], "segs": rev}

def inside(pt, poly):
    x, y = pt; c = False
    for i in range(len(poly)):
        (x1, y1), (x2, y2) = poly[i-1], poly[i]
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1)*(x2 - x1)/(y2 - y1): c = not c
    return c

def fix(d):
    subs = subpaths(d)
    polys = [flatten(write(s))[0][0] for s in subs]
    out = []
    for k, (s, p) in enumerate(zip(subs, polys)):
        depth = sum(1 for j, q in enumerate(polys) if j != k and inside(p[0], q))
        want_pos = depth % 2 == 0
        if (_area(p) > 0) != want_pos:
            s = reverse(s)
        out.append(write(s))
    return "".join(out)

if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    s = open(src).read()
    s = re.sub(r"<metadata>.*?</metadata>", "", s, flags=re.S)
    s = re.sub(r'd="([^"]+)"', lambda m: f'd="{fix(m.group(1))}"' if 'evenodd' in s else m.group(0), s)
    open(dst, "w").write(s)
