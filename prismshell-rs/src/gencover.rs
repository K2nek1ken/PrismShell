// своя обложка для трека без картинки (неко, 15.12: «стоит трекам без обложки давать свою сгенерированную», с его рисунков —
// размытые фигуры на чёрном и нота посередине). Из исполнителя и названия выводятся оттенки, фигуры M3E, где они лежат, их
// поворот и мягкость (или готический набор) — у каждого трека своя, у одного трека всегда одна и та же. Рисуется один раз в фоне (resvg) и лежит в
// ~/.cache/prismshell/gencovers; пока рисуется — обычная заглушка. Потом сюда же — готические фоны, предметы и узоры
// (ROADMAP)
// our own cover for a track without a picture (neko, 15 Dec: "tracks without a cover should get their own generated one",
// after his drawings: blurred shapes on black with a note in the middle). The artist and title give the hues, the M3E shapes,
// where they lie, their turn and softness: every track has its own, one track always the same. Drawn once in the background
// (resvg) and kept in ~/.cache/prismshell/gencovers; while it's drawn, the usual placeholder. Later the gothic backgrounds,
// objects and patterns go here too (ROADMAP)

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::shapes::M3;

const SIZE: u32 = 512;
// версия рисунка: поменял рисование — старые копии не годятся / the drawing's version: change the drawing and old copies don't fit
const VERSION: u32 = 2;

static MAKING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell/gencovers")
}

// путь к готовой обложке; ещё нет — заказать и вернуть None / the path of a ready cover; none yet: order it and return None
pub fn get(seed: &str) -> Option<String> {
    let seed = seed.trim();
    if seed.is_empty() {
        return None;
    }
    let h = hash(seed);
    let style = if crate::theme::setting_str("genCover", "gothic") == "glow" { Style::Glow } else { Style::Gothic };
    // готика со своими деталями: метка набора — в имени, новые детали дают новые обложки / gothic with our own parts: the set's
    // mark goes into the name, so new parts give new covers
    let set = if style == Style::Gothic { Some(parts()).filter(|(m, _)| !m.is_empty()) } else { None };
    let tag = match (&set, style) {
        (Some((_, mark)), _) => format!("p{:08x}", mark & 0xffff_ffff),
        (None, Style::Glow) => "g".into(),
        (None, Style::Gothic) => "t".into(),
    };
    let path = dir().join(format!("{h:016x}-{tag}{VERSION}.png"));
    let p = path.to_string_lossy().into_owned();
    if path.exists() {
        return Some(p);
    }
    let mut m = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if m.get_or_insert_with(HashSet::new).insert(p.clone()) {
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(dir());
            let png = match &set {
                Some((m, _)) => parts_png(h, m),
                None => render(h, style),
            };
            if let Some(png) = png {
                let tmp = path.with_extension("part");
                if std::fs::write(&tmp, png).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                    crate::theme::touch();
                }
            }
        });
    }
    None
}

// простой генератор из семени / a simple generator from the seed
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // splitmix: соседние семена дают совсем разные числа / neighbouring seeds give quite different numbers
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Rng((z ^ (z >> 31)) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() % 10_000) as f32 / 10_000.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

fn hsl(h: f32, s: f32, l: f32) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b))
}

const SHAPES: [M3; 9] = [M3::Cookie9, M3::Flower, M3::VerySunny, M3::Sunny, M3::Cookie6, M3::Clover8, M3::SoftBurst, M3::Cookie12, M3::Cookie4];

// места по краям: углы и середины сторон, фигура выглядывает из-за края / spots along the edges: corners and side middles,
// a shape peeks in from past the edge
const SPOTS: [(f32, f32); 8] = [(0.12, 0.1), (0.9, 0.12), (0.88, 0.88), (0.1, 0.9), (0.5, 0.02), (0.98, 0.5), (0.5, 0.98), (0.02, 0.5)];

fn glow_svg(h: u64) -> String {
    let mut r = Rng::new(h);
    let s = SIZE as f32;
    let base = r.range(0.0, 360.0);
    // мягкость на всю обложку: от «фигур» до «огоньков» (оба рисунка неко) / softness for the whole cover: from "shapes" to
    // "glows" (both of neko's drawings)
    let blur = r.range(8.0, 40.0);
    let n = 3 + (r.next() % 2) as usize;
    let mut spots: Vec<usize> = (0..SPOTS.len()).collect();
    let mut body = String::new();
    for i in 0..n {
        let k = (r.next() as usize) % spots.len();
        let (sx, sy) = SPOTS[spots.remove(k)];
        let shape = SHAPES[(r.next() as usize) % SHAPES.len()];
        let rad = s * r.range(0.2, 0.34) * if i == 0 { 1.25 } else { 1.0 };
        let cx = s * sx + r.range(-0.06, 0.06) * s;
        let cy = s * sy + r.range(-0.06, 0.06) * s;
        let hue = base + i as f32 * r.range(70.0, 150.0);
        let col = hsl(hue, r.range(0.5, 0.78), r.range(0.58, 0.7));
        let d = crate::shapes::svg(shape, cx, cy, rad, r.range(0.0, 1.0));
        body.push_str(&format!("<path d=\"{d}\" fill=\"{col}\"/>"));
    }
    // нота посередине — белая, как значок шелла / the note in the middle: white, like the shell's icon
    let k = s * 0.26 / 24.0;
    let (ox, oy) = (s / 2.0 - 12.0 * k, s / 2.0 - 12.0 * k);
    let note = format!(
        "<g transform=\"translate({ox} {oy}) scale({k})\" fill=\"#fff\" stroke=\"#fff\" stroke-width=\"2.2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
         <path d=\"M4.6 17A3.4 3.4 0 1 1 11.4 17A3.4 3.4 0 1 1 4.6 17Z\" stroke=\"none\"/>\
         <path d=\"M10.3 17V4.6L17 3.6\" fill=\"none\"/><path d=\"M10.3 8.4L17 7.4\" fill=\"none\"/></g>"
    );
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\" viewBox=\"0 0 {s} {s}\">\
         <defs><filter id=\"b\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"{blur}\"/></filter></defs>\
         <rect width=\"{s}\" height=\"{s}\" fill=\"#000\"/><g filter=\"url(#b)\">{body}</g>{note}</svg>"
    )
}

// ─── готика (неко, 15.12): серебро на чёрном — розетки, стрельчатые арки, кресты с ореолом, филигрань с шипами, цепочки с
// каплями, звёздочки и рукописные строки фоном; каждое семя собирает свой набор. Рисунки неко были образцом настроения, сами
// фигуры — свои, из линий / gothic (neko, 15 Dec): silver on black, rose windows, pointed arches, crosses with halos, thorny
// filigree, chains with drops, sparkles and handwriting in the background; every seed puts together its own set. Neko's
// pictures set the mood, the shapes themselves are our own, made of lines ───

fn p2(x: f32, y: f32) -> String {
    format!("{x:.1} {y:.1}")
}

// строки «почерка»: петельки разной высоты, слова через пробелы / "handwriting" lines: loops of varying height, words with gaps
fn script(r: &mut Rng, x0: f32, y0: f32, w: f32, rows: usize, op: f32) -> String {
    let mut out = String::new();
    for row in 0..rows {
        let y = y0 + row as f32 * r.range(13.0, 17.0);
        let mut x = x0 + r.range(0.0, 20.0);
        let end = x0 + w * r.range(0.7, 1.0);
        let mut d = format!("M{}", p2(x, y));
        while x < end {
            let lw = r.range(4.0, 10.0);
            let up = r.range(-9.0, -3.0);
            d.push_str(&format!(" c{:.1} {:.1} {:.1} {:.1} {:.1} 0", lw * 0.2, up, lw * 0.9, up * 0.6, lw));
            x += lw;
            if r.f() < 0.12 {
                x += r.range(6.0, 14.0);
                d.push_str(&format!(" M{}", p2(x, y)));
            }
        }
        out.push_str(&format!("<path d=\"{d}\" fill=\"none\" stroke-width=\"0.9\" opacity=\"{op:.2}\"/>"));
    }
    out
}

// розетка — круглое окно собора / a rose window
fn rosette(r: &mut Rng, cx: f32, cy: f32, rad: f32) -> String {
    let n = [8usize, 10, 12, 16][(r.next() % 4) as usize];
    let mut o = String::new();
    for k in [1.0, 0.93, 0.4, 0.15] {
        o.push_str(&format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" fill=\"none\" stroke-width=\"{}\"/>", rad * k, if k > 0.9 { 1.6 } else { 1.2 }));
    }
    let tau = std::f32::consts::TAU;
    let turn = r.range(0.0, tau);
    let lobe = (tau * rad * 0.66 / n as f32) * 0.36;
    for i in 0..n {
        let a = turn + tau * i as f32 / n as f32;
        let (c, s) = (a.cos(), a.sin());
        o.push_str(&format!("<path d=\"M{} L{}\" stroke-width=\"1.1\"/>", p2(cx + c * rad * 0.4, cy + s * rad * 0.4), p2(cx + c * rad * 0.93, cy + s * rad * 0.93)));
        let b = a + tau / (2.0 * n as f32);
        let (bc, bs) = (b.cos(), b.sin());
        o.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{lobe:.1}\" fill=\"none\" stroke-width=\"1\"/>", cx + bc * rad * 0.66, cy + bs * rad * 0.66));
        o.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"1.6\" stroke=\"none\"/>", cx + bc * rad * 0.965, cy + bs * rad * 0.965));
        // трилистники у внутреннего кольца / trefoils by the inner ring
        o.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"none\" stroke-width=\"0.9\"/>", cx + bc * rad * 0.27, cy + bs * rad * 0.27, rad * 0.06));
    }
    o
}

// крест: ажурный контур с шипами по рукам, трилистники на концах, розетка в середине, ореол из лучей
// a cross: an open outline with thorns along the arms, trefoil ends, a rose at the centre, a halo of rays
fn cross(r: &mut Rng, cx: f32, cy: f32, l: f32) -> String {
    let mut o = String::new();
    let tau = std::f32::consts::TAU;
    let rays = 28 + (r.next() % 20) as usize;
    for i in 0..rays {
        let a = tau * i as f32 / rays as f32 + r.range(-0.03, 0.03);
        let len = l * r.range(0.6, 1.4);
        o.push_str(&format!("<path d=\"M{} L{}\" stroke-width=\"{:.2}\" opacity=\"{:.2}\"/>",
            p2(cx + a.cos() * l * 0.5, cy + a.sin() * l * 0.5), p2(cx + a.cos() * len, cy + a.sin() * len), r.range(0.4, 0.9), r.range(0.35, 0.8)));
    }
    let w = l * 0.075;
    let (up, down, side) = (l * 0.95, l * 1.75, l * 0.78);
    // контур креста: чёрная заливка гасит лучи под ним / the cross's outline: a black fill hides the rays beneath
    let d = format!("M{} L{} L{} L{} L{} L{} L{} L{} L{} L{} L{} L{} L{} Z",
        p2(cx - w, cy - up), p2(cx + w, cy - up), p2(cx + w, cy - w), p2(cx + side, cy - w), p2(cx + side, cy + w),
        p2(cx + w, cy + w), p2(cx + w, cy + down), p2(cx, cy + down + l * 0.55), p2(cx - w, cy + down), p2(cx - w, cy + w),
        p2(cx - side, cy + w), p2(cx - side, cy - w), p2(cx - w, cy - w));
    o.push_str(&format!("<path d=\"{d}\" fill=\"#000\" stroke-width=\"1.6\"/>"));
    o.push_str(&format!("<path d=\"M{} L{} M{} L{}\" stroke-width=\"0.8\" opacity=\"0.7\"/>",
        p2(cx, cy - up + w), p2(cx, cy + down), p2(cx - side + w, cy), p2(cx + side - w, cy)));
    // шипы по рукам наружу / thorns out along the arms
    let thorn = |x: f32, y: f32, dx: f32, dy: f32, len: f32| format!("<path d=\"M{} L{} L{} Z\" stroke=\"none\"/>",
        p2(x - dy * 2.2, y - dx * 2.2), p2(x + dy * 2.2, y + dx * 2.2), p2(x + dx * len, y + dy * len));
    for k in 1..4 {
        let t = k as f32 / 4.0;
        let ln = l * r.range(0.08, 0.16);
        o.push_str(&thorn(cx - w, cy + w + (down - w) * t, -1.0, 0.0, ln));
        o.push_str(&thorn(cx + w, cy + w + (down - w) * t, 1.0, 0.0, ln));
        o.push_str(&thorn(cx + w + (side - w) * t, cy - w, 0.0, -1.0, ln * 0.8));
        o.push_str(&thorn(cx - w - (side - w) * t, cy - w, 0.0, -1.0, ln * 0.8));
    }
    for (ex, ey) in [(cx, cy - up), (cx - side, cy), (cx + side, cy)] {
        o.push_str(&format!("<circle cx=\"{ex:.1}\" cy=\"{ey:.1}\" r=\"{:.1}\" fill=\"#000\" stroke-width=\"1.4\"/>", w * 1.7));
        o.push_str(&format!("<circle cx=\"{ex:.1}\" cy=\"{ey:.1}\" r=\"{:.1}\" stroke=\"none\"/>", w * 0.6));
        o.push_str(&sparkle(ex + (ex - cx).signum() * w * 3.2, ey - if ex == cx { w * 3.2 } else { 0.0 }, w * 2.4));
    }
    o.push_str(&rosette(r, cx, cy, w * 3.2));
    o
}

// колючая лоза: изгибистая линия от края, шипы в обе стороны, конец закручен / a thorny vine: a winding line from an edge,
// thorns both ways, a curled end
fn vine(r: &mut Rng, s: f32) -> String {
    let side = r.next() % 4;
    let t0 = r.range(0.1, 0.9) * s;
    let (mut x, mut y, mut a) = match side {
        0 => (t0, -4.0, std::f32::consts::FRAC_PI_2),
        1 => (s + 4.0, t0, std::f32::consts::PI),
        2 => (t0, s + 4.0, -std::f32::consts::FRAC_PI_2),
        _ => (-4.0, t0, 0.0),
    };
    a += r.range(-0.5, 0.5);
    let steps = 26 + (r.next() % 20) as usize;
    let step = s * r.range(0.012, 0.02);
    let mut bend = r.range(-0.12, 0.12);
    let mut d = format!("M{}", p2(x, y));
    let mut thorns = String::new();
    for i in 0..steps {
        if i % 7 == 0 {
            bend = r.range(-0.16, 0.16);
        }
        a += bend;
        x += a.cos() * step;
        y += a.sin() * step;
        d.push_str(&format!(" L{}", p2(x, y)));
        if i % 2 == 1 {
            let sgn = if i % 4 == 1 { 1.0 } else { -1.0 };
            let (nx, ny) = (-a.sin() * sgn, a.cos() * sgn);
            let len = step * r.range(1.0, 2.6);
            let (fx, fy) = (a.cos(), a.sin());
            thorns.push_str(&format!("<path d=\"M{} L{} L{} Z\" stroke=\"none\"/>",
                p2(x - fx * 1.8, y - fy * 1.8), p2(x + fx * 1.8, y + fy * 1.8), p2(x + nx * len + fx * len * 0.5, y + ny * len + fy * len * 0.5)));
        }
    }
    let curl = scroll(r, x, y, step * 3.0, if bend > 0.0 { 1.0 } else { -1.0 });
    format!("<path d=\"{d}\" fill=\"none\" stroke-width=\"{:.1}\"/>{thorns}{curl}", r.range(1.2, 2.2))
}

// гирлянда: провисающая цепочка точек между двумя точками, посередине капля / a garland: a sagging chain of dots between two
// points with a drop in the middle
fn garland(r: &mut Rng, s: f32) -> String {
    let y = s * r.range(0.02, 0.22);
    let x0 = s * r.range(0.0, 0.45);
    let x1 = x0 + s * r.range(0.2, 0.5);
    let sag = s * r.range(0.04, 0.12);
    let mut o = String::new();
    let n = ((x1 - x0) / 6.0) as usize;
    for i in 0..=n {
        let t = i as f32 / n.max(1) as f32;
        let (px, py) = (x0 + (x1 - x0) * t, y + sag * 4.0 * t * (1.0 - t));
        o.push_str(&format!("<circle cx=\"{px:.1}\" cy=\"{py:.1}\" r=\"1.1\" stroke=\"none\"/>"));
    }
    // капля на нити из середины гирлянды / a drop on a thread from the garland's middle
    let (mx, my) = ((x0 + x1) / 2.0, y + sag);
    let drop = my + s * r.range(0.03, 0.08);
    o.push_str(&format!("<path d=\"M{} L{}\" stroke-width=\"0.7\"/>", p2(mx, my), p2(mx, drop)));
    o.push_str(&format!("<path d=\"M{} C{} {} {} C{} {} {}\" stroke=\"none\"/>",
        p2(mx, drop), p2(mx + 5.0, drop + 8.0), p2(mx + 4.0, drop + 14.0), p2(mx, drop + 14.0), p2(mx - 4.0, drop + 14.0), p2(mx - 5.0, drop + 8.0), p2(mx, drop)));
    o
}

// медальон: овальный камень в оправе, вокруг — колючие лучи и гирлянды / a medallion: an oval stone in a setting, spiky rays
// and garlands around it
fn medallion(r: &mut Rng, cx: f32, cy: f32, l: f32) -> String {
    let mut o = String::new();
    let tau = std::f32::consts::TAU;
    let n = 10 + (r.next() % 8) as usize;
    for i in 0..n {
        let a = tau * i as f32 / n as f32;
        let len = l * if i % 2 == 0 { r.range(1.3, 2.2) } else { r.range(0.7, 1.1) };
        let (c, s) = (a.cos(), a.sin());
        o.push_str(&format!("<path d=\"M{} L{} L{} Z\" stroke=\"none\"/>",
            p2(cx + c * l * 0.6 - s * 2.5, cy + s * l * 0.6 + c * 2.5), p2(cx + c * l * 0.6 + s * 2.5, cy + s * l * 0.6 - c * 2.5), p2(cx + c * len, cy + s * len)));
    }
    o.push_str(&format!("<ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" fill=\"#000\" stroke-width=\"1.8\"/>", l * 0.55, l * 0.72));
    o.push_str(&format!("<ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" fill=\"none\" stroke-width=\"1\"/>", l * 0.42, l * 0.58));
    o.push_str(&format!("<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" stroke=\"none\" opacity=\"0.85\"/>", cx - l * 0.08, cy - l * 0.1, l * 0.18, l * 0.26));
    for k in [-1.0f32, 1.0] {
        let mut d = format!("M{}", p2(cx + k * l * 0.5, cy + l * 0.3));
        for i in 1..=12 {
            let t = i as f32 / 12.0;
            d.push_str(&format!(" L{}", p2(cx + k * (l * 0.5 + l * 1.6 * t), cy + l * 0.3 + l * 1.2 * t * (1.0 - t) * 2.0)));
        }
        o.push_str(&format!("<path d=\"{d}\" fill=\"none\" stroke-width=\"1\" stroke-dasharray=\"1 4\"/>"));
    }
    o.push_str(&format!("<path d=\"M{} C{} {} {} C{} {} {}\" stroke=\"none\"/>",
        p2(cx, cy + l * 0.85), p2(cx + 7.0, cy + l * 0.85 + 10.0), p2(cx + 6.0, cy + l * 0.85 + 18.0), p2(cx, cy + l * 0.85 + 18.0),
        p2(cx - 6.0, cy + l * 0.85 + 18.0), p2(cx - 7.0, cy + l * 0.85 + 10.0), p2(cx, cy + l * 0.85)));
    o
}

// кинжал: длинный тонкий клинок, гарда завитками, навершие-камень / a dagger: a long thin blade, a guard of scrolls, a stone
// pommel
fn dagger(r: &mut Rng, cx: f32, top: f32, len: f32) -> String {
    let w = len * 0.035;
    let guard = top + len * 0.22;
    let tip = top + len;
    let mut o = format!("<path d=\"M{} L{} L{} L{} Z\" fill=\"#000\" stroke-width=\"1.4\"/>",
        p2(cx - w, guard), p2(cx + w, guard), p2(cx, tip), p2(cx - w, guard));
    o.push_str(&format!("<path d=\"M{} L{}\" stroke-width=\"0.7\"/>", p2(cx, guard + 4.0), p2(cx, tip - 10.0)));
    o.push_str(&format!("<path d=\"M{} L{}\" stroke-width=\"{:.1}\"/>", p2(cx, top + len * 0.06), p2(cx, guard), w * 1.4));
    let gw = len * r.range(0.16, 0.26);
    o.push_str(&format!("<path d=\"M{} Q{} {}\" fill=\"none\" stroke-width=\"2\"/>", p2(cx - gw, guard - gw * 0.3), p2(cx, guard + gw * 0.15), p2(cx + gw, guard - gw * 0.3)));
    o.push_str(&scroll(r, cx - gw, guard - gw * 0.42, gw * 0.18, 1.0));
    o.push_str(&scroll(r, cx + gw, guard - gw * 0.42, gw * 0.18, -1.0));
    o.push_str(&format!("<circle cx=\"{cx:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#000\" stroke-width=\"1.5\"/>", top + len * 0.04, w * 2.2));
    o.push_str(&sparkle(cx, top + len * 0.04, w * 4.0));
    o
}

// стрельчатая арка с переплётом: две малые арки и розетка над ними / a pointed arch with tracery: two small arches and a rose
// above them
fn arch_path(x: f32, base: f32, w: f32, spring: f32) -> String {
    let top = spring - w * 0.866;
    format!("M{} L{} A{w:.1} {w:.1} 0 0 1 {} A{w:.1} {w:.1} 0 0 1 {} L{}",
        p2(x, base), p2(x, spring), p2(x + w / 2.0, top), p2(x + w, spring), p2(x + w, base))
}

fn arch(r: &mut Rng, cx: f32, base: f32, w: f32) -> String {
    let spring = base - w * r.range(0.6, 1.0);
    let x = cx - w / 2.0;
    let mut o = format!("<path d=\"{}\" fill=\"none\" stroke-width=\"1.8\"/>", arch_path(x, base, w, spring));
    let m = w * 0.07;
    o.push_str(&format!("<path d=\"{}\" fill=\"none\" stroke-width=\"1\"/>", arch_path(x + m, base, w - 2.0 * m, spring + m * 0.4)));
    let sw = (w - 2.0 * m) * 0.42;
    let sp2 = spring + w * 0.28;
    o.push_str(&format!("<path d=\"{}\" fill=\"none\" stroke-width=\"1\"/>", arch_path(x + m + sw * 0.08, base, sw, sp2)));
    o.push_str(&format!("<path d=\"{}\" fill=\"none\" stroke-width=\"1\"/>", arch_path(cx + (w / 2.0 - m) - sw - sw * 0.08, base, sw, sp2)));
    o.push_str(&rosette(r, cx, spring - w * 0.08, w * 0.17));
    // шпиль с крестиком / a spire with a small cross
    let top = spring - w * 0.866;
    let st = top - w * r.range(0.25, 0.5);
    o.push_str(&format!("<path d=\"M{} L{} M{} L{}\" stroke-width=\"1.2\"/>", p2(cx, top), p2(cx, st), p2(cx - 6.0, st + 10.0), p2(cx + 6.0, st + 10.0)));
    o
}

// завиток: спираль, сходящаяся внутрь, с шипами наружу / a scroll: a spiral winding inward with thorns pointing out
fn scroll(r: &mut Rng, cx: f32, cy: f32, rad: f32, dir: f32) -> String {
    let mut d = String::new();
    let a0 = r.range(0.0, std::f32::consts::TAU);
    let turns = r.range(1.4, 2.3) * std::f32::consts::TAU;
    let mut thorns = String::new();
    let steps = 48;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = a0 + dir * turns * t;
        let rr = rad * (1.0 - 0.85 * t);
        let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
        d.push_str(&format!("{}{}", if i == 0 { "M" } else { " L" }, p2(x, y)));
        if i % 9 == 4 && t < 0.6 {
            let (nx, ny) = (a.cos(), a.sin());
            let len = rad * r.range(0.18, 0.35);
            let (tx, ty) = (-ny * dir, nx * dir);
            thorns.push_str(&format!("<path d=\"M{} L{} L{} Z\" stroke=\"none\"/>",
                p2(x - tx * 2.0, y - ty * 2.0), p2(x + tx * 2.0, y + ty * 2.0), p2(x + nx * len + tx * len * 0.4, y + ny * len + ty * len * 0.4)));
        }
    }
    format!("<path d=\"{d}\" fill=\"none\" stroke-width=\"1.4\"/>{thorns}")
}

// филигрань из угла: стебель вдоль краёв, на нём завитки / filigree from a corner: a stem along the edges with scrolls on it
fn filigree(r: &mut Rng, s: f32, corner: usize) -> String {
    let (fx, fy) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][corner];
    let (ox, oy) = (if fx > 0.0 { 0.0 } else { s }, if fy > 0.0 { 0.0 } else { s });
    let reach = s * r.range(0.45, 0.8);
    let inset = s * r.range(0.05, 0.1);
    let mut o = format!("<path d=\"M{} L{} M{} L{}\" stroke-width=\"1.3\"/>",
        p2(ox + fx * inset, oy + fy * inset), p2(ox + fx * reach, oy + fy * inset),
        p2(ox + fx * inset, oy + fy * inset), p2(ox + fx * inset, oy + fy * reach));
    let n = 3 + (r.next() % 3) as usize;
    for i in 0..n {
        let along = inset + (reach - inset) * (i as f32 + 0.6) / n as f32;
        let rad = s * r.range(0.025, 0.06);
        let horizontal = i % 2 == 0;
        let (x, y) = if horizontal { (ox + fx * along, oy + fy * (inset + rad)) } else { (ox + fx * (inset + rad), oy + fy * along) };
        let dir = if r.f() < 0.5 { 1.0 } else { -1.0 };
        o.push_str(&scroll(r, x, y, rad, dir));
    }
    // драгоценность в углу / a jewel in the corner
    let (jx, jy) = (ox + fx * inset * 1.9, oy + fy * inset * 1.9);
    o.push_str(&format!("<ellipse cx=\"{jx:.1}\" cy=\"{jy:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" fill=\"none\" stroke-width=\"1.4\"/>", s * 0.02, s * 0.028));
    o.push_str(&format!("<circle cx=\"{jx:.1}\" cy=\"{jy:.1}\" r=\"{:.1}\" stroke=\"none\"/>", s * 0.008));
    o
}

// цепочка из точек сверху, внизу — капля / a chain of dots from the top with a drop at the end
fn chain(x: f32, len: f32) -> String {
    let mut o = String::new();
    let mut y = 4.0;
    while y < len {
        o.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"1.3\" stroke=\"none\"/>"));
        y += 6.0;
    }
    o.push_str(&format!("<path d=\"M{} C{} {} {} C{} {} {}\" stroke=\"none\"/>",
        p2(x, len), p2(x + 6.0, len + 9.0), p2(x + 5.0, len + 16.0), p2(x, len + 16.0), p2(x - 5.0, len + 16.0), p2(x - 6.0, len + 9.0), p2(x, len)));
    o
}

// четырёхлучевая звёздочка / a four-pointed sparkle
fn sparkle(cx: f32, cy: f32, l: f32) -> String {
    let w = l * 0.12;
    format!("<path d=\"M{} L{} L{} L{} Z M{} L{} L{} L{} Z\" stroke=\"none\"/>",
        p2(cx, cy - l), p2(cx + w, cy), p2(cx, cy + l), p2(cx - w, cy),
        p2(cx - l * 0.6, cy), p2(cx, cy - w), p2(cx + l * 0.6, cy), p2(cx, cy + w))
}

fn gothic_svg(h: u64) -> String {
    let mut r = Rng::new(h);
    let s = SIZE as f32;
    let mut body = String::new();
    // большие дуги-орбиты фоном / big orbit arcs in the background
    for _ in 0..(r.next() % 3) {
        let (cx, cy) = (s * r.range(-0.2, 1.2), s * r.range(-0.2, 1.2));
        body.push_str(&format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" fill=\"none\" stroke-width=\"0.8\" opacity=\"0.35\"/>", s * r.range(0.45, 0.8)));
    }
    if r.f() < 0.75 {
        let (x0, y0) = (s * r.range(0.05, 0.4), s * r.range(0.15, 0.55));
        let rows = 6 + (r.next() % 8) as usize;
        let (sw, op) = (s * r.range(0.35, 0.55), r.range(0.14, 0.26));
        body.push_str(&script(&mut r, x0, y0, sw, rows, op));
    }
    // главная фигура — одна из шести / the main figure, one of six
    let (mx, my) = (s * r.range(0.36, 0.64), s * r.range(0.36, 0.6));
    let (k1, k2) = (r.f(), r.f());
    match r.next() % 6 {
        0 => body.push_str(&rosette(&mut r, mx, my, s * (0.24 + 0.1 * k1))),
        1 => body.push_str(&cross(&mut r, mx, my - s * 0.1, s * (0.15 + 0.05 * k1))),
        2 => body.push_str(&arch(&mut r, mx, s * (0.88 + 0.1 * k1), s * (0.42 + 0.14 * k2))),
        3 => body.push_str(&medallion(&mut r, mx, s * (0.3 + 0.12 * k1), s * (0.09 + 0.04 * k2))),
        4 => body.push_str(&dagger(&mut r, mx, s * (0.1 + 0.1 * k1), s * (0.7 + 0.15 * k2))),
        _ => {
            body.push_str(&rosette(&mut r, mx, my, s * (0.28 + 0.08 * k1)));
            body.push_str(&dagger(&mut r, mx, my - s * 0.3, s * (0.6 + 0.1 * k2)));
        }
    }
    // колючие лозы с краёв / thorny vines from the edges
    for _ in 0..(1 + r.next() % 3) {
        body.push_str(&vine(&mut r, s));
    }
    if r.f() < 0.55 {
        for _ in 0..(1 + r.next() % 2) {
            body.push_str(&garland(&mut r, s));
        }
    }
    // филигрань из одного-двух углов / filigree from one or two corners
    let c0 = (r.next() % 4) as usize;
    body.push_str(&filigree(&mut r, s, c0));
    if r.f() < 0.5 {
        body.push_str(&filigree(&mut r, s, (c0 + 2) % 4));
    }
    if r.f() < 0.65 {
        for _ in 0..(2 + r.next() % 4) {
            let (x, len) = (s * r.range(0.08, 0.92), s * r.range(0.08, 0.3));
            body.push_str(&chain(x, len));
        }
    }
    for _ in 0..(2 + r.next() % 4) {
        let (x, y, l) = (s * r.range(0.06, 0.94), s * r.range(0.06, 0.94), s * r.range(0.02, 0.06));
        body.push_str(&sparkle(x, y, l));
    }
    // серебро: холоднее или теплее; свечение — размытая копия под резкой; зерно поверх
    // silver: colder or warmer; the glow is a blurred copy under the sharp one; grain on top
    let ink = ["#f2f2f2", "#e9edf2", "#f1ece3"][(r.next() % 3) as usize];
    let glow = r.range(1.6, 3.2);
    // второй проход со сдвигом — линии как набросок пером / a second, shifted pass: the lines look sketched with a pen
    let (j1, j2, jr, c) = (r.range(-1.4, 1.4), r.range(-1.4, 1.4), r.range(-0.5, 0.5), s / 2.0);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\" viewBox=\"0 0 {s} {s}\">\
         <defs><filter id=\"g\" x=\"-10%\" y=\"-10%\" width=\"120%\" height=\"120%\"><feGaussianBlur stdDeviation=\"{glow:.1}\"/></filter>\
         <filter id=\"n\"><feTurbulence type=\"fractalNoise\" baseFrequency=\"0.9\" numOctaves=\"2\" seed=\"{}\"/><feColorMatrix type=\"saturate\" values=\"0\"/></filter>\
         <g id=\"art\" fill=\"{ink}\" stroke=\"{ink}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{body}</g></defs>\
         <rect width=\"{s}\" height=\"{s}\" fill=\"#000\"/>\
         <use href=\"#art\" filter=\"url(#g)\" opacity=\"0.7\"/><use href=\"#art\"/>\
         <use href=\"#art\" transform=\"translate({j1:.1} {j2:.1}) rotate({jr:.2} {c} {c})\" opacity=\"0.35\"/>\
         <rect width=\"{s}\" height=\"{s}\" filter=\"url(#n)\" opacity=\"0.07\"/></svg>",
        r.next() % 1000
    )
}

// ─── свои детали (неко, 15.12: «своё — круто, но не выглядит как надо»): картинки-детали лежат в
// ~/.local/share/prismshell/cover-parts/<вид>/*.png — серебро на прозрачном; виды: ring, vertical, wings, sparkle (середина),
// corner (угол), band (полоса сверху или снизу), shard (осколки по краям). Встроенный набор — assets/cover-parts
// (coverparts.rs); своя папка, если в ней что-то есть, заменяет его. Собирается так: тусклая крупная деталь фоном, главная посередине, угол, полоса,
// осколки; под всем — свечение, поверх — зерно
// our own parts (neko, 15 Dec: "our own is cool, but it doesn't look right"): part pictures live in
// ~/.local/share/prismshell/cover-parts/<kind>/*.png, silver on transparent; kinds: ring, vertical, wings, sparkle (the
// middle), corner, band (a strip at the top or bottom), shard (splinters along the edges). The folder isn't in the repository:
// everyone has their own parts (their licences are the owner's business). Put together as: a dim big part as the background,
// the main one in the middle, a corner, a band, splinters; a glow under it all, grain on top ───

use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

pub fn parts_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/prismshell/cover-parts")
}

// детали по видам и метка набора (число файлов и самое свежее время) — новые детали дают новые обложки
// the parts by kind and the set's mark (the file count and the newest time): new parts give new covers
fn parts() -> (std::collections::BTreeMap<String, Vec<PathBuf>>, u64) {
    let mut out: std::collections::BTreeMap<String, Vec<PathBuf>> = Default::default();
    let mut mark: u64 = 0;
    for kind in std::fs::read_dir(parts_dir()).into_iter().flatten().flatten() {
        if !kind.path().is_dir() {
            continue;
        }
        let name = kind.file_name().to_string_lossy().into_owned();
        let mut files: Vec<PathBuf> = std::fs::read_dir(kind.path()).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))).collect();
        files.sort();
        for f in &files {
            let t = std::fs::metadata(f).and_then(|m| m.modified()).ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            mark = mark.wrapping_mul(31).wrapping_add(t ^ hash(&f.to_string_lossy()));
        }
        if !files.is_empty() {
            out.insert(name, files);
        }
    }
    // своих нет — встроенные (неко, 16.12: «а нельзя их встроить в шелл?»); путь «builtin:вид/имя», своя метка набора
    // none of your own: the built-in ones (neko, 16 Dec: "can't we build them into the shell?"); the path is "builtin:kind/name",
    // with a set mark of its own
    if out.is_empty() {
        for (kind, name, _) in crate::coverparts::BUILTIN {
            out.entry(kind.to_string()).or_default().push(PathBuf::from(format!("builtin:{kind}/{name}")));
        }
        mark = hash("builtin-1");
    }
    (out, mark)
}

fn load(p: &std::path::Path) -> Option<Pixmap> {
    let s = p.to_string_lossy();
    let bytes: Vec<u8> = match s.strip_prefix("builtin:") {
        Some(rest) => crate::coverparts::BUILTIN.iter().find(|(k, n, _)| format!("{k}/{n}") == rest)?.2.to_vec(),
        None => std::fs::read(p).ok()?,
    };
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    // палитра и 16 бит — в обычные 8 бит: детали часто сохранены с палитрой, раньше такие молча пропускались
    // a palette and 16 bits into plain 8 bits: parts are often saved with a palette, such ones used to be skipped silently
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut rd = dec.read_info().ok()?;
    let mut buf = vec![0; rd.output_buffer_size()?];
    let info = rd.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let src = &buf[..info.buffer_size()];
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(src),
        png::ColorType::Rgb => src.chunks(3).for_each(|c| rgba.extend_from_slice(&[c[0], c[1], c[2], 255])),
        png::ColorType::GrayscaleAlpha => src.chunks(2).for_each(|c| rgba.extend_from_slice(&[c[0], c[0], c[0], c[1]])),
        png::ColorType::Grayscale => src.iter().for_each(|&c| rgba.extend_from_slice(&[c, c, c, 255])),
        png::ColorType::Indexed => return None,
    }
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    // tiny-skia хочет предумноженные цвета / tiny-skia wants premultiplied colours
    for px in rgba.chunks_mut(4) {
        let a = u16::from(px[3]);
        for c in &mut px[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(rgba, IntSize::from_wh(w, h)?)
}

// к какому углу прижата угловая деталь: где по краям больше густоты / which corner a corner part hugs: where the edges are denser
fn anchor(p: &Pixmap) -> (bool, bool) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let px = p.data();
    let band = |x0: usize, x1: usize, y0: usize, y1: usize| -> u64 {
        let mut s = 0u64;
        for y in y0..y1 {
            for x in x0..x1 {
                s += u64::from(px[(y * w + x) * 4 + 3]);
            }
        }
        s
    };
    let (bw, bh) = ((w / 6).max(1), (h / 6).max(1));
    let top = band(0, w, 0, bh) > band(0, w, h - bh, h);
    let left = band(0, bw, 0, h) > band(w - bw, w, 0, h);
    (top, left)
}

// положить деталь: середина (cx, cy), длинная сторона — size, поворот в градусах, отражения, прозрачность
// place a part: centre (cx, cy), the long side is size, a turn in degrees, mirroring, opacity
#[allow(clippy::too_many_arguments)]
fn put(canvas: &mut Pixmap, part: &Pixmap, cx: f32, cy: f32, size: f32, turn: f32, fx: bool, fy: bool, op: f32) {
    let (w, h) = (part.width() as f32, part.height() as f32);
    let k = size / w.max(h);
    let t = Transform::from_translate(-w / 2.0, -h / 2.0)
        .post_scale(if fx { -k } else { k }, if fy { -k } else { k })
        .post_rotate(turn)
        .post_translate(cx, cy);
    let paint = PixmapPaint { opacity: op.clamp(0.0, 1.0), quality: FilterQuality::Bicubic, ..Default::default() };
    canvas.draw_pixmap(0, 0, part.as_ref(), &paint, t, None);
}

fn parts_png(h: u64, set: &std::collections::BTreeMap<String, Vec<PathBuf>>) -> Option<Vec<u8>> {
    let mut r = Rng::new(h);
    let s = SIZE as f32;
    let pick = |r: &mut Rng, kinds: &[&str]| -> Option<Pixmap> {
        let all: Vec<&PathBuf> = kinds.iter().filter_map(|k| set.get(*k)).flatten().collect();
        if all.is_empty() {
            return None;
        }
        load(all[(r.next() as usize) % all.len()])
    };
    // фон: дуги и почерк из встроенной готики, едва заметно / the background: arcs and handwriting from the built-in gothic, faint
    let mut canvas = Pixmap::new(SIZE, SIZE)?;
    canvas.fill(resvg::tiny_skia::Color::BLACK);
    let mut back = String::new();
    for _ in 0..(1 + r.next() % 3) {
        let (cx, cy) = (s * r.range(-0.2, 1.2), s * r.range(-0.2, 1.2));
        back.push_str(&format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" fill=\"none\" stroke-width=\"0.8\" opacity=\"0.3\"/>", s * r.range(0.45, 0.8)));
    }
    if r.f() < 0.6 {
        let (x0, y0, sw, rows) = (s * r.range(0.05, 0.5), s * r.range(0.1, 0.7), s * r.range(0.3, 0.45), 5 + (r.next() % 7) as usize);
        back.push_str(&script(&mut r, x0, y0, sw, rows, 0.16));
    }
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{s}\" height=\"{s}\"><g fill=\"#e8e8e8\" stroke=\"#e8e8e8\" stroke-linecap=\"round\">{back}</g></svg>");
    if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) {
        resvg::render(&tree, Transform::identity(), &mut canvas.as_mut());
    }
    // детали — на своём прозрачном слое: от него же свечение / the parts on their own transparent layer, the glow comes from it
    let mut art = Pixmap::new(SIZE, SIZE)?;
    // тусклая крупная деталь фоном / a dim big part as the background
    if let Some(p) = pick(&mut r, &["ring", "wings", "vertical", "sparkle"]) {
        let (x, y, sz, tn, op) = (s * r.range(0.2, 0.8), s * r.range(0.2, 0.8), s * r.range(1.0, 1.5), r.range(-40.0, 40.0), r.range(0.12, 0.22));
        put(&mut art, &p, x, y, sz, tn, r.f() < 0.5, false, op);
    }
    // главная / the main one
    let main_kinds: &[&str] = match r.next() % 4 {
        0 => &["ring"],
        1 => &["vertical"],
        2 => &["wings", "sparkle"],
        _ => &["ring", "vertical", "wings"],
    };
    let mut ring_main = false;
    if let Some(p) = pick(&mut r, main_kinds).or_else(|| pick(&mut r, &["ring", "vertical", "wings", "sparkle", "shard", "corner", "band"])) {
        ring_main = p.width().abs_diff(p.height()) < p.width().max(p.height()) / 6;
        let (x, y, sz) = (s * r.range(0.45, 0.55), s * r.range(0.45, 0.55), s * r.range(0.7, 0.92));
        put(&mut art, &p, x, y, sz, 0.0, r.f() < 0.5, false, 1.0);
    }
    // в кольцо — вертикаль насквозь, иногда / sometimes a vertical straight through a ring
    if ring_main && r.f() < 0.45 {
        if let Some(p) = pick(&mut r, &["vertical"]) {
            put(&mut art, &p, s * 0.5, s * 0.5, s * r.range(0.8, 1.0), 0.0, false, false, r.range(0.75, 1.0));
        }
    }
    // угол / a corner
    if r.f() < 0.6 {
        if let Some(p) = pick(&mut r, &["corner"]) {
            let (top, left) = anchor(&p);
            let (want_top, want_left) = (r.f() < 0.5, r.f() < 0.5);
            let size = s * r.range(0.38, 0.55);
            let (w, h) = (p.width() as f32, p.height() as f32);
            let k = size / w.max(h);
            let (pw, ph) = (w * k, h * k);
            let cx = if want_left { pw / 2.0 } else { s - pw / 2.0 };
            let cy = if want_top { ph / 2.0 } else { s - ph / 2.0 };
            put(&mut art, &p, cx, cy, size, 0.0, left != want_left, top != want_top, r.range(0.7, 1.0));
        }
    }
    // полоса сверху или снизу / a band at the top or bottom
    if r.f() < 0.45 {
        if let Some(p) = pick(&mut r, &["band"]) {
            let at_top = r.f() < 0.5;
            let size = s * r.range(0.6, 0.95);
            let k = size / (p.width().max(p.height()) as f32);
            let ph = p.height() as f32 * k;
            let cy = if at_top { ph / 2.0 + s * 0.03 } else { s - ph / 2.0 - s * 0.03 };
            put(&mut art, &p, s * r.range(0.4, 0.6), cy, size, 0.0, false, !at_top, r.range(0.7, 1.0));
        }
    }
    // осколки по краям / splinters along the edges
    for _ in 0..(r.next() % 3) {
        if let Some(p) = pick(&mut r, &["shard"]) {
            let side = r.f() < 0.5;
            let (x, y, sz, tn) = (if side { s * r.range(0.05, 0.22) } else { s * r.range(0.78, 0.95) }, s * r.range(0.15, 0.85), s * r.range(0.22, 0.38), r.range(-35.0, 35.0));
            put(&mut art, &p, x, y, sz, tn, !side, false, r.range(0.55, 0.9));
        }
    }
    // искры / sparkles
    if r.f() < 0.35 {
        if let Some(p) = pick(&mut r, &["sparkle"]) {
            let (x, y, sz) = (s * r.range(0.2, 0.8), s * r.range(0.2, 0.8), s * r.range(0.3, 0.6));
            put(&mut art, &p, x, y, sz, r.range(-20.0, 20.0), false, false, r.range(0.4, 0.7));
        }
    }
    // свечение: слой, уменьшенный в 8 раз и растянутый обратно / the glow: the layer shrunk 8 times and stretched back
    let small = SIZE / 8;
    let mut blur = Pixmap::new(small, small)?;
    let q = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    blur.draw_pixmap(0, 0, art.as_ref(), &q, Transform::from_scale(1.0 / 8.0, 1.0 / 8.0), None);
    let glow = PixmapPaint { opacity: 0.55, quality: FilterQuality::Bicubic, ..Default::default() };
    canvas.draw_pixmap(0, 0, blur.as_ref(), &glow, Transform::from_scale(8.0, 8.0), None);
    canvas.draw_pixmap(0, 0, art.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    // зерно / grain
    let data = canvas.data_mut();
    for px in data.chunks_mut(4) {
        let n = (r.next() % 13) as i16 - 6;
        for c in &mut px[..3] {
            *c = (i16::from(*c) + n).clamp(0, 255) as u8;
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, SIZE, SIZE);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().ok()?;
        w.write_image_data(canvas.data()).ok()?;
    }
    Some(out)
}

// вид своей обложки: готика (по умолчанию) или огоньки / the style of our own cover: gothic (the default) or glows
#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Gothic,
    Glow,
}

fn svg(h: u64, style: Style) -> String {
    match style {
        Style::Gothic => gothic_svg(h),
        Style::Glow => glow_svg(h),
    }
}

fn render(h: u64, style: Style) -> Option<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(&svg(h, style), &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(SIZE, SIZE)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    // фон непрозрачный — предумножение ничего не меняет / the background is opaque, so premultiplication changes nothing
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, SIZE, SIZE);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().ok()?;
        w.write_image_data(pm.data()).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_seed_same_picture() {
        use super::Style::*;
        for st in [Gothic, Glow] {
            assert_eq!(super::svg(42, st), super::svg(42, st));
            assert_ne!(super::svg(42, st), super::svg(43, st));
            assert!(super::render(super::hash("Aimer\nKataomoi"), st).is_some_and(|p| p.len() > 1000));
        }
    }
}

#[cfg(test)]
mod samples {
    // образцы в /tmp/gencover-*.png: cargo test gencover_samples -- --ignored / samples into /tmp
    #[test]
    #[ignore]
    fn gencover_samples() {
        for (i, s) in ["Aimer\nKataomoi", "ZUTOMAYO\nMirror Tune", "Lacrimosa\nCathedral Rain2", "Ado\nShow2", "Kanaria\nKing",
            "YOASOBI\nIdol", "Eve\nKaikai Kitan", "Reol\nNo title", "Hiroyuki Sawano\nYouseeBIGGIRL"].iter().enumerate() {
            let png = match std::env::var("PARTS").ok().map(|_| super::parts()).filter(|(m, _)| !m.is_empty()) {
                Some((m, _)) => super::parts_png(super::hash(s), &m),
                None => super::render(super::hash(s), super::Style::Gothic),
            };
            std::fs::write(format!("/tmp/gencover-{i}.png"), png.unwrap()).unwrap();
        }
    }
}
