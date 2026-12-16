// Фигуры Material 3 Expressive — точные, как в Android. Неко дал таблицу фигур и сказал, какие берём: печеньки (кроме
// четырёхсторонней), веер, солнышко, очень солнечное, восьмилистный клевер, мягкий взрыв и цветок — для цветка дня; стрелку,
// ракушку, ромб, круг, квадрат, полукруг, таблетку и треугольник — «для некоторых штук» (точки страниц, значки, кнопки).
// Числа фигур взяты из androidx (compose/material3/MaterialShapes.kt), алгоритм скругления углов — оттуда же
// (graphics/graphics-shapes/RoundedPolygon.kt); оба файла — © The Android Open Source Project, Apache License 2.0. Прототип
// этого порта сверен с таблицей неко: совпадение по площади 97–99.7 % у всех восемнадцати фигур.
//
// Как устроено: фигура — многоугольник, у каждой вершины своё скругление (радиус и «сглаживание»). Скругление — дуга
// окружности, касающаяся обеих сторон; сглаживание добавляет по бокам дуги кривые Безье, которые плавно переходят в стороны.
// Если стороне не хватает длины на оба соседних скругления, они урезаются пропорционально: сначала на сами дуги, остаток — на
// сглаживание.
//
// Material 3 Expressive shapes, exact, as in Android. neko gave the table of shapes and said which ones we take: the cookies
// (except the four-sided one), the fan, sunny, very sunny, the 8-leaf clover, the soft burst and the flower for the day's
// flower; the arrow, clamshell, diamond, circle, square, semicircle, pill and triangle "for some things" (page dots, icons,
// buttons). The shapes' numbers come from androidx (compose/material3/MaterialShapes.kt), the corner rounding algorithm from
// the same place (graphics/graphics-shapes/RoundedPolygon.kt); both files are © The Android Open Source Project, Apache
// License 2.0. This port's prototype was checked against neko's table: 97–99.7 % area match for all eighteen shapes.
//
// How it works: a shape is a polygon, each vertex with its own rounding (a radius and a "smoothing"). Rounding is a circular
// arc touching both sides; smoothing adds Bézier curves on either side of the arc that blend into the sides. If a side is too
// short for both neighbouring roundings, they're cut down proportionally: first for the arcs themselves, the rest for the
// smoothing.

use amane::Path;

// круг, квадрат, полукруг, таблетка, треугольник, стрелка, ромб и ракушка — «для некоторых штук», пока ждут своего места
// (ROADMAP: точки страниц, формы значков) / the circle, square, semicircle, pill, triangle, arrow, diamond and clamshell are
// "for some things" and are waiting for their place (ROADMAP: page dots, icon shapes)
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum M3 {
    Circle,
    Square,
    SemiCircle,
    Pill,
    Triangle,
    Arrow,
    Fan,
    Diamond,
    ClamShell,
    VerySunny,
    Sunny,
    Cookie6,
    Cookie7,
    Cookie9,
    Cookie12,
    Clover8,
    SoftBurst,
    Flower,
    // для точек страниц (новый порядок неко): двенадцатилучевая звезда со скруглёнными лучами (с рисунка неко, в M3 такой
    // нет: Burst там острый) и четырёхлепестковая печенька M3 / for the page dots (neko's new order): a twelve-ray star with
    // rounded rays (from neko's drawing; M3 has none, its Burst is sharp) and M3's four-lobed cookie
    Sunny12,
    Cookie4,
    // для индикатора загрузки M3E (LoadingIndicatorDefaults: SoftBurst, Cookie9, Pentagon, Pill, Sunny, Cookie4, Oval)
    // for the M3E loading indicator (LoadingIndicatorDefaults: SoftBurst, Cookie9, Pentagon, Pill, Sunny, Cookie4, Oval)
    Pentagon,
    // кошачья голова: круглая мордочка и два уха (неко: «давно её жду»); в M3 такой нет — своя, тем же способом скругления
    // a cat's head: a round face and two ears (neko: "been waiting for it a long time"); M3 has none, ours, rounded the same way
    Cat,
}

type P = (f32, f32);

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
fn mul(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}
fn dot(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn len(a: P) -> f32 {
    a.0.hypot(a.1)
}
fn dir(a: P) -> P {
    let l = len(a);
    if l > 0.0 { (a.0 / l, a.1 / l) } else { (0.0, 0.0) }
}
fn rot90(a: P) -> P {
    (-a.1, a.0)
}
// поворот вокруг точки (экранные координаты: y вниз, положительный угол — по часовой) / a turn about a point (screen
// coordinates: y down, a positive angle is clockwise)
fn rotate(p: P, deg: f32, c: P) -> P {
    let (s, co) = deg.to_radians().sin_cos();
    let o = sub(p, c);
    add((o.0 * co - o.1 * s, o.0 * s + o.1 * co), c)
}

const EPS: f32 = 1e-4;

// скругление вершины: радиус и сглаживание (0…1) / a vertex's rounding: radius and smoothing (0…1)
#[derive(Clone, Copy, Debug)]
struct Round {
    r: f32,
    smooth: f32,
}

const SHARP: Round = Round { r: 0.0, smooth: 0.0 };

const fn rd(r: f32) -> Round {
    Round { r, smooth: 0.0 }
}

const fn rs(r: f32, smooth: f32) -> Round {
    Round { r, smooth }
}

// кусок контура / a piece of the outline
#[derive(Clone, Copy, Debug)]
enum Seg {
    // острая вершина / a sharp vertex
    Point(P),
    Cubic(P, P, P, P),
    // дуга вокруг c радиусом r от точки from до точки to (короткой стороной) / an arc about c of radius r from point from to
    // point to (the short way)
    Arc { c: P, r: f32, from: P, to: P },
}

// угол при вершине и сколько стороны он хочет отрезать (RoundedCorner в androidx) / a vertex's corner and how much of the
// sides it wants to cut (RoundedCorner in androidx)
struct Corner {
    p0: P,
    p1: P,
    p2: P,
    d1: P,
    d2: P,
    radius: f32,
    smooth: f32,
    round_cut: f32,
}

impl Corner {
    fn new(p0: P, p1: P, p2: P, round: Round) -> Corner {
        let (v01, v21) = (sub(p0, p1), sub(p2, p1));
        let (d01, d21) = (len(v01), len(v21));
        if d01 > 0.0 && d21 > 0.0 {
            let (d1, d2) = (mul(v01, 1.0 / d01), mul(v21, 1.0 / d21));
            let cos = dot(d1, d2);
            let sin = (1.0 - cos * cos).max(0.0).sqrt();
            // tg(A/2) = sinA / (1 + cosA) = радиус / срез / tan(A/2) = sinA / (1 + cosA) = radius / cut
            let round_cut = if sin > 1e-3 { round.r * (cos + 1.0) / sin } else { 0.0 };
            Corner { p0, p1, p2, d1, d2, radius: round.r, smooth: round.smooth, round_cut }
        } else {
            Corner { p0, p1, p2, d1: (0.0, 0.0), d2: (0.0, 0.0), radius: 0.0, smooth: 0.0, round_cut: 0.0 }
        }
    }

    // сглаживание добавляет срез: 0 — как у дуги, 1 — вдвое / smoothing adds to the cut: 0 is the arc's, 1 doubles it
    fn cut(&self) -> f32 {
        (1.0 + self.smooth) * self.round_cut
    }

    fn actual_smooth(&self, allowed: f32) -> f32 {
        if allowed > self.cut() {
            self.smooth
        } else if allowed > self.round_cut {
            self.smooth * (allowed - self.round_cut) / (self.cut() - self.round_cut)
        } else {
            0.0
        }
    }

    // кривые угла, если со сторон разрешено срезать allowed0 и allowed1 / the corner's curves when allowed0 and allowed1 may
    // be cut from the sides
    fn segs(&self, allowed0: f32, allowed1: f32) -> Vec<Seg> {
        let allowed = allowed0.min(allowed1);
        if self.round_cut < EPS || allowed < EPS || self.radius < EPS {
            return vec![Seg::Point(self.p1)];
        }
        let arc_cut = allowed.min(self.round_cut);
        let (s0, s1) = (self.actual_smooth(allowed0), self.actual_smooth(allowed1));
        let r = self.radius * arc_cut / self.round_cut;
        let center_dist = (r * r + arc_cut * arc_cut).sqrt();
        let center = add(self.p1, mul(dir(mul(add(self.d1, self.d2), 0.5)), center_dist));
        let ci0 = add(self.p1, mul(self.d1, arc_cut));
        let ci2 = add(self.p1, mul(self.d2, arc_cut));
        let f0 = flank(arc_cut, s0, self.p1, self.p0, ci0, ci2, center, r);
        let f2 = flank(arc_cut, s1, self.p1, self.p2, ci2, ci0, center, r);
        let f2 = (f2.3, f2.2, f2.1, f2.0);
        vec![Seg::Cubic(f0.0, f0.1, f0.2, f0.3), Seg::Arc { c: center, r, from: f0.3, to: f2.0 }, Seg::Cubic(f2.0, f2.1, f2.2, f2.3)]
    }
}

// боковая кривая: от прямой стороны к дуге (computeFlankingCurve) / a flanking curve: from the straight side to the arc
#[allow(clippy::too_many_arguments)]
fn flank(arc_cut: f32, smooth: f32, corner: P, side_start: P, ci: P, other_ci: P, center: P, r: f32) -> (P, P, P, P) {
    let side_dir = dir(sub(side_start, corner));
    let start = add(corner, mul(side_dir, arc_cut * (1.0 + smooth)));
    let p = add(ci, mul(sub(mul(add(ci, other_ci), 0.5), ci), smooth));
    let end = add(center, mul(dir(sub(p, center)), r));
    let tangent = rot90(sub(end, center));
    let anchor_end = line_cross(side_start, side_dir, end, tangent).unwrap_or(ci);
    // 2/3 — «видимо, из дизайнерских программ», как сказано в androidx / 2/3 "seems to come from design tools", as androidx says
    let anchor_start = mul(add(start, mul(anchor_end, 2.0)), 1.0 / 3.0);
    (start, anchor_start, anchor_end, end)
}

fn line_cross(p0: P, d0: P, p1: P, d1: P) -> Option<P> {
    let r = rot90(d1);
    let den = dot(d0, r);
    if den.abs() < EPS {
        return None;
    }
    let num = dot(sub(p1, p0), r);
    if den.abs() < EPS * num.abs() {
        return None;
    }
    Some(add(p0, mul(d0, num / den)))
}

// многоугольник со скруглёнными вершинами → куски контура по углам / a polygon with rounded vertices → the outline's pieces by
// corner
fn polygon(verts: &[P], rounds: &[Round]) -> Vec<Vec<Seg>> {
    let n = verts.len();
    let cs: Vec<Corner> = (0..n).map(|i| Corner::new(verts[(i + n - 1) % n], verts[i], verts[(i + 1) % n], rounds[i])).collect();
    // сколько можно срезать с каждой стороны: сначала под дуги, остаток — под сглаживание / how much each side allows: first
    // for the arcs, the rest for the smoothing
    let adjust: Vec<(f32, f32)> = (0..n).map(|i| {
        let j = (i + 1) % n;
        let (rc, c) = (cs[i].round_cut + cs[j].round_cut, cs[i].cut() + cs[j].cut());
        let side = len(sub(verts[i], verts[j]));
        if rc > side {
            (side / rc, 0.0)
        } else if c > side {
            (1.0, (side - rc) / (c - rc))
        } else {
            (1.0, 1.0)
        }
    }).collect();
    (0..n).map(|i| {
        let allowed = |delta: usize| {
            let (rr, cr) = adjust[(i + n - 1 + delta) % n];
            cs[i].round_cut * rr + (cs[i].cut() - cs[i].round_cut) * cr
        };
        cs[i].segs(allowed(0), allowed(1))
    }).collect()
}

// повторить точки reps раз вокруг центра, с отражением или без (doRepeat в MaterialShapes) / repeat the points reps times
// around the centre, mirrored or not (doRepeat in MaterialShapes)
fn custom(points: &[(P, Round)], reps: usize, mirroring: bool) -> (Vec<Vec<Seg>>, P) {
    let center = (0.5, 0.5);
    let mut out: Vec<(P, Round)> = Vec::new();
    if mirroring {
        let angles: Vec<f32> = points.iter().map(|(p, _)| { let o = sub(*p, center); o.1.atan2(o.0).to_degrees() }).collect();
        let dists: Vec<f32> = points.iter().map(|(p, _)| len(sub(*p, center))).collect();
        let actual = reps * 2;
        let section = 360.0 / actual as f32;
        let last = points.len() - 1;
        for it in 0..actual {
            for index in 0..points.len() {
                let i = if it % 2 == 0 { index } else { last - index };
                if i > 0 || it % 2 == 0 {
                    let a = (section * it as f32 + if it % 2 == 0 { angles[i] } else { section - angles[i] + 2.0 * angles[0] }).to_radians();
                    out.push((add(mul((a.cos(), a.sin()), dists[i]), center), points[i].1));
                }
            }
        }
    } else {
        let np = points.len();
        for it in 0..np * reps {
            let (p, r) = points[it % np];
            out.push((rotate(p, (it / np) as f32 * 360.0 / reps as f32, center), r));
        }
    }
    let verts: Vec<P> = out.iter().map(|(p, _)| *p).collect();
    let rounds: Vec<Round> = out.iter().map(|(_, r)| *r).collect();
    (polygon(&verts, &rounds), center)
}

// правильный многоугольник радиусом radius с центром в нуле, первая вершина справа / a regular polygon of radius radius
// centred at zero, the first vertex on the right
fn regular(n: usize, radius: f32) -> Vec<P> {
    (0..n).map(|i| { let a = std::f32::consts::PI / n as f32 * 2.0 * i as f32; (radius * a.cos(), radius * a.sin()) }).collect()
}

// звезда: внешние и внутренние вершины по очереди / a star: outer and inner vertices in turn
fn star(n: usize, inner: f32) -> Vec<P> {
    let mut v = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = (std::f32::consts::PI / n as f32 * 2.0 * i as f32, std::f32::consts::PI / n as f32 * (2 * i + 1) as f32);
        v.push((a.cos(), a.sin()));
        v.push((inner * b.cos(), inner * b.sin()));
    }
    v
}

// прямоугольник: низ-право, низ-лево, верх-лево, верх-право / a rectangle: bottom right, bottom left, top left, top right
fn rect(w: f32, h: f32) -> Vec<P> {
    let (l, t, r, b) = (-w / 2.0, -h / 2.0, w / 2.0, h / 2.0);
    vec![(r, b), (l, b), (l, t), (r, t)]
}

fn turned(v: Vec<P>, deg: f32) -> Vec<P> {
    v.into_iter().map(|p| rotate(p, deg, (0.0, 0.0))).collect()
}

// кошка по картинке неко (20.11): ровный круг и два маленьких острых уха по диагоналям сверху, кончики торчат за круг. Дуги
// круга — описанными многоугольниками со скруглением 1 (как у M3::Circle, это даёт точную окружность), основания ушей лежат
// на круге с маленьким скруглением, кончики почти острые
// the cat from neko's picture (20 Nov): an even circle and two small sharp ears on the top diagonals, the tips sticking out past
// the circle. The circle's arcs are circumscribed polygons with rounding 1 (as in M3::Circle, which gives an exact circle), the ear
// bases lie on the circle with a small rounding, the tips nearly sharp
fn cat() -> Vec<Vec<Seg>> {
    let at = |deg: f32, r: f32| { let a = deg.to_radians(); (r * a.cos(), r * a.sin()) };
    let mut v: Vec<P> = Vec::new();
    let mut rs_: Vec<Round> = Vec::new();
    // дуга от a0 до a1 (по часовой на экране, градусы растут): вершины-касательные / an arc from a0 to a1: tangent vertices
    let arc = |a0: f32, a1: f32, v: &mut Vec<P>, rs_: &mut Vec<Round>| {
        let k = ((a1 - a0) / 24.0).ceil().max(1.0) as usize;
        let step = (a1 - a0) / k as f32;
        for i in 0..k {
            v.push(at(a0 + step * (i as f32 + 0.5), 1.0 / (step.to_radians() / 2.0).cos()));
            rs_.push(rd(1.0));
        }
    };
    // числа сняты с силуэта неко (20.11, круг r=290 px с центром (370, 402)): внешнее основание уха на 24.6° выше горизонтали,
    // внутреннее — на 54.8°, кончик почти над краем круга, чуть выше его верха — уши стоят торчком, а не висят
    // the numbers are taken from neko's silhouette (20 Nov, a circle of r=290 px centred at (370, 402)): the ear's outer base
    // 24.6° above the horizontal, the inner one 54.8°, the tip nearly above the circle's edge and a bit above its top: the ears
    // stand up instead of drooping
    let (outer, inner) = (24.6, 54.8);
    v.push(at(-outer, 1.0));
    rs_.push(rd(0.06));
    arc(-outer, 180.0 + outer, &mut v, &mut rs_);
    // левое ухо / the left ear
    v.push(at(180.0 + outer, 1.0));
    rs_.push(rd(0.06));
    v.push((-0.972, -1.028));
    rs_.push(rd(0.045));
    v.push(at(180.0 + inner, 1.0));
    rs_.push(rd(0.06));
    arc(180.0 + inner, 360.0 - inner, &mut v, &mut rs_);
    v.push(at(-inner, 1.0));
    rs_.push(rd(0.06));
    v.push((0.972, -1.028));
    rs_.push(rd(0.045));
    polygon(&v, &rs_)
}

// фигура: куски контура и её центр (вокруг него она крутится) / a shape: the outline's pieces and its centre (it turns about it)
fn build(shape: M3) -> (Vec<Vec<Seg>>, P) {
    let zero = (0.0, 0.0);
    match shape {
        M3::Circle => {
            let n = 10;
            (polygon(&regular(n, 1.0 / (std::f32::consts::PI / n as f32).cos()), &[rd(1.0); 10]), zero)
        }
        M3::Square => (polygon(&rect(1.0, 1.0), &[rd(0.3); 4]), zero),
        M3::SemiCircle => (polygon(&rect(1.6, 1.0), &[rd(0.2), rd(0.2), rd(1.0), rd(1.0)]), zero),
        M3::Pill => custom(&[((0.961, 0.039), rd(0.426)), ((1.001, 0.428), SHARP), ((1.000, 0.609), rd(1.0))], 2, true),
        M3::Triangle => (polygon(&turned(regular(3, 1.0), -90.0), &[rd(0.2); 3]), zero),
        M3::Arrow => custom(&[((0.500, 0.892), rd(0.313)), ((-0.216, 1.050), rd(0.207)), ((0.499, -0.160), rs(0.215, 1.0)),
            ((1.225, 1.060), rd(0.211))], 1, false),
        M3::Fan => custom(&[((1.004, 1.000), rs(0.148, 0.417)), ((0.000, 1.000), rd(0.151)), ((0.000, -0.003), rd(0.148)),
            ((0.978, 0.020), rd(0.803))], 1, false),
        M3::Diamond => custom(&[((0.500, 1.096), rs(0.151, 0.524)), ((0.040, 0.500), rd(0.159))], 2, false),
        M3::ClamShell => custom(&[((0.171, 0.841), rd(0.159)), ((-0.020, 0.500), rd(0.140)), ((0.170, 0.159), rd(0.159))], 2, false),
        M3::VerySunny => custom(&[((0.500, 1.080), rd(0.085)), ((0.358, 0.843), rd(0.085))], 8, false),
        M3::Sunny => (polygon(&star(8, 0.8), &[rd(0.15); 16]), zero),
        M3::Cookie6 => custom(&[((0.723, 0.884), rd(0.394)), ((0.500, 1.099), rd(0.398))], 6, false),
        M3::Cookie7 => (polygon(&turned(star(7, 0.75), -90.0), &[rd(0.5); 14]), zero),
        M3::Cookie9 => (polygon(&turned(star(9, 0.8), -90.0), &[rd(0.5); 18]), zero),
        M3::Cookie12 => (polygon(&turned(star(12, 0.8), -90.0), &[rd(0.5); 24]), zero),
        M3::Clover8 => custom(&[((0.500, 0.036), SHARP), ((0.758, -0.101), rd(0.209))], 8, false),
        M3::SoftBurst => custom(&[((0.193, 0.277), rd(0.053)), ((0.176, 0.055), rd(0.053))], 10, false),
        M3::Flower => custom(&[((0.370, 0.187), SHARP), ((0.416, 0.049), rd(0.381)), ((0.479, 0.001), rd(0.095))], 8, true),
        M3::Sunny12 => (polygon(&turned(star(12, 0.78), -90.0), &[rd(0.13); 24]), zero),
        M3::Cookie4 => custom(&[((1.237, 1.236), rd(0.258)), ((0.500, 0.918), rd(0.233))], 4, false),
        M3::Pentagon => (polygon(&turned(regular(5, 1.0), -90.0), &[rd(0.172); 5]), zero),
        M3::Cat => (cat(), zero),
    }
}

// точки контура (для размеров и проверок) / the outline's points (for sizes and checks)
fn sample(corners: &[Vec<Seg>], steps: usize) -> Vec<P> {
    let mut pts = Vec::new();
    for corner in corners {
        for seg in corner {
            match *seg {
                Seg::Point(p) => pts.push(p),
                Seg::Cubic(a, b, c, d) => {
                    for k in 0..=steps {
                        let t = k as f32 / steps as f32;
                        let u = 1.0 - t;
                        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        pts.push((w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0, w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1));
                    }
                }
                Seg::Arc { c, r, from, to } => {
                    let a0 = (from.1 - c.1).atan2(from.0 - c.0);
                    let a1 = (to.1 - c.1).atan2(to.0 - c.0);
                    let d = (a1 - a0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    for k in 0..=steps {
                        let t = a0 + d * k as f32 / steps as f32;
                        pts.push((c.0 + r * t.cos(), c.1 + r * t.sin()));
                    }
                }
            }
        }
    }
    pts
}

// готовая фигура: контур и размеры / a ready shape: the outline and its sizes
struct Ready {
    corners: Vec<Vec<Seg>>,
    center: P,
    // дальше всего от центра / the farthest from the centre
    reach: f32,
    // ближе всего к центру (самая глубокая выемка) / the closest to the centre (the deepest notch)
    inner: f32,
    // габариты (minx, miny, maxx, maxy) / the bounds (minx, miny, maxx, maxy)
    bounds: (f32, f32, f32, f32),
}

thread_local! {
    static CACHE: std::cell::RefCell<std::collections::HashMap<M3, std::rc::Rc<Ready>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

fn ready(shape: M3) -> std::rc::Rc<Ready> {
    CACHE.with(|c| {
        c.borrow_mut().entry(shape).or_insert_with(|| {
            let (corners, center) = build(shape);
            let pts = sample(&corners, 32);
            let reach = pts.iter().fold(0.0f32, |m, p| m.max(len(sub(*p, center))));
            let inner = pts.iter().fold(f32::MAX, |m, p| m.min(len(sub(*p, center))));
            let bounds = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
            std::rc::Rc::new(Ready { corners, center, reach, inner, bounds })
        }).clone()
    })
}

// угол Аманэ (0° — вверх, по часовой) у вектора / Amane's angle (0° up, clockwise) of a vector
fn amane_angle(v: P) -> f32 {
    v.0.atan2(-v.1).to_degrees()
}

// куда рисуется контур: путь Аманэ (на экран) или данные svg (курсор, значки-файлы) — обход один, приёмники разные
// where an outline is drawn: an Amane path (to the screen) or svg data (the cursor, icon files): one walk, different sinks
trait Sink {
    fn move_to(&mut self, to: P);
    fn line_to(&mut self, to: P);
    fn cubic_to(&mut self, b: P, c: P, d: P);
    // дуга радиусом rad от from до to вокруг c; sweep — в градусах Аманэ (по часовой — плюс)
    // an arc of radius rad from from to to about c; sweep in Amane degrees (clockwise is plus)
    fn arc(&mut self, c: P, rad: f32, from: P, to: P, sweep: f32);
    fn close(&mut self);
}

// перо Аманэ. Переход к первой точке откладывается: если контур начинается с дуги, дуга Аманэ сама встаёт в своё начало,
// а отложенный переход плюс её отрезок «от пера к началу» дали бы отрезок нулевой длины — у него нет направления, и обводка
// рисовала на нём шип (хвостик справа у печеньки-галочки)
// the Amane pen. The move to the first point is deferred: if the outline starts with an arc, Amane's arc moves to its own
// start, while the deferred move plus its "pen to start" line would make a zero-length segment, which has no direction, and the
// stroke drew a spike on it (the little tail on the right of the cookie checkbox)
struct AmanePath(Option<Path>, Option<P>);

impl AmanePath {
    fn take(&mut self) -> Path {
        self.0.take().unwrap_or_else(Path::new)
    }
    fn flush(&mut self) {
        if let Some(to) = self.1.take() {
            let p = self.take();
            self.0 = Some(p.move_to(to.0, to.1));
        }
    }
}

impl Sink for AmanePath {
    fn move_to(&mut self, to: P) {
        self.flush();
        self.1 = Some(to);
    }
    fn line_to(&mut self, to: P) {
        self.flush();
        let p = self.take();
        self.0 = Some(p.line_to(to.0, to.1));
    }
    fn cubic_to(&mut self, b: P, c: P, d: P) {
        self.flush();
        let p = self.take();
        self.0 = Some(p.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1));
    }
    fn arc(&mut self, c: P, rad: f32, from: P, _to: P, sweep: f32) {
        // отложенный переход — в начало этой же дуги: его делает сама дуга / a deferred move to this very arc's start: the arc
        // makes it itself
        if self.1.is_some_and(|m| len(sub(m, from)) < 1e-3) {
            self.1 = None;
        } else {
            self.flush();
        }
        let p = self.take();
        self.0 = Some(p.arc(c.0, c.1, rad, amane_angle(sub(from, c)), sweep));
    }
    fn close(&mut self) {
        self.flush();
        let p = self.take();
        self.0 = Some(p.close());
    }
}

// данные пути svg («M … C … A … Z»), y вниз, как у Аманэ / svg path data ("M … C … A … Z"), y down, as in Amane
struct SvgPath(String);

impl Sink for SvgPath {
    fn move_to(&mut self, to: P) {
        self.0 += &format!("M{:.3} {:.3}", to.0, to.1);
    }
    fn line_to(&mut self, to: P) {
        self.0 += &format!("L{:.3} {:.3}", to.0, to.1);
    }
    fn cubic_to(&mut self, b: P, c: P, d: P) {
        self.0 += &format!("C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}", b.0, b.1, c.0, c.1, d.0, d.1);
    }
    fn arc(&mut self, _c: P, rad: f32, from: P, to: P, sweep: f32) {
        // дуга Аманэ сама тянет отрезок от прежней точки к своему началу, а дуга svg начинается там, где перо, — отрезок
        // пишем явно; у svg «по часовой» на экране (y вниз) — флаг 1 / an Amane arc draws a line from the previous point to its
        // start by itself, while an svg arc starts where the pen is, so the line is written out; in svg "clockwise" on screen
        // (y down) is flag 1
        self.line_to(from);
        self.0 += &format!("A{rad:.3} {rad:.3} 0 {} {} {:.3} {:.3}", u8::from(sweep.abs() > 180.0), u8::from(sweep > 0.0), to.0, to.1);
    }
    fn close(&mut self) {
        self.0 += "Z";
    }
}

// контур, пересчитанный через f (поворот, масштаб, сдвиг): кривые и дуги остаются точными на любом размере
// the outline mapped through f (turn, scale, shift): curves and arcs stay exact at any size
fn walk(r: &Ready, scale: f32, f: impl Fn(P) -> P, sink: &mut impl Sink) {
    let mut started = false;
    for corner in &r.corners {
        for seg in corner {
            match *seg {
                Seg::Point(a) => point(sink, &mut started, f(a)),
                Seg::Cubic(a, b, c, d) => {
                    // нулевая кривая (без сглаживания) — просто точка / a zero curve (no smoothing) is just a point
                    if len(sub(a, d)) < 1e-6 {
                        continue;
                    }
                    point(sink, &mut started, f(a));
                    sink.cubic_to(f(b), f(c), f(d));
                }
                Seg::Arc { c, r: rad, from, to } => {
                    let (c, from, to) = (f(c), f(from), f(to));
                    if !started {
                        point(sink, &mut started, from);
                    }
                    let a0 = amane_angle(sub(from, c));
                    let a1 = amane_angle(sub(to, c));
                    let sweep = (a1 - a0 + 180.0).rem_euclid(360.0) - 180.0;
                    sink.arc(c, rad * scale, from, to, sweep);
                }
            }
        }
    }
    sink.close();
}

// первая точка контура — переход, остальные — отрезки / the outline's first point is a move, the rest are lines
fn point(sink: &mut impl Sink, started: &mut bool, to: P) {
    if *started {
        sink.line_to(to);
    } else {
        *started = true;
        sink.move_to(to);
    }
}

fn trace(r: &Ready, scale: f32, f: impl Fn(P) -> P) -> Path {
    let mut p = AmanePath(Some(Path::new()), None);
    walk(r, scale, f, &mut p);
    p.take()
}

// то же радиусом r вокруг (cx, cy), но данными пути svg — для файлов: курсор, значок настроек
// the same, radius r about (cx, cy), but as svg path data: for files, the cursor and the settings icon
// во что вписывается фигура радиусом r: в самую дальнюю точку, а кошка — в габариты / what a shape of radius r fits by: its
// farthest point, the cat by its bounds
fn extent(shape: M3, rd: &Ready) -> f32 {
    if shape == M3::Cat {
        let b = rd.bounds;
        b.0.abs().max(b.1.abs()).max(b.2.abs()).max(b.3.abs())
    } else {
        rd.reach
    }
}

pub fn svg(shape: M3, cx: f32, cy: f32, r: f32, turn: f32) -> String {
    let rd = ready(shape);
    let k = r / extent(shape, &rd).max(1e-6);
    let center = rd.center;
    let mut p = SvgPath(String::new());
    walk(&rd, k, move |p| { let q = rotate(p, turn, center); ((q.0 - center.0) * k + cx, (q.1 - center.1) * k + cy) }, &mut p);
    p.0
}

// точки контура радиусом r вокруг (cx, cy), повёрнутого на turn: чтобы найти кончик стрелки или габариты
// the outline's points, radius r about (cx, cy), turned by turn: to find an arrow's tip or the bounds
pub fn points(shape: M3, cx: f32, cy: f32, r: f32, turn: f32) -> Vec<(f32, f32)> {
    let rd = ready(shape);
    let k = r / rd.reach.max(1e-6);
    let center = rd.center;
    sample(&rd.corners, 24).into_iter()
        .map(|p| { let q = rotate(p, turn, center); ((q.0 - center.0) * k + cx, (q.1 - center.1) * k + cy) }).collect()
}

// фигура радиусом r вокруг (cx, cy), повёрнутая на turn градусов; r — до самой дальней точки
// a shape of radius r about (cx, cy), turned by turn degrees; r reaches the farthest point
pub fn path(shape: M3, cx: f32, cy: f32, r: f32, turn: f32) -> Path {
    let rd = ready(shape);
    // кошка не крутится и вписывается по габаритам, а не по самой дальней точке: иначе кончики ушей (в углах) сжимали бы круг
    // до двух третей / the cat doesn't turn and fits by its bounds, not its farthest point: otherwise the ear tips (in the
    // corners) would shrink the circle to two thirds
    let k = r / extent(shape, &rd).max(1e-6);
    let center = rd.center;
    trace(&rd, k, move |p| { let q = rotate(p, turn, center); ((q.0 - center.0) * k + cx, (q.1 - center.1) * k + cy) })
}

// сплошная середина фигуры: до самой глубокой выемки, в долях радиуса (там помещается надпись)
// the shape's solid middle: up to the deepest notch, as a share of the radius (a caption fits there)
pub fn inner(shape: M3) -> f32 {
    let r = ready(shape);
    r.inner / r.reach.max(1e-6)
}

// фигура, вписанная в прямоугольник (с сохранением пропорций, по центру) — для значков и кнопок
// a shape fitted into a rectangle (keeping its proportions, centred), for icons and buttons
#[allow(dead_code)] // для точек страниц и форм значков (ROADMAP) / for the page dots and icon shapes (ROADMAP)
pub fn path_in(shape: M3, x: f32, y: f32, w: f32, h: f32) -> Path {
    let rd = ready(shape);
    let (bx0, by0, bx1, by1) = rd.bounds;
    let k = (w / (bx1 - bx0)).min(h / (by1 - by0));
    let (ox, oy) = (x + w / 2.0 - (bx0 + bx1) / 2.0 * k, y + h / 2.0 - (by0 + by1) / 2.0 * k);
    trace(&rd, k, move |p| (p.0 * k + ox, p.1 * k + oy))
}

// фигура в прямоугольнике с отражением по осям (веер можно развернуть дугой к середине карточки)
// a shape in a rectangle, mirrored along the axes (the fan can face its arc towards the card's middle)
pub fn path_in_flipped(shape: M3, x: f32, y: f32, w: f32, h: f32, flip_x: bool, flip_y: bool) -> Path {
    let rd = ready(shape);
    let (bx0, by0, bx1, by1) = rd.bounds;
    let k = (w / (bx1 - bx0)).min(h / (by1 - by0));
    let (mx, my) = ((bx0 + bx1) / 2.0, (by0 + by1) / 2.0);
    let (sx, sy) = (if flip_x { -k } else { k }, if flip_y { -k } else { k });
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    trace(&rd, k, move |p| ((p.0 - mx) * sx + cx, (p.1 - my) * sy + cy))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [M3; 21] = [M3::Pentagon, M3::Circle, M3::Square, M3::SemiCircle, M3::Pill, M3::Triangle, M3::Arrow, M3::Fan, M3::Diamond,
        M3::ClamShell, M3::VerySunny, M3::Sunny, M3::Cookie6, M3::Cookie7, M3::Cookie9, M3::Cookie12, M3::Clover8, M3::SoftBurst,
        M3::Flower, M3::Sunny12, M3::Cookie4];

    // круг из десяти скруглённых вершин — ровно окружность радиуса 1: проверка самого скругления
    // a circle of ten rounded vertices is exactly a circle of radius 1: a check of the rounding itself
    #[test]
    fn circle_is_round() {
        let (corners, c) = build(M3::Circle);
        for p in sample(&corners, 16) {
            assert!((len(sub(p, c)) - 1.0).abs() < 2e-3, "{p:?}");
        }
    }

    // габариты совпадают с прототипом, сверенным с таблицей неко / the bounds match the prototype checked against neko's table
    #[test]
    fn matches_prototype() {
        let expect = [
            (M3::Sunny, [-0.9529, -0.9529, 0.9529, 0.9529, 0.9529]),
            (M3::Cookie9, [-0.8922, -0.9017, 0.8922, 0.8642, 0.9017]),
            (M3::Flower, [0.001, 0.001, 0.999, 0.999, 0.499]),
            (M3::Fan, [0.0, 0.0005, 0.9994, 1.0, 0.6458]),
            (M3::VerySunny, [0.0003, 0.0003, 0.9997, 0.9997, 0.4997]),
            (M3::Arrow, [-0.0025, 0.0465, 1.0017, 0.9537, 0.5909]),
            (M3::SemiCircle, [-0.8, -0.5, 0.8, 0.5, 0.8824]),
            (M3::Clover8, [-0.0014, -0.0014, 1.0014, 1.0014, 0.5252]),
        ];
        for (shape, e) in expect {
            let (corners, c) = build(shape);
            let pts = sample(&corners, 48);
            let b = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
            let reach = pts.iter().fold(0.0f32, |m, p| m.max(len(sub(*p, c))));
            for (got, want) in [b.0, b.1, b.2, b.3, reach].iter().zip(e) {
                assert!((got - want).abs() < 2e-3, "{shape:?}: {got} vs {want}");
            }
        }
    }

    // у всех фигур контур без дыр и без мусора / every shape's outline has no gaps and no junk
    #[test]
    fn outlines_are_sane() {
        for s in ALL {
            let (corners, _) = build(s);
            let pts = sample(&corners, 8);
            assert!(pts.len() >= 3 && pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()), "{s:?}");
            let r = ready(s);
            assert!(r.reach > 0.3 && r.reach < 1.5, "{s:?}: {}", r.reach);
        }
    }
}
