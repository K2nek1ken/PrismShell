// редактор скриншотов прямо в шелле (идея из glyph-rice, неко: «это реальный QoL, я бы им часто пользовался»). После снимка
// — кнопка «Править» в уведомлении (или сразу, настройкой); окно со снимком и инструментами: карандаш, стрелка, рамка, текст,
// пикселизация и размытие важного, обрезка; цвет и толщина; отменить / вернуть; «копировать» и «сохранить». Свой, не swappy.
// Пиксельные правки (пикселизация, размытие) применяются к самой картинке в фоне — превью показывает их честно; рисунки —
// поверх. При сохранении рисунки собираются в SVG (подписи — контурами букв шрифта шелла, патч Аманэ 47), resvg рисует их
// без видеокарты, и они накладываются на картинку; потом обрезка
// неко, 14.11: инструменты и цвета — панелью слева, «сохранить» и «копировать» — справа сверху, толщина — вертикальным
// ползунком-клином (рисунок неко), Ctrl+S, наклейки — картинки поверх снимка (двигать, тянуть за угол, колёсико)
// neko, 14 Nov: tools and colours as a panel on the left, "save" and "copy" at the top right, the thickness as a vertical wedge
// slider (neko's drawing), Ctrl+S, stickers: pictures over the shot (move, drag a corner, the wheel)
// a screenshot editor right in the shell (an idea from glyph-rice; neko: "it's real QoL, I'd use it often"). After a shot, an
// "Edit" button in the notification (or straight away, by a setting); a window with the shot and tools: a pen, an arrow, a box,
// text, pixelating and blurring sensitive bits, cropping; colour and thickness; undo / redo; "copy" and "save". Our own, not
// swappy. Pixel edits (pixelate, blur) are applied to the picture itself in the background, so the preview shows them honestly;
// drawings go on top. On saving the drawings are put together as SVG (captions as the shell font's letter outlines, Amane patch
// 47), resvg draws them without the GPU and they're laid over the picture; then the crop

use std::cell::RefCell;
use std::sync::Mutex;

use amane::{
    Canvas, Center, Color, Column, Key, Line, Padding, Parent, Pointer, Rectangle, Row, Service, Shape, Stack, Text, TextInput,
    Widget, Window, children, close_window, open_window,
};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

pub const ID: &str = "prismshell-shot";
const TEXT_ID: &str = "shot-text";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pen,
    Marker,
    Number,
    Arrow,
    Box,
    Text,
    Pixel,
    Blur,
    Crop,
    Sticker,
}

// маркер и кружки с цифрами (неко, 14.11) — во втором ряду, рядом с пером / the marker and numbered circles (neko, 14 Nov) in
// the second row, next to the pen
const TOOLS: [(Tool, &str); 10] = [
    (Tool::Pen, "edit"), (Tool::Marker, "marker"), (Tool::Number, "counter"), (Tool::Arrow, "arrow_right"),
    (Tool::Box, "window"), (Tool::Text, "description"), (Tool::Pixel, "apps"), (Tool::Blur, "eye_off"),
    (Tool::Crop, "fullscreen"), (Tool::Sticker, "image"),
];

// маркер: полупрозрачный и втрое шире пера (но не уже строки текста), концы прямые — как у настоящего маркера; ширина
// считается при создании / the marker: translucent and three times wider than the pen (but no narrower than a line of text),
// square ends, like a real highlighter; the width is fixed at creation
const MARKER_ALPHA: f32 = 0.4;
const MARKER_K: f32 = 3.0;

// кружок с цифрой: радиус от толщины, цифра контрастная к заливке / a numbered circle: the radius from the thickness, the digit
// contrasting with the fill
fn number_ink(c: [u8; 4]) -> [u8; 4] {
    let l = 0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2]);
    if l > 150.0 { [20, 20, 20, 255] } else { [255, 255, 255, 255] }
}

type P = (f32, f32);

#[derive(Clone)]
enum Op {
    Pen { pts: Vec<P>, color: [u8; 4], w: f32 },
    Marker { pts: Vec<P>, color: [u8; 4], w: f32 },
    // номер не хранится: это порядок среди кружков, так что после отмены цифры идут подряд / the number isn't stored: it's the
    // order among circles, so after an undo the digits stay consecutive
    Number { at: P, color: [u8; 4], r: f32 },
    Arrow { a: P, b: P, color: [u8; 4], w: f32 },
    Box { a: P, b: P, color: [u8; 4], w: f32 },
    Text { at: P, text: String, color: [u8; 4], size: f32 },
    Pixel { a: P, b: P },
    Blur { a: P, b: P },
    Crop { a: P, b: P },
    // наклейка: картинка, левый верхний угол и размер в точках снимка / a sticker: a picture, its top left corner and size in shot
    // points
    Sticker { path: String, at: P, w: f32, h: f32 },
}

impl Op {
    fn pixel(&self) -> bool {
        matches!(self, Op::Pixel { .. } | Op::Blur { .. })
    }
}

struct Ed {
    file: String,
    iw: usize,
    ih: usize,
    // исходные пиксели (RGBA) / the original pixels (RGBA)
    orig: Vec<u8>,
    ops: Vec<Op>,
    redo: Vec<Op>,
    tool: Tool,
    color: usize,
    // толщина 0…1 (ползунок-клин) / the thickness 0…1 (the wedge slider)
    thick: f32,
    // наклейку тащат: (номер в ops, тянут ли за угол, где взяли, исходные at и размер) / a sticker being dragged: (its index in
    // ops, whether it's the corner, where it was grabbed, the original at and size)
    grab: Option<(usize, bool, P, P, (f32, f32))>,
    sel: Option<usize>,
    drag: Option<Op>,
    text_at: Option<P>,
    // где картинка в окне при последней отрисовке: (x, y, масштаб) / where the picture was in the window last drawn: (x, y, scale)
    place: (f32, f32, f32),
}

thread_local! {
    static ED: RefCell<Option<Ed>> = const { RefCell::new(None) };
}

// превью с пиксельными правками: путь к PNG и номер версии / the preview with the pixel edits: a PNG path and a version number
static SHOWN: Mutex<(String, u32)> = Mutex::new((String::new(), 0));

const COLORS: [[u8; 4]; 7] = [
    [0, 0, 0, 0], // акцент палитры / the palette's accent
    [239, 83, 80, 255], [255, 202, 40, 255], [102, 187, 106, 255], [66, 165, 245, 255], [250, 250, 250, 255], [24, 24, 24, 255],
];

fn color_of(th: &Theme, i: usize) -> [u8; 4] {
    if i == 0 {
        let a = th.accent;
        [a.0, a.1, a.2, 255]
    } else if i >= COLORS.len() {
        CUSTOM.with(std::cell::Cell::get)
    } else {
        COLORS[i]
    }
}

// ─── свой цвет: радужный кружок → окошко с кругом оттенков и пипеткой (неко, 14.11) / a custom colour: the rainbow circle → a
//     popup with a hue wheel and an eyedropper (neko, 14 Nov) ───

#[derive(Clone, Copy)]
struct Picker {
    h: f32,
    s: f32,
    v: f32,
    // пипетка: окошко прячется, следующий щелчок по снимку берёт цвет / the eyedropper: the popup hides, the next click on the shot
    // takes the colour
    pipette: bool,
}

thread_local! {
    static CUSTOM: std::cell::Cell<[u8; 4]> = const { std::cell::Cell::new([171, 71, 188, 255]) };
    static PICK: std::cell::Cell<Option<Picker>> = const { std::cell::Cell::new(None) };
}

fn hsv(h: f32, s: f32, v: f32) -> [u8; 4] {
    let c = v * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = v - c;
    let k = |q: f32| ((q + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [k(r), k(g), k(b), 255]
}

fn to_hsv(c: [u8; 4]) -> (f32, f32, f32) {
    let (r, g, b) = (f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d < 1e-6 { 0.0 } else if mx == r { 60.0 * ((g - b) / d).rem_euclid(6.0) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
    (h, if mx < 1e-6 { 0.0 } else { d / mx }, mx)
}

// сохранённый свой цвет (настройка shotCustomColor) / the saved custom colour (the shotCustomColor setting)
fn saved_custom() -> Option<[u8; 4]> {
    let h = crate::theme::setting_str("shotCustomColor", "");
    let h = h.trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?, 255])
}

thread_local! {
    static RAINBOW_AT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

// радужный кружок: свой цвет уже есть — щелчок выбирает его, двойной щелчок открывает круг; нет — щелчок сразу открывает
// (неко: «при выбранном цвете не открывать колесо, а давать выбранный ранее цвет, а при двойном нажатии уже открывать палитру»)
// the rainbow circle: with a custom colour saved a click picks it and a double click opens the wheel; without one a click opens
// it right away (neko: "with a colour chosen, don't open the wheel but give the colour from before; a double click opens the
// palette")
fn rainbow_click() {
    let now = std::time::Instant::now();
    let double = RAINBOW_AT.with(|c| c.replace(Some(now))).is_some_and(|t| now.duration_since(t).as_millis() < 380);
    match saved_custom() {
        Some(c) if !double => {
            CUSTOM.with(|x| x.set(c));
            with(|e| e.color = COLORS.len());
            touch();
        }
        _ => open_picker(),
    }
}

fn open_picker() {
    let (h, s, v) = to_hsv(CUSTOM.with(std::cell::Cell::get));
    PICK.with(|p| p.set(Some(Picker { h, s, v, pipette: false })));
    touch();
}

fn set_pick(f: impl FnOnce(&mut Picker)) {
    PICK.with(|p| {
        if let Some(mut k) = p.get() {
            f(&mut k);
            p.set(Some(k));
        }
    });
    touch();
}

// точка на круге: угол 0 — вверх, по часовой / a point on the wheel: angle 0 is up, clockwise
fn polar(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

// радужный кружок для панели цветов / the rainbow circle for the colour panel
fn rainbow(d: f32) -> Canvas {
    let (c, r) = (d / 2.0, d / 2.0);
    let n = 24;
    let shapes: Vec<Box<dyn Shape>> = (0..n).map(|i| {
        let (a0, da) = (i as f32 * 360.0 / n as f32, 360.0 / n as f32 + 0.8);
        let (x, y) = polar(c, c, r, a0);
        Box::new(amane::Path::new().move_to(c, c).line_to(x, y).arc(c, c, r, a0, da).close().fill(rgba_c(hsv(a0 + da / 2.0, 0.85, 0.95))))
            as Box<dyn Shape>
    }).collect();
    Canvas::new().width(d).height(d).shapes(shapes)
}

// окошко выбора: круг оттенков (по кругу — оттенок, от центра — насыщенность), яркость полосой, пипетка, «сохранить»
// the picker popup: a hue wheel (around: the hue, from the centre: saturation), brightness as a bar, the eyedropper, "save"
fn picker_card(th: &Theme, hov: &Hover, pk: Picker) -> Rectangle {
    let wd = 240.0;
    let (c, r) = (wd / 2.0, wd / 2.0);
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
    let (rings, segs) = (7, 40);
    for k in 0..rings {
        let (r0, r1) = (r * k as f32 / rings as f32, r * (k + 1) as f32 / rings as f32 + 0.6);
        for j in 0..segs {
            let (a0, da) = (j as f32 * 360.0 / segs as f32, 360.0 / segs as f32 + 0.6);
            let col = hsv(a0 + da / 2.0, (k as f32 + 0.5) / rings as f32, pk.v);
            let (x0, y0) = polar(c, c, r1, a0);
            let (x1, y1) = polar(c, c, r0, a0 + da);
            let mut path = amane::Path::new().move_to(x0, y0).arc(c, c, r1, a0, da).line_to(x1, y1);
            if r0 > 0.5 {
                path = path.arc(c, c, r0, a0 + da, -da);
            }
            shapes.push(Box::new(path.close().fill(rgba_c(col))));
        }
    }
    // где выбранный цвет / where the chosen colour is
    let (mx, my) = polar(c, c, pk.s * r, pk.h);
    shapes.push(Box::new(amane::Circle::new().center(mx, my).radius(8.0).fill(rgba_c(hsv(pk.h, pk.s, pk.v))).stroke(3.0, Color::rgba(255, 255, 255, 255))));
    let wheel = Rectangle::new().width(wd).height(wd).cursor(Pointer)
        .on_drag(move |p| {
            let (dx, dy) = (p.x - c, p.y - c);
            let ang = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
            let sat = ((dx * dx + dy * dy).sqrt() / r).clamp(0.0, 1.0);
            set_pick(|k| { k.h = ang; k.s = sat; });
        })
        .child(Canvas::new().width(wd).height(wd).shapes(shapes));
    // яркость: полоса от чёрного к цвету / brightness: a bar from black to the colour
    let (bw, bh) = (wd, 22.0);
    let n = 30;
    let mut bar: Vec<Box<dyn Shape>> = (0..n).map(|i| {
        let x0 = bw * i as f32 / n as f32;
        let x1 = bw * (i + 1) as f32 / n as f32 + 0.6;
        Box::new(amane::Path::new().move_to(x0, 0.0).line_to(x1, 0.0).line_to(x1, bh).line_to(x0, bh).close()
            .fill(rgba_c(hsv(pk.h, pk.s, (i as f32 + 0.5) / n as f32)))) as Box<dyn Shape>
    }).collect();
    bar.push(Box::new(amane::Circle::new().center(pk.v * bw, bh / 2.0).radius(9.0).fill(rgba_c(hsv(pk.h, pk.s, pk.v))).stroke(3.0, Color::rgba(255, 255, 255, 255))));
    let bright = Rectangle::new().width(bw).height(bh).radius(bh / 2.0).clip().cursor(Pointer)
        .on_drag(move |p| set_pick(|k| k.v = (p.x / bw).clamp(0.0, 1.0)))
        .child(Canvas::new().width(bw).height(bh).shapes(bar));
    let cur = hsv(pk.h, pk.s, pk.v);
    let hex = format!("#{:02x}{:02x}{:02x}", cur[0], cur[1], cur[2]);
    let pip_on = pk.pipette;
    let pipette = round_btn(th, hov, "shot-pipette", "colorize", pip_on, true, Box::new(|| set_pick(|k| k.pipette = true)));
    let save = Rectangle::new().width(crate::ui::text_width(t("сохранить"), 13.0) + 56.0).height(44.0).radius(amane::Full).fill(th.accent.c())
        .cursor(Pointer).align_child(Center, Center)
        .on_click(move |_| {
            CUSTOM.with(|c| c.set(cur));
            // свой цвет запоминается между снимками / the custom colour is remembered between shots
            crate::theme::set_setting("shotCustomColor", serde_json::json!(format!("#{:02x}{:02x}{:02x}", cur[0], cur[1], cur[2])));
            with(|e| e.color = COLORS.len());
            PICK.with(|p| p.set(None));
            touch();
        })
        .child(Row::new(children![icon("check", 14.0, th.on_accent.c()), gap(8.0, 1.0),
            label(t("сохранить"), 13.0, th.on_accent.c()).weight(amane::Weight::Bold)]).align(Center));
    let close = round_btn(th, hov, "shot-pick-close", "close", false, true, Box::new(|| { PICK.with(|p| p.set(None)); touch(); }));
    let inner = wd + 70.0;
    let wheel = Rectangle::new().width(inner).height(wd).align_child(Center, Center).child(wheel);
    let bright = Rectangle::new().width(inner).height(bh).align_child(Center, Center).child(bright);
    Rectangle::new().width(inner + 48.0).height(wd + 220.0).radius(28.0).fill(th.surface.c()).padding(24.0)
        .shadow(amane::Shadow::drop(Color::rgba(0, 0, 0, 150)).blur(18.0))
        .child(Column::new(children![
            Row::new(children![
                label(t("Свой цвет"), 17.0, th.text.c()).weight(amane::Weight::Bold),
                gap(Parent, 1.0),
                close,
            ]).width(Parent).align(Center),
            gap(1.0, 12.0),
            wheel,
            gap(1.0, 16.0),
            bright,
            gap(1.0, 16.0),
            Row::new(children![
                pipette,
                gap(10.0, 1.0),
                Rectangle::new().width(30.0).height(30.0).radius(amane::Full).fill(rgba_c(cur)).border(1.0, th.line.c()),
                gap(8.0, 1.0),
                label(hex, 12.0, th.text_dim.c()),
                gap(Parent, 1.0),
                save,
            ]).width(Parent).align(Center),
        ]).width(Parent))
}

// толщина и кегль от размера снимка / thickness and type size from the shot's size
fn unit(ed: &Ed) -> f32 {
    (ed.iw.max(ed.ih) as f32 / 1600.0).max(0.6)
}

fn stroke_w(ed: &Ed) -> f32 {
    (2.0 + 16.0 * ed.thick) * unit(ed)
}

fn text_size(ed: &Ed) -> f32 {
    (14.0 + 50.0 * ed.thick) * unit(ed)
}

// открыть снимок в редакторе / open a shot in the editor
pub fn open(file: &str) {
    if let Some(c) = saved_custom() {
        CUSTOM.with(|x| x.set(c));
    }
    let Ok(bytes) = std::fs::read(file) else {
        crate::toast::show("image", t("снимок не открылся"), std::time::Duration::from_millis(1800));
        return;
    };
    let Some((iw, ih, orig)) = png_rgba(&bytes) else {
        crate::toast::show("image", t("снимок не открылся"), std::time::Duration::from_millis(1800));
        return;
    };
    ED.with(|e| *e.borrow_mut() = Some(Ed {
        file: file.to_string(), iw, ih, orig, ops: Vec::new(), redo: Vec::new(), tool: Tool::Pen, color: 0, thick: 0.3, grab: None, sel: None,
        drag: None, text_at: None, place: (0.0, 0.0, 1.0),
    }));
    *SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (file.to_string(), 0);
    TextInput::set_text(TEXT_ID, "");
    open_window(ID, view);
}

fn with<R>(f: impl FnOnce(&mut Ed) -> R) -> Option<R> {
    ED.with(|e| e.borrow_mut().as_mut().map(f))
}

fn touch() {
    crate::theme::touch();
    amane::request_frame();
}

// пиксельные правки поменялись — пересобрать превью в фоне / the pixel edits changed: rebuild the preview in the background
fn rebuild_preview() {
    let Some((orig, iw, ih, ops)) = with(|e| (e.orig.clone(), e.iw, e.ih, e.ops.iter().filter(|o| o.pixel()).cloned().collect::<Vec<_>>())) else { return };
    let ver = { let mut s = SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner); s.1 += 1; s.1 };
    std::thread::spawn(move || {
        let mut px = orig;
        for o in &ops {
            apply_pixel(&mut px, iw, ih, o);
        }
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
        // новое имя на каждую версию: картинки Аманэ кэширует по пути / a new name per version: Amane caches pictures by path
        let path = format!("{dir}/prismshell-shot-{}-{ver}.png", std::process::id());
        if write_png(&path, iw, ih, &px).is_some() {
            let mut s = SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if s.1 == ver {
                let old = std::mem::replace(&mut s.0, path);
                if old.contains("/prismshell-shot-") {
                    let _ = std::fs::remove_file(old);
                }
            }
        }
        amane::Lock::refresh();
    });
}

fn commit(op: Op) {
    let pixel = op.pixel();
    with(|e| {
        // новая обрезка заменяет прежнюю / a new crop replaces the previous one
        if matches!(op, Op::Crop { .. }) {
            e.ops.retain(|o| !matches!(o, Op::Crop { .. }));
        }
        e.ops.push(op);
        e.redo.clear();
    });
    if pixel {
        rebuild_preview();
    }
    touch();
}

fn undo() {
    let pixel = with(|e| e.ops.pop().map(|o| { let p = o.pixel(); e.redo.push(o); p })).flatten();
    if pixel == Some(true) {
        rebuild_preview();
    }
    touch();
}

fn redo() {
    let pixel = with(|e| e.redo.pop().map(|o| { let p = o.pixel(); e.ops.push(o); p })).flatten();
    if pixel == Some(true) {
        rebuild_preview();
    }
    touch();
}

fn commit_text() {
    let text = TextInput::text(TEXT_ID);
    let op = with(|e| {
        let at = e.text_at.take()?;
        if text.trim().is_empty() {
            return None;
        }
        Some(Op::Text { at, text: text.trim().to_string(), color: [0; 4], size: text_size(e) })
    }).flatten();
    TextInput::set_text(TEXT_ID, "");
    if let Some(Op::Text { at, text, size, .. }) = op {
        let th = Theme::read();
        let color = with(|e| color_of(&th, e.color)).unwrap_or([255; 4]);
        drop(th);
        commit(Op::Text { at, text, color, size });
    }
    touch();
}

fn on_key(k: Key) {
    let typing = with(|e| e.text_at.is_some()).unwrap_or(false);
    // Ctrl+S — сохранить, Ctrl+C — копировать, Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y — отменить и вернуть (клавиша по первой раскладке)
    // Ctrl+S saves, Ctrl+C copies, Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo (the key on the first layout)
    if let Some(ch) = amane::last_chord().filter(|c| c.ctrl) {
        match (ch.key.to_lowercase().as_str(), ch.shift) {
            ("s", true) => return save_as(),
            ("s", false) => return finish(false),
            ("c", _) if !typing => return finish(true),
            ("z", false) if !typing => return undo(),
            ("z", true) | ("y", _) if !typing => return redo(),
            _ => {}
        }
    }
    if typing && matches!(k, Key::Enter) {
        return commit_text();
    }
    if !typing && matches!(k, Key::Delete | Key::Backspace) {
        // выбранная наклейка — убрать / the selected sticker: remove it
        let had = with(|e| e.sel.take().map(|i| { if i < e.ops.len() { let o = e.ops.remove(i); e.redo.push(o); } })).flatten();
        if had.is_some() {
            touch();
        }
        return;
    }
    match k {
        Key::Escape if typing => {
            with(|e| e.text_at = None);
            TextInput::set_text(TEXT_ID, "");
            touch();
        }
        Key::Escape if PICK.with(|p| p.get()).is_some() => {
            PICK.with(|p| p.set(None));
            touch();
        }
        Key::Escape => close_window(ID),
        Key::Character(c) if !typing => match c {
            'z' | 'я' => undo(),
            'y' | 'н' => redo(),
            'c' | 'с' => finish(true),
            's' | 'ы' => finish(false),
            _ => {}
        },
        _ => {}
    }
}

// ─── вид / the view ───

// выбранная в окне выбора файла наклейка: путь и размер картинки / a sticker picked in the file chooser: its path and picture size
static PENDING: Mutex<Option<(String, u32, u32)>> = Mutex::new(None);

fn pick_sticker() {
    std::thread::spawn(|| {
        let o = crate::sys::sh(r#"if command -v zenity >/dev/null; then zenity --file-selection --title="$1" --file-filter="*.png *.jpg *.jpeg *.svg *.webp"; else kdialog --title "$1" --getopenfilename "$HOME" "image/png image/jpeg image/svg+xml"; fi"#, &[t("Наклейка")]);
        let path = o.out.trim().to_string();
        if path.is_empty() {
            return;
        }
        if let Some((w, h, _)) = amane::read_image_rgba(std::path::Path::new(&path)) {
            *PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((path, w, h));
            amane::Lock::refresh();
        } else {
            crate::toast::show("image", t("эту картинку не открыть"), std::time::Duration::from_millis(1800));
        }
    });
}

fn view() -> Window {
    if let Some(path) = SAVE_AS.lock().ok().and_then(|mut p| p.take()) {
        finish_to(false, Some(path));
    }
    // новая наклейка — посередине, на треть снимка / a new sticker goes in the middle, a third of the shot
    if let Some((path, pw, ph)) = PENDING.lock().ok().and_then(|mut p| p.take()) {
        let op = with(|e| {
            let side = e.iw.min(e.ih) as f32 * 0.33;
            let k = side / (pw.max(ph).max(1) as f32);
            let (w, h) = (pw as f32 * k, ph as f32 * k);
            Op::Sticker { path, at: ((e.iw as f32 - w) / 2.0, (e.ih as f32 - h) / 2.0), w, h }
        });
        if let Some(op) = op {
            commit(op);
            with(|e| e.sel = Some(e.ops.len() - 1));
        }
    }
    let th = Theme::read();
    let hov = Hover::read();
    let (ww, wh) = crate::ui::window_size_or((1100.0, 720.0));
    amane::set_radius_family(Some(crate::parts::family_radius(crate::parts::Sz::of(wh))));
    let pad = 16.0;
    let top_h = 52.0;
    let panel_w = 112.0;
    let (aw, ah) = (ww - 3.0 * pad - panel_w, wh - top_h - 3.0 * pad);
    let shown = SHOWN.lock().map(|s| s.0.clone()).unwrap_or_default();
    let canvas: Box<dyn Widget> = ED.with(|e| {
        let mut e = e.borrow_mut();
        let Some(ed) = e.as_mut() else {
            return Box::new(label(t("нет снимка"), 14.0, th.text_dim.c())) as Box<dyn Widget>;
        };
        let s = (aw / ed.iw as f32).min(ah / ed.ih as f32).min(2.0);
        let (dw, dh) = (ed.iw as f32 * s, ed.ih as f32 * s);
        let (ox, oy) = ((aw - dw) / 2.0, (ah - dh) / 2.0);
        ed.place = (ox, oy, s);
        let mut layers: Vec<Box<dyn Widget>> = vec![
            Box::new(Rectangle::new().width(dw).height(dh).translate(ox, oy).fill(amane::Image::stretch(shown.clone()))),
        ];
        // наклейки — под рисунками; выбранная — с рамкой и уголком, за который тянуть / stickers under the drawings; the selected
        // one with an outline and a corner to drag
        for (i, op) in ed.ops.iter().enumerate() {
            if let Op::Sticker { path, at, w, h } = op {
                let sel = ed.sel == Some(i) && ed.tool == Tool::Sticker;
                let mut r = Rectangle::new().width(w * s).height(h * s).translate(ox + at.0 * s, oy + at.1 * s)
                    .fill(amane::Image::stretch(path.clone()));
                if sel {
                    r = r.border(2.0, th.accent.c());
                }
                layers.push(Box::new(r));
                if sel {
                    let d = 14.0;
                    layers.push(Box::new(Rectangle::new().width(d).height(d).radius(amane::Full).fill(th.accent.c())
                        .border(2.0, th.on_accent.c())
                        .translate(ox + (at.0 + w) * s - d / 2.0, oy + (at.1 + h) * s - d / 2.0)));
                }
            }
        }
        let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
        let mut texts: Vec<Box<dyn Widget>> = Vec::new();
        let all: Vec<&Op> = ed.ops.iter().chain(ed.drag.iter()).collect();
        let mut crop: Option<(P, P)> = None;
        let mut num = 0;
        for op in &all {
            if matches!(op, Op::Number { .. }) {
                num += 1;
            }
            draw_op(&th, op, num, s, &mut shapes, &mut texts, ed.drag.as_ref().is_some_and(|d| std::ptr::eq(*op, d)));
            if let Op::Crop { a, b } = op {
                crop = Some((*a, *b));
            }
        }
        layers.push(Box::new(Rectangle::new().width(dw).height(dh).translate(ox, oy)
            .child(Canvas::new().width(dw).height(dh).shapes(shapes))));
        for t in texts {
            layers.push(Box::new(Rectangle::new().width(dw).height(dh).translate(ox, oy).child(t)));
        }
        // обрезка: всё вне рамки — притушено / the crop: everything outside the box is dimmed
        if let Some((a, b)) = crop {
            let (x0, y0, x1, y1) = (a.0.min(b.0) * s, a.1.min(b.1) * s, a.0.max(b.0) * s, a.1.max(b.1) * s);
            let dim = Color::rgba(0, 0, 0, 150);
            for (x, y, w, h) in [(0.0, 0.0, dw, y0), (0.0, y1, dw, dh - y1), (0.0, y0, x0, y1 - y0), (x1, y0, dw - x1, y1 - y0)] {
                if w > 0.5 && h > 0.5 {
                    layers.push(Box::new(Rectangle::new().width(w).height(h).translate(ox + x, oy + y).fill(dim)));
                }
            }
        }
        // поле для подписи там, где щёлкнули / the caption field where you clicked
        if let Some(at) = ed.text_at {
            let size = text_size(ed) * s;
            let col = color_of(&th, ed.color);
            layers.push(Box::new(Rectangle::new().width((dw - at.0 * s).max(120.0)).height(size * 1.4).translate(ox + at.0 * s, oy + at.1 * s)
                .child(crate::qs::focus_if(TextInput::new(TEXT_ID).focused(), TEXT_ID).size(size).color(Color::rgba(col[0], col[1], col[2], 255))
                    .placeholder(t("подпись, Enter — готово")).on_submit(|_| commit_text()))));
        }
        Box::new(Rectangle::new().width(aw).height(ah).cursor(Pointer)
            .on_drag(|p| drag(p.x, p.y))
            .on_release(release)
            .on_scroll(|sc| scale_sticker(sc.y))
            .child(Stack::new(layers)))
    });
    let top = top_bar(&th, &hov, ww - 2.0 * pad, top_h);
    let panel = side_panel(&th, &hov, panel_w, ah);
    drop(hov);
    Window::new()
        .title(t("Правка скриншота"))
        .app_id(ID)
        .size(1100.0, 720.0)
        .on_key(on_key)
        .child({
            let main = Rectangle::new().width(Parent).height(Parent).fill(th.frame.c()).padding(pad)
                .child(Column::new(vec![
                    Box::new(top),
                    Box::new(gap(1.0, pad)),
                    Box::new(Row::new(vec![Box::new(panel), Box::new(gap(pad, 1.0)), canvas])),
                ]));
            // окошко своего цвета — по центру поверх; пока пипетка — спрятано / the custom colour popup in the middle on top;
            // hidden while the eyedropper is on
            match PICK.with(|p| p.get()).filter(|k| !k.pipette) {
                Some(pk) => Rectangle::new().width(Parent).height(Parent).child(Stack::new(vec![
                    Box::new(main),
                    Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 110)).align_child(Center, Center)
                        .on_click(|_| {})
                        .child(picker_card(&th, &Hover::read(), pk))),
                ])),
                None => main,
            }
        })
}

// колёсико над снимком — выбранная наклейка больше / меньше / the wheel over the shot makes the selected sticker bigger / smaller
fn scale_sticker(dy: f32) {
    let changed = with(|e| {
        if e.tool != Tool::Sticker {
            return false;
        }
        let Some(i) = e.sel else { return false };
        let Some(Op::Sticker { at, w, h, .. }) = e.ops.get_mut(i) else { return false };
        let k = if dy > 0.0 { 1.0 / 1.08 } else { 1.08 };
        let (nw, nh) = ((*w * k).max(12.0), (*h * k).max(12.0));
        *at = (at.0 + (*w - nw) / 2.0, at.1 + (*h - nh) / 2.0);
        *w = nw;
        *h = nh;
        true
    }).unwrap_or(false);
    if changed {
        touch();
    }
}

fn rgba_c(c: [u8; 4]) -> Color {
    Color::rgba(c[0], c[1], c[2], c[3])
}

fn draw_op(th: &Theme, op: &Op, n: usize, s: f32, shapes: &mut Vec<Box<dyn Shape>>, texts: &mut Vec<Box<dyn Widget>>, live: bool) {
    let sp = |p: P| (p.0 * s, p.1 * s);
    match op {
        Op::Pen { pts, color, w } => {
            if pts.len() < 2 {
                return;
            }
            let mut path = amane::Path::new().move_to(pts[0].0 * s, pts[0].1 * s);
            for p in &pts[1..] {
                path = path.line_to(p.0 * s, p.1 * s);
            }
            shapes.push(Box::new(path.stroke(w * s, rgba_c(*color)).cap(amane::Cap::Round)));
        }
        Op::Marker { pts, color, w } => {
            if pts.len() < 2 {
                return;
            }
            let mut path = amane::Path::new().move_to(pts[0].0 * s, pts[0].1 * s);
            for p in &pts[1..] {
                path = path.line_to(p.0 * s, p.1 * s);
            }
            let c = Color::rgba(color[0], color[1], color[2], (MARKER_ALPHA * 255.0) as u8);
            shapes.push(Box::new(path.stroke(w * s, c).cap(amane::Cap::Square)));
        }
        Op::Number { at, color, r } => {
            let (cx, cy, rs) = (at.0 * s, at.1 * s, r * s);
            let circle = amane::Path::new().move_to(cx + rs, cy).arc(cx, cy, rs, 0.0, 360.0).close();
            shapes.push(Box::new(circle.fill(rgba_c(*color))));
            let label = n.to_string();
            let size = rs * 1.15;
            let tw = crate::ui::text_width(&label, size);
            texts.push(Box::new(Rectangle::new().width(Parent).height(Parent)
                .padding(Padding { top: cy - size * 0.62, right: 0.0, bottom: 0.0, left: cx - tw / 2.0 })
                .child(Text::new(label).font(crate::theme::font()).weight(amane::Weight::Bold).size(size).color(rgba_c(number_ink(*color))))));
        }
        Op::Arrow { a, b, color, w } => {
            let ((ax, ay), (bx, by)) = (sp(*a), sp(*b));
            let ws = w * s;
            shapes.push(Box::new(Line::new().from(ax, ay).to(bx, by).stroke(ws, rgba_c(*color)).cap(amane::Cap::Round)));
            let ang = (by - ay).atan2(bx - ax);
            let len = (ws * 4.5).max(10.0);
            for d in [2.6f32, -2.6] {
                let (hx, hy) = (bx - len * (ang + d * 0.2).cos(), by - len * (ang + d * 0.2).sin());
                shapes.push(Box::new(Line::new().from(bx, by).to(hx, hy).stroke(ws, rgba_c(*color)).cap(amane::Cap::Round)));
            }
        }
        Op::Box { a, b, color, w } => {
            let ((ax, ay), (bx, by)) = (sp(*a), sp(*b));
            let path = amane::Path::new().move_to(ax, ay).line_to(bx, ay).line_to(bx, by).line_to(ax, by).close();
            shapes.push(Box::new(path.stroke(w * s, rgba_c(*color))));
        }
        Op::Text { at, text, color, size } => {
            texts.push(Box::new(Rectangle::new().width(Parent).height(Parent).padding(Padding { top: at.1 * s, right: 0.0, bottom: 0.0, left: at.0 * s })
                .child(Text::new(text.clone()).font(crate::theme::font()).weight(crate::theme::base_weight()).size(size * s).color(rgba_c(*color)))));
        }
        Op::Sticker { .. } => {}
        // пиксельные правки уже в превью; пока тянешь — рамка / pixel edits are already in the preview; while dragging, a box
        Op::Pixel { a, b } | Op::Blur { a, b } | Op::Crop { a, b } => {
            if !live && !matches!(op, Op::Crop { .. }) {
                return;
            }
            let ((ax, ay), (bx, by)) = (sp(*a), sp(*b));
            let path = amane::Path::new().move_to(ax, ay).line_to(bx, ay).line_to(bx, by).line_to(ax, by).close();
            shapes.push(Box::new(path.fill(th.accent.a(if live { 0.18 } else { 0.0 })).stroke(2.0, th.accent.c())));
        }
    }
}

// точка холста → точка снимка / a canvas point → a shot point
fn to_img(e: &Ed, x: f32, y: f32) -> P {
    let (ox, oy, s) = e.place;
    (((x - ox) / s).clamp(0.0, e.iw as f32), ((y - oy) / s).clamp(0.0, e.ih as f32))
}

fn drag(x: f32, y: f32) {
    // пипетка: цвет пикселя снимка под щелчком — в окошко выбора / the eyedropper: the shot pixel's colour under the click goes
    // into the picker
    if PICK.with(|p| p.get()).is_some_and(|k| k.pipette) {
        let c = with(|e| {
            let p = to_img(e, x, y);
            let (px, py) = ((p.0 as usize).min(e.iw - 1), (p.1 as usize).min(e.ih - 1));
            let o = (py * e.iw + px) * 4;
            [e.orig[o], e.orig[o + 1], e.orig[o + 2], 255]
        });
        if let Some(c) = c {
            let (h, s, v) = to_hsv(c);
            set_pick(|k| { k.h = h; k.s = s; k.v = v; k.pipette = false; });
        }
        return;
    }
    let th = Theme::read();
    with(|e| {
        let p = to_img(e, x, y);
        let color = color_of(&th, e.color);
        let w = stroke_w(e);
        // наклейки: взять (за середину — двигать, за уголок — тянуть) или выбрать новую картинку / stickers: grab one (the middle
        // moves, the corner resizes) or pick a new picture
        if e.tool == Tool::Sticker {
            match e.grab {
                None => {
                    let corner = 16.0 / e.place.2;
                    let hit = e.ops.iter().enumerate().rev().find_map(|(i, o)| match o {
                        Op::Sticker { at, w, h, .. } => {
                            let near_corner = (p.0 - (at.0 + w)).abs() < corner && (p.1 - (at.1 + h)).abs() < corner;
                            let inside = p.0 >= at.0 && p.0 <= at.0 + w && p.1 >= at.1 && p.1 <= at.1 + h;
                            (near_corner || inside).then_some((i, near_corner, *at, (*w, *h)))
                        }
                        _ => None,
                    });
                    match hit {
                        Some((i, c, at, wh)) => {
                            e.grab = Some((i, c, p, at, wh));
                            e.sel = Some(i);
                        }
                        None => {
                            e.sel = None;
                            e.grab = Some((usize::MAX, false, p, p, (0.0, 0.0)));
                            pick_sticker();
                        }
                    }
                }
                Some((i, corner, start, at0, (w0, h0))) => {
                    if let Some(Op::Sticker { at, w, h, .. }) = e.ops.get_mut(i) {
                        if corner {
                            let nw = (w0 + (p.0 - start.0)).max(12.0);
                            *w = nw;
                            *h = nw * h0 / w0.max(1.0);
                        } else {
                            *at = (at0.0 + p.0 - start.0, at0.1 + p.1 - start.1);
                        }
                    }
                }
            }
            return;
        }
        match (&mut e.drag, e.tool) {
            (None, Tool::Text) => {
                e.text_at = Some(p);
                crate::qs::focus_once(TEXT_ID);
            }
            (None, tool) => {
                e.drag = Some(match tool {
                    Tool::Pen => Op::Pen { pts: vec![p], color, w },
                    Tool::Marker => Op::Marker { pts: vec![p], color, w: (w * MARKER_K).max(18.0 * unit(e)) },
                    Tool::Number => Op::Number { at: p, color, r: w * 1.6 + 8.0 * unit(e) },
                    Tool::Arrow => Op::Arrow { a: p, b: p, color, w },
                    Tool::Box => Op::Box { a: p, b: p, color, w },
                    Tool::Pixel => Op::Pixel { a: p, b: p },
                    Tool::Blur => Op::Blur { a: p, b: p },
                    Tool::Crop => Op::Crop { a: p, b: p },
                    _ => return,
                });
            }
            (Some(Op::Pen { pts, .. } | Op::Marker { pts, .. }), _) => {
                if pts.last().is_none_or(|l| (l.0 - p.0).abs() + (l.1 - p.1).abs() > 1.5) {
                    pts.push(p);
                }
            }
            (Some(Op::Arrow { b, .. } | Op::Box { b, .. } | Op::Pixel { b, .. } | Op::Blur { b, .. } | Op::Crop { b, .. }), _) => *b = p,
            _ => {}
        }
    });
    drop(th);
    touch();
}

fn release() {
    with(|e| e.grab = None);
    let op = with(|e| e.drag.take()).flatten();
    let Some(op) = op else { return };
    // слишком маленькое — случайный щелчок / too small: an accidental click
    let tiny = match &op {
        Op::Pen { pts, .. } | Op::Marker { pts, .. } => pts.len() < 2,
        Op::Number { .. } => false,
        Op::Arrow { a, b, .. } | Op::Box { a, b, .. } | Op::Pixel { a, b } | Op::Blur { a, b } | Op::Crop { a, b } => (a.0 - b.0).abs() + (a.1 - b.1).abs() < 4.0,
        Op::Text { .. } | Op::Sticker { .. } => false,
    };
    if !tiny {
        commit(op);
    }
    touch();
}

fn round_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, on: bool, enabled: bool, f: Box<dyn Fn()>) -> Box<dyn Widget> {
    let c = 44.0;
    let fill = if on { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.surface_hi.c() };
    Box::new(Rectangle::new().width(c).height(c).radius(amane::Full).fill(fill).cursor(Pointer).align_child(Center, Center)
        .opacity(if enabled { 1.0 } else { 0.4 })
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| if enabled { f() })
        .child(icon(glyph, 15.0, if on { th.on_accent.c() } else { th.text.c() })))
}

// сверху: название слева; отменить, вернуть, «копировать» и «сохранить» — справа / on top: the title on the left; undo, redo,
// "copy" and "save" on the right
fn top_bar(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let (can_undo, can_redo) = with(|e| (!e.ops.is_empty(), !e.redo.is_empty())).unwrap_or((false, false));
    let text_btn = |id: &'static str, glyph: &str, text: &str, accent: bool, f: fn()| -> Box<dyn Widget> {
        let tw = crate::ui::text_width(text, 13.0) + 15.0 + 40.0;
        let fill = if accent { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.surface.c() };
        let ink = if accent { th.on_accent.c() } else { th.text.c() };
        Box::new(Rectangle::new().width(tw).height(44.0).radius(amane::Full).fill(fill).cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| f())
            .child(Row::new(children![icon(glyph, 14.0, ink), gap(8.0, 1.0), label(text.to_string(), 13.0, ink).weight(amane::Weight::Bold)]).align(Center)))
    };
    Rectangle::new().width(w).height(h).align_child(amane::Start, Center).child(Row::new(vec![
        Box::new(Column::new(children![
            label(t("Правка скриншота"), 17.0, th.text.c()).weight(amane::Weight::Bold),
            label(t("Ctrl+S — сохранить · Ctrl+Shift+S — как… · Ctrl+C — копировать · Ctrl+Z — отменить"), 11.0, th.text_dim.c()),
        ]).gap(2.0)),
        Box::new(gap(Parent, 1.0)),
        round_btn(th, hov, "shot-undo", "history", false, can_undo, Box::new(undo)),
        Box::new(gap(6.0, 1.0)),
        round_btn(th, hov, "shot-redo", "restart", false, can_redo, Box::new(redo)),
        Box::new(gap(14.0, 1.0)),
        text_btn("shot-copy", "copy", t("копировать"), false, || finish(true)),
        Box::new(gap(8.0, 1.0)),
        round_btn(th, hov, "shot-save-as", "folder_open", false, true, Box::new(save_as)),
        Box::new(gap(8.0, 1.0)),
        text_btn("shot-save", "check", t("сохранить"), true, || finish(false)),
    ]).width(Parent).align(Center))
}

// слева: инструменты и цвета сеткой по два, ниже — толщина ползунком-клином / on the left: tools and colours in a grid of two,
// below them the thickness as a wedge slider
fn side_panel(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let (tool, color, thick) = with(|e| (e.tool, e.color, e.thick)).unwrap_or((Tool::Pen, 0, 0.3));
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    for pair in TOOLS.chunks(2) {
        let mut row: Vec<Box<dyn Widget>> = Vec::new();
        for &(tl, glyph) in pair {
            let id = crate::ui::id(format!("shot-tool-{glyph}"));
            row.push(round_btn(th, hov, id, glyph, tool == tl, true, Box::new(move || {
                with(|e| { e.tool = tl; e.text_at = None; });
                touch();
            })));
        }
        col.push(Box::new(Row::new(row).gap(8.0)));
    }
    col.push(Box::new(gap(1.0, 6.0)));
    // последняя ячейка — радужный кружок своего цвета; выбранный свой цвет обводит его / the last cell is the rainbow circle of a
    // custom colour; a chosen custom colour rings it
    for chunk in (0..=COLORS.len()).collect::<Vec<_>>().chunks(2) {
        let mut row: Vec<Box<dyn Widget>> = Vec::new();
        for &i in chunk {
            let id = crate::ui::id(format!("shot-col-{i}"));
            let on = color == i;
            let d = if on { 30.0 } else { 24.0 };
            let cell = Rectangle::new().width(44.0).height(36.0).align_child(Center, Center).cursor(Pointer)
                .on_hover(move |inside| Hover::set(id, inside));
            if i == COLORS.len() {
                // сохранённый цвет — тонким кольцом, выбранный — толстым / a saved colour as a thin ring, a chosen one as a thick one
                let saved = saved_custom();
                let ring = saved.map(rgba_c).unwrap_or(th.line.c());
                let bw = if on { 3.0 } else if saved.is_some() { 1.5 } else { 0.0 };
                row.push(Box::new(cell.on_click(|_| rainbow_click())
                    .child(Rectangle::new().width(d + 6.0).height(d + 6.0).radius(amane::Full).border(bw, ring)
                        .align_child(Center, Center).child(rainbow(d)))));
                continue;
            }
            let c = color_of(th, i);
            // акцент палитры — со значком палитры внутри, чтобы не путать с белым и чёрным / the palette's accent with a palette
            // icon inside, so it isn't mistaken for white or black
            let swatch = Rectangle::new().width(d).height(d).radius(amane::Full).fill(rgba_c(c))
                .border(if on { 2.0 } else { 1.0 }, if on { th.text.c() } else { th.line.c() });
            let swatch = if i == 0 { swatch.align_child(Center, Center).child(icon("palette", d * 0.42, th.on_accent.c())) } else { swatch };
            row.push(Box::new(cell.on_click(move |_| { with(|e| e.color = i); touch(); }).child(swatch)));
        }
        col.push(Box::new(Row::new(row).gap(8.0)));
    }
    col.push(Box::new(gap(1.0, 10.0)));
    let rows = TOOLS.len().div_ceil(2) as f32;
    let used = rows * 44.0 + (rows - 1.0) * 8.0 + 6.0 + 4.0 * 36.0 + 3.0 * 8.0 + 10.0 + 2.0 * 12.0;
    let sh = (h - used).clamp(90.0, 260.0);
    col.push(Box::new(Rectangle::new().width(w - 24.0).height(sh).align_child(Center, amane::Start).child(wedge(th, thick, 40.0, sh))));
    Rectangle::new().width(w).height(h).radius(28.0).fill(th.surface.c()).padding(12.0)
        .align_child(Center, amane::Start)
        .child(Column::new(col).gap(8.0).align(Center))
}

// ползунок-клин по рисунку неко: сверху круглый и широкий, книзу сходится в точку; заливка растёт снизу и тоже скруглена сверху
// the wedge slider after neko's drawing: round and wide on top, narrowing to a point below; the fill grows from the bottom and is
// rounded on top too
fn wedge(th: &Theme, v: f32, w: f32, h: f32) -> Rectangle {
    let (cx, r) = (w / 2.0, w / 2.0);
    let track = amane::Path::new().move_to(cx, h).line_to(cx + r, r).arc(cx, r, r, 90.0, -180.0).line_to(cx - r, r).close();
    let yc = h - 6.0 - v.clamp(0.0, 1.0) * (h - 6.0 - r);
    let hw = r * (h - yc) / (h - r).max(1.0);
    let fr = (hw - 2.0).max(1.0);
    let fill = amane::Path::new().move_to(cx, h - 2.0).line_to(cx + fr, yc).arc(cx, yc, fr, 90.0, -180.0).line_to(cx - fr, yc).close();
    let track_c = crate::parts::mix_color(th.card_hi.c(), th.accent.c(), 0.22);
    let pick = move |y: f32| {
        let v = ((h - 6.0 - y) / (h - 6.0 - r).max(1.0)).clamp(0.0, 1.0);
        with(|e| e.thick = v);
        touch();
    };
    Rectangle::new().width(w).height(h).cursor(Pointer)
        .on_drag(move |p| pick(p.y))
        .on_scroll(|s| { with(|e| e.thick = (e.thick - s.y.signum() * 0.05).clamp(0.0, 1.0)); touch(); })
        .child(Canvas::new().width(w).height(h).shapes(vec![
            Box::new(track.fill(track_c)) as Box<dyn Shape>,
            Box::new(fill.fill(th.accent.c())),
        ]))
}

// ─── сохранение / saving ───

// собрать итоговую картинку и сохранить поверх снимка; copy — ещё и в буфер / build the final picture and save it over the shot;
// copy also puts it on the clipboard
fn finish(copy: bool) {
    finish_to(copy, None);
}

// «сохранить как…»: свой путь, снимок не трогается; не .png — расширение допишется (пишется всегда PNG) / "save as…": a path of
// your own, the shot is left alone; not .png: the extension is added (it always writes PNG)
static SAVE_AS: Mutex<Option<String>> = Mutex::new(None);

fn save_as() {
    let Some(file) = with(|e| e.file.clone()) else { return };
    let suggest = {
        let p = std::path::Path::new(&file);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("screenshot");
        p.with_file_name(format!("{stem}-edit.png")).to_string_lossy().into_owned()
    };
    std::thread::spawn(move || {
        if !crate::sys::run(&["sh", "-c", "command -v zenity || command -v kdialog"]).ok {
            crate::toast::show("info", t("выбрать файл нечем — поставь zenity или kdialog"), std::time::Duration::from_millis(2600));
            return;
        }
        let o = crate::sys::sh(r#"if command -v zenity >/dev/null; then zenity --file-selection --save --confirm-overwrite --title="$1" --filename="$2" --file-filter="*.png";
            else kdialog --title "$1" --getsavefilename "$2" "*.png"; fi"#, &[t("Сохранить снимок как"), &suggest]);
        let path = o.out.trim().to_string();
        if !o.ok || path.is_empty() {
            return;
        }
        let path = if path.to_lowercase().ends_with(".png") { path } else { format!("{path}.png") };
        *SAVE_AS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
        amane::Lock::refresh();
    });
}

fn finish_to(copy: bool, target: Option<String>) {
    if with(|e| e.text_at.is_some()).unwrap_or(false) {
        commit_text();
    }
    let Some((file, iw, ih, mut px, ops)) = with(|e| (e.file.clone(), e.iw, e.ih, e.orig.clone(), e.ops.clone())) else { return };
    let family = crate::theme::font().to_string();
    let weight = crate::theme::base_weight();
    // подписи — контурами здесь, в потоке шелла (шрифты живут тут) / captions as outlines here, on the shell's thread (fonts live here)
    let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{iw}' height='{ih}' viewBox='0 0 {iw} {ih}'>");
    let col = |c: [u8; 4]| format!("rgb({},{},{})", c[0], c[1], c[2]);
    let mut crop: Option<(P, P)> = None;
    let mut num = 0;
    for op in &ops {
        match op {
            Op::Pen { pts, color, w } if pts.len() > 1 => {
                let d: String = pts.iter().enumerate().map(|(i, p)| format!("{}{:.1} {:.1} ", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect();
                svg.push_str(&format!("<path d='{d}' fill='none' stroke='{}' stroke-width='{w:.1}' stroke-linecap='round' stroke-linejoin='round'/>", col(*color)));
            }
            Op::Marker { pts, color, w } if pts.len() > 1 => {
                let d: String = pts.iter().enumerate().map(|(i, p)| format!("{}{:.1} {:.1} ", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect();
                svg.push_str(&format!("<path d='{d}' fill='none' stroke='{}' stroke-opacity='{MARKER_ALPHA}' stroke-width='{:.1}' stroke-linecap='square' stroke-linejoin='round'/>",
                    col(*color), w));
            }
            Op::Number { at, color, r } => {
                num += 1;
                let label = num.to_string();
                let size = r * 1.15;
                let (_, tw) = amane::text_svg_path(&label, size, Some(&family), amane::Weight::Bold, 0.0, 0.0);
                let (d, _) = amane::text_svg_path(&label, size, Some(&family), amane::Weight::Bold, at.0 - tw / 2.0, at.1 - size * 0.62);
                svg.push_str(&format!("<circle cx='{:.1}' cy='{:.1}' r='{r:.1}' fill='{}'/><path d='{d}' fill='{}'/>",
                    at.0, at.1, col(*color), col(number_ink(*color))));
            }
            Op::Arrow { a, b, color, w } => {
                let ang = (b.1 - a.1).atan2(b.0 - a.0);
                let len = (w * 4.5).max(10.0);
                let h1 = (b.0 - len * (ang + 0.52).cos(), b.1 - len * (ang + 0.52).sin());
                let h2 = (b.0 - len * (ang - 0.52).cos(), b.1 - len * (ang - 0.52).sin());
                svg.push_str(&format!("<path d='M{:.1} {:.1} L{:.1} {:.1} M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1}' fill='none' stroke='{}' stroke-width='{w:.1}' stroke-linecap='round' stroke-linejoin='round'/>",
                    a.0, a.1, b.0, b.1, h1.0, h1.1, b.0, b.1, h2.0, h2.1, col(*color)));
            }
            Op::Box { a, b, color, w } => {
                svg.push_str(&format!("<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='none' stroke='{}' stroke-width='{w:.1}'/>",
                    a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs(), col(*color)));
            }
            Op::Text { at, text, color, size } => {
                let (d, _) = amane::text_svg_path(text, *size, Some(&family), weight, at.0, at.1);
                svg.push_str(&format!("<path d='{d}' fill='{}'/>", col(*color)));
            }
            Op::Crop { a, b } => crop = Some((*a, *b)),
            _ => {}
        }
    }
    svg.push_str("</svg>");
    std::thread::spawn(move || {
        for o in ops.iter().filter(|o| o.pixel()) {
            apply_pixel(&mut px, iw, ih, o);
        }
        // наклейки — под рисунками, в порядке добавления / stickers go under the drawings, in the order they were added
        for o in &ops {
            if let Op::Sticker { path, at, w, h } = o {
                paste(&mut px, iw, ih, path, *at, *w, *h);
            }
        }
        if let Some(over) = render_svg(&svg, iw, ih) {
            blend(&mut px, &over);
        }
        let (mut ow, mut oh) = (iw, ih);
        if let Some((a, b)) = crop {
            let (x0, y0) = (a.0.min(b.0).max(0.0) as usize, a.1.min(b.1).max(0.0) as usize);
            let (x1, y1) = ((a.0.max(b.0) as usize).min(iw), (a.1.max(b.1) as usize).min(ih));
            if x1 > x0 + 1 && y1 > y0 + 1 {
                let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
                for y in y0..y1 {
                    out.extend_from_slice(&px[(y * iw + x0) * 4..(y * iw + x1) * 4]);
                }
                px = out;
                ow = x1 - x0;
                oh = y1 - y0;
            }
        }
        let out = target.unwrap_or(file);
        if write_png(&out, ow, oh, &px).is_none() {
            crate::toast::show("image", t("не удалось сохранить снимок"), std::time::Duration::from_millis(2000));
            return;
        }
        // в буфер — всегда: там лежал снимок до правок, и «сохранить» оставляло в буфере старую картинку (неко, 15.11)
        // onto the clipboard always: the shot from before the edits sat there, and "save" left the old picture on the
        // clipboard (neko, 15 Nov)
        let _ = copy;
        crate::sys::sh("wl-copy --type image/png < \"$1\"", &[&out]);
        crate::toast::show("image", t("снимок сохранён и скопирован"), std::time::Duration::from_millis(1600));
    });
    close_window(ID);
}

// наклейка на снимок: картинка, растянутая в прямоугольник (ближайший пиксель), с прозрачностью / a sticker on the shot: the
// picture stretched into the rectangle (nearest pixel), with transparency
fn paste(px: &mut [u8], iw: usize, ih: usize, path: &str, at: P, w: f32, h: f32) {
    let Some((sw, sh, sp)) = amane::read_image_rgba(std::path::Path::new(path)) else { return };
    let (sw, sh) = (sw as usize, sh as usize);
    if sw == 0 || sh == 0 || w < 1.0 || h < 1.0 {
        return;
    }
    let (x0, y0) = (at.0.floor().max(0.0) as usize, at.1.floor().max(0.0) as usize);
    let (x1, y1) = (((at.0 + w).ceil() as usize).min(iw), ((at.1 + h).ceil() as usize).min(ih));
    for y in y0..y1 {
        let sy = (((y as f32 + 0.5 - at.1) / h * sh as f32) as usize).min(sh - 1);
        for x in x0..x1 {
            let sx = (((x as f32 + 0.5 - at.0) / w * sw as f32) as usize).min(sw - 1);
            let s = &sp[(sy * sw + sx) * 4..(sy * sw + sx) * 4 + 4];
            let a = u32::from(s[3]);
            if a == 0 {
                continue;
            }
            let o = (y * iw + x) * 4;
            for i in 0..3 {
                px[o + i] = ((u32::from(s[i]) * a + u32::from(px[o + i]) * (255 - a)) / 255) as u8;
            }
            px[o + 3] = 255;
        }
    }
}

fn render_svg(svg: &str, w: usize, h: usize) -> Option<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(w as u32, h as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    Some(pm.take())
}

// поверх: over — premultiplied RGBA от tiny-skia / on top: over is tiny-skia's premultiplied RGBA
fn blend(px: &mut [u8], over: &[u8]) {
    for (d, s) in px.chunks_exact_mut(4).zip(over.chunks_exact(4)) {
        let a = u32::from(s[3]);
        if a == 0 {
            continue;
        }
        for i in 0..3 {
            d[i] = (u32::from(s[i]) + u32::from(d[i]) * (255 - a) / 255).min(255) as u8;
        }
        d[3] = 255;
    }
}

// пикселизация и размытие прямоугольника снимка / pixelating and blurring a rectangle of the shot
fn apply_pixel(px: &mut [u8], w: usize, h: usize, op: &Op) {
    let (Op::Pixel { a, b } | Op::Blur { a, b }) = op else { return };
    let x0 = a.0.min(b.0).max(0.0) as usize;
    let y0 = a.1.min(b.1).max(0.0) as usize;
    let x1 = (a.0.max(b.0) as usize).min(w);
    let y1 = (a.1.max(b.1) as usize).min(h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    if matches!(op, Op::Pixel { .. }) {
        let cell = ((w.max(h) as f32 / 90.0) as usize).max(8);
        for cy in (y0..y1).step_by(cell) {
            for cx in (x0..x1).step_by(cell) {
                let (ex, ey) = ((cx + cell).min(x1), (cy + cell).min(y1));
                let mut sum = [0u64; 4];
                let n = ((ex - cx) * (ey - cy)) as u64;
                for y in cy..ey {
                    for x in cx..ex {
                        let o = (y * w + x) * 4;
                        for i in 0..4 {
                            sum[i] += u64::from(px[o + i]);
                        }
                    }
                }
                let avg = sum.map(|v| (v / n.max(1)) as u8);
                for y in cy..ey {
                    for x in cx..ex {
                        let o = (y * w + x) * 4;
                        px[o..o + 4].copy_from_slice(&avg);
                    }
                }
            }
        }
    } else {
        // три прохода коробочного размытия ≈ гаусс; радиус от размера снимка / three box blur passes ≈ a Gaussian; the radius
        // from the shot's size
        let r = ((w.max(h) as f32 / 120.0) as usize).max(6);
        let (rw, rh) = (x1 - x0, y1 - y0);
        let mut buf: Vec<[u32; 4]> = (0..rw * rh).map(|i| {
            let (x, y) = (x0 + i % rw, y0 + i / rw);
            let o = (y * w + x) * 4;
            [u32::from(px[o]), u32::from(px[o + 1]), u32::from(px[o + 2]), u32::from(px[o + 3])]
        }).collect();
        for _ in 0..3 {
            for horizontal in [true, false] {
                let (len, lines) = if horizontal { (rw, rh) } else { (rh, rw) };
                let idx = |line: usize, k: usize| if horizontal { line * rw + k } else { k * rw + line };
                for line in 0..lines {
                    let src: Vec<[u32; 4]> = (0..len).map(|k| buf[idx(line, k)]).collect();
                    let mut acc = [0u32; 4];
                    let mut cnt = 0u32;
                    for k in 0..len.min(r + 1) {
                        for i in 0..4 {
                            acc[i] += src[k][i];
                        }
                        cnt += 1;
                    }
                    for k in 0..len {
                        buf[idx(line, k)] = acc.map(|v| v / cnt.max(1));
                        if k + r + 1 < len {
                            for i in 0..4 {
                                acc[i] += src[k + r + 1][i];
                            }
                            cnt += 1;
                        }
                        if k >= r {
                            for i in 0..4 {
                                acc[i] -= src[k - r][i];
                            }
                            cnt -= 1;
                        }
                    }
                }
            }
        }
        for (i, v) in buf.iter().enumerate() {
            let (x, y) = (x0 + i % rw, y0 + i / rw);
            let o = (y * w + x) * 4;
            for k in 0..4 {
                px[o + k] = v[k].min(255) as u8;
            }
        }
    }
}

fn png_rgba(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let src = &buf[..info.buffer_size()];
    let px: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => src.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => src.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((w, h, px))
}

fn write_png(path: &str, w: usize, h: usize, px: &[u8]) -> Option<()> {
    let tmp = format!("{path}.tmp");
    {
        let f = std::fs::File::create(&tmp).ok()?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(px).ok()?;
    }
    std::fs::rename(&tmp, path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixelate_makes_cells_flat() {
        let (w, h) = (32usize, 32usize);
        let mut px: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, 0, 0, 255]).collect();
        apply_pixel(&mut px, w, h, &Op::Pixel { a: (0.0, 0.0), b: (8.0, 8.0) });
        let first = px[0];
        assert!((0..8).all(|x| px[x * 4] == first));
    }

    // подпись превращается в контуры и рисуется (нужен хоть один шрифт в системе) / a caption becomes outlines and gets drawn
    // (needs at least one font on the system)
    #[test]
    fn caption_outlines_render() {
        let (d, w) = amane::text_svg_path("Ня", 32.0, None, amane::Weight::Regular, 2.0, 2.0);
        assert!(w > 10.0 && d.contains('M'));
        let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='80' height='48'><path d='{d}' fill='rgb(255,0,0)'/></svg>");
        let over = render_svg(&svg, 80, 48).unwrap_or_default();
        assert!(over.chunks(4).any(|p| p[3] > 200));
    }

    // наклейка ложится в свой прямоугольник с растяжением / a sticker lands in its rectangle, stretched
    #[test]
    fn sticker_pastes_stretched() {
        let dir = std::env::temp_dir().join(format!("prism-st-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("s.png").to_string_lossy().into_owned();
        let _ = write_png(&f, 2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]);
        let mut px = vec![0u8; 8 * 4 * 4];
        paste(&mut px, 8, 4, &f, (0.0, 0.0), 8.0, 4.0);
        assert_eq!(&px[0..4], &[255, 0, 0, 255]);
        assert_eq!(&px[7 * 4..7 * 4 + 4], &[0, 0, 255, 255]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn svg_overlay_blends() {
        let over = render_svg("<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='rgb(255,0,0)'/></svg>", 4, 4)
            .unwrap_or_default();
        let mut px = vec![0u8; 64];
        blend(&mut px, &over);
        assert_eq!(&px[0..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn number_ink_contrasts() {
        assert_eq!(number_ink([255, 230, 0, 255]), [20, 20, 20, 255]);
        assert_eq!(number_ink([230, 60, 60, 255]), [255, 255, 255, 255]);
        assert_eq!(number_ink([20, 20, 20, 255]), [255, 255, 255, 255]);
    }
}
