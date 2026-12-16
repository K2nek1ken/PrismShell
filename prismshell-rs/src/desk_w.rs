// содержимое виджетов рабочего стола — как W*.qml старого шелла: часы, дата, плеер, кнопка, картинка, таймер,
// калькулятор, погода, обзор, эквалайзер, система и новая мини-консоль. Каждый подстраивается под форму рамки
// (широкая, высокая, маленькая), а «fit» гарантирует, что содержимое не вылезет за рамку: если прикидка размеров
// промахнулась, блок ужмётся целиком
// the contents of desktop widgets, like the old shell's W*.qml: clock, date, player, button, picture, timer, calculator,
// weather, glance, equaliser, system and the new mini console. Each adapts to the frame's shape (wide, tall, small), and "fit"
// guarantees the contents never spill past the frame: if the size guess misses, the block shrinks as a whole

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::{Arc as StdArc, Mutex};

use amane::{
    Arc, Battery, Canvas, Cap, Center, Color, Column, Cpu, Memory, Padding, Pointer, Rectangle, Row, Service,
    Shape, Size, Stack, TextInput, Widget, children,
};
use serde_json::Value;

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

// ─── общее / shared ───

// размер виджета, если он фиксированный / a widget's size, if it's fixed
fn size_of(w: &dyn Widget) -> (f32, f32) {
    let f = |s: Size| match s { Size::Fixed(v) => v, Size::Parent => 0.0 };
    (f(w.width()), f(w.height()))
}

// «влезай»: по центру, а если больше места — уменьшить целиком (max > 1 — и растянуть мелкое)
// "fit in": centred, and if bigger than the room, shrunk as a whole (max > 1 also stretches small contents)
fn fit(content: impl Widget + 'static, w: f32, h: f32, max: f32) -> Rectangle {
    fit_to(content, w, h, max, amane::Align::Center, amane::Align::Center)
}

// то же, но прижать к краю, а не к середине / the same, but pressed to an edge instead of the middle
fn fit_to(content: impl Widget + 'static, w: f32, h: f32, max: f32, ax: impl Into<amane::Align>, ay: impl Into<amane::Align>) -> Rectangle {
    let (cw, ch) = size_of(&content);
    let s = if cw > 0.0 && ch > 0.0 { (w / cw).min(h / ch).min(max) } else { 1.0 };
    let (sw, sh) = (cw.max(1.0) * s, ch.max(1.0) * s);
    // масштаб — от середины, поэтому место под уменьшенное содержимое отводим отдельно / scaling goes from the middle, so the
    // room for the scaled content is set aside separately
    Rectangle::new().width(w).height(h).align_child(ax, ay).child(Rectangle::new().width(sw).height(sh).align_child(Center, Center)
        .child(Rectangle::new().width(cw.max(1.0)).height(ch.max(1.0)).scale(s).child(content)))
}

fn opt_s(o: &Value, k: &str, def: &str) -> String {
    o.get(k).and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| def.to_string())
}

fn opt_b(o: &Value, k: &str, def: bool) -> bool {
    o.get(k).and_then(|v| v.as_bool()).unwrap_or(def)
}

fn opt_n(o: &Value, k: &str, def: f64) -> f64 {
    o.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(def)
}

fn bold(s: impl Into<String>, size: f32, c: Color) -> amane::Text {
    label(s, size, c).weight(amane::Weight::Bold)
}

// кольцо-шкала на три четверти / a three-quarter ring gauge
fn ring(th: &Theme, size: f32, thick: f32, v: f32, color: Color) -> Canvas {
    let rad = (size - thick) / 2.0;
    Canvas::new().width(size).height(size).shapes(vec![
        Box::new(Arc::new().radius(rad).start(-135.0).sweep(270.0).stroke(thick, th.card_hi.c()).cap(Cap::Round)),
        Box::new(Arc::new().radius(rad).start(-135.0).sweep(270.0 * v.clamp(0.001, 1.0)).stroke(thick, color).cap(Cap::Round)),
    ])
}

fn round_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, s: f32, main: bool, f: impl Fn() + 'static) -> Rectangle {
    crate::motion::pressable(Rectangle::new().width(s).height(s).radius(s / 2.0)
        .fill(if main { th.accent.c() } else if hov.is(id) { th.hover() } else { Color::TRANSPARENT })
        .cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(icon(glyph, s * 0.5, if main { th.on_accent.c() } else { th.text.c() })), id)
}

pub(crate) fn date_parts() -> (String, u32, String, String) {
    use chrono::Datelike;
    let now = chrono::Local::now();
    let wd = now.weekday().num_days_from_monday() as usize;
    let m = now.month0() as usize;
    if crate::l10n::english() {
        let days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        (days[wd].to_string(), now.day(), months[m].to_string(), months[m].to_string())
    } else {
        let days = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
        let genitive = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
        let nom = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];
        (days[wd].to_string(), now.day(), genitive[m].to_string(), nom[m].to_string())
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ─── сборка по типу / dispatch by type ───

pub struct Ctx<'a> {
    pub th: &'a Theme,
    pub hov: &'a Hover,
    pub id: &'a str,
    pub opts: &'a Value,
    pub w: f32,
    pub h: f32,
    // отступ карточки: виджет может выйти под край, до самой карточки (форма дня у даты) / the card's padding: a widget may
    // reach under the edge, right to the card (the date's day form)
    pub pad: f32,
    pub corner: f32,
    #[allow(dead_code)] // на будущее: содержимое, которое в правке ведёт себя иначе / for later: contents that behave differently while editing
    pub editing: bool,
    // на странице есть окна: бесконечные анимации (катушки кассеты) замирают, как частицы, и видеокарту не тратят
    // the page has windows: endless animations (the cassette's reels) freeze, like the particles, and don't spend the GPU
    pub still: bool,
}

pub fn render(kind: &str, c: &Ctx) -> Box<dyn Widget> {
    match kind {
        "clock" => clock(c),
        "date" => date(c),
        "player" => player(c),
        "action" => action(c),
        "image" => image(c),
        "timer" => timer(c),
        "calc" => calc(c),
        "weather" => weather(c),
        "wmini" => weather_mini(c),
        "app" => app(c),
        "glance" => glance(c),
        "eq" => eq(c),
        "system" => system(c),
        "console" => console(c),
        "note" => note(c),
        "model" => Box::new(crate::model3d::view(c.th, c.id, &opt_s(c.opts, "shape", "tetra"), &opt_s(c.opts, "file", ""), c.w, c.h,
            opt_n(c.opts, "speed_x", 18.0) as f32, opt_n(c.opts, "speed_y", 28.0) as f32, c.still, !c.editing)),
        _ => Box::new(fit(label(format!("? {kind}"), 12.0, c.th.text_dim.c()), c.w, c.h, 1.0)),
    }
}

// ─── часы / clock ───
// «Material You» — часы и минуты двумя акцентами; «строгие» — цифры через двоеточие. Широкие — в строку (и дата),
// высокие — часы над минутами
// "Material You": hours and minutes in two accents; "plain": digits with a colon. Wide is one line (and the date), tall puts
// hours over minutes
fn clock(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let you = opt_s(c.opts, "style", "you") == "you";
    let secs = opt_b(c.opts, "seconds", false);
    let now = chrono::Local::now();
    let mut parts = vec![now.format("%H").to_string(), now.format("%M").to_string()];
    if secs {
        parts.push(now.format("%S").to_string());
        crate::desk::need_ticks();
    }
    let tint = |i: usize| if !you { th.text.c() } else if i == 0 { th.accent.c() } else if i == 1 { crate::theme::accent2(th) } else { th.text_dim.c() };
    let tall = c.h > c.w * 1.15;
    if tall {
        let size = (c.w * 0.62).min(c.h / (parts.len() as f32 * 1.05)).max(10.0);
        let col: Vec<Box<dyn Widget>> = parts.iter().enumerate().map(|(i, p)| -> Box<dyn Widget> {
            Box::new(crate::ui::clock_tab(p.clone(), size, if you { tint(i) } else if i == 0 { th.text.c() } else { th.accent.c() }))
        }).collect();
        return Box::new(fit(Column::new(col).gap(-size * 0.12).align(Center), c.w, c.h, 1.0));
    }
    let show_date = opt_b(c.opts, "date", true) && c.h > c.w * 0.3;
    let size = (c.h * if show_date { 0.62 } else { 0.85 }).max(10.0);
    let mut row: Vec<Box<dyn Widget>> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if !you && i > 0 {
            row.push(Box::new(crate::ui::clock(":", size, th.text_dim.c())));
        }
        if you && i > 0 {
            row.push(Box::new(gap(size * 0.12, 1.0)));
        }
        row.push(Box::new(crate::ui::clock_tab(p.clone(), size, tint(i))));
    }
    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(Row::new(row).align(Center))];
    if show_date {
        let (wd, day, month, _) = date_parts();
        let text = if crate::l10n::english() { format!("{wd}, {month} {day}") } else { format!("{}, {day} {month}", if you { capital(&wd) } else { wd }) };
        col.push(Box::new(label(text, (size * 0.24).max(9.0), th.text_dim.c())));
    }
    Box::new(fit(Column::new(col).align(Center), c.w, c.h, 1.0))
}

// ─── дата / date ───
// Мелочи, как в примере неко (docs/dev/DESIGN.md, раздел 8): день недели крупно шрифтом заголовков, месяц — таблеткой с годом
// потише, точки недели, а число — большой цифрой на форме дня (deco::Form, фигуры Material 3). Форма медленно крутится, а стоит у каждого
// виджета по-своему и по-разному в разные дни: серединой в любом углу карточки (видна четверть), серединой на краю (видна
// целая половина — неко: «лучше брать половину цветка») или целиком. Волнистые формы — только целиком. Цветок заходит под
// отступ карточки до самого края, и карточка его срезает. Цвета — три разных (docs/dev/DESIGN.md, раздел 9): цветок — третьим
// акцентом, число — его тёмной коробкой, месяц — коробкой второго акцента.
// Small things, as in neko's example (docs/dev/DESIGN.md, section 8): the weekday large in the heading font, the month as a pill with a
// quieter year, the week's dots, and the date as a big number on the day's flower (deco::Form). The flower slowly turns, and it
// sits differently on each widget and on different days: its middle in any corner of the card (a quarter shows), its middle on
// an edge (a whole half shows; neko: "better take half the flower") or whole. Wavy forms only whole. The flower reaches under
// the card's padding to the very edge, and the card cuts it. Three different colours (docs/dev/DESIGN.md, section 9): the flower in the
// third accent, the number in its dark box, the month in the second accent's box.

// где стоит цветок / where the flower sits
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    // серединой в углу / its middle in a corner
    Corner { right: bool, bottom: bool },
    // серединой на боковом краю: видна целая половина / its middle on a side edge: a whole half shows
    Side { right: bool },
    // серединой на нижнем краю (восход) / its middle on the bottom edge (a sunrise)
    Rise { right: bool },
    Whole { right: bool },
}

// выбор места: у каждого виджета своё, меняется по дням; волнистым — только целиком
// picking the place: each widget's own, changing by the day; wavy forms only whole
fn date_place(seed: u64, landscape: bool, fan: bool) -> Place {
    let r = (seed >> 3) % 2 == 0;
    let b = (seed >> 5) % 2 == 0;
    // веер — всегда в углу, целиком, будто четверть фигуры / the fan always sits in a corner, whole, as if a quarter of a shape
    if fan {
        return Place::Corner { right: r, bottom: !landscape || b };
    }
    if landscape {
        match seed % 5 {
            0 | 1 => Place::Corner { right: r, bottom: b },
            2 => Place::Side { right: r },
            3 => Place::Rise { right: r },
            _ => Place::Whole { right: r },
        }
    } else {
        match seed % 3 {
            0 => Place::Corner { right: r, bottom: true },
            1 => Place::Rise { right: true },
            _ => Place::Whole { right: true },
        }
    }
}

// радиус формы — до самой дальней точки (shapes::path), поэтому вылет — ровно радиус / a form's radius reaches its farthest
// point (shapes::path), so its reach is exactly the radius
const REACH: f32 = 1.0;

fn date(c: &Ctx) -> Box<dyn Widget> {
    use chrono::Datelike;
    let th = c.th;
    let (wd, day, genitive, nom) = date_parts();
    let now = chrono::Local::now();
    let year = now.format("%Y").to_string();
    let today = now.weekday().num_days_from_monday() as usize;
    let form = crate::deco::today_form();
    let seed = crate::deco::mix(crate::deco::day_seed() ^ crate::deco::hash(c.id));
    // свой начальный поворот у каждого виджета, крутятся все вместе / each widget its own starting turn, they all turn together
    let turn = if crate::deco::spins(form) { crate::deco::spin(!c.still) + ((seed >> 16) % 360) as f32 } else { 0.0 };
    let (flower, ink) = (th.accent3.c(), th.box3.c());
    let pill = |size: f32| -> Rectangle {
        let text = Row::new(children![
            label(capital(&nom), size, th.on_box2.c()).weight(amane::Weight::Bold),
            gap(size * 0.5, 1.0),
            label(year.clone(), size, th.on_box2.a(0.66)),
        ]).align(Center);
        let pw = crate::ui::text_width(&capital(&nom), size) + crate::ui::text_width(&year, size) + size * 0.5 + size * 1.8;
        Rectangle::new().width(pw).height(crate::ui::fs(size) * 2.0).radius(amane::Full).fill(th.box2.c()).align_child(Center, Center).child(text)
    };
    let number = |size: f32| crate::ui::clock(day.to_string(), size, ink);
    let dots = |d: f32| crate::deco::week_dots(d, today, turn, flower, th.text_dim.c());
    if c.w > c.h * 2.4 {
        // число уже на цветке слева, поэтому месяц идёт сразу за ним: «[8] ноября, воскресенье» / the number is already on the
        // flower to the left, so the month follows it straight away: "[8] November, Sun"
        let text = if crate::l10n::english() { format!("{genitive}, {}", &wd[..3]) } else { format!("{genitive}, {wd}") };
        let size = (c.h * 0.4).max(10.0);
        let d = c.h * 0.9;
        return Box::new(fit(Row::new(children![crate::deco::form_with(d, form, turn, flower, number(d * 0.46)), gap(c.h * 0.2, 1.0),
            bold(text, size, th.text.c())]).align(Center), c.w, c.h, 1.0));
    }
    // карточка целиком (с отступом): здесь цветок может уйти за край / the whole card (with the padding): here the flower may go
    // past the edge
    let p = c.pad;
    let (cw, ch) = (c.w + 2.0 * p, c.h + 2.0 * p);
    let landscape = c.w >= c.h * 1.25;
    let fan = !crate::deco::cuttable(form);
    let place = date_place(seed, landscape, fan);
    let side = |right: bool, r: f32| if right { cw - r * REACH - p } else { r * REACH + p };
    // в углу видна четверть: у форм с глубокими выемками (цветок) она крупнее, чтобы число не оказалось между лепестками
    // in a corner a quarter shows: forms with deep notches (the flower) get it bigger, so the number doesn't end up between
    // the petals
    let deep = (0.82 / crate::shapes::inner(form)).max(1.0);
    let (bx, by, br) = match (landscape, place) {
        (true, Place::Corner { right, bottom }) => (if right { cw } else { 0.0 }, if bottom { ch } else { 0.0 }, ch * 0.94 * deep),
        // половина целиком помещается по высоте / the half fits the height whole
        (true, Place::Side { right }) => (if right { cw } else { 0.0 }, ch / 2.0, (ch / 2.0 - p * 0.5) / REACH),
        // восход не шире половины карточки, иначе наезжает на слова / the sunrise no wider than half the card, or it runs into
        // the words
        // восход крупнее и уходит за боковой край, чтобы число стояло ближе к середине формы, а слова не задевало (неко:
        // «стоит их сделать больше, чтобы цифра была ближе к центру») / the sunrise is bigger and runs past the side edge, so
        // the number sits nearer the form's middle without touching the words (neko: "make them bigger so the digit is closer
        // to the centre")
        (true, Place::Rise { right }) => { let r = ch * 0.66; (if right { cw - r * 0.55 } else { r * 0.55 }, ch, r) }
        (true, Place::Whole { right }) => { let r = ch * 0.42; (side(right, r), ch / 2.0, r) }
        (false, Place::Corner { right, .. }) => (if right { cw } else { 0.0 }, ch, cw.min(ch) * 0.66 * deep),
        (false, Place::Rise { .. } | Place::Side { .. }) => (cw / 2.0, ch, (cw * 0.55).min(ch * 0.6)),
        (false, Place::Whole { .. }) => { let r = (cw * 0.34).min(ch * 0.26); (cw / 2.0, ch * 0.47, r) }
    };
    // веер: целиком в углу, прямые углы — к углу карточки, дуга — к середине (неко: «ему самое место сбоку, как будто это
    // четверть фигуры»); bx, by — угол, br — сторона веера
    // the fan: whole in a corner, its square corners towards the card's corner, its arc towards the middle (neko: "its place
    // is at the side, as if it were a quarter of a shape"); bx, by is the corner, br the fan's side
    let fan_box = if fan {
        let (right, bottom) = match place { Place::Corner { right, bottom } => (right, bottom), _ => (true, true) };
        let size = if landscape { ch * 0.9 } else { cw.min(ch) * 0.62 };
        let m = (ch * 0.012).max(2.0);
        Some((if right { cw - m - size } else { m }, if bottom { ch - m - size } else { m }, size, right, !bottom))
    } else {
        None
    };
    let (bx, by, br) = if let Some((_, _, size, _, _)) = fan_box { (bx, by, size) } else { (bx, by, br) };
    // видимая часть формы — там и число / the visible part of the form: the number goes there
    let reach = br * REACH;
    let (x0, x1, y0, y1) = match fan_box {
        Some((fx, fy, size, _, _)) => (fx, fx + size, fy, fy + size),
        None => ((bx - reach).max(0.0), (bx + reach).min(cw), (by - reach).max(0.0), (by + reach).min(ch)),
    };
    let (vw, vh) = (x1 - x0, y1 - y0);
    // срезанная форма: число ближе к её середине и не больше сплошной сердцевины, иначе у цветка оно попадает в выемку между
    // лепестками и вылезает на фон; целая — по центру; у веера — у прямого угла / a cut form: the number closer to its middle
    // and no bigger than the solid core, otherwise on the flower it lands in a notch between petals and spills onto the
    // background; a whole one: in the centre; the fan's: by its square corner
    let cut = !matches!(place, Place::Whole { .. });
    let core = crate::shapes::inner(form) * br;
    let nsize = if fan { br * 0.34 } else if cut { (vw.min(vh) * 0.42).min(core * 0.5) } else { vw.min(vh) * 0.42 }.max(10.0);
    let num = number(nsize);
    let (nw, nh) = (crate::ui::text_width(&day.to_string(), nsize) * 1.15, crate::ui::fs(nsize) * 1.3);
    let (mx, my) = (x0 + vw / 2.0, y0 + vh / 2.0);
    let (nx, ny) = if fan {
        (bx + (mx - bx).signum() * br * 0.43, by + (my - by).signum() * br * 0.43)
    } else if cut {
        // у угла — подальше от краёв карточки, у восхода и половины — ближе к середине формы / by a corner further from the
        // card's edges, on a sunrise or a half nearer the form's middle
        let reach = if matches!(place, Place::Corner { .. }) { 0.45 } else { 0.36 };
        let (dx, dy) = (mx - bx, my - by);
        let l = dx.hypot(dy).max(1e-3);
        (bx + dx / l * br * reach, by + dy / l * br * reach)
    } else {
        (mx, my)
    };
    // и целиком на карточке / and wholly on the card
    let nx = nx.clamp(p + nw / 2.0, (cw - p - nw / 2.0).max(p + nw / 2.0));
    let ny = ny.clamp(p * 0.5 + nh / 2.0, (ch - p * 0.5 - nh / 2.0).max(p * 0.5 + nh / 2.0));
    let shape: Vec<Box<dyn Shape>> = match fan_box {
        Some((fx, fy, size, flip_x, flip_y)) => vec![Box::new(crate::shapes::path_in_flipped(form, fx, fy, size, size, flip_x, flip_y).fill(flower))],
        None => crate::deco::form_shapes(form, bx, by, br, turn, flower),
    };
    let mut layers: Vec<Box<dyn Widget>> = vec![
        Box::new(Canvas::new().width(cw).height(ch).shapes(shape)),
        Box::new(Rectangle::new().width(nw).height(nh).translate((nx - nw / 2.0).round(), (ny - nh / 2.0).round())
            .align_child(Center, Center).child(num)),
    ];
    let whole_square = !landscape && matches!(place, Place::Whole { .. });
    if landscape {
        // слова — по другую сторону от цветка / the words go on the other side from the flower
        let right = bx > cw / 2.0;
        // слова сжимаются под место, а не залезают на цветок / the words shrink to the room instead of climbing onto the flower
        let lw = if right { x0 - p - 8.0 } else { cw - p - x1 - 8.0 }.max(c.w * 0.3).min(c.w);
        let ws = (c.h * 0.17).max(9.0);
        let col = Column::new(children![
            crate::ui::heading(wd.to_uppercase(), ws, th.text.c()),
            gap(1.0, ws * 0.35),
            pill((ws * 0.5).max(8.0)),
            gap(1.0, ws * 0.7),
            dots((ws * 0.32).max(4.0)),
        ]);
        let x = if right { p } else { cw - p - lw };
        layers.push(Box::new(Rectangle::new().width(lw).height(c.h).translate(x, p).align_child(amane::Start, Center)
            .child(fit_to(col, lw, c.h * 0.9, 1.0, amane::Start, Center))));
    } else if !whole_square {
        // квадрат с цветком внизу: слова сверху на всю ширину / a square with the flower at the bottom: the words on top across
        // the whole width
        let ws = (c.h * 0.11).max(9.0);
        let col = Column::new(children![
            crate::ui::heading(wd.to_uppercase(), ws, th.text.c()),
            gap(1.0, ws * 0.35),
            pill((ws * 0.5).max(8.0)),
            gap(1.0, ws * 0.7),
            dots((ws * 0.32).max(4.0)),
        ]);
        layers.push(Box::new(Rectangle::new().width(c.w).height(c.h).translate(p, p).align_child(amane::Start, amane::Start)
            .child(fit_to(col, c.w, (y0 - p - 4.0).max(c.h * 0.34), 1.0, amane::Start, amane::Start))));
    } else {
        // квадрат с цветком целиком: день недели сверху, месяц и точки снизу / a square with the whole flower: the weekday on
        // top, the month and the dots below
        let ws = (br * 0.32).max(9.0);
        layers.push(Box::new(Rectangle::new().width(cw).height(y0).align_child(Center, Center)
            .child(crate::deco::overline(&wd, ws * 0.8, th.accent.c()))));
        layers.push(Box::new(Rectangle::new().width(cw).height(ch - y1).translate(0.0, y1).align_child(Center, Center)
            .child(Column::new(children![
                pill((ws * 0.62).max(8.0)),
                gap(1.0, ws * 0.45),
                dots((ws * 0.3).max(4.0)),
            ]).align(Center))));
    }
    let card = Rectangle::new().width(cw).height(ch).radius(c.corner).clip().child(Stack::new(layers));
    Box::new(Rectangle::new().width(c.w).height(c.h).child(card.translate(-p, -p)))
}

// ─── плеер (MPD) / player (MPD) ───
// маленький — обложка с кнопкой поверх (кассета — просто кассета); широкий — обложка слева, название и кнопки справа;
// высокий — обложка сверху.
// Колесо — громкость, клик по обложке — пауза
// small is the cover with a button on top (a cassette is just the cassette); wide has the cover on the left, the title and buttons on the right; tall has the
// cover on top. The wheel changes the volume, clicking the cover pauses
fn player(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let m = crate::mpd::Mpd::read();
    let title = if !m.cur.title.is_empty() { m.cur.title.clone() } else if !m.cur.file.is_empty() {
        m.cur.file.rsplit('/').next().unwrap_or("").to_string()
    } else { t("тишина").to_string() };
    let (artist, art, playing) = (m.cur.artist.clone(), m.art.clone(), m.playing);
    let own_seed = crate::music::seed(&m.cur.artist, &m.cur.title);
    let frac = if m.duration > 0.0 { m.elapsed / m.duration } else { 0.0 };
    drop(m);
    let (tape_title, tape_artist) = (title.clone(), artist.clone());
    // вид: современный (обложка), кассета или пластинка (carrier.rs) / the style: modern (the cover), cassette or record
    let kind = crate::carrier::from_style(&opt_s(c.opts, "style", "modern"));
    let classic = crate::carrier::volumetric(kind);
    let u = c.w.min(c.h);
    let tiny = u < 110.0 && (c.w - c.h).abs() < u * 0.6;
    let wide = c.w > c.h * 1.5;
    let radius = (c.corner - 6.0).max(6.0);
    // ширина обложки при высоте h и доступной ширине w: кассета шире квадрата / the cover's width for a height h and an available
    // width w: a cassette is wider than a square
    // кассета на столе — на ~18 % меньше места, что ей досталось (неко: «меньше где-то на 15–20 %») / the cassette on the
    // desktop takes ~18 % less than the room it got (neko: "smaller by about 15–20 %")
    let shrink = 1.0;
    let cover_w = |w: f32, h: f32| if classic { crate::carrier::fit_width(kind, w * 0.92, h) * shrink } else { w.min(h) };
    let cover = |d: f32| -> Box<dyn Widget> {
        // «кассета» — объёмный носитель шириной d; иначе — квадратная обложка / "cassette": the volumetric carrier, d wide;
        // otherwise a square cover
        if classic {
            return Box::new(Rectangle::new().width(d).height(crate::carrier::height_for(kind, d)).cursor(Pointer).on_click(|_| crate::mpd::toggle())
                .child(crate::carrier::draw(th, kind, d, &crate::carrier::Tape { art: &art, title: &tape_title, artist: &tape_artist, playing: playing && !c.still })));
        }
        // своя обложка без картинки, блик и смахивание при смене трека — как в плеере борда (неко, 16.12)
        // our own cover without a picture, the glint and the swipe on a track change, like the board's player (neko, 16 Dec)
        let face = crate::music::sliding_cover(th, d, &art, &own_seed, playing && !c.still, &format!("w-{}", c.id), Some(radius));
        Box::new(Rectangle::new().width(d).height(d).cursor(Pointer).on_click(|_| crate::mpd::toggle()).child(face))
    };
    // кнопки — общей группой (deco::media_group), как на рисунке неко / the buttons as the shared group (deco::media_group), as
    // in neko's drawing
    let ids = [crate::ui::id(format!("w-{}-prev", c.id)), crate::ui::id(format!("w-{}-play", c.id)), crate::ui::id(format!("w-{}-next", c.id))];
    // перемешивание и повтор по краям (deco::Toggles); в узкой карточке — только если влезают
    // shuffle and repeat at the edges (deco::Toggles); in a narrow card only if they fit
    let toggles = crate::deco::Toggles::mpd([crate::ui::id(format!("w-{}-shuffle", c.id)), crate::ui::id(format!("w-{}-repeat", c.id))]);
    let btn_s = (u * 0.24).clamp(22.0, 40.0);
    let btns = if crate::deco::media_group_t_width(btn_s) <= c.w * 0.96 {
        crate::deco::media_group_t(th, c.hov, ids, btn_s, playing, true, [crate::mpd::prev, crate::mpd::toggle, crate::mpd::next], &toggles)
    } else {
        crate::deco::media_group(th, c.hov, ids, btn_s, playing, true, [crate::mpd::prev, crate::mpd::toggle, crate::mpd::next])
    };
    let body: Box<dyn Widget> = if tiny && classic {
        Box::new(Rectangle::new().width(c.w).height(c.h).align_child(Center, Center).child(Row::new(vec![cover(cover_w(c.w, c.h))])))
    } else if tiny {
        Box::new(Stack::new(vec![cover(u), Box::new(Rectangle::new().width(u).height(u).radius(radius).fill(Color::rgba(0, 0, 0, 90))
            .align_child(Center, Center).child(icon(if playing { "pause" } else { "play_arrow" }, u * 0.3, Color::rgb(255, 255, 255))))]))
    } else if wide {
        // по рисунку неко с развёрнутым плеером («плохо, когда есть один огромный элемент, остальные части маленькие, а
        // вокруг куча свободного пространства»): носитель слева ~0.7 высоты, справа колонка во всю оставшуюся
        // ширину — крупное название в две строки, исполнитель, кнопки во всю колонку и толстая волна прогресса под ними. Всё —
        // в долях высоты карточки, поэтому на любом размере пропорции те же.
        // after neko's second drawing ("it's bad when there's one huge element, the other parts small and loads of empty space
        // around"): the carrier on the left at ~0.7 of the height, on the right a column the whole remaining width: a big
        // two-line title, the artist, the buttons the whole column wide and a thick progress wave under them. Everything in
        // shares of the card's height, so the proportions hold at any size.
        // доли — от всей карточки вместе с её полями (c.pad), как на рисунке; поля карточки и есть воздух слева и справа
        // the shares are of the whole card with its margins (c.pad), as in the drawing; the card's margins are the air on the
        // left and right
        let hh = c.h + 2.0 * c.pad;
        let cw = (hh * 0.66).min(c.h).min(c.w * 0.42);
        let between = (hh * 0.07).round();
        let tw = (c.w - cw - between).max(40.0);
        // название — крупное, обычной жирности (у Material 3 крупные заголовки не жирные), светлое с лёгким оттенком акцента;
        // исполнитель — тихий / the title big, regular weight (Material 3's large headlines aren't bold), light with a slight
        // accent tint; the artist quiet
        // длинное название сначала мельчает (до ~3/4), и только потом обрезается многоточием — мерим, а не угадываем
        // a long title first gets smaller (down to ~3/4) and only then is cut with an ellipsis: measured, not guessed
        let base = (hh * 0.107).clamp(12.0, 64.0);
        let fs_t = [1.0, 0.86, 0.74].into_iter().map(|k| base * k)
            .find(|&fs| crate::ui::para_h(&title, fs, tw, 0) <= crate::ui::para_h(&title, fs, tw, 2) + 0.5).unwrap_or(base * 0.74);
        let mut info: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para(title, fs_t, th.tone(0.92, 0.6), tw, 2))];
        if !artist.is_empty() {
            info.push(Box::new(gap(1.0, (hh * 0.025).max(2.0))));
            info.push(Box::new(crate::ui::para(artist, (hh * 0.042).clamp(9.0, 24.0), th.text_dim.c(), tw, 1)));
        }
        info.push(Box::new(gap(1.0, (hh * 0.09).max(6.0))));
        let bh = (hh * 0.107).clamp(20.0, 72.0).round();
        info.push(Box::new(Rectangle::new().width(tw).height(bh).align_child(Center, Center)
            .child(crate::deco::media_group_w(th, c.hov, ids, bh, tw, playing, true, [crate::mpd::prev, crate::mpd::toggle, crate::mpd::next],
                Some(&toggles)))));
        if hh > 110.0 {
            let wh = (hh * 0.075).max(12.0).round();
            info.push(Box::new(gap(1.0, (hh * 0.035).max(4.0))));
            // остаток — коробкой акцента, как неактивная дорожка слайдера Material 3 / the rest in the accent's box, like Material
            // 3's inactive slider track
            info.push(Box::new(crate::deco::progress(tw, wh, frac, playing && !c.still, th.accent.c(), th.box1.c())));
        }
        Box::new(Row::new(vec![cover(cw), Box::new(gap(between, 1.0)),
            Box::new(Rectangle::new().width(tw).height(c.h).align_child(amane::Start, Center).child(Column::new(info)))]).align(Center))
    } else {
        let mut info: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para_cb(title, (u * 0.14).clamp(10.0, 18.0), th.text.c(), c.w, 2))];
        if !artist.is_empty() {
            info.push(Box::new(crate::ui::para_c(artist, (u * 0.11).clamp(9.0, 14.0), th.text_dim.c(), c.w, 1)));
        }
        if c.h > 200.0 {
            let ww = (c.w * 0.8).min(260.0);
            let pg = crate::deco::progress(ww, 14.0, frac, playing && !c.still, th.accent.c(), th.card_hi.c());
            let ph = size_of(&pg).1;
            info.push(Box::new(Rectangle::new().width(c.w).height(ph).align_child(Center, Center).child(pg)));
        }
        info.push(Box::new(Rectangle::new().width(c.w).height(btn_s + 4.0).align_child(Center, Center).child(btns)));
        let info = Column::new(info).gap(4.0).width(c.w);
        let ih = size_of(&info).1;
        let dh = (c.h - ih - 10.0).max(0.0);
        let d = cover_w(c.w, dh);
        let mut col: Vec<Box<dyn Widget>> = Vec::new();
        if d > 24.0 {
            col.push(Box::new(Rectangle::new().width(c.w).height(dh.min(if classic { crate::carrier::height_for(kind, d) } else { d }))
                .align_child(Center, Center).child(Row::new(vec![cover(d)]))));
            col.push(Box::new(gap(1.0, 10.0)));
        }
        col.push(Box::new(info));
        Box::new(Rectangle::new().width(c.w).height(c.h).align_child(Center, Center).child(Column::new(col)))
    };
    Box::new(Rectangle::new().width(c.w).height(c.h).align_child(Center, Center)
        .on_scroll(|s| { let n = crate::ui::steps("desk-volume", s.y); if n != 0 { crate::osd::step_volume(-5 * n) } }).child(Row::new(vec![body])))
}

// ─── кнопка / action button ───
fn action(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let cmd = opt_s(c.opts, "command", "");
    let lab = opt_s(c.opts, "label", "");
    let glyph = { let g = opt_s(c.opts, "icon", "bolt"); if g.is_empty() { String::from("bolt") } else { g } };
    let u = c.w.min(c.h);
    let wide = c.w > c.h * 1.6;
    let show_label = !lab.is_empty() && u > 70.0;
    let id = crate::ui::id(format!("w-{}-act", c.id));
    let isz = if show_label { if wide { c.h * 0.38 } else { u * 0.32 } } else { u * 0.42 };
    let text = if cmd.is_empty() { t("задай команду ⚙").to_string() } else { lab.clone() };
    let fs = (u * 0.15).clamp(10.0, 20.0);
    let mut parts: Vec<Box<dyn Widget>> = vec![Box::new(icon(&glyph, isz, th.accent.c()))];
    if show_label || cmd.is_empty() {
        let tw = if wide { c.w * 0.6 } else { c.w - 16.0 };
        parts.push(Box::new(if wide { crate::ui::para_b(text, fs, th.text.c(), tw, 2) } else { crate::ui::para_cb(text, fs, th.text.c(), tw, 2) }));
    }
    let inner: Box<dyn Widget> = if wide { Box::new(Row::new(parts).gap(u * 0.08).align(Center)) } else { Box::new(Column::new(parts).gap(u * 0.08).align(Center)) };
    let cmd2 = cmd.clone();
    Box::new(Rectangle::new().width(c.w).height(c.h).radius((c.corner - 6.0).max(6.0))
        .fill(if c.hov.is(id) { th.tonal_hi() } else { th.tonal() }).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| if !cmd2.is_empty() { crate::sys::spawn(&["sh", "-c", &cmd2]) })
        .child(fit(Row::new(vec![inner]), c.w - 8.0, c.h - 8.0, 1.0)))
}

// ─── картинка / picture ───
// картинка — как есть; гифка и видео — пока своим кадром-постером (как живые обои)
// a picture as it is; a gif or a video by its poster frame for now (like live wallpapers)
fn image(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let file = opt_s(c.opts, "file", "");
    if file.is_empty() {
        return Box::new(fit(Column::new(children![icon("image", 22.0, th.text_dim.c()), label(t("выбери файл ⚙"), 11.0, th.text_dim.c())]).gap(6.0).align(Center), c.w, c.h, 1.0));
    }
    // гифка двигается (кадры из gifanim.rs); пока страница с окнами — стоит на кадре / a GIF moves (frames from gifanim.rs);
    // while the page has windows it stands on a frame
    let pic = if c.still {
        crate::gifanim::first(&file).unwrap_or_else(|| crate::wallpaper::still(&file))
    } else {
        crate::wallpaper::moving(&file)
    };
    let crop = opt_s(c.opts, "fit", "crop") == "crop";
    let r = Rectangle::new().width(c.w).height(c.h).radius(c.corner).clip();
    if pic.is_empty() {
        return Box::new(r.fill(th.card_hi.c()).align_child(Center, Center).child(icon("movie", 22.0, th.text_dim.c())));
    }
    Box::new(r.fill(if crop { crate::ui::small_cover(pic, c.w, c.h) } else { crate::ui::small_contain(pic, c.w, c.h) }))
}

// ─── таймер / timer ───
// колесо — ±1 минута (пока стоит), клик по цифрам — старт/пауза, «⟲» — сброс; кончился — уведомление и мигание.
// Идущий таймер считает от момента окончания и хранится вне рамки — переживёт пересоздание виджета
// the wheel adds ±1 minute (while stopped), clicking the digits starts/pauses, "⟲" resets; when it ends: a notification and
// blinking. A running timer counts from its end moment and is kept outside the frame, so it survives the widget being rebuilt
#[derive(Clone, Copy)]
struct TimerState {
    total: u64,
    remain: u64,
    running: bool,
    rang: bool,
    end_at: Option<std::time::Instant>,
    rang_at: Option<std::time::Instant>,
}

thread_local! {
    static TIMERS: RefCell<HashMap<String, TimerState>> = RefCell::new(HashMap::new());
}

fn timer(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let base = (opt_n(c.opts, "minutes", 5.0).max(1.0) * 60.0) as u64;
    let id = c.id.to_string();
    let st = TIMERS.with(|tm| {
        let mut tm = tm.borrow_mut();
        let s = tm.entry(id.clone()).or_insert(TimerState { total: base, remain: base, running: false, rang: false, end_at: None, rang_at: None });
        if s.running {
            let left = s.end_at.map(|e| e.saturating_duration_since(std::time::Instant::now()).as_secs_f32().ceil() as u64).unwrap_or(0);
            s.remain = left;
            if left == 0 {
                s.running = false;
                s.rang = true;
                s.rang_at = Some(std::time::Instant::now());
                crate::sys::spawn(&["notify-send", "-a", "PrismShell", "-i", "alarm", t("Таймер"), crate::l10n::v("время вышло", "время вышло. ты просил{а} напомнить.")]);
            }
        }
        *s
    });
    if st.running || st.rang_at.is_some_and(|a| a.elapsed().as_secs() < 4) {
        crate::desk::need_ticks();
    }
    let u = c.w.min(c.h);
    let text = format!("{}:{:02}", st.remain / 60, st.remain % 60);
    let col = if st.rang { th.danger.c() } else { th.text.c() };
    // мигание после окончания / blinking after the end
    let blink = st.rang_at.is_some_and(|a| a.elapsed().as_millis() < 3600 && (a.elapsed().as_millis() / 300) % 2 == 1);
    let toggle = {
        let id = id.clone();
        move || TIMERS.with(|t| {
            let mut t = t.borrow_mut();
            if let Some(s) = t.get_mut(&id) {
                if s.remain == 0 {
                    s.total = base;
                    s.remain = base;
                }
                s.rang = false;
                s.rang_at = None;
                s.running = !s.running;
                s.end_at = if s.running { Some(std::time::Instant::now() + std::time::Duration::from_secs(s.remain)) } else { None };
            }
        })
    };
    let reset = {
        let id = id.clone();
        move || TIMERS.with(|t| {
            if let Some(s) = t.borrow_mut().get_mut(&id) {
                *s = TimerState { total: base, remain: base, running: false, rang: false, end_at: None, rang_at: None };
            }
        })
    };
    let mut inner: Vec<Box<dyn Widget>> = vec![Box::new(bold(text, (u * 0.24).max(10.0), if blink { th.text_dim.c() } else { col }))];
    if u > 120.0 {
        let s = u * 0.17;
        let t1 = toggle.clone();
        let tg = crate::ui::id(format!("w-{}-tt", c.id));
        let rs = crate::ui::id(format!("w-{}-tr", c.id));
        inner.push(Box::new(Row::new(children![
            round_btn(th, c.hov, tg, if st.running { "pause" } else { "play_arrow" }, s, true, move || { t1(); crate::desk::poke(); }),
            round_btn(th, c.hov, rs, "refresh", s, false, move || { reset(); crate::desk::poke(); }),
        ]).gap(6.0)));
    }
    let id2 = id.clone();
    let wheel = move |sc: amane::Scroll| TIMERS.with(|t| {
        if let Some(s) = t.borrow_mut().get_mut(&id2) {
            if s.running {
                return;
            }
            let n = crate::ui::steps("desk-timer", sc.y);
            if n == 0 {
                return;
            }
            s.rang = false;
            s.total = if n < 0 { s.total + 60 * n.unsigned_abs() as u64 } else { s.total.saturating_sub(60 * n as u64) }.clamp(60, 24 * 3600);
            s.remain = s.total;
            crate::desk::poke();
        }
    });
    let small = u <= 120.0;
    let t2 = toggle.clone();
    Box::new(Rectangle::new().width(c.w).height(c.h).align_child(Center, Center)
        .on_scroll(wheel)
        .on_click(move |_| if small { t2(); crate::desk::poke(); })
        .child(Stack::new(children![
            ring(th, u * 0.92, (u * 0.05).max(3.0), if st.total > 0 { st.remain as f32 / st.total as f32 } else { 0.0 }, if st.rang { th.danger.c() } else { th.accent.c() }),
            Rectangle::new().width(u * 0.92).height(u * 0.92).align_child(Center, Center).child(fit(Column::new(inner).gap(2.0).align(Center), u * 0.62, u * 0.55, 1.0)),
        ])))
}

// ─── калькулятор / calculator ───
// пишешь выражение — ответ сразу под ним; Enter — ответ встаёт на место выражения
// type an expression and the answer shows right below; Enter puts the answer in place of the expression
fn calc(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let id = crate::ui::id(format!("w-calc-{}", c.id));
    let text = TextInput::text(id);
    let res = crate::calc::eval(&text);
    let fh = (c.h * 0.45).clamp(30.0, 48.0);
    let fs = (fh * 0.42).max(11.0);
    let input = TextInput::new(id).size(fs).color(th.text.c()).placeholder("2+2×2")
        .on_submit(move |s| if let Some(v) = crate::calc::eval(&s) { TextInput::set_text(id, &crate::calc::fmt(v)) });
    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(c.w).height(fh).radius((c.corner - 8.0).max(6.0)).fill(th.card_hi.c())
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center).child(input))];
    if let Some(v) = res {
        let s = format!("= {}", crate::calc::fmt(v));
        let size = (c.h * 0.3).min(c.w / 8.0).max(12.0);
        col.push(Box::new(Rectangle::new().width(c.w).height(size * 1.4).align_child(amane::End, Center)
            .child(crate::ui::para(s, size, th.accent.c(), c.w, 1))));
    }
    Box::new(Column::new(col).gap(6.0))
}

// ─── погода / weather ───
fn weather(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let wx = crate::weather::Weather::read();
    if !wx.ok {
        return Box::new(fit(label(t("погода загружается…"), 11.0, th.text_dim.c()), c.w, c.h, 1.0));
    }
    let u = c.w.min(c.h);
    let wide = c.w > c.h * 1.5;
    let tall = c.h > c.w * 1.3;
    let small = u < 120.0 && !wide;
    let big = if wide { c.h * 0.42 } else if tall { c.w * 0.34 } else { u * 0.3 };
    let sub = match wx.now.days.first() { Some(d) => format!("{}  ·  {}° / {}°", wx.city, d.min, d.max), None => wx.city.clone() };
    let now = Row::new(children![
        icon(crate::weather::icon_for(wx.now.code, !wx.now.is_day), big * 1.05, th.accent.c()),
        bold(format!("{}°", wx.now.temp), big, th.text.c()),
    ]).gap(big * 0.18).align(Center);
    let desc_size = (big * 0.42).clamp(10.0, 18.0);
    let sub_size = (big * 0.34).clamp(9.0, 14.0);
    let body: Box<dyn Widget> = if wide {
        Box::new(Row::new(children![now, Column::new(children![
            label(crate::weather::describe(wx.now.code), desc_size, th.text.c()),
            label(sub, sub_size, th.text_dim.c()),
        ]).gap(2.0)]).gap(big * 0.45).align(Center))
    } else if small {
        Box::new(now)
    } else {
        Box::new(Column::new(children![now, label(crate::weather::describe(wx.now.code), desc_size, th.text.c()), label(sub, sub_size, th.text_dim.c())]).gap(big * 0.12).align(Center))
    };
    Box::new(fit(Row::new(vec![body]), c.w, c.h, 1.0))
}

// ─── приложение / an app ───
// значок программы в той же фигуре, что в меню приложений, без карточки — как ярлык на телефоне (неко, 13.11: «значком
// приложения без подписи»); подпись под ним — только если включены «подписи под значками»
// the program's icon in the same shape as in the app menu, without a card, like a phone shortcut (neko, 13 Nov: "the app's icon
// without a name"); the name under it only when "names under icons" is on
fn app(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let aid = opt_s(c.opts, "app", "");
    let apps = <amane::Apps as Service>::read();
    let found = apps.list().iter().find(|a| a.id() == aid).cloned();
    drop(apps);
    let u = c.w.min(c.h);
    let id = crate::ui::id(format!("w-{}-app", c.id));
    let Some(a) = found else {
        return Box::new(fit(Column::new(children![icon("apps", u * 0.3, th.text_dim.c()), crate::ui::para_c(t("выбери приложение ⚙"), (u * 0.1).clamp(9.0, 13.0), th.text_dim.c(), c.w, 2)]).gap(6.0).align(Center), c.w, c.h, 1.0));
    };
    let names = th.b("appLabels", true) && u > 64.0;
    let fs = (u * 0.12).clamp(10.0, 15.0);
    // подложка — фигура виджетов (печенька-4) тоном карточки, значок на ней поменьше: видно, что это виджет, а не голый стол
    // (неко, 13.11) / the backing is the widgets' shape (a 4-cookie) in the card's tone with the icon smaller on it: it reads as a
    // widget rather than the bare desktop (neko, 13 Nov)
    let plate = if names { u - fs * 1.6 } else { u };
    let size = plate * 0.6;
    let name = a.name().to_string();
    let shape = crate::forms::of(crate::forms::Role::WidgetPlate);
    let back = if c.hov.is(id) { th.card_hi.c() } else { th.card.c() };
    let mut parts: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(plate).height(plate).child(Stack::new(children![
        Canvas::new().width(plate).height(plate).shapes(vec![Box::new(crate::shapes::path(shape, plate / 2.0, plate / 2.0, plate / 2.0, 0.0).fill(back)) as Box<dyn amane::Shape>]),
        Rectangle::new().width(plate).height(plate).align_child(Center, Center).child(crate::launcher::app_icon(th, &a, size.round())),
    ])))];
    if names {
        parts.push(Box::new(crate::ui::para_c(name, fs, th.text.c(), c.w, 1)));
    }
    Box::new(Rectangle::new().width(c.w).height(c.h).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| crate::launcher::launch(&a))
        .align_child(Center, Center)
        .child(Column::new(parts).gap((u * 0.05).round()).align(Center)))
}

// ─── мини-погода / mini weather ───
// по рисунку неко (13.11, «пример, нежели правило»): квадрат, по диагонали снизу-слева вверх-вправо лежит таблетка тоном
// карточки — она и есть фон (виджет создаётся без карточки); справа вверху крупно температура акцентом, слева внизу значок.
// Переменная облачность — в два тона: солнце или луна акцентом, облако приглушённым поверх
// after neko's drawing (13 Nov, "an example rather than a rule"): a square with a pill in the card's tone lying diagonally from
// the bottom left to the top right; it is the backing (the widget is made without a card); the temperature big in the accent at
// the top right, the icon at the bottom left. Partly cloudy is two-tone: the sun or the moon in the accent, a muted cloud over it
fn weather_mini(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    // таблетка тянется под поля, до краёв виджета / the pill reaches under the padding, to the widget's edges
    let (fw, fh) = (c.w + 2.0 * c.pad, c.h + 2.0 * c.pad);
    let u = fw.min(fh);
    let (ox, oy) = ((fw - u) / 2.0, (fh - u) / 2.0);
    // мерки с рисунка: ширина таблетки 0.78 стороны, длина 1.09 / the drawing's measures: the pill is 0.78 of the side wide, 1.09 long
    let (pw, pl) = (u * 0.78, u * 1.09);
    let r = pw / 2.0;
    let d = (pl - pw) / 2.0 / std::f32::consts::SQRT_2;
    let (cx, cy) = (ox + u / 2.0, oy + u / 2.0);
    let (c1, c2) = ((cx - d, cy + d), (cx + d, cy - d));
    let k = std::f32::consts::FRAC_1_SQRT_2;
    // ось таблетки — вверх-вправо, нормаль — вниз-вправо (135° у Аманэ: 0 — вверх, по часовой) / the pill's axis points up
    // right, the normal down right (135° in Amane: 0 is up, clockwise)
    let pill = amane::Path::new().move_to(c2.0 + r * k, c2.1 + r * k)
        .arc(c1.0, c1.1, r, 135.0, 180.0)
        .arc(c2.0, c2.1, r, 315.0, 180.0)
        .close();
    // в общем размытии таблетка — та же полупрозрачная основа, что у остальных виджетов (mango размывает под ней)
    // with the shared blur the pill is the same see-through base as the other widgets (mango blurs under it)
    let pill_fill = if crate::glass::on() { crate::glass::even(th) } else { th.card.c() };
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Canvas::new().width(fw).height(fh)
        .shapes(vec![Box::new(pill.fill(pill_fill)) as Box<dyn amane::Shape>]))];
    let wx = crate::weather::Weather::read();
    // для снимков: PRISM_DEMO_WEATHER="код,градусы,ночь" (например "2,11,1") / for screenshots: PRISM_DEMO_WEATHER="code,degrees,night"
    let demo: Option<(i32, i32, bool)> = std::env::var("PRISM_DEMO_WEATHER").ok().and_then(|s| {
        let v: Vec<&str> = s.split(',').collect();
        Some((v.first()?.trim().parse().ok()?, v.get(1)?.trim().parse().ok()?, v.get(2).is_some_and(|x| x.trim() == "1")))
    });
    if wx.ok || demo.is_some() {
        let (code, deg, night) = demo.unwrap_or((wx.now.code, wx.now.temp, !wx.now.is_day));
        let accent = th.accent.c();
        let muted = crate::theme::tone_of(th.accent, 0.58, 0.35);
        let temp = format!("{deg}°");
        // двузначная температура с градусом не шире 0.42 стороны — остаётся воздух до края таблетки / a two-digit temperature
        // with the degree is no wider than 0.42 of the side, leaving air to the pill's edge
        let ts = (u * 0.33).round().min((u * 0.42 / (crate::ui::text_width(&temp, 100.0) / 100.0)).round());
        let tw = crate::ui::text_width(&temp, ts) * 1.08;
        layers.push(Box::new(Rectangle::new().width(tw).height(ts * 1.2)
            .translate(ox + u * 0.63 - tw / 2.0, oy + u * 0.36 - ts * 0.6).align_child(Center, Center)
            .child(bold(temp, ts, accent))));
        let is = (u * 0.34).round();
        let (ix, iy) = (ox + u * 0.29 - is / 2.0, oy + u * 0.71 - is / 2.0);
        if code == 2 {
            // солнце или луна сзади, облако спереди чуть ниже и правее / the sun or the moon behind, the cloud in front a bit lower and right
            layers.push(Box::new(Rectangle::new().width(is).height(is).translate(ix - is * 0.06, iy - is * 0.08)
                .child(icon(if night { "w_night" } else { "w_sunny" }, is, accent))));
            let cs = (is * 0.72).round();
            layers.push(Box::new(Rectangle::new().width(cs).height(cs).translate(ix + is * 0.02, iy + is * 0.36)
                .child(icon("w_cloudy", cs, muted))));
        } else {
            layers.push(Box::new(Rectangle::new().width(is).height(is).translate(ix, iy)
                .child(icon(crate::weather::icon_for(code, night), is, accent))));
        }
    }
    drop(wx);
    Box::new(Rectangle::new().width(fw).height(fh).translate(-c.pad, -c.pad).child(Stack::new(layers)))
}

// ─── обзор / glance ───
// «циферблат» в духе Nothing: строки заглавного текста с таблетками — дата, погода, что играет (или уведомления), время в сети
// a Nothing-style "dial": lines of uppercase text with pills: date, weather, what's playing (or notifications), uptime
fn glance(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let s = 22.0;
    let ink = th.text.c();
    let knock = th.frame.c();
    let word = |text: String| -> Box<dyn Widget> { Box::new(label(text.to_uppercase(), s, ink)) };
    let pill = |text: String, filled: bool| -> Box<dyn Widget> {
        let w = crate::ui::text_width(&text.to_uppercase(), s * 0.95) + s * 0.6;
        Box::new(Rectangle::new().width(w).height(s * 1.25).radius(s * 0.625)
            .fill(if filled { ink } else { Color::TRANSPARENT }).border(if filled { 0.0 } else { (s * 0.06).max(1.5) }, ink)
            .align_child(Center, Center).child(bold(text.to_uppercase(), s * 0.95, if filled { knock } else { ink })))
    };
    let (wd, day, _, nom) = date_parts();
    let short = |x: &str, n: usize| x.chars().take(n).collect::<String>();
    let _ = &wd;
    let wshort = {
        use chrono::Datelike;
        let i = chrono::Local::now().weekday().num_days_from_monday() as usize;
        if crate::l10n::english() { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i] } else { ["пн", "вт", "ср", "чт", "пт", "сб", "вс"][i] }
    };
    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(Row::new(vec![word(wshort.to_string()), pill(day.to_string(), true), pill(short(&nom, 3), false)]).gap(s * 0.25).align(Center))];
    {
        let wx = crate::weather::Weather::read();
        if wx.ok {
            rows.push(Box::new(Row::new(vec![
                Box::new(icon("thermo", s * 0.85, ink)), word(format!("{}°", wx.now.temp)),
                Box::new(icon(crate::weather::icon_for(wx.now.code, !wx.now.is_day), s * 0.85, ink)),
                pill(crate::weather::describe(wx.now.code).to_string(), true),
            ]).gap(s * 0.25).align(Center)));
        }
    }
    let np = crate::now::now();
    let line = if np.playing {
        (String::from("music"), if np.title.is_empty() { t("тишина").to_string() } else { np.title })
    } else {
        let n = amane::Notifications::read().list().len();
        (String::from("bell"), if n > 0 { crate::l10n::count(n, "уведомление", "уведомления", "уведомлений") } else { t("уведомлений нет").to_string() })
    };
    rows.push(Box::new(Row::new(vec![Box::new(icon(&line.0, s * 0.85, ink)), Box::new(crate::ui::para(line.1.to_uppercase(), s, ink, s * 12.0, 1))]).gap(s * 0.25).align(Center)));
    let up = crate::sysinfo::SysInfo::read().uptime_text();
    rows.push(Box::new(Row::new(vec![word(t("в сети").to_string()), pill(up, false)]).gap(s * 0.25).align(Center)));
    Box::new(fit(Column::new(rows).gap(s * 0.18), c.w, c.h, 4.0))
}

// ─── эквалайзер / equaliser ───
// эквалайзер — тот же, что в «Музыка → Звук» (eq.rs): полосы тянутся прямо на столе / the equaliser, the same as in "Music →
// Sound" (eq.rs): the bands drag right on the desktop
fn eq(c: &Ctx) -> Box<dyn Widget> {
    let pad = (c.w.min(c.h) * 0.06).clamp(6.0, 16.0);
    Box::new(Rectangle::new().width(c.w).height(c.h).padding(pad).child(crate::eq::bands(c.th, c.w - 2.0 * pad, c.h - 2.0 * pad, !c.id.starts_with("pv-") && !c.editing)))
}

// ─── система / system ───
fn system(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let metric = opt_s(c.opts, "metric", "ram");
    let gib = |kib: u64| kib as f32 / 1024.0 / 1024.0;
    let (v, glyph, name, sub, num, unit) = match metric.as_str() {
        "cpu" => {
            let v = Cpu::read().percent() as f32 / 100.0;
            let tp = crate::sysinfo::SysInfo::read().temp;
            (v, "memory", t("процессор").to_string(), if tp > 0.0 { format!("{}°C", tp.round() as i32) } else { String::new() },
             format!("{}", (v * 100.0).round() as i32), "%")
        }
        "disk" => {
            let v = crate::sysinfo::SysInfo::read().disk;
            (v, "hdd", t("диск").to_string(), t("корень").to_string(), format!("{}", (v * 100.0).round() as i32), "%")
        }
        "battery" => {
            let b = Battery::read();
            let v = b.percent() as f32 / 100.0;
            let sub = if !b.present() { t("нет батареи") } else if b.charging() { t("заряжается") } else { t("от батареи") };
            (v, if b.charging() { "bolt" } else { "battery_full" }, t("батарея").to_string(), sub.to_string(), format!("{}", b.percent()), "%")
        }
        "temp" => {
            let tp = crate::sysinfo::SysInfo::read().temp;
            ((tp / 100.0).clamp(0.0, 1.0), "thermo", t("температура").to_string(), String::new(), format!("{}", tp.round() as i32), "°")
        }
        _ => {
            let m = Memory::read();
            let v = m.percent() as f32 / 100.0;
            let sub = format!("{:.1} / {:.1} {}", gib(m.used_kib()), gib(m.total_kib()), t("ГБ"));
            (v, "ram", t("память").to_string(), sub, format!("{}", (v * 100.0).round() as i32), "%")
        }
    };
    let warn = v > 0.85 && metric != "battery";
    // плитки системы — вторым акцентом, чтобы стол не был одного цвета (docs/dev/DESIGN.md, раздел 9) / the system tiles in the second
    // accent, so the desktop isn't all one colour (docs/dev/DESIGN.md, section 9)
    let tint_rgba = if warn { th.danger } else { th.accent2 };
    let tint = tint_rgba.c();
    // кольцо — прежний вид, на выбор / the ring: the old look, by choice
    if opt_s(c.opts, "look", "graph") == "ring" {
        let wide = c.w > c.h * 1.5;
        let d = if wide { c.h } else { c.w.min(c.h) };
        let mut mid: Vec<Box<dyn Widget>> = Vec::new();
        if d > 90.0 {
            mid.push(Box::new(icon(glyph, d * 0.13, th.text_dim.c())));
        }
        mid.push(Box::new(bold(format!("{num}{unit}"), (d * 0.22).max(10.0), th.text.c())));
        let gauge = Rectangle::new().width(d).height(d).child(Stack::new(children![
            ring(th, d * 0.94, (d * 0.07).max(3.0), v, tint),
            Rectangle::new().width(d * 0.94).height(d * 0.94).align_child(Center, Center).child(fit(Column::new(mid).align(Center), d * 0.64, d * 0.56, 1.0)),
        ]));
        if !wide {
            return Box::new(Rectangle::new().width(c.w).height(c.h).align_child(Center, Center).child(gauge));
        }
        let tw = c.w - d - 12.0;
        let mut info: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para_b(name, (c.h * 0.22).clamp(10.0, 18.0), th.text.c(), tw, 2))];
        if !sub.is_empty() {
            info.push(Box::new(crate::ui::para(sub, (c.h * 0.17).clamp(9.0, 14.0), th.text_dim.c(), tw, 2)));
        }
        return Box::new(Row::new(children![gauge, gap(12.0, 1.0), Rectangle::new().width(tw).height(c.h).align_child(amane::Start, Center).child(Column::new(info).gap(2.0))]).align(Center));
    }
    // ── плитка с графиком, как в примере неко: значок слева сверху, надстрочник справа, большое число с маленькой единицей,
    //    подпись снизу, а под всем — история значения заливкой и тонкая полоса текущего ──
    // ── a tile with a graph, as in neko's example: an icon at the top left, an overline at the right, a big number with a
    //    small unit, a caption below, and under it all the value's history as a fill and a thin bar of the current one ──
    let u = c.w.min(c.h);
    let pad = (u * 0.09).clamp(6.0, 14.0);
    let (iw, ih) = (c.w - 2.0 * pad, c.h - 2.0 * pad);
    let hist = crate::deco::history(&format!("{}-{metric}", c.id), v, 40);
    let graph_h = c.h * 0.58;
    let radius = (c.corner - 4.0).max(6.0);
    let chip = (u * 0.2).clamp(16.0, 28.0);
    let over = (u * 0.075).clamp(7.0, 10.0);
    let head = Row::new(children![
        Rectangle::new().width(chip).height(chip).radius(amane::Round).fill(if warn { th.danger.a(0.18) } else { th.box2.c() }).align_child(Center, Center)
            .child(icon(glyph, chip * 0.5, if warn { tint } else { th.on_box2.c() })),
        gap(amane::Parent, 1.0),
        crate::deco::overline(&name, over, th.text_dim.c()),
    ]).width(iw).align(Center);
    let size = (c.h * 0.36).min(c.w * 0.3).max(12.0);
    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(head), Box::new(gap(1.0, amane::Parent))];
    col.push(Box::new(crate::deco::number(&num, unit, size, th.text.c(), th.text_dim.c())));
    if !sub.is_empty() && c.h > 90.0 {
        col.push(Box::new(label(sub, (u * 0.08).clamp(8.0, 11.0), th.text_dim.c())));
    }
    col.push(Box::new(gap(1.0, (u * 0.05).max(4.0))));
    // тонкая полоса текущего значения / a thin bar of the current value
    col.push(Box::new(Rectangle::new().width(iw).height(3.0).radius(amane::Full).fill(th.card_hi.c()).align_child(amane::Start, Center)
        .child(Rectangle::new().width((iw * v.clamp(0.0, 1.0)).max(3.0)).height(3.0).radius(amane::Full).fill(tint))));
    Box::new(Rectangle::new().width(c.w).height(c.h).radius(radius).clip().child(Stack::new(children![
        Rectangle::new().width(c.w).height(c.h).align_child(amane::Start, amane::End)
            .child(crate::deco::area(&hist, c.w, graph_h, tint_rgba.a(0.55), tint_rgba.a(0.12))),
        Rectangle::new().width(c.w).height(c.h).padding(pad).child(Column::new(col).width(iw).height(ih)),
    ])))
}

// ─── мини-консоль / mini console ───
// пишешь команду — она выполняется в своей папке, вывод копится выше; cd и clear понимает сама. Приглашение — просто «>»,
// а не в домашней папке — путь перед ним («~/Downloads >»). Кнопка-корзина стирает всё и возвращает в ~, квадрат —
// останавливает идущую команду. Это не терминал: программы, которые ждут ввода с клавиатуры (vim, top), тут не работают
// type a command and it runs in its folder, the output piles up above; cd and clear are handled by the widget itself. The prompt is
// just ">", and outside the home folder the path goes before it ("~/Downloads >"). The bin button wipes everything and goes back
// to ~, the square stops a running command. It's not a terminal: programs waiting for keyboard input (vim, top) don't work here
#[derive(Default)]
struct Console {
    cwd: PathBuf,
    lines: Vec<(String, u8)>, // 0 — вывод, 1 — команда, 2 — ошибка / 0 output, 1 command, 2 error
    running: Option<u32>,
    scroll: usize,
    // «cd -» — обратно / "cd -" goes back
    prev_cwd: Option<PathBuf>,
    // листание истории: на сколько шагов назад и что было набрано до него / history browsing: how many steps back and what was
    // typed before it
    hist: Option<usize>,
    draft: String,
    // варианты дополнения, когда их несколько / completion choices when there are several
    cands: Vec<String>,
}

// ─── история и дополнение (неко: «нет подсказок, истории и т. д.») / history and completion (neko: "no hints, no history") ───
// История общая для всех консолей и переживает перезапуск (~/.cache/prismshell/console-history). Подсказка — как в fish:
// последняя команда из истории, начинающаяся с набранного, серым после курсора; → или End принимают её. ↑/↓ листают
// историю (только подходящие под набранное начало), Tab дополняет команду (из PATH) или путь, при нескольких вариантах — общее
// начало и список под строкой. Ctrl+C останавливает команду (или бросает строку), Ctrl+L чистит экран, Esc стирает строку.
// The history is shared by every console and survives restarts. The suggestion works as in fish: the latest history entry
// starting with what's typed, grey after the cursor; → or End accept it. ↑/↓ browse the history (only entries matching the typed
// start), Tab completes a command (from PATH) or a path, with several choices the common start and a list under the line.
// Ctrl+C stops the command (or drops the line), Ctrl+L clears the screen, Esc wipes the line.
static HISTORY: Mutex<Option<Vec<String>>> = Mutex::new(None);
const HISTORY_MAX: usize = 1000;

fn history_file() -> PathBuf {
    home().join(".cache/prismshell/console-history")
}

fn with_history<R>(f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    let mut h = HISTORY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let list = h.get_or_insert_with(|| {
        std::fs::read_to_string(history_file()).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()
    });
    f(list)
}

fn remember(cmd: &str) {
    let cmd = cmd.trim();
    if cmd.is_empty() || cmd.contains('\n') {
        return;
    }
    let text = with_history(|h| {
        // повтор уезжает в конец, а не копится / a repeat moves to the end instead of piling up
        h.retain(|x| x != cmd);
        h.push(cmd.to_string());
        let n = h.len();
        if n > HISTORY_MAX {
            h.drain(..n - HISTORY_MAX);
        }
        h.join("\n") + "\n"
    });
    crate::sys::bg(move || {
        let f = history_file();
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = f.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &f);
        }
    });
}

// подсказка: последняя команда, начинающаяся с набранного / the suggestion: the latest command starting with what's typed
fn suggestion(typed: &str) -> Option<String> {
    if typed.trim().is_empty() {
        return None;
    }
    with_history(|h| h.iter().rev().find(|x| x.starts_with(typed) && x.len() > typed.len()).cloned())
}

// n-я с конца команда, подходящая под начало / the n-th matching command from the end
fn history_back(prefix: &str, n: usize) -> Option<String> {
    with_history(|h| {
        let mut seen: Vec<&String> = Vec::new();
        for x in h.iter().rev().filter(|x| x.starts_with(prefix) && x.as_str() != prefix) {
            if !seen.contains(&x) {
                seen.push(x);
            }
        }
        seen.get(n).map(|x| (*x).clone())
    })
}

// команды из PATH (раз в минуту заново) / commands from PATH (anew once a minute)
static COMMANDS: Mutex<Option<(std::time::Instant, Vec<String>)>> = Mutex::new(None);

fn commands() -> Vec<String> {
    let mut c = COMMANDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if c.as_ref().is_none_or(|(at, _)| at.elapsed().as_secs() > 60) {
        let mut all: Vec<String> = vec![String::from("cd"), String::from("clear")];
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                let Ok(rd) = std::fs::read_dir(dir) else { continue };
                for e in rd.flatten() {
                    use std::os::unix::fs::PermissionsExt;
                    if e.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                        && let Some(n) = e.file_name().to_str()
                    {
                        all.push(n.to_string());
                    }
                }
            }
        }
        all.sort();
        all.dedup();
        *c = Some((std::time::Instant::now(), all));
    }
    c.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
}

fn common_prefix(items: &[String]) -> String {
    let Some(first) = items.first() else { return String::new() };
    let mut end = first.len();
    for x in &items[1..] {
        end = end.min(first.bytes().zip(x.bytes()).take_while(|(a, b)| a == b).count());
    }
    while !first.is_char_boundary(end) {
        end -= 1;
    }
    first[..end].to_string()
}

// пробелы в путях — с «\» / spaces in paths get a "\"
fn escape(s: &str) -> String {
    s.replace(' ', "\\ ")
}

// дополнение последнего слова: новый текст и варианты (если их несколько) / completing the last word: the new text and the
// choices (when there are several)
fn complete(text: &str, cwd: &std::path::Path) -> (String, Vec<String>) {
    let cut = text.rfind(' ').map(|i| i + 1).unwrap_or(0);
    let (head, word) = text.split_at(cut);
    let first = head.trim().is_empty();
    let word_plain = word.replace("\\ ", " ");
    // команда — первое слово без «/» / a command: the first word without "/"
    if first && !word.contains('/') && !word.is_empty() {
        let found: Vec<String> = commands().into_iter().filter(|c| c.starts_with(word)).collect();
        return match found.len() {
            0 => (text.to_string(), Vec::new()),
            1 => (format!("{head}{} ", found[0]), Vec::new()),
            _ => {
                let p = common_prefix(&found);
                (format!("{head}{p}"), if p.len() > word.len() { Vec::new() } else { found })
            }
        };
    }
    // путь: папка и начало имени / a path: the folder and the start of the name
    let (dir_part, name) = match word_plain.rfind('/') {
        Some(i) => (&word_plain[..=i], &word_plain[i + 1..]),
        None => ("", word_plain.as_str()),
    };
    let dir = if let Some(r) = dir_part.strip_prefix("~/") { home().join(r) } else if dir_part == "~/" || dir_part.is_empty() {
        if dir_part.is_empty() { cwd.to_path_buf() } else { home() }
    } else if dir_part.starts_with('/') { PathBuf::from(dir_part) } else { cwd.join(dir_part) };
    let Ok(rd) = std::fs::read_dir(&dir) else { return (text.to_string(), Vec::new()) };
    let mut found: Vec<String> = rd.flatten().filter_map(|e| {
        let n = e.file_name().to_str()?.to_string();
        if !n.starts_with(name) || (n.starts_with('.') && !name.starts_with('.')) {
            return None;
        }
        Some(if e.path().is_dir() { format!("{n}/") } else { n })
    }).collect();
    found.sort();
    match found.len() {
        0 => (text.to_string(), Vec::new()),
        1 => {
            let n = &found[0];
            let tail = if n.ends_with('/') { "" } else { " " };
            (format!("{head}{}{}{tail}", escape(dir_part), escape(n)), Vec::new())
        }
        _ => {
            let p = common_prefix(&found);
            let text2 = format!("{head}{}{}", escape(dir_part), escape(&p));
            (text2, if p.len() > name.len() { Vec::new() } else { found })
        }
    }
}

// клавиши в строке ввода: true — забрали / keys in the input line: true means taken
// буква сочетания с Ctrl в латинице: при русской раскладке приходит «Cyrillic_tse» вместо «w» и т. п.
// the letter of a Ctrl chord in Latin: with the Russian layout "Cyrillic_tse" arrives instead of "w" and so on
fn chord_letter(key: &str) -> &str {
    match key {
        "Cyrillic_tse" => "w",
        "Cyrillic_yeru" => "s",
        "Cyrillic_ef" => "a",
        "Cyrillic_ve" => "d",
        "Cyrillic_es" => "c",
        "Cyrillic_de" => "l",
        other => other,
    }
}

fn console_key(id: &str, input_id: &'static str, k: amane::Key) -> bool {
    use amane::Key;
    let con = console_of(id);
    let text = TextInput::text(input_id);
    let chord = amane::last_chord();
    let ctrl = chord.as_ref().is_some_and(|c| c.ctrl);
    let poke = || crate::desk::poke();
    // Ctrl+W/S/A/D — стрелки, если так настроено (неко: «лень до стрелок тянуться») / Ctrl+W/S/A/D are the arrows if set so
    let k = if ctrl && k == Key::Other && crate::theme::setting_bool("wasdArrows", false) {
        match chord.as_ref().map(|c| chord_letter(&c.key)) {
            Some("w") => Key::Up,
            Some("s") => Key::Down,
            Some("a") => Key::Left,
            Some("d") => Key::Right,
            _ => k,
        }
    } else {
        k
    };
    // стрелки вбок, пришедшие из Ctrl+A/D, двигают курсор сами (поле их уже не увидит) / sideways arrows that came from Ctrl+A/D
    // move the cursor here (the input won't see them)
    let from_chord = ctrl && matches!(k, Key::Left | Key::Right);
    match k {
        Key::Up | Key::Down => {
            let mut g = con.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if g.hist.is_none() {
                g.draft = text.clone();
            }
            let next = match (k, g.hist) {
                (Key::Up, None) => Some(0),
                (Key::Up, Some(n)) => Some(n + 1),
                (_, Some(0)) | (_, None) => None,
                (_, Some(n)) => Some(n - 1),
            };
            let draft = g.draft.clone();
            match next {
                Some(n) => match history_back(&draft, n) {
                    Some(cmd) => {
                        g.hist = Some(n);
                        drop(g);
                        TextInput::set_text_at(input_id, &cmd, cmd.chars().count());
                    }
                    None => return true,
                },
                None => {
                    g.hist = None;
                    drop(g);
                    TextInput::set_text_at(input_id, &draft, draft.chars().count());
                }
            }
            poke();
            true
        }
        Key::Right | Key::End if TextInput::cursor(input_id) >= text.chars().count() => {
            let Some(s) = suggestion(&text) else { return from_chord };
            TextInput::set_text_at(input_id, &s, s.chars().count());
            poke();
            true
        }
        Key::Left | Key::Right if from_chord => {
            let cur = TextInput::cursor(input_id);
            let n = text.chars().count();
            let to = if k == Key::Left { cur.saturating_sub(1) } else { (cur + 1).min(n) };
            TextInput::set_text_at(input_id, &text, to);
            poke();
            true
        }
        Key::Tab => {
            let cwd = con.lock().map(|c| c.cwd.clone()).unwrap_or_else(|_| home());
            let (new, cands) = complete(&text, &cwd);
            if new != text {
                TextInput::set_text_at(input_id, &new, new.chars().count());
            }
            con.lock().map(|mut c| c.cands = cands.into_iter().take(60).collect()).ok();
            poke();
            true
        }
        Key::Escape if !text.is_empty() => {
            TextInput::set_text(input_id, "");
            con.lock().map(|mut c| { c.cands.clear(); c.hist = None; }).ok();
            poke();
            true
        }
        Key::Other if ctrl => match chord.as_ref().map(|c| chord_letter(&c.key)) {
            Some("c") => {
                let running = con.lock().map(|c| c.running).unwrap_or(None);
                if let Some(pid) = running {
                    stop(pid);
                } else {
                    let cwd = con.lock().map(|c| c.cwd.clone()).unwrap_or_else(|_| home());
                    push_line(&con, format!("{} {text}^C", prompt(&cwd)), 1);
                    TextInput::set_text(input_id, "");
                }
                poke();
                true
            }
            Some("l") => {
                con.lock().map(|mut c| { c.lines.clear(); c.scroll = 0; }).ok();
                poke();
                true
            }
            _ => false,
        },
        _ => {
            // любая правка — выход из листания и прочь список вариантов / any edit leaves browsing and drops the choices
            con.lock().map(|mut c| { c.hist = None; c.cands.clear(); }).ok();
            false
        }
    }
}

// остановить команду со всеми её потомками (у неё своя группа процессов) / stop a command with all its children (it has its own
// process group)
fn stop(pid: u32) {
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
}

// оболочка пользователя: fish/bash/zsh знают его функции и алиасы; иначе sh / the user's shell: fish/bash/zsh know their functions
// and aliases; otherwise sh
fn user_shell() -> String {
    let sh = std::env::var("SHELL").unwrap_or_default();
    let name = std::path::Path::new(&sh).file_name().and_then(|n| n.to_str()).unwrap_or("");
    if ["fish", "bash", "zsh"].contains(&name) && std::path::Path::new(&sh).is_file() { sh } else { String::from("sh") }
}

static CONSOLES: Mutex<Option<HashMap<String, StdArc<Mutex<Console>>>>> = Mutex::new(None);

fn console_of(id: &str) -> StdArc<Mutex<Console>> {
    let mut all = CONSOLES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    all.get_or_insert_with(HashMap::new).entry(id.to_string()).or_insert_with(|| {
        StdArc::new(Mutex::new(Console { cwd: home(), ..Console::default() }))
    }).clone()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| String::from("/")))
}

fn prompt(cwd: &std::path::Path) -> String {
    let h = home();
    if cwd == h {
        String::from(">")
    } else if let Ok(rest) = cwd.strip_prefix(&h) {
        format!("~/{} >", rest.display())
    } else {
        format!("{} >", cwd.display())
    }
}

fn push_line(con: &StdArc<Mutex<Console>>, text: String, kind: u8) {
    let mut c = con.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    c.lines.push((text, kind));
    let n = c.lines.len();
    if n > 600 {
        c.lines.drain(..n - 600);
    }
}

fn run_command(id: &str, cmd: &str) {
    let con = console_of(id);
    let cmd = cmd.trim().to_string();
    let cwd = con.lock().map(|c| c.cwd.clone()).unwrap_or_else(|_| home());
    push_line(&con, format!("{} {cmd}", prompt(&cwd)), 1);
    con.lock().map(|mut c| c.scroll = 0).ok();
    if cmd.is_empty() {
        return;
    }
    if cmd == "clear" {
        con.lock().map(|mut c| c.lines.clear()).ok();
        return;
    }
    remember(&cmd);
    if cmd == "cd" || cmd.starts_with("cd ") {
        let arg = cmd[2..].trim().replace("\\ ", " ");
        let arg = arg.trim_matches(|c| c == '"' || c == '\'');
        let prev = con.lock().ok().and_then(|c| c.prev_cwd.clone());
        let target = if arg.is_empty() || arg == "~" { home() } else if arg == "-" { prev.unwrap_or_else(|| cwd.clone()) }
            else if let Some(r) = arg.strip_prefix("~/") { home().join(r) } else { cwd.join(arg) };
        match std::fs::canonicalize(&target) {
            Ok(p) if p.is_dir() => { con.lock().map(|mut c| { c.prev_cwd = Some(c.cwd.clone()); c.cwd = p; }).ok(); }
            _ => push_line(&con, crate::l10n::vs(format!("cd: {}: {arg}", t("нет такой папки")),
                t("такой папки не существует. ты, наверное, что-то перепутал{а}.").to_string()), 2),
        }
        return;
    }
    if con.lock().map(|c| c.running.is_some()).unwrap_or(false) {
        push_line(&con, crate::l10n::v("сначала дождись или останови прошлую команду", "прошлая команда ещё идёт. подожди или останови её.").to_string(), 2);
        return;
    }
    // вывод и ошибки — в одну трубу, по порядку; своя группа процессов — «стоп» гасит и потомков
    // output and errors into one pipe, in order; its own process group, so "stop" takes the children down too
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        push_line(&con, std::io::Error::last_os_error().to_string(), 2);
        return;
    }
    use std::os::fd::FromRawFd;
    let (r, w) = unsafe { (std::os::fd::OwnedFd::from_raw_fd(fds[0]), std::os::fd::OwnedFd::from_raw_fd(fds[1])) };
    let w2 = match w.try_clone() {
        Ok(x) => x,
        Err(e) => {
            push_line(&con, e.to_string(), 2);
            return;
        }
    };
    let child = {
        use std::os::unix::process::CommandExt;
        let mut c = std::process::Command::new(user_shell());
        c.arg("-c").arg(&cmd).current_dir(&cwd).stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::from(w)).stderr(std::process::Stdio::from(w2))
            .env("TERM", "dumb").env("NO_COLOR", "1").process_group(0);
        c.spawn()
        // c уходит здесь — и с ним наши концы трубы на запись, иначе чтение не увидит конца / c goes here, and with it our
        // write ends of the pipe, otherwise reading never sees the end
    };
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            push_line(&con, e.to_string(), 2);
            return;
        }
    };
    con.lock().map(|mut c| c.running = Some(child.id())).ok();
    let out = Some(std::fs::File::from(r));
    let con2 = con.clone();
    std::thread::spawn(move || {
        if let Some(out) = out {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                // без цветовых кодов, если программа их всё же шлёт / without colour codes, if a program sends them anyway
                push_line(&con2, strip_ansi(&line), 0);
                crate::desk::poke();
            }
        }
        let status = child.wait();
        if let Ok(s) = status {
            if !s.success() {
                use std::os::unix::process::ExitStatusExt;
                let code = format!("[{}{}]", t("код "), s.code().map(|c| c.to_string()).unwrap_or_else(|| String::from("—")));
                // 127 — нет такой команды, 126 — не запускается, сигнал 15 — наш «стоп» (docs/dev/VOICE.md)
                // 127: no such command, 126: can't run, signal 15: our "stop" (docs/dev/VOICE.md)
                let line = match (s.code(), s.signal()) {
                    (Some(127), _) => crate::l10n::vs(code, t("такой команды нет. ты её придумал{а}.").to_string()),
                    (Some(126), _) => crate::l10n::vs(code.clone(), format!("{code} {}", t("это не запускается: нет права на запуск."))),
                    (None, Some(15)) => crate::l10n::vs(code, t("остановлено. ты сам{а} попросил{а}.").to_string()),
                    (None, Some(sig)) => format!("[{}{sig}]", t("сигнал ")),
                    _ => code,
                };
                push_line(&con2, line, 2);
            }
        }
        con2.lock().map(|mut c| c.running = None).ok();
        crate::desk::poke();
    });
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(ch) = it.next() {
        if ch == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for c in it.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

// блокнот (src/note.rs): «живой» — пишется на столе; «только чтение» — в правке стола пишется в панели настроек
// the notepad (src/note.rs): "live" is written on the desktop; "read only" is written in the options panel in edit mode
fn note(c: &Ctx) -> Box<dyn Widget> {
    let live = opt_s(c.opts, "mode", "live") != "read" && !c.editing;
    Box::new(crate::note::view(crate::note::Note { th: c.th, key: c.id.to_string(), id: c.id.to_string(), text: opt_s(c.opts, "text", ""),
        w: c.w, h: c.h, live, size: 13.0, highlight: opt_b(c.opts, "highlight", true), bleed: c.pad }))
}

// консоль как маленький терминал (неко, 14.12: «излишний минимализм бесит»): сверху — папка и кнопки, посередине — вывод
// моноширинным, команды выделены «❯» и отбиты от вывода, снизу — своё поле ввода таблеткой; варианты дополнения — над полем
// the console as a small terminal (neko, 14 Dec: "the excessive minimalism is annoying"): on top the folder and buttons, in the
// middle the output in the monospace, commands marked with "❯" and set apart from the output, at the bottom an input field of
// its own as a pill; completion choices above the field
fn console(c: &Ctx) -> Box<dyn Widget> {
    let th = c.th;
    let id = c.id.to_string();
    let con = console_of(&id);
    let (cwd, lines, running, scroll, cands) = {
        let g = con.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (g.cwd.clone(), g.lines.clone(), g.running, g.scroll, g.cands.clone())
    };
    let fs = 12.0;
    let input_id = crate::ui::id(format!("w-con-{id}"));
    let w = c.w;

    // ── шапка: значок, папка, «идёт…», стереть и стоп / the header: an icon, the folder, "running…", wipe and stop ──
    let head_h = 28.0;
    let con2 = con.clone();
    let mut btns: Vec<Box<dyn Widget>> = Vec::new();
    if let Some(pid) = running {
        btns.push(Box::new(Rectangle::new().width(crate::ui::text_width(t("идёт…"), 11.0) + 18.0).height(22.0).radius(11.0)
            .fill(th.accent.a(0.18)).align_child(Center, Center).child(label(t("идёт…"), 11.0, th.accent.c()))));
        btns.push(Box::new(gap(4.0, 1.0)));
        btns.push(Box::new(round_btn(th, c.hov, crate::ui::id(format!("w-{id}-stop")), "close", 26.0, false, move || stop(pid))));
    }
    btns.push(Box::new(round_btn(th, c.hov, crate::ui::id(format!("w-{id}-wipe")), "bin", 26.0, false, move || {
        let mut g = con2.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        g.lines.clear();
        g.cwd = home();
        g.scroll = 0;
        drop(g);
        crate::desk::poke();
    })));
    let btns_w: f32 = btns.iter().map(|b| size_of(b.as_ref()).0).sum();
    let place = prompt(&cwd).trim_end_matches(" >").trim_end_matches('>').trim().to_string();
    let place = if place.is_empty() { String::from("~") } else { place };
    let head = Row::new(vec![
        Box::new(Rectangle::new().width(22.0).height(22.0).radius(amane::Full).fill(th.accent.a(0.18)).align_child(Center, Center)
            .child(icon("code", 11.0, th.accent.c()))) as Box<dyn Widget>,
        Box::new(gap(8.0, 1.0)),
        Box::new(Rectangle::new().width((w - 30.0 - btns_w - 8.0).max(20.0)).height(head_h).align_child(amane::Start, Center)
            .child(crate::ui::para_mono(place, 11.0, th.text_dim.c(), (w - 30.0 - btns_w - 8.0).max(20.0), 1))),
        Box::new(Row::new(btns).align(Center)),
    ]).height(head_h).align(Center);

    // ── поле ввода / the input field ──
    let input_h = 34.0;
    let id2 = id.clone();
    let id3 = id.clone();
    let mark_w = 18.0;
    let fw = (w - 24.0 - mark_w - 6.0).max(20.0);
    let typed = TextInput::text(input_id);
    // подсказка из истории — серым сразу за набранным; поле пишет размером fs как есть — мерим так же
    // the history suggestion, grey right after what's typed; the field writes at fs as is, so measure the same way
    let in_text = |s: String| amane::Text::new(s).font(crate::theme::font()).size(fs).weight(crate::theme::base_weight());
    let typed_w = match in_text(typed.clone()).width() { amane::Size::Fixed(w) => w, _ => 0.0 };
    let ghost = suggestion(&typed).filter(|_| typed_w < fw - 24.0).map(|s| s[typed.len()..].to_string());
    let field = crate::qs::focus_if(TextInput::new(input_id), input_id).size(fs).color(th.text.c())
        .placeholder(if running.is_some() { t("идёт… Ctrl+C — стоп") } else { t("команда…   ↑ история · Tab дополнить") })
        .on_key(move |k| console_key(&id3, input_id, k))
        .on_change(|_| crate::desk::poke())
        .on_submit(move |s| {
            run_command(&id2, &s);
            TextInput::set_text(input_id, "");
            console_of(&id2).lock().map(|mut c| { c.hist = None; c.cands.clear(); }).ok();
            // фокус остаётся в консоли — можно сразу писать следующую команду / the focus stays in the console
            crate::qs::focus_once(input_id);
            crate::desk::poke();
        });
    let mut field_layers: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(fw).height(input_h).align_child(amane::Start, Center).child(field))];
    if let Some(g) = ghost {
        field_layers.push(Box::new(Rectangle::new().width(fw).height(input_h).translate(typed_w, 0.0).align_child(amane::Start, Center)
            .child(in_text(g).color(th.text_dim.a(0.55)))));
    }
    // пока набрана команда — поле подсвечено / while a command is typed the field is lit
    let focused = !typed.is_empty();
    let input = Rectangle::new().width(w).height(input_h).radius(amane::Own(input_h / 2.0))
        .fill(if focused { crate::parts::mix_color(th.surface_hi.c(), th.accent.c(), 0.08) } else { th.surface_hi.c() })
        .border(1.0, if focused { th.accent.a(0.5) } else { th.line.a(0.6) })
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            Rectangle::new().width(mark_w).height(input_h).align_child(amane::Start, Center).child(bold("❯", fs + 1.0, th.accent.c())),
            gap(6.0, 1.0),
            Rectangle::new().width(fw).height(input_h).child(amane::Stack::new(field_layers).width(fw).height(input_h)),
        ]).align(Center));

    // варианты дополнения — над полем, тускло / the completion choices above the field, dim
    let (cand_w, cand_h): (Option<Box<dyn Widget>>, f32) = if cands.is_empty() { (None, 0.0) } else {
        let p = crate::ui::para_mono(cands.join("  "), 11.0, th.text_dim.c(), w - 8.0, 3);
        let h = size_of(&p).1;
        (Some(Box::new(Rectangle::new().width(w).height(h + 6.0).padding(Padding { top: 0.0, right: 4.0, bottom: 6.0, left: 4.0 }).child(p))), h + 6.0)
    };

    // ── вывод / the output ──
    let out_h = (c.h - head_h - 8.0 - input_h - 8.0 - cand_h).max(16.0);
    let tw = w - 4.0;
    let mut items: Vec<(Box<dyn Widget>, f32)> = Vec::new();
    for (i, (text, kind)) in lines.iter().enumerate() {
        if *kind == 1 {
            // команда: «❯ текст», отбита сверху от прежнего вывода / a command: "❯ text", set apart from the output before it
            let cmd = text.split_once(' ').map(|(p, rest)| if p.ends_with('>') || p == ">" { rest.to_string() } else { text.clone() })
                .unwrap_or_else(|| text.clone());
            let cmd = text.rsplit_once("> ").map(|(_, r)| r.to_string()).unwrap_or(cmd);
            let top = if i == 0 { 0.0 } else { 8.0 };
            let p = crate::ui::para_mono(cmd, fs, th.text.c(), tw - mark_w, 0);
            let h = size_of(&p).1.max(fs * 1.4);
            items.push((Box::new(Rectangle::new().width(tw).height(h + top).padding(Padding { top, right: 0.0, bottom: 0.0, left: 0.0 })
                .child(Row::new(children![
                    Rectangle::new().width(mark_w).height(h).align_child(amane::Start, amane::Start).child(bold("❯", fs, th.accent.c())),
                    p,
                ]))), h + top));
        } else {
            let color = if *kind == 2 { th.danger.c() } else { th.text.a(0.86) };
            // вывод — моноширинным, чтобы столбцы стояли ровно / the output in the monospace, so the columns line up
            let p = crate::ui::para_mono(text.clone(), fs - 0.5, color, tw - mark_w, 0);
            let h = size_of(&p).1;
            items.push((Box::new(Rectangle::new().width(tw).height(h).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: mark_w }).child(p)), h));
        }
    }
    let empty = items.is_empty();
    let total_h: f32 = items.iter().map(|x| x.1).sum();
    let overflow = total_h > out_h;
    let n = items.len();
    let scroll = if overflow { scroll.min(n.saturating_sub(1)) } else { 0 };
    // с конца (минус прокрутка) назад, сколько влезет / from the end (minus the scroll) backwards, as much as fits
    let end = n - scroll;
    let mut begin = end;
    let mut used = 0.0;
    while begin > 0 && used + items[begin - 1].1 <= out_h {
        begin -= 1;
        used += items[begin].1;
    }
    let shown: Vec<Box<dyn Widget>> = items.into_iter().skip(begin).take(end - begin).map(|x| x.0).collect();
    let con3 = con.clone();
    let out = Rectangle::new().width(w).height(out_h).clip()
        .align_child(amane::Start, if overflow { amane::Align::End } else { amane::Align::Start })
        .on_scroll(move |s| {
            let k = crate::ui::steps("desk-console", s.y);
            if !overflow || k == 0 {
                return;
            }
            let mut g = con3.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            g.scroll = if k < 0 { (g.scroll + 3 * k.unsigned_abs() as usize).min(n.saturating_sub(1)) } else { g.scroll.saturating_sub(3 * k as usize) };
            drop(g);
            crate::desk::poke();
        });
    let out: Box<dyn Widget> = if empty {
        // пусто — подсказка, что тут можно / empty: a hint at what's possible here
        Box::new(out.align_child(Center, Center).child(Column::new(children![
            Rectangle::new().width(w).height(20.0).align_child(Center, Center).child(bold(t("консоль"), 13.0, th.text.c())),
            crate::ui::para_c(t("команды идут через твою оболочку — с её функциями и алиасами").to_string(), 11.0, th.text_dim.c(), (w - 24.0).max(40.0), 2),
        ]).gap(4.0)))
    } else {
        Box::new(out.child(Column::new(shown)))
    };
    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(head), Box::new(gap(1.0, 8.0)), out, Box::new(gap(1.0, 8.0))];
    if let Some(cw) = cand_w {
        col.push(cw);
    }
    col.push(Box::new(input));
    Box::new(Column::new(col).width(w).height(c.h))
}

#[cfg(test)]
mod console_tests {
    use super::*;

    #[test]
    fn completes_paths_and_lists_choices() {
        let d = std::env::temp_dir().join(format!("prism-con-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Downloads")).unwrap();
        std::fs::create_dir_all(d.join("Documents")).unwrap();
        std::fs::write(d.join("my notes.txt"), "").unwrap();
        std::fs::write(d.join(".hidden"), "").unwrap();
        // одно совпадение — папка целиком со «/» / one match: the whole folder with "/"
        assert_eq!(complete("ls Dow", &d).0, "ls Downloads/");
        // два — общее начало, а без продвижения — список / two: the common start, and with no progress the list
        let (t, c) = complete("ls Do", &d);
        assert_eq!(t, "ls Do");
        assert_eq!(c, vec!["Documents/".to_string(), "Downloads/".to_string()]);
        // пробел в имени экранируется, у файла в конце пробел / a space in the name is escaped, a file gets a trailing space
        assert_eq!(complete("cat my", &d).0, "cat my\\ notes.txt ");
        // скрытые — только если начали с точки / hidden ones only when the word starts with a dot
        assert!(complete("ls ", &d).1.iter().all(|x| !x.starts_with('.')));
        assert_eq!(complete("ls .hi", &d).0, "ls .hidden ");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn common_start() {
        assert_eq!(common_prefix(&["cargo".into(), "cargo-clippy".into(), "car".into()]), "car");
        assert_eq!(common_prefix(&["ёлка".into(), "ёж".into()]), "ё");
    }
}
