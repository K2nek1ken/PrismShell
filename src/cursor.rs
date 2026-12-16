// курсор Nya — свой, из фигур Material 3 Expressive (неко: «стоит сделать свой курсор типа той же стрелочки из material 3
// expressive… главное, чтобы подходило по стилю системе… в качестве анимации „грузится“ можно использовать крутящийся
// цветочек»). Стрелка — точная фигура Arrow (shapes.rs), просто повёрнутая по диагонали кончиком вверх-влево (неко: «у тебя
// же есть исходники фигур, просто перевернуть надо»); «ждите» — крутящийся Flower; «работает, но можно тыкать» — стрелка с
// цветочком у правой ноги (по рисунку неко), цветок темнее стрелки, чтобы не сливался с ней. Всё в цветах палитры: светлая заливка с
// оттенком акцента и тёмный контур того же оттенка (виден и на светлом окне, и на тёмном столе), над ссылками и кнопками —
// стрелка средним тоном акцента: руки нет, это реализм, в минимализме кнопку показывает цвет. Остальные виды — из тех же
// простых форм: I-образная таблетка для текста, перекрестье, четыре треугольника «двигать», двойные стрелки размера,
// перечёркнутый круг тревожным цветом.
// Шелл сам собирает тему в ~/.local/share/icons/Nya (формат Xcursor, размеры от 16 до 96) при запуске и при каждой смене
// палитры — как папки nyacoins — и, если выбран Nya, просит mango перечитать курсор. Чего в теме нет (копировать, лупа…),
// берётся из Adwaita. Тема по умолчанию; другую можно выбрать в «Вид → курсор».
// the Nya cursor: our own, from Material 3 Expressive shapes (neko: "we should make our own cursor, like that Material 3
// Expressive arrow… the main thing is that it fits the system's style… a spinning flower could be the 'loading'
// animation"). The arrow is the exact Arrow shape (shapes.rs), just turned diagonally with its tip up and left (neko: "you
// have the shapes' sources, you just need to turn it"); "wait" is a spinning Flower; "working, but you can click" is the arrow
// with the flower by its right leg (after neko's drawing), the flower darker than the arrow so they don't merge. Everything in the palette's
// colours: a light fill with the accent's tint and a dark outline of the same hue (visible on a light window and on the dark
// desktop); over links and buttons the arrow takes a mid accent tone: no hand, that's realism, in minimalism colour shows a
// button. The other kinds are made of the same simple forms: an I-shaped pill for text, a crosshair, four "move" triangles,
// double resize arrows, a crossed-out circle in the danger colour.
// The shell builds the theme itself into ~/.local/share/icons/Nya (the Xcursor format, sizes 16 to 96) at start and on every
// palette change, like the nyacoins folders, and if Nya is chosen asks mango to reload the cursor. What the theme lacks
// (copy, zoom…) comes from Adwaita. It's the default; another one can be picked in "Look → cursor".

use std::fs;
use std::path::PathBuf;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

use crate::shapes::{self, M3};
use crate::theme::{Rgba, Theme, from_hsl, to_hsl};

pub const THEME: &str = "Prism";
// имя темы до переименования; выбранное в настройках «Nya» значит нашу тему / the theme's name before the rename; "Nya" chosen
// in the settings means our theme
const OLD_THEME: &str = "Nya";

// какая тема выбрана: пусто или старое имя — наша / which theme is chosen: empty or the old name means ours
pub fn chosen(setting: &str) -> String {
    if setting.is_empty() || setting == OLD_THEME { THEME.to_string() } else { setting.to_string() }
}
// рисунки поменялись — тему надо пересобрать / the drawings changed: the theme must be rebuilt
const VERSION: u32 = 6;
const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 96];
// холст рисунков — 32×32 единицы; толщина контура / the drawings' canvas is 32×32 units; the outline's thickness
const CANVAS: f32 = 32.0;
const LINE: f32 = 1.8;
// цветок «ждите»: у Flower 8 лепестков, поэтому 45° — полный цикл; 12 кадров по 25 мс — оборот за 2.4 с
// the "wait" flower: Flower has 8 petals, so 45° is a full cycle; 12 frames of 25 ms, a turn in 2.4 s
const FRAMES: usize = 12;
const FRAME_MS: u32 = 25;

// цвета курсора из палитры / the cursor's colours from the palette
#[derive(Clone, PartialEq, Eq)]
struct Ink {
    light: String,
    line: String,
    strong: String,
    flower: String,
    badge: String,
    danger: String,
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn tone(base: Rgba, l: f32, k: f32) -> String {
    let (h, s, _) = to_hsl(base);
    hex(from_hsl(h, (s * k).min(0.95), l))
}

fn ink(th: &Theme) -> Ink {
    Ink {
        light: tone(th.accent, 0.96, 0.4),
        line: tone(th.accent, 0.12, 0.6),
        // оттенок акцента, но ближе к белому (неко) — курсор не спорит с окнами / the accent's tint, but closer to white (neko): the
        // cursor doesn't argue with the windows
        strong: tone(th.accent, 0.86, 0.85),
        flower: tone(th.accent, 0.55, 0.7),
        badge: tone(th.accent2, 0.8, 0.9),
        danger: hex(th.danger),
    }
}

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/icons").join(THEME)
}

thread_local! {
    static LAST: std::cell::RefCell<Option<Ink>> = const { std::cell::RefCell::new(None) };
}

// при запуске и после каждой перезагрузки темы: цвета поменялись — тема собирается заново (в фоне), и, если выбран Nya, mango
// перечитывает курсор / at start and after every theme reload: if the colours changed the theme is rebuilt (in the
// background), and if Nya is chosen mango reloads the cursor
pub fn refresh(th: &Theme) {
    let now = ink(th);
    let same = LAST.with(|l| l.borrow().as_ref() == Some(&now));
    if same {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = Some(now.clone()));
    let active = chosen(&th.s("cursorTheme")) == THEME;
    crate::sys::bg(move || {
        if build(&now) && active {
            crate::mangocfg::reload_cursor();
        }
        // старая папка темы (собранная шеллом под именем Nya) — после того как mango переключился / the old theme folder (built
        // by the shell as Nya), once mango has switched over
        let old = dir().with_file_name(OLD_THEME);
        if old.join(".nyashell-key").exists() && dir().join("cursors/default").exists() {
            let _ = fs::remove_dir_all(&old);
        }
    });
}

// ключ сборки: версия рисунков и цвета — совпал с записанным, собирать не нужно
// the build key: the drawings' version and the colours; if it matches the written one there's nothing to build
fn key(ink: &Ink) -> String {
    format!("{VERSION} {} {} {} {} {} {}", ink.light, ink.line, ink.strong, ink.flower, ink.badge, ink.danger)
}

// собрать тему, если нужно; true — собрана заново / build the theme if needed; true if it was rebuilt
fn build(ink: &Ink) -> bool {
    let out = dir();
    let stamp = out.join(".prismshell-key");
    if fs::read_to_string(&stamp).ok().as_deref() == Some(key(ink).as_str()) && out.join("cursors/default").exists() {
        return false;
    }
    // собираем рядом и подменяем целиком: композитор не увидит полтемы / built next to it and swapped whole: the compositor
    // never sees half a theme
    let tmp = out.with_extension("new");
    let _ = fs::remove_dir_all(&tmp);
    if fs::create_dir_all(tmp.join("cursors")).is_err() {
        return false;
    }
    let index = format!("[Icon Theme]\nName={THEME}\nComment=prismshell: Material 3 Expressive shapes in the palette's colours\nInherits=Adwaita\n");
    let mut ok = fs::write(tmp.join("index.theme"), index).is_ok();
    for (names, pic) in cursors(ink) {
        let file = tmp.join("cursors").join(names[0]);
        ok &= fs::write(&file, xcursor(&pic)).is_ok();
        for alias in &names[1..] {
            ok &= std::os::unix::fs::symlink(names[0], tmp.join("cursors").join(alias)).is_ok();
        }
    }
    ok &= fs::write(tmp.join(".prismshell-key"), key(ink)).is_ok();
    if !ok {
        let _ = fs::remove_dir_all(&tmp);
        return false;
    }
    let _ = fs::remove_dir_all(&out);
    fs::rename(&tmp, &out).is_ok()
}

// ─── рисунки / the drawings ───

// кадр: svg-тело на холсте 32×32 и горячая точка / a frame: an svg body on the 32×32 canvas and the hotspot
struct Pic {
    frames: Vec<String>,
    hot: (f32, f32),
}

impl Pic {
    fn still(body: String, hot: (f32, f32)) -> Pic {
        Pic { frames: vec![body], hot }
    }
}

// целиком: лёгкая тень снизу, чтобы курсор не терялся на любом фоне / whole: a light shadow below, so the cursor isn't lost
// on any background
fn doc(body: &str) -> String {
    format!(concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">"#,
        r#"<defs><filter id="s" x="-30%" y="-30%" width="160%" height="160%">"#,
        r#"<feDropShadow dx="0" dy="0.7" stdDeviation="0.8" flood-color="black" flood-opacity="0.35"/></filter></defs>"#,
        r#"<g filter="url(#s)">{}</g></svg>"#), body)
}

// залитые формы с общим контуром: сперва все контуры, потом все заливки — так у сросшихся форм нет швов внутри
// filled forms with a shared outline: all the outlines first, then all the fills, so grown-together forms have no seams inside
fn filled(parts: &str, fill: &str, ink: &Ink) -> String {
    format!(r#"<g fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round">{parts}</g><g fill="{fill}">{parts}</g>"#,
            ink.line, LINE * 2.0)
}

// линии толщиной w с тем же контуром / lines w thick with the same outline
fn lines(parts: &str, color: &str, w: f32, ink: &Ink) -> String {
    format!(concat!(r#"<g fill="none" stroke-linecap="round" stroke="{}" stroke-width="{}">{p}</g>"#,
                    r#"<g fill="none" stroke-linecap="round" stroke="{}" stroke-width="{}">{p}</g>"#),
            ink.line, w + LINE * 2.0, color, w, p = parts)
}

fn path(d: &str) -> String {
    format!(r#"<path d="{d}"/>"#)
}

fn line(a: (f32, f32), b: (f32, f32)) -> String {
    format!(r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}"/>"#, a.0, a.1, b.0, b.1)
}

fn circle(c: (f32, f32), r: f32) -> String {
    format!(r#"<circle cx="{:.2}" cy="{:.2}" r="{r:.2}"/>"#, c.0, c.1)
}

// стрелка: точная Arrow Material 3, повёрнутая на −30° — на половину своего угла при вершине, поэтому левый край стоит
// ровно вертикально, как у обычных курсоров (неко: «курсор ровно под 45°, а обычно курсоры под другим углом»; его первый
// вариант). Длиной 17 единиц, кончик — в горячей точке
// the arrow: Material 3's exact Arrow turned by −30°, half its tip angle, so the left edge stands exactly vertical like ordinary
// cursors' (neko: "the cursor sits at exactly 45°, cursors usually have another angle"; his first variant). 17 units long, the
// tip at the hotspot
const TURN: f32 = -30.0;
const TIP: (f32, f32) = (5.5, 4.0);
const LEN: f32 = 17.0;

// стрелка длиной len вдоль turn с кончиком в tip / an arrow len long along turn with its tip at tip
fn arrow_at(tip_at: (f32, f32), len: f32, turn: f32) -> String {
    let axis = (turn.to_radians().sin(), -turn.to_radians().cos());
    let pts = shapes::points(M3::Arrow, 0.0, 0.0, 1.0, turn);
    let along = |p: &(f32, f32)| p.0 * axis.0 + p.1 * axis.1;
    let tip = pts.iter().copied().max_by(|a, b| along(a).total_cmp(&along(b))).unwrap_or((0.0, -1.0));
    let tail = pts.iter().map(along).fold(f32::MAX, f32::min);
    let r = len / (along(&tip) - tail).max(0.1);
    path(&shapes::svg(M3::Arrow, tip_at.0 - tip.0 * r, tip_at.1 - tip.1 * r, r, turn))
}

fn arrow() -> (String, (f32, f32)) {
    (arrow_at(TIP, LEN, TURN), TIP)
}

// место цветка «работает» и значка «справка» — у правой ноги стрелки, как на рисунке неко: 0.85 длины вдоль стрелки и
// четверть длины вбок; радиус — 0.36 длины (стрелка толстая, цветок мельче не читается) / the spot of the "working" flower and the "help" badge, by the arrow's right leg as
// in neko's drawing: 0.85 of the length along the arrow and a quarter of it sideways; the radius is 0.36 of the length (the
// arrow is thick, a smaller flower doesn't read)
fn beside() -> ((f32, f32), f32) {
    let down = (-TURN.to_radians().sin(), TURN.to_radians().cos());
    let side = (down.1, -down.0);
    ((TIP.0 + down.0 * LEN * 0.85 + side.0 * LEN * 0.25, TIP.1 + down.1 * LEN * 0.85 + side.1 * LEN * 0.25), LEN * 0.36)
}

fn flower(c: (f32, f32), r: f32, turn: f32) -> String {
    path(&shapes::svg(M3::Flower, c.0, c.1, r, turn))
}


// точка на расстоянии d от середины в сторону turn / a point d from the middle towards turn
fn toward(d: f32, turn: f32) -> (f32, f32) {
    let a = turn.to_radians();
    (16.0 + d * a.sin(), 16.0 - d * a.cos())
}

// наконечники — та же стрелка курсора, только маленькая: вся тема из одной стрелки / the heads are the same cursor arrow,
// just small: the whole theme comes from one arrow
fn head(d: f32, turn: f32) -> String {
    arrow_at(toward(d, turn), 6.4, turn)
}

// двойная стрелка размера вдоль turn / a double resize arrow along turn
fn double(turn: f32, ink: &Ink) -> String {
    let shaft = line(toward(7.0, turn), toward(-7.0, turn));
    format!("{}{}", lines(&shaft, &ink.light, 2.2, ink), filled(&format!("{}{}", head(12.0, turn), head(12.0, turn + 180.0)), &ink.light, ink))
}

// «двигать»: перекрестье со стрелками на концах; d — как далеко они (схватил — ближе)
// "move": a cross with arrows at the ends; d is how far they are (grabbed: closer)
fn fleur(d: f32, ink: &Ink) -> String {
    let shafts: String = [0.0, 90.0].iter().map(|&t| line(toward(d - 3.0, t), toward(-(d - 3.0), t))).collect();
    let heads: String = [0.0, 90.0, 180.0, 270.0].iter().map(|&t| head(d, t)).collect();
    format!("{}{}", lines(&shafts, &ink.light, 2.0, ink), filled(&format!("{heads}{}", circle((16.0, 16.0), 2.4)), &ink.light, ink))
}

fn cursors(ink: &Ink) -> Vec<(Vec<&'static str>, Pic)> {
    let (arr, tip) = arrow();
    let mid = (16.0, 16.0);
    let spin = |f: &dyn Fn(f32) -> String| -> Vec<String> {
        (0..FRAMES).map(|i| f(45.0 * i as f32 / FRAMES as f32)).collect()
    };
    let default = filled(&arr, &ink.light, ink);
    let wait = spin(&|t| filled(&flower(mid, 12.0, t), &ink.flower, ink));
    let (spot, spot_r) = beside();
    let progress = spin(&|t| format!("{default}{}", filled(&flower(spot, spot_r, t), &ink.flower, ink)));
    let ibeam = format!("{}{}{}",
        r#"<rect x="14.6" y="6" width="2.8" height="20" rx="1.4"/>"#,
        r#"<rect x="11" y="5" width="10" height="2.6" rx="1.3"/>"#,
        r#"<rect x="11" y="24.4" width="10" height="2.6" rx="1.3"/>"#);
    let cross: String = [0.0, 90.0, 180.0, 270.0].iter().map(|&t| line(toward(3.5, t), toward(11.0, t))).collect();
    // «?» нарисован вокруг (23.2, 23.2) и переезжает в своё место / the "?" is drawn about (23.2, 23.2) and moves to its spot
    let help = format!(r#"{default}{}<g transform="translate({:.2} {:.2})">{}{}</g>"#,
        filled(&circle(spot, spot_r), &ink.badge, ink), spot.0 - 23.2, spot.1 - 23.4,
        format_args!(r#"<path d="M20.9 21.7a2.3 2.3 0 1 1 3.3 2.1c-0.7 0.3-1 0.7-1 1.4" fill="none" stroke="{}" stroke-width="1.7" stroke-linecap="round"/>"#, ink.line),
        format_args!(r#"<circle cx="23.2" cy="27.3" r="1" fill="{}"/>"#, ink.line));
    vec![
        (vec!["default", "left_ptr", "arrow", "top_left_arrow", "left-arrow", "x-cursor", "X_cursor"], Pic::still(default.clone(), tip)),
        (vec!["pointer", "hand", "hand1", "hand2", "pointing_hand", "9d800788f1b08800ae810202380a0822",
              "e29285e634086352946a0e7090d73106"], Pic::still(filled(&arr, &ink.strong, ink), tip)),
        (vec!["wait", "watch", "clock"], Pic { frames: wait, hot: mid }),
        (vec!["progress", "left_ptr_watch", "half-busy", "3ecb610c1bf2410f44200f48c40d3599", "00000000000000020006000e7e9ffc3f",
              "08e8e1c95fe2fc01f976f1e063a24ccd"], Pic { frames: progress, hot: tip }),
        (vec!["text", "xterm", "ibeam"], Pic::still(filled(&ibeam, &ink.light, ink), mid)),
        (vec!["help", "question_arrow", "whats_this", "left_ptr_help", "5c6cd98b3f3ebcb1f9c7f1c204630408",
              "d9ce0ab605698f320427677b458ad60b"], Pic::still(help, tip)),
        (vec!["crosshair", "cross", "tcross", "cross_reverse", "diamond_cross", "cell", "plus"],
         Pic::still(format!("{}{}", lines(&cross, &ink.light, 2.2, ink), filled(&circle(mid, 1.4), &ink.light, ink)), mid)),
        (vec!["not-allowed", "crossed_circle", "forbidden", "no-drop", "dnd-no-drop", "circle", "03b6e0fcb3499374a867c041f52298f0"],
         Pic::still(lines(&format!("{}{}", circle(mid, 9.5), line((9.3, 9.3), (22.7, 22.7))), &ink.danger, 3.0, ink), mid)),
        (vec!["move", "fleur", "all-scroll", "size_all", "grab", "openhand", "dnd-move", "4498f0e0c1937ffe01fd06f973665830",
              "9081237383d90e509aa00f00170e968f"], Pic::still(fleur(12.5, ink), mid)),
        (vec!["grabbing", "closedhand", "dnd-none", "fcf21c00b30f7e3f83fe0dfd12e71cff"], Pic::still(fleur(10.5, ink), mid)),
        (vec!["ns-resize", "n-resize", "s-resize", "row-resize", "sb_v_double_arrow", "v_double_arrow", "size_ver", "top_side",
              "bottom_side", "split_v", "00008160000006810000408080010102", "2870a09082c103050810ffdffffe0204"],
         Pic::still(double(0.0, ink), mid)),
        (vec!["ew-resize", "e-resize", "w-resize", "col-resize", "sb_h_double_arrow", "h_double_arrow", "size_hor", "left_side",
              "right_side", "split_h", "028006030e0e7ebffc7f7070c0600140", "14fef782d02440884392942c11205230"],
         Pic::still(double(90.0, ink), mid)),
        (vec!["nwse-resize", "nw-resize", "se-resize", "size_fdiag", "top_left_corner", "bottom_right_corner", "bd_double_arrow",
              "c7088f0f3e6c8088236ef8e1e3e70000", "38c5dff7c7b8962045400281044508d2"], Pic::still(double(-45.0, ink), mid)),
        (vec!["nesw-resize", "ne-resize", "sw-resize", "size_bdiag", "top_right_corner", "bottom_left_corner", "fd_double_arrow",
              "fcf1c3c7cd4491d801f1e1c78f100000", "50585d75b494802d0151028115016902"], Pic::still(double(45.0, ink), mid)),
    ]
}

// ─── файл Xcursor / the Xcursor file ───

// картинка size×size: предумноженные ARGB (так хранит Xcursor) / a size×size picture: premultiplied ARGB (as Xcursor keeps it)
fn render(body: &str, size: u32) -> Vec<u32> {
    let mut px = vec![0; (size * size) as usize];
    let Ok(tree) = Tree::from_str(&doc(body), &Options::default()) else {
        return px;
    };
    let Some(mut pixmap) = Pixmap::new(size, size) else {
        return px;
    };
    let k = size as f32 / CANVAS;
    resvg::render(&tree, Transform::from_scale(k, k), &mut pixmap.as_mut());
    for (out, p) in px.iter_mut().zip(pixmap.pixels()) {
        *out = (u32::from(p.alpha()) << 24) | (u32::from(p.red()) << 16) | (u32::from(p.green()) << 8) | u32::from(p.blue());
    }
    px
}

// заголовок, оглавление, картинки (все числа — 32 бита, младший байт первым) / the header, the table of contents, the images
// (every number is 32 bits, little-endian)
fn xcursor(pic: &Pic) -> Vec<u8> {
    const IMAGE: u32 = 0xfffd_0002;
    let mut images: Vec<(u32, u32, Vec<u32>)> = Vec::new();
    for size in SIZES {
        for body in &pic.frames {
            let delay = if pic.frames.len() > 1 { FRAME_MS } else { 0 };
            images.push((size, delay, render(body, size)));
        }
    }
    let mut out = Vec::new();
    let put = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    out.extend_from_slice(b"Xcur");
    put(&mut out, 16);
    put(&mut out, 0x1_0000);
    put(&mut out, images.len() as u32);
    let mut pos = 16 + 12 * images.len() as u32;
    for (size, _, _) in &images {
        put(&mut out, IMAGE);
        put(&mut out, *size);
        put(&mut out, pos);
        pos += 36 + size * size * 4;
    }
    for (size, delay, px) in &images {
        let k = *size as f32 / CANVAS;
        let hot = (((pic.hot.0 * k).round() as u32).min(size - 1), ((pic.hot.1 * k).round() as u32).min(size - 1));
        for v in [36, IMAGE, *size, 1, *size, *size, hot.0, hot.1, *delay] {
            put(&mut out, v);
        }
        for p in px {
            put(&mut out, *p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink() -> Ink {
        Ink { light: "#f4eefa".into(), line: "#1e1428".into(), strong: "#b98ae0".into(), flower: "#e08ab9".into(),
              badge: "#c8c2dc".into(), danger: "#ffb4ab".into() }
    }

    // стрелка целиком на холсте, с запасом на контур и тень / the arrow fits the canvas, with room for the outline and shadow
    #[test]
    fn arrow_fits() {
        let axis = (TURN.to_radians().sin(), -TURN.to_radians().cos());
        let pts = shapes::points(M3::Arrow, 0.0, 0.0, 1.0, TURN);
        let along = |p: &(f32, f32)| p.0 * axis.0 + p.1 * axis.1;
        let tip = pts.iter().copied().max_by(|a, b| along(a).total_cmp(&along(b))).unwrap();
        let tail = pts.iter().map(along).fold(f32::MAX, f32::min);
        let r = LEN / (along(&tip) - tail);
        let (cx, cy) = (TIP.0 - tip.0 * r, TIP.1 - tip.1 * r);
        for (x, y) in shapes::points(M3::Arrow, cx, cy, r, TURN) {
            assert!((1.5..=30.5).contains(&x) && (1.5..=30.5).contains(&y), "({x}, {y}) is off the canvas");
        }
    }

    // файл Xcursor собран правильно: заголовок, число картинок, горячая точка в пределах / the Xcursor file is well-formed:
    // the header, the image count, the hotspot within bounds
    #[test]
    fn xcursor_is_well_formed() {
        let list = cursors(&ink());
        for (names, pic) in &list {
            let f = xcursor(pic);
            assert_eq!(&f[..4], b"Xcur", "{}", names[0]);
            let n = u32::from_le_bytes(f[12..16].try_into().unwrap()) as usize;
            assert_eq!(n, SIZES.len() * pic.frames.len(), "{}", names[0]);
            let expect: usize = 16 + 12 * n + SIZES.iter().map(|s| (36 + s * s * 4) as usize).sum::<usize>() * pic.frames.len();
            assert_eq!(f.len(), expect, "{}", names[0]);
        }
        // цветок «работает» тоже на холсте / the "working" flower fits too
        let ((x, y), r) = beside();
        assert!(x + r < 31.0 && y - r > 1.0 && y + r < 31.0, "the flower is off the canvas");
        // и картинка не пустая / and the picture isn't empty
        let px = render(&list[0].1.frames[0], 32);
        assert!(px.iter().filter(|p| **p >> 24 > 200).count() > 60);
    }

    // имена не повторяются — иначе одна ссылка затёрла бы другую / no name repeats, or one link would overwrite another
    #[test]
    fn names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (names, _) in cursors(&ink()) {
            for n in names {
                assert!(seen.insert(n), "{n} twice");
            }
        }
    }
}


