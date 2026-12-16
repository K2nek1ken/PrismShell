import math, sys
sys.path.insert(0, ".")
from geo import *

I = {}
def new(name): I[name] = Icon(); return I[name]

ic = new("wifi"); ic.fill(circle(12, 18.5, 1.8)); ic.line(arc_pts(12, 18.5, 5.5, 225, 315)); ic.line(arc_pts(12, 18.5, 10, 225, 315))
new("bluetooth").line("M7 8L17 16L12 20V4L17 8L7 16")
ic = new("vol_up"); ic.fill(poly([(3.5, 9), (7.5, 9), (12.5, 5), (12.5, 19), (7.5, 15), (3.5, 15)], 1.3))
ic.line(arc_pts(12.5, 12, 3.8, -45, 45)); ic.line(arc_pts(12.5, 12, 7.6, -48, 48))
ic = new("vol_off"); ic.fill(poly([(3.5, 9), (7.5, 9), (12.5, 5), (12.5, 19), (7.5, 15), (3.5, 15)], 1.3)); ic.line("M16 9.5L21 14.5M21 9.5L16 14.5")
ic = new("bell"); ic.fill(rrect(6, 3.5, 12, 13, 6)); ic.fill(rrect(4, 13.5, 16, 3.6, 1.8)); ic.fill(circle(12, 19.9, 1.7))
ic = new("bell_off"); ic.fill(rrect(6, 3.5, 12, 13, 6)); ic.fill(rrect(4, 13.5, 16, 3.6, 1.8)); ic.fill(circle(12, 19.9, 1.7)); cut_slash(ic, (3.5, 3.5), (20.5, 20.5))
ic = new("search"); ic.ring(10.5, 10.5, 6.8, 2.3); ic.line("M15.6 15.6L20 20", 2.8)
ic = new("lock"); ic.fill(rrect(4.5, 10, 15, 11, 2.8)); ic.fill(circle(12, 15.5, 1.7, hole=True)); ic.line("M8 10V7.5a4 4 0 0 1 8 0V10")
ic = new("power"); ic.line(arc_pts(12, 13, 7.5, -50, 230)); ic.line("M12 3.5V11")
new("moon").fill(crescent(12, 12, 8.5, 5.2, -4.2, 6.8))
ic = new("sun"); ic.fill(circle(12, 12, 4.4))
for k in range(8):
    a = math.radians(k * 45); ic.fill(circle(12 + 8.3*math.cos(a), 12 + 8.3*math.sin(a), 1.35))
new("play_arrow").fill(poly([(7.5, 4.5), (19.5, 12), (7.5, 19.5)], 2.2))
ic = new("pause"); ic.fill(rrect(6, 4.5, 4.4, 15, 2.2)); ic.fill(rrect(13.6, 4.5, 4.4, 15, 2.2))
ic = new("skip_next"); ic.fill(poly([(4.5, 5.5), (14.5, 12), (4.5, 18.5)], 1.8)); ic.fill(rrect(16, 5.5, 3.4, 13, 1.7))
ic = new("music"); ic.fill(circle(8, 17, 3.4)); ic.line("M10.3 17V4.6L17 3.6", 2.2); ic.line("M10.3 8.4L17 7.4", 2.2)
ic = new("folder"); ic.fill(rrect(2.5, 4.5, 8.5, 5, 2)); ic.fill(rrect(2.5, 7, 19, 13, 2.6))
ic = new("bin"); ic.fill(rrect(3.5, 5, 17, 2.6, 1.3)); ic.fill(rrect(9, 2.8, 6, 3.4, 1.4)); ic.fill(poly([(5.2, 9), (18.8, 9), (17.4, 21), (6.6, 21)], 1.8))
new("close").line("M6 6L18 18M18 6L6 18", 2.5)
new("plus").line("M12 4.5V19.5M4.5 12H19.5", 2.5)
new("check").line("M4.5 12.5L9.5 17.5L19.5 6.5", 2.5)
ic = new("mic"); ic.fill(rrect(8.5, 2.8, 7, 12, 3.5)); ic.line("M5.5 11.5a6.5 6.5 0 0 0 13 0"); ic.line("M12 18.2V21")
ic = new("calendar"); ic.fill(rrect(3.5, 5, 17, 5.5, 2.8)); ic.frame(3.5, 5, 17, 16, 2.8, 2.3); ic.line("M8.5 3V7M15.5 3V7"); ic.fill(circle(9.6, 14.4, 1.5))
ic = new("clock"); ic.ring(12, 12, 9, 2.3); ic.line("M12 7.5V12.2L15.2 14.2")
ic = new("image"); ic.frame(3, 4, 18, 16, 2.8, 2.3)
ic.fill(poly([(6.8, 16.3), (10.4, 11.2), (13.2, 14.6), (14.8, 12.8), (17.2, 16.3)], 0.7)); ic.fill(circle(15.2, 9.4, 1.5))
ic = new("copy"); ic.fill(rrect(8, 7.5, 12.5, 14, 2.6)); ic.line("M4.8 16V6.2a2.2 2.2 0 0 1 2.2-2.2H15")
ic = new("apps"); ic.fill(rrect(3.5, 3.5, 7.5, 7.5, 2)); ic.fill(rrect(13, 3.5, 7.5, 7.5, 2)); ic.fill(rrect(3.5, 13, 7.5, 7.5, 2)); ic.fill(circle(16.75, 16.75, 3.9))
ic = new("bolt"); ic.fill(poly([(14, 1.8), (4.8, 13.8), (11, 13.8), (10, 22.2), (19.2, 10.2), (13, 10.2)], 0.45))
ic = new("history"); ic.line(arc_pts(12, 12, 8.3, 200, 520 - 360 + 360)); ic.line("M12 7.5V12.2L15 14"); ic.fill(poly([(1.8, 8.6), (7.4, 9.2), (3.2, 13.4)], 0.8))

if __name__ == "__main__":
    import os
    for v in "AB":
        os.makedirs(f"out{v}", exist_ok=True)
        for n, ic in I.items():
            open(f"out{v}/{n}.svg", "w").write(ic.svg(v))
    print(len(I), "icons")
