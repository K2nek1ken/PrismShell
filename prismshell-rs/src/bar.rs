// нижняя панель — как Bar.qml старого шелла, 1:1: лежит прямо на рамке экрана. Слева — кнопка меню (шестерёнка; в
// настройках launcherIcon — любой значок или путь к своей картинке), страницы точками в таблетке со значком режима,
// нагрузка (процессор · видеокарта · температура); в середине — окна; справа — трей, раскладка, батарея, звук,
// Bluetooth, сеть, часы, колокольчик. Размеры, цвета, скругления и анимации — из Tokens.qml / TagDots.qml / TaskApp.qml
// the bottom bar, 1:1 with the old shell's Bar.qml: it sits right on the screen frame. On the left: the menu button (a gear;
// launcherIcon in the settings takes any icon or a path to your own picture), the page dots in a pill with the layout icon,
// the load (CPU · GPU · temperature); in the middle the windows; on the right the tray, layout, battery, sound,
// Bluetooth, network, clock, bell. Sizes, colours, radii and animations come from Tokens.qml / TagDots.qml / TaskApp.qml

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

use amane::{
    Animation, Audio, Button, Canvas, Center, Color, Full, Image, Layer, LayerWindow, Monitor, Notifications,
    Padding, Parent, Path, Pointer, Rectangle, Row, Service, Shape, Stack, Vertical, Widget, Zone, children,
};

use crate::bt::{self, Bt};
use crate::l10n::t;
use crate::launcher;
use crate::menu;
use crate::net::{self, Net};
use crate::notif::NotifUi;
use crate::state::{Hover, Pop, Ui};
use crate::theme::{Colors, Theme};
use crate::tray::{self, Tray};
use crate::ui::{gap, icon, label, text_width};

// ─── часы / the clock ───
pub struct Clock {
    pub time: String,
}

impl Service for Clock {
    fn new() -> Self {
        Clock { time: now() }
    }
    fn interval() -> Duration {
        Duration::from_secs(1)
    }
    fn update(&mut self) -> bool {
        let n = now();
        if n == self.time {
            return false;
        }
        self.time = n;
        true
    }
}

// «HH : mm» с пробелами, как в старом шелле; 24/12 часов и секунды — из настроек
// "HH : mm" with spaces, as in the old shell; 24/12 hours and seconds from the settings
fn now() -> String {
    let (h24, secs) = crate::theme::clock_format();
    let f = match (h24, secs) {
        (true, false) => "%H : %M",
        (true, true) => "%H : %M : %S",
        (false, false) => "%-I : %M %p",
        (false, true) => "%-I : %M : %S %p",
    };
    chrono::Local::now().format(f).to_string()
}

// ─── токены (Tokens.qml) / tokens (Tokens.qml) ───
const GAP_S: f32 = 8.0;
const GAP_M: f32 = 12.0;
const GAP_L: f32 = 16.0;
const F_SMALL: f32 = 11.0;
const F_SMALLER: f32 = 12.0;
const F_NORMAL: f32 = 13.0;
const F_LARGER: f32 = 15.0;
const PILL_H: f32 = 34.0;
const BTN_H: f32 = 40.0;
const TASK_W: f32 = 46.0;

// ─── состояние анимаций панели / the bar's animation state ───

struct DotsAnim {
    prev: i64,
    cur: i64,
    k: Animation,
}

thread_local! {
    // переезд активной точки: старая сжимается, новая растёт (fastSpatial, с лёгким перелётом)
    // the active dot moving: the old one shrinks, the new one grows (fastSpatial, with a slight overshoot)
    static DOTS: RefCell<HashMap<String, DotsAnim>> = RefCell::new(HashMap::new());
    // «на странице есть окна» по каждой странице каждого монитора — фигура вырастает из точки плавно
    // "the page has windows" for each page of each monitor: the shape grows out of the dot smoothly
    static BUSY_K: RefCell<HashMap<(String, i64), Animation>> = RefCell::new(HashMap::new());
    // трей: раскрытие (slowSpatial) / the tray: opening (slowSpatial)
    static TRAY_O: RefCell<Animation> = RefCell::new(crate::motion::slow_spatial(0.0));
    // кнопка меню: скругление 17 → 12 при открытии / the menu button: radius 17 → 12 when open
    static MENU_K: RefCell<Animation> = RefCell::new(crate::motion::fast_spatial(0.0));
    // что последним писали в файл точек — чтобы не писать каждый кадр / what we last wrote to the dots file, not to write every frame
    static DOTS_FILE: RefCell<String> = const { RefCell::new(String::new()) };
    // «страница:режим» с прошлого кадра — для всплывашки о смене режима / last frame's "page:layout", for the layout-change popup
    static LAST_LAYOUT: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    // где указатель над панелью — меню панели открывается под ним / where the pointer is over the bar: its menu opens there
    static POINTER_X: Cell<f32> = const { Cell::new(0.0) };
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

// ─── режимы страниц (как layoutNames в Bar.qml) / page layouts (as layoutNames in Bar.qml) ───
fn layout_info(sym: &str) -> (&'static str, &'static str) {
    match sym {
        "S" => ("лента", "l_scroller"),
        "VS" => ("стопка", "l_stack"),
        "F" => ("сетка", "l_grid"),
        "T" => ("мастер + стек", "l_tile"),
        "DW" => ("спираль", "l_grid"),
        "M" => ("монокль", "fullscreen"),
        "G" => ("грид", "l_grid"),
        "FL" => ("плавающий", "l_float"),
        _ => ("", "l_grid"),
    }
}

// где на экране точки страниц — для mango: окно, которое тащат (Ctrl+Super+ЛКМ) и отпускают над точкой, переезжает туда.
// Формат тот же, что у старого шелла: «N x y w h» построчно
// where the page dots are on screen, for mango: a window dragged (Ctrl+Super+left-drag) and dropped over a dot moves there.
// The same format as the old shell's: "N x y w h" per line
fn publish_dots(lines: String) {
    let changed = DOTS_FILE.with(|f| {
        let mut f = f.borrow_mut();
        if *f == lines {
            false
        } else {
            *f = lines.clone();
            true
        }
    });
    if changed {
        // имя файла читает патч mango: старый — nyash-*, перенесённый на 0.19 — prism-*
        // the patched mango reads this name: the old patch nyash-*, the one ported to 0.19 prism-*
        let _ = std::fs::write(runtime_file(page_file("pagedots")), lines);
    }
}

fn page_file(what: &str) -> String {
    if crate::mangodialect::installed().prism { format!("prism-{what}") } else { format!("nyash-{what}") }
}

fn runtime_file(name: impl AsRef<str>) -> String {
    let name = name.as_ref();
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
    format!("{dir}/{name}")
}

// над какой точкой сейчас несут окно (mango пишет номер; 0 — ни над какой)
// which dot a window is carried over right now (mango writes the number; 0 means none)
fn drop_page() -> i64 {
    std::fs::read_to_string(runtime_file(page_file("pagehover"))).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

// подложка со «слоем состояния» (StateLayer): при наведении поверх ложится цвет текста на 8 %
// a backing with a "state layer" (StateLayer): on hover the text colour lies on top at 8 %
fn layered(c: &Colors, id: &'static str, hovered: bool, w: f32, h: f32, radius: f32, fill: Color, child: impl Widget + 'static) -> Rectangle {
    let over = if hovered { c.text.a(0.08) } else { Color::TRANSPARENT };
    Rectangle::new().width(w).height(h).radius(radius).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .child(Rectangle::new().width(w).height(h).radius(radius).fill(over).align_child(Center, Center).child(child))
}

// ширина таблетки-группы (Group): отступы по 12 / a pill group's (Group) width: 12 padding each side
fn group_w(inner: f32) -> f32 {
    inner + GAP_M * 2.0
}

fn glyph_w(name: &str, size: f32) -> f32 {
    crate::ui::icon_side(name, size)
}

// кнопка системного значка (SysBtn): ширина = ряд + 24, значок 22, подпись 12 через 6
// a system icon button (SysBtn): width = the row + 24, a 22 icon, a 12 label 6 apart
fn sys_w(glyph: &str, text: &str) -> f32 {
    let lw = if text.is_empty() { 0.0 } else { 6.0 + text_width(text, F_SMALLER) };
    glyph_w(glyph, 22.0) + lw + 24.0
}

fn sys_inner(c: &Colors, glyph: &str, text: &str, color: Color) -> Row {
    let mut row: Vec<Box<dyn Widget>> = vec![Box::new(icon(glyph, 22.0, color))];
    if !text.is_empty() {
        row.push(Box::new(label(text.to_string(), F_SMALLER, c.text.c())));
    }
    Row::new(row).gap(6.0).align(Center)
}

// колокольчик; непрочитанные — кружок справа сверху, как на рисунке неко: приглушённый тон акцента в тонком кольце цвета
// подложки, чтобы не сливался с колокольчиком / the bell; unread ones put a dot at the top right, as in neko's drawing: a muted
// accent tone in a thin ring of the backing's colour so it doesn't merge with the bell
fn bell_inner(c: &Colors, glyph: &str, color: Color, unread: bool, backing: Color) -> Row {
    let s = 22.0;
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(icon(glyph, s, color))];
    if unread {
        let (d, ring) = (8.0, 1.5);
        layers.push(Box::new(Rectangle::new().width(s).height(s)
            .padding(Padding { top: 1.0, right: 0.0, bottom: 0.0, left: s - d - ring })
            .child(Rectangle::new().width(d + 2.0 * ring).height(d + 2.0 * ring).radius(amane::Own(d / 2.0 + ring)).fill(backing)
                .align_child(Center, Center)
                .child(Rectangle::new().width(d).height(d).radius(amane::Own(d / 2.0)).fill(crate::theme::tone_of(c.accent, 0.5, 0.45))))));
    }
    Row::new(vec![Box::new(Rectangle::new().width(s).height(s).child(Stack::new(layers))) as Box<dyn Widget>]).align(Center)
}

// значок VPN: стрелка Material 3, повёрнутая вверх-вправо, — «трафик уходит в туннель» / the VPN glyph: a Material 3 arrow
// turned up and to the right, "the traffic leaves through a tunnel"
fn vpn_arrow(color: Color) -> Rectangle {
    let d = 22.0;
    let path = crate::shapes::path(crate::shapes::M3::Arrow, d / 2.0, d / 2.0, d * 0.44, 45.0);
    Rectangle::new().width(d).height(d)
        .child(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(path, color)) as Box<dyn amane::Shape>]))
}

// SysBtn: подложка frame_hi (задняя зона — темнее виджетов, docs/dev/DESIGN.md, раздел 9), tonalHi — пока открыт её менеджер
// SysBtn: a frame_hi backing (the back zone, darker than the widgets, docs/dev/DESIGN.md, section 9), tonalHi while its manager is open
fn sys_btn(c: &Colors, id: &'static str, hovered: bool, hot: bool, w: f32, child: impl Widget + 'static,
           on_click: impl Fn(Button) + 'static) -> Rectangle {
    layered(c, id, hovered, w, BTN_H, BTN_H / 2.0, if hot { c.tonal_hi() } else { c.frame_hi.c() }, child).on_click(on_click)
}

// клик по приложению на панели задач (как TaskApp.qml): не запущено — запустить; в фокусе и окон несколько —
// оставить одно; в фокусе — свернуть; иначе — показать
// a click on a taskbar app (as TaskApp.qml): not running, launch; focused with several windows, keep one; focused, minimise;
// otherwise show
fn task_primary(appid: &str, wins: &[crate::mango::Client]) {
    if wins.is_empty() {
        // второй клик, пока окно ещё не появилось, — не второй запуск / a second click before the window shows isn't a second launch
        thread_local! {
            static LAST: std::cell::RefCell<Option<(String, std::time::Instant)>> = const { std::cell::RefCell::new(None) };
        }
        let again = LAST.with(|l| matches!(&*l.borrow(), Some((a, at)) if a == appid && at.elapsed() < std::time::Duration::from_secs(3)));
        if again {
            crate::toast::already();
            return;
        }
        LAST.with(|l| *l.borrow_mut() = Some((appid.to_string(), std::time::Instant::now())));
        crate::objects::launch_app(appid);
        return;
    }
    let shown: Vec<&crate::mango::Client> = wins.iter().filter(|c| !c.minimized).collect();
    let active = wins.iter().any(|c| c.focused && !c.minimized);
    if active && shown.len() > 1 {
        let keep = shown.iter().find(|c| c.focused).map(|c| c.id).unwrap_or(shown[0].id);
        for c in &shown {
            if c.id != keep {
                crate::mango::minimize(c.id);
            }
        }
        crate::mango::focus(keep);
    } else if active {
        for c in &shown {
            crate::mango::minimize(c.id);
        }
    } else {
        crate::mango::focus(wins[0].id);
    }
}

// своя картинка вместо значка меню? / your own picture instead of the menu icon?
fn is_picture(s: &str) -> bool {
    let l = s.to_lowercase();
    ["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp"].iter().any(|e| l.ends_with(&format!(".{e}")))
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    crate::ui::set_screen(monitor.width as f32, monitor.height as f32);
    let th = Theme::read();
    let c = th.clone_colors();
    let accent2 = crate::theme::accent2(&th);
    let launcher_icon = th.s("launcherIcon");
    let order: Vec<String> = th.settings.get("trayOrder").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_else(|| ["tray", "kb", "battery", "audio", "bt", "wifi", "vpn", "clock", "notifs"].iter().map(|s| s.to_string()).collect());
    let hidden: Vec<String> = th.settings.get("trayHidden").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let bar_h = th.bar_h;
    let (th_r, th_ft) = (th.frame_r, th.frame_t);
    // по умолчанию — всегда цифры: таблетка, которая то сжимается в значок, то раскрывается, выглядела как «не единой ширины и
    // постоянно исчезает» (неко) / numbers all the time by default: a pill that shrank to an icon and opened up again looked
    // like "not one width and always vanishing" (neko)
    let load_mode = { let m = th.s("barLoad"); if m == "busy" || m == "off" { m } else { String::from("always") } };
    let vpn_on = th.b("vpnEnabled", true);
    let bat_percent = th.b("barBatteryPercent", true);
    let net_speed = th.b("barNetSpeed", false);
    // фигуры страниц: «vary» — у каждой своя, иначе — одна выбранная на всех / the pages' shapes: "vary" gives each its own,
    // otherwise one chosen shape for all
    let page_mode = { let x = th.s("pageShape"); if x.is_empty() { String::from("vary") } else { x } };
    // форма значков панели задач — та же, что в меню приложений / the taskbar's icon shape, the same as the app menu's
    let icon_plate = crate::iconshape::current(&th).map(|sh| (sh, crate::iconshape::plate(&th)));
    drop(th);
    let hov = Hover::read();
    let audio = Audio::read();
    // Power раньше Battery (порядок блокировок) и держит сервис питания живым; звук — чтобы его меню было полным сразу
    // Power before Battery (lock order) and keeps the power service alive; sound, so its menu is complete right away
    let _pw = crate::power::Power::read();
    let _snd = crate::sound::Sound::read();
    let (bat_present, bat_pct, bat_charging, _) = crate::power::battery_now();
    let (pop, launcher_open, tray_open) = {
        let ui = Ui::read();
        (if ui.pop_monitor.is_empty() || ui.pop_monitor == monitor.name { ui.pop } else { None }, ui.launcher, ui.tray_open)
    };
    let clock = Clock::read().time.clone();
    let sw = monitor.width as f32;
    let sh = monitor.height as f32;
    let mon = monitor.name.clone();
    // широкий экран: панель — «отросток» шириной bw по центру, слева от неё ox пустоты (wide_span) / an ultrawide screen: the bar
    // is an "outgrowth" bw wide in the middle, with ox of empty room to its left (wide_span)
    let wide = wide_span(sw, sh);
    let (ox, bw) = wide.unwrap_or((0.0, sw));

    // ═══ слева / left ═══
    let mut left: Vec<Box<dyn Widget>> = Vec::new();
    let mut lx = ox + GAP_M; // левый край следующего элемента на экране / the next element's left edge on screen

    // кнопка меню: 34×34, круг → скругление 12 при открытии, tonal → accent
    // the menu button: 34×34, a circle → radius 12 when open, tonal → accent
    {
        let k = MENU_K.with(|a| {
            let mut a = a.borrow_mut();
            a.to(if launcher_open { 1.0 } else { 0.0 });
            a.value()
        });
        let radius = lerp(17.0, 12.0, k);
        let fill = if launcher_open { c.accent.c() } else { c.tonal() };
        let pic = is_picture(&launcher_icon) && std::path::Path::new(&launcher_icon).exists();
        let inner: Box<dyn Widget> = if pic {
            // своя картинка во всю кнопку (гифка пока показывает первый кадр) / your own picture fills the button (a GIF shows its first frame for now)
            Box::new(Rectangle::new().width(34.0).height(34.0).radius(radius).clip().fill(crate::ui::small_cover(crate::wallpaper::moving(&launcher_icon), 34.0, 34.0)))
        } else {
            let col = if launcher_open { c.on_accent.c() } else { c.accent.c() };
            if launcher_icon.is_empty() {
                // шестерёнка по рисунку неко — ~84 % кнопки, а не мелкий значок посередине / the gear after neko's drawing:
                // ~84 % of the button, not a small icon in the middle
                let side = (34.0 * 624.0 / 742.0_f32).round();
                Box::new(amane::SvgIcon::new(crate::icons::get("start_gear"), side).color(col))
            } else {
                Box::new(icon(&launcher_icon, 15.0, col))
            }
        };
        left.push(Box::new(layered(&c, "bar-menu", hov.is("bar-menu"), 34.0, 34.0, radius, fill, Row::new(vec![inner]))
            .on_click(|_| launcher::toggle())));
        lx += 34.0 + GAP_M;
    }

    // страницы: таблетка с точками и значком режима / pages: a pill with the dots and the layout icon
    {
        let mut tags: Vec<crate::mango::Tag> = crate::mango::Mango::read().tags.get(&monitor.name).cloned().unwrap_or_default();
        if tags.is_empty() {
            // mango ещё не ответил — рисуем девять пустых, чтобы панель не прыгала / mango hasn't answered yet: nine empty ones, so the bar doesn't jump
            tags = demo_pages().unwrap_or_else(|| (1..=9).map(|i| crate::mango::Tag { index: i, active: i == 1, ..Default::default() }).collect());
        }
        let n = tags.len();
        let kscale = if n > 9 { (9.0 / n as f32).max(0.55) } else { 1.0 };
        let spacing = if n > 12 { 3.0 } else { 6.0 };
        let active = tags.iter().find(|t| t.active).map(|t| t.index).unwrap_or(1);
        let layout_sym = tags.iter().find(|t| t.active).map(|t| t.layout.clone()).unwrap_or_default();
        let dropping = drop_page();
        let (kk, prev) = DOTS.with(|d| {
            let mut d = d.borrow_mut();
            let e = d.entry(monitor.name.clone())
                .or_insert_with(|| DotsAnim { prev: active, cur: active, k: crate::motion::fast_spatial(1.0) });
            if e.cur != active {
                e.prev = e.cur;
                e.cur = active;
                e.k = crate::motion::fast_spatial(0.0);
                e.k.to(1.0);
            }
            (e.k.value(), e.prev)
        });
        // точки страниц как символы пароля на блокировке (неко): у каждой страницы своя фигура — чем дальше от начала, тем
        // меньше углов, предпоследняя — пилюля, последняя — круг (дальше — обратно); фигуру видно, только пока ты на этой
        // странице или пока на ней есть окна, иначе она сжимается в точку. Текущая — крупнее и акцентом
        // the page dots like password characters on the lock screen (neko): each page has its own shape, fewer corners the
        // farther from the start, the second-to-last a pill, the last a circle (then back again); the shape shows only while
        // you're on that page or while it has windows, otherwise it shrinks into a dot. The current one is bigger, in the accent
        // ряд точек почти во всю высоту таблетки: текущая ~0.93 ряда, с окнами ~0.72, точка ~0.27 (по рисунку неко)
        // the dots' row almost the pill's full height: the current one ~0.93 of it, with windows ~0.72, a dot ~0.27 (after
        // neko's drawing)
        let hd = PILL_H - 4.0;
        let unit = hd * kscale.max(0.75);
        // не текущие с окнами — ~0.56 (неко: «если нынешний масштаб за 90 %, нужно где-то 70 %») / the non-current ones
        // with windows ~0.56 (neko: "if the current scale is 90 %, make it about 70 %")
        // по новому рисунку неко: фигуры с окнами — ~0.56 ряда, текущая лишь чуть крупнее (~0.64) и отличается цветом, а не
        // размером / after neko's new drawing: shapes with windows are ~0.56 of the row, the current one only a little bigger
        // (~0.64), told apart by colour rather than size
        let (dot_d, busy_d, cur_d) = ((unit * 0.27).round(), (unit * 0.56).round(), (unit * 0.64).round());
        let dot_y = sh - bar_h + (bar_h - hd) / 2.0;
        let mut dots: Vec<Box<dyn Widget>> = Vec::new();
        let mut dx = lx + GAP_M;
        let mut lines = String::new();
        let mut dots_w = 0.0;
        for (i, tg) in tags.iter().enumerate() {
            // насколько точка «текущая», 0…1 (с перелётом) / how "current" the dot is, 0…1 (with overshoot)
            let a = if tg.index == active { kk } else if tg.index == prev && prev != active { 1.0 - kk } else { 0.0 };
            // насколько на странице «есть окна» — тоже плавно: фигура вырастает из точки и сжимается обратно
            // how much the page "has windows", smoothly too: the shape grows out of the dot and shrinks back
            let b = BUSY_K.with(|m| {
                let mut m = m.borrow_mut();
                let e = m.entry((monitor.name.clone(), tg.index)).or_insert_with(|| crate::motion::fast_spatial(if tg.clients > 0 || tg.urgent { 1.0 } else { 0.0 }));
                e.to(if tg.clients > 0 || tg.urgent { 1.0 } else { 0.0 });
                e.value()
            });
            let shown = a.max(b).clamp(0.0, 1.2);
            let here = dropping == tg.index;
            let (shape, turn) = page_shape(tg.index, &page_mode);
            // фигуры одной «массы»: круг того же радиуса, что и звезда, кажется крупнее — его чуть уменьшаем, звезду чуть
            // увеличиваем; точку не трогаем / shapes of one "mass": a circle of the same radius as a star looks bigger, so it
            // shrinks a little and the star grows a little; a dot stays as is
            // круг на текущей странице — кольцо с точкой внутри и без уменьшения: «по объёму он как печеньки, но на глаз
            // иначе» (неко) / the circle on the current page is a ring with a dot inside and isn't shrunk: "by volume it's
            // like the cookies, but not to the eye" (neko)
            let round = shape == crate::shapes::M3::Circle;
            let opt = if round { lerp(optical(shape), 1.04, a.clamp(0.0, 1.0)) } else { optical(shape) };
            let size = (lerp(lerp(dot_d, busy_d, b), cur_d, a) * lerp(1.0, opt, a.max(b).clamp(0.0, 1.0))).max(1.0);
            let cell_w = if here { hd } else { (size + 5.0).max((12.0 * kscale).round()) };
            // не текущие — того же цвета, что точки: фигура лишь говорит «тут есть окна», выделяться ей незачем (неко, 19.11)
            // the non-current ones share the dots' colour: the shape only says "there are windows here", it needn't stand out
            // (neko, 19 Nov)
            let color = if tg.urgent { c.danger.c() } else if a > 0.5 { c.accent.c() } else { c.text_dim.c() };
            let alpha = lerp(0.5, 1.0, a.clamp(0.0, 1.0));
            let idx = tg.index;
            let from_right = sw - (dx + cell_w / 2.0);
            lines.push_str(&format!("{} {} {} {} {}\n", idx, dx.round(), dot_y.round(), cell_w.round(), hd.round()));
            // пока фигура мала, она ещё круглая — точка перетекает в фигуру / while the shape is small it's still round: the dot
            // flows into the shape
            let path = crate::iconshape::toward_circle_turned(shape, cell_w / 2.0, hd / 2.0, size / 2.0, 1.0 - shown.min(1.0), turn);
            let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(cell_w).height(hd).opacity(alpha)
                .child(Canvas::new().width(cell_w).height(hd).shapes(vec![Box::new(amane::Shape::fill(path, color)) as Box<dyn amane::Shape>])))];
            if round && a > 0.02 {
                let hole = (size * 0.37 * a.clamp(0.0, 1.0)).round();
                layers.push(Box::new(Rectangle::new().width(cell_w).height(hd).align_child(Center, Center)
                    .child(Rectangle::new().width(hole).height(hole).radius(amane::Own(hole / 2.0)).fill(c.frame_hi.c()))));
            }
            if here {
                // сюда несут окно — кольцо-приглашение / a window is being carried here: an inviting ring
                layers.push(Box::new(Rectangle::new().width(cell_w).height(hd).align_child(Center, Center)
                    .child(Rectangle::new().width(hd).height(hd).radius(amane::Round).border(2.0, c.accent.c()))));
            }
            let mon_d = mon.clone();
            dots.push(Box::new(Rectangle::new().width(cell_w).height(hd).cursor(Pointer)
                .on_click(move |b| match b {
                    Button::Right => crate::objects::page(&mon_d, idx, from_right),
                    _ => crate::mango::view_tag(idx),
                })
                .child(Stack::new(layers))));
            dx += cell_w + spacing;
            dots_w += cell_w + if i + 1 < n { spacing } else { 0.0 };
        }
        publish_dots(lines);
        let (_, lay_glyph) = layout_info(&layout_sym);
        let gw = group_w(dots_w + GAP_S + glyph_w(lay_glyph, 13.0));
        // сменился режим на той же странице — всплывашка «режим: …» / the layout changed on the same page: a "layout: …" popup
        LAST_LAYOUT.with(|m| {
            let mut m = m.borrow_mut();
            let key = format!("{active}:{layout_sym}");
            if let Some(prev) = m.get(&monitor.name) {
                if prev.split(':').next() == Some(&active.to_string()) && *prev != key && !layout_sym.is_empty() {
                    let (name, glyph) = layout_info(&layout_sym);
                    let mut lt = LayoutToast::write();
                    lt.monitor = monitor.name.clone();
                    lt.glyph = glyph;
                    lt.name = name;
                    lt.center = lx + gw / 2.0;
                    lt.until = Some(std::time::Instant::now() + Duration::from_millis(1400));
                }
            }
            m.insert(monitor.name.clone(), key);
        });
        let idx_all: Vec<i64> = tags.iter().map(|t| t.index).collect();
        left.push(Box::new(Rectangle::new().width(gw).height(PILL_H).radius(PILL_H / 2.0).fill(c.frame_hi.c())
            .align_child(Center, Center)
            // колесо — листать страницы по кругу / the wheel flips the pages round
            .on_scroll(move |s| {
                let n = crate::ui::steps("bar-tags", s.y);
                if idx_all.is_empty() || n == 0 {
                    return;
                }
                let i = idx_all.iter().position(|x| *x == active).unwrap_or(0);
                let j = if n > 0 { (i + 1) % idx_all.len() } else { (i + idx_all.len() - 1) % idx_all.len() };
                crate::mango::view_tag(idx_all[j]);
            })
            .child(Row::new(children![
                Row::new(dots).gap(spacing).align(Center),
                gap(GAP_S, 1.0),
                icon(lay_glyph, 13.0, c.accent.c()),
            ]).align(Center))));
        lx += gw + GAP_M;
    }

    // нагрузка: процессор · видеокарта · температура; цифры шириной под «100%», чтобы таблетка не дёргалась.
    // По умолчанию (barLoad = busy) цифры молчат, пока всё спокойно: на панели только значок, щелчок — монитор системы.
    // Нагрузка выросла (ЦП > 75%, видеокарта > 85%, > 80°) — таблетка раскрывается и держится, пока не станет заметно
    // тише (запас, чтобы не мигала на границе). always — цифры всегда, off — ни значка, ни цифр
    // the load: CPU · GPU · temperature; the numbers are as wide as "100%" so the pill doesn't twitch.
    // By default (barLoad = busy) the numbers keep quiet while all is calm: the bar shows only an icon, a click opens the
    // system monitor. When the load rises (CPU > 75%, GPU > 85%, > 80°) the pill opens up and stays until it's clearly
    // quieter (a margin so it doesn't blink at the edge). always: numbers all the time, off: neither icon nor numbers
    if load_mode != "off" {
        let (cpu, gpu, temp) = {
            let si = crate::sysinfo::SysInfo::read();
            (amane::Cpu::read().percent() as f32 / 100.0, si.gpu, si.temp)
        };
        thread_local! {
            static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        let busy = BUSY.with(|b| {
            let was = b.get();
            let now = if was { cpu > 0.6 || gpu > 0.7 || temp > 72.0 } else { cpu > 0.75 || gpu > 0.85 || temp > 80.0 };
            b.set(now);
            now
        });
        let full = load_mode == "always" || busy;
        let (gw, row): (f32, Box<dyn Widget>) = if full {
            let num_w = text_width("100%", F_SMALLER);
            let num = |s: String, col: Color| Rectangle::new().width(num_w).height(PILL_H).align_child(amane::End, Center).child(label(s, F_SMALLER, col));
            let inner_w = glyph_w("memory", 13.0) + num_w + text_width("GPU", F_SMALL) + num_w + glyph_w("thermo", 13.0) + num_w + GAP_S * 5.0;
            (group_w(inner_w), Box::new(Row::new(children![
                icon("memory", 13.0, c.accent.c()),
                num(format!("{}%", (cpu * 100.0).round() as i32), if cpu > 0.85 { c.danger.c() } else { c.text.c() }),
                label("GPU", F_SMALL, c.text_dim.c()),
                num(format!("{}%", (gpu * 100.0).round() as i32), c.text.c()),
                thermo_icon(13.0, accent2, crate::theme::tone_of(c.accent2, 0.42, 0.35)),
                num(format!("{}°", temp.round() as i32), if temp > 85.0 { c.danger.c() } else { c.text.c() }),
            ]).gap(GAP_S).align(Center)))
        } else {
            (PILL_H, Box::new(icon("memory", 13.0, c.text_dim.c())))
        };
        // центр — монитор системы вырастает прямо над ним / the centre: the system monitor grows right above it
        crate::sysmon::set_anchor(&monitor.name, lx + gw / 2.0);
        let mon_s = monitor.name.clone();
        left.push(Box::new(layered(&c, "bar-stats", hov.is("bar-stats"), gw, PILL_H, PILL_H / 2.0, c.frame_hi.c(), row)
            .on_click(move |_| crate::sysmon::toggle_on(&mon_s))));
        lx += gw;
    }
    let left_w = lx;

    // ═══ справа: порядок — из настроек (trayOrder), спрятанные — trayHidden ═══
    // ═══ right: the order comes from the settings (trayOrder), hidden ones from trayHidden ═══
    let mut slots: Vec<Slot> = Vec::new();
    for key in order.iter().filter(|k| !hidden.contains(k)) {
        match key.as_str() {
            "tray" => {
                let items = Tray::read().items.clone();
                if items.is_empty() {
                    continue;
                }
                let o = TRAY_O.with(|a| {
                    let mut a = a.borrow_mut();
                    a.to(if tray_open { 1.0 } else { 0.0 });
                    a.value()
                });
                let row_w = items.len() as f32 * 34.0 + items.len().saturating_sub(1) as f32 * 2.0;
                let full_w = o.max(0.0) * (row_w + 6.0) + 40.0;
                let c2 = c.clone();
                let hv_arrow = hov.is("bar-tray-arrow");
                let hov_items: Vec<bool> = (0..items.len()).map(|i| hov.is(crate::ui::id(format!("bar-tray-{i}")))).collect();
                slots.push(Slot::new(full_w, move |center| {
                    // правый край ряда значков — сразу левее стрелки / the icon row's right edge is just left of the arrow
                    let row_right = center - full_w / 2.0 + 40.0;
                    let mut row: Vec<Box<dyn Widget>> = Vec::new();
                    for (i, item) in items.iter().enumerate() {
                        let from_right = row_right + (items.len() - 1 - i) as f32 * 36.0 + 17.0;
                        let (it, it2) = (item.clone(), item.clone());
                        let id = crate::ui::id(format!("bar-tray-{i}"));
                        // своего значка нет — дискета с подписью (имя программы в трее, иначе её адрес на шине)
                        // no icon of its own: a floppy with a label (the program's tray name, else its bus address)
                        let pic = match &item.icon {
                            Some(p) => Rectangle::new().width(22.0).height(22.0).fill(Image::contain(p.clone())),
                            None => crate::floppy::floppy(if item.title.is_empty() { &item.key } else { &item.title }, 22.0),
                        };
                        row.push(Box::new(Rectangle::new().width(34.0).height(34.0).radius(17.0)
                            .fill(if hov_items[i] { c2.text.a(0.08) } else if item.attention { c2.tonal() } else { Color::TRANSPARENT })
                            .cursor(Pointer).align_child(Center, Center)
                            .on_hover(move |inside| Hover::set(id, inside))
                            .on_click(move |b| match b {
                                Button::Left if !it.item_is_menu => tray::activate(&it),
                                Button::Middle => tray::secondary(&it),
                                _ => tray::open_menu(&it, from_right, menu::show),
                            })
                            .on_scroll(move |s| { let n = crate::ui::steps("bar-tray", s.y); if n != 0 { tray::scroll(&it2, -n.signum()) } })
                            .child(pic)));
                    }
                    let list_w = (full_w - 40.0).max(0.0);
                    let list = Rectangle::new().width(list_w).height(BTN_H).clip().align_child(amane::Start, Center)
                        .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 6.0 })
                        .child(Row::new(row).gap(2.0).align(Center));
                    // стрелка нарисована линиями и при раскрытии разворачивается / the arrow is drawn with lines and turns round when open
                    let (x0, x1) = if o > 0.5 { (2.5, 7.5) } else { (7.5, 2.5) };
                    let arrow = Path::new().move_to(x0, 2.0).line_to(x1, 7.0).line_to(x0, 12.0)
                        .stroke(2.0, if o > 0.5 { c2.accent.c() } else { c2.text.c() });
                    let arrow_btn = Rectangle::new().width(40.0).height(40.0).radius(20.0)
                        .fill(if hv_arrow { c2.text.a(0.08) } else { Color::TRANSPARENT })
                        .cursor(Pointer).align_child(Center, Center)
                        .on_hover(|inside| Hover::set("bar-tray-arrow", inside))
                        .on_click(|_| {
                            let mut ui = Ui::write();
                            ui.tray_open = !ui.tray_open;
                        })
                        .child(Canvas::new().width(10.0).height(14.0).shapes(vec![Box::new(arrow)]));
                    Box::new(Rectangle::new().width(full_w).height(BTN_H).radius(BTN_H / 2.0)
                        .fill(if o > 0.5 { c2.tonal() } else { c2.frame_hi.c() })
                        .child(Row::new(children![list, arrow_btn]).align(Center)))
                }));
            }
            "kb" => {
                let lay = crate::mango::short_layout(&crate::mango::Mango::read().layout);
                if lay.is_empty() {
                    continue;
                }
                let w = group_w(text_width(&lay, F_LARGER) + 2.0);
                let (c2, hv) = (c.clone(), hov.is("bar-kb"));
                slots.push(Slot::new(w, move |center| Box::new(
                    layered(&c2, "bar-kb", hv, w, PILL_H, PILL_H / 2.0, c2.frame_hi.c(),
                        label(lay.clone(), F_LARGER, c2.accent.c()).weight(amane::Weight::Bold))
                        .on_click(move |b| match b {
                            Button::Right => crate::objects::layout(center),
                            _ => crate::mango::next_layout(),
                        }))));
            }
            "battery" => {
                // заряд — числом внутри батареи, «%» мельче числа, как в мини-менеджере (неко); в настройках панели проценты
                // выключаются — остаётся уровень заливкой / the charge is a number inside the battery, the "%" smaller than
                // the number, as in the mini-manager (neko); the bar's settings turn the percent off, leaving the level as a fill
                let caffeine = crate::idle::caffeine_on();
                let inside = bat_percent && bat_present && !caffeine;
                let w = battery_w() + 24.0;
                let hot = pop == Some(Pop::Battery);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-battery"));
                slots.push(Slot::new(w, move |center| {
                    // подложка кнопки (как в sys_btn) — для «выреза» вилки / the button's backing (as in sys_btn), for the plug's "cut-out"
                    let backing = if hot { over(c2.frame_hi, c2.accent, 0.24) } else { c2.frame_hi.c() };
                    let row: Vec<Box<dyn Widget>> = vec![Box::new(battery_icon(&c2, bat_present, bat_pct, bat_charging, caffeine, backing, inside))];
                    Box::new(sys_btn(&c2, "bar-battery", hv, hot, w, Row::new(row).gap(6.0).align(Center), move |b| match b {
                        Button::Right => crate::objects::battery_button(&at(&mon2, sw, center)),
                        _ => crate::barpop::toggle(Pop::Battery, &mon2, sw - center),
                    }))
                }));
            }
            "audio" => {
                let vol = audio.volume();
                let muted = audio.muted();
                let txt = format!("{}%", if muted { 0 } else { vol });
                let glyph = crate::ui::volume_icon(vol, muted);
                // значки звука, сети, Bluetooth и часов — того же цвета, что батарея и язык (неко) / the sound, network,
                // Bluetooth and clock glyphs share the battery's and the language's colour (neko)
                let color = if muted { c.text_dim.c() } else { c.accent.c() };
                let w = sys_w(glyph, &txt);
                let hot = pop == Some(Pop::Audio);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-audio"));
                slots.push(Slot::new(w, move |center| Box::new(
                    sys_btn(&c2, "bar-audio", hv, hot, w, sys_inner(&c2, glyph, &txt, color), move |b| match b {
                        Button::Middle => {
                            crate::osd::quiet();
                            Audio::toggle_mute()
                        }
                        Button::Right => crate::objects::volume_button(&at(&mon2, sw, center)),
                        _ => crate::barpop::toggle(Pop::Audio, &mon2, sw - center),
                    })
                    .on_scroll(|s| {
                        // на панели и так видно проценты — OSD тут лишний / the bar shows the percent anyway, the OSD is redundant here
                        let n = crate::ui::steps("bar-volume", s.y);
                        if n == 0 {
                            return;
                        }
                        crate::osd::quiet();
                        let v = Audio::read().volume() as i32;
                        Audio::set_volume((v - 5 * n).clamp(0, 150) as u8);
                    }))));
            }
            "bt" => {
                let b = Bt::read();
                if !b.present {
                    continue;
                }
                let color = if !b.powered { c.text.a(0.4) } else if !bt::connected(&b).is_empty() { c.accent.c() } else { c.accent.a(0.6) };
                drop(b);
                let w = sys_w("bluetooth", "");
                let hot = pop == Some(Pop::Bt);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-bt"));
                slots.push(Slot::new(w, move |center| Box::new(
                    sys_btn(&c2, "bar-bt", hv, hot, w, sys_inner(&c2, "bluetooth", "", color), move |b| match b {
                        Button::Right => crate::objects::bt_button(&at(&mon2, sw, center)),
                        // колесом — включить/выключить, не открывая менеджер (как у VPN) / the middle button toggles it without
                        // opening the manager (as with the VPN)
                        Button::Middle => crate::bt::toggle(),
                        _ => crate::barpop::toggle(Pop::Bt, &mon2, sw - center),
                    }))));
            }
            // VPN: повёрнутая стрелка Material 3 (неко: «если повернуть стрелочку, получится кнопка для впна»), только если
            // серверы вообще есть; акцентом — когда подключено
            // the VPN: a turned Material 3 arrow (neko: "turn the arrow and you get a VPN button"), only if there are any servers
            // at all; in the accent colour while connected
            "vpn" => {
                if !vpn_on {
                    continue;
                }
                let (has, running) = {
                    let v = crate::vpn::Vpn::read();
                    (!crate::vpn::groups(&v.st).is_empty(), v.running)
                };
                if !has {
                    continue;
                }
                let color = if running { c.accent.c() } else { c.text.a(0.4) };
                let w = sys_w("vpn", "");
                let hot = pop == Some(Pop::Vpn);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-vpn"));
                slots.push(Slot::new(w, move |center| Box::new(
                    sys_btn(&c2, "bar-vpn", hv, hot, w, vpn_arrow(color), move |b| match b {
                        Button::Right => crate::objects::vpn_button(&at(&mon2, sw, center)),
                        Button::Middle => crate::vpn::toggle(),
                        _ => crate::barpop::toggle(Pop::Vpn, &mon2, sw - center),
                    }))));
            }
            "wifi" => {
                let n = Net::read();
                let wired = net::wired_up(&n).map(|w| w.kind.clone());
                let signal = net::current(&n).map(|x| x.signal);
                let enabled = n.enabled;
                drop(n);
                let glyph: &'static str = match wired.as_deref() {
                    Some("usb") => "usb",
                    Some("gsm") => "cell",
                    Some(_) => "ethernet",
                    None => "wifi",
                };
                // подключено — полный акцент, как у Bluetooth: прозрачность по силе сигнала делала значок сероватым, и было не
                // понять, подключён ли он (неко, 14.12) / connected: the full accent, as Bluetooth: the signal-strength alpha made
                // the icon greyish, and you couldn't tell whether it was connected (neko, 14 Dec)
                let color = if wired.is_some() || signal.is_some() {
                    c.accent.c()
                } else if !enabled {
                    c.text.a(0.4)
                } else {
                    c.text_dim.c()
                };
                // скорость сети двумя строчками у значка (неко: «на андроиде давно есть… не прожорливая»): счётчики ядра раз в
                // секунду (net::Speed); место под число постоянное, чтобы панель не дёргалась
                // the network speed in two lines by the icon (neko: "Android has had it for ages… it's not hungry"): the
                // kernel's counters once a second (net::Speed); the number's room is constant so the bar doesn't twitch
                let online = wired.is_some() || signal.is_some();
                let speed = (online && net_speed).then(|| {
                    let s = net::Speed::read();
                    net::rate_short(s.rx + s.tx)
                });
                let sp_w = if speed.is_some() { 6.0 + text_width("999", 10.5).max(text_width(t("МБ/с"), 8.5)) + 2.0 } else { 0.0 };
                let w = sys_w(glyph, "") + sp_w;
                let hot = pop == Some(Pop::Wifi);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-wifi"));
                let inner = move |c2: &Colors| -> Row {
                    // веер Wi-Fi занимает весь квадрат и выглядел крупнее звука и VPN (неко) — рисуем его меньше в той же
                    // клетке 22×22, чтобы ширина кнопки не менялась / the Wi-Fi fan fills its whole square and looked bigger than
                    // sound and VPN (neko): draw it smaller inside the same 22×22 cell so the button width stays
                    let gs = if glyph == "wifi" { 18.0 } else { 22.0 };
                    let mut row: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(22.0).height(22.0).align_child(Center, Center)
                        .child(Box::new(icon(glyph, gs, color)) as Box<dyn Widget>))];
                    if let Some((num, unit)) = &speed {
                        row.push(Box::new(Rectangle::new().width(sp_w - 6.0).height(24.0).align_child(Center, Center)
                            .child(amane::Column::new(children![
                                label(num.clone(), 10.5, c2.text.c()).weight(amane::Weight::Bold),
                                label(unit.to_string(), 8.5, c2.text_dim.c()),
                            ]).align(Center))));
                    }
                    Row::new(row).gap(6.0).align(Center)
                };
                slots.push(Slot::new(w, move |center| Box::new(
                    sys_btn(&c2, "bar-wifi", hv, hot, w, inner(&c2), move |b| match b {
                        Button::Right => crate::objects::wifi_button(&at(&mon2, sw, center)),
                        Button::Middle => crate::net::toggle(),
                        _ => crate::barpop::toggle(Pop::Wifi, &mon2, sw - center),
                    }))));
            }
            "clock" => {
                let w = group_w(glyph_w("calendar", 12.0) + GAP_S + crate::ui::clock_width(&clock, F_NORMAL) + 2.0);
                let hot = pop == Some(Pop::Qs);
                let (c2, mon2, hv, txt) = (c.clone(), mon.clone(), hov.is("bar-clock"), clock.clone());
                slots.push(Slot::new(w, move |center| Box::new(
                    layered(&c2, "bar-clock", hv, w, PILL_H, PILL_H / 2.0, if hot { c2.tonal_hi() } else { c2.frame_hi.c() },
                        Row::new(children![
                            icon("calendar", 12.0, c2.accent.c()),
                            crate::ui::clock_tab(txt.clone(), F_NORMAL, c2.text.c()),
                        ]).gap(GAP_S).align(Center))
                        .on_click(move |b| match b {
                            Button::Right => crate::objects::clock(&at(&mon2, sw, center)),
                            _ => crate::barpop::toggle(Pop::Qs, &mon2, sw - center),
                        }))));
            }
            "notifs" => {
                let nui = NotifUi::read();
                let (unread, any) = {
                    let list = Notifications::read();
                    (crate::notif::unread(&nui, &list), !list.list().is_empty())
                };
                let dnd = nui.dnd;
                drop(nui);
                let txt = String::new();
                // есть уведомления — акцент, нет — тот же приглушённый тон, что у выключенных VPN и Bluetooth (неко);
                // непрочитанные (накопились за игру или «не беспокоить») — ещё и кружок на колокольчике вместо числа
                // notifications present: the accent; none: the same muted tone as VPN and Bluetooth when off (neko); unread ones
                // (piled up during a game or "do not disturb") also get a dot on the bell instead of a number
                let color = if any { c.accent.c() } else { c.text.a(0.4) };
                let glyph = if dnd { "bell_off" } else { "bell" };
                let w = sys_w(glyph, &txt);
                let hot = pop == Some(Pop::Notifs);
                let (c2, mon2, hv) = (c.clone(), mon.clone(), hov.is("bar-bell"));
                slots.push(Slot::new(w, move |center| Box::new(
                    sys_btn(&c2, "bar-bell", hv, hot, w, bell_inner(&c2, glyph, color, unread > 0, if hot { over(c2.frame_hi, c2.accent, 0.24) } else { c2.frame_hi.c() }), move |b| match b {
                        Button::Middle => crate::notif::toggle_dnd(),
                        Button::Right => crate::objects::bell(&at(&mon2, sw, center)),
                        _ => crate::barpop::toggle(Pop::Notifs, &mon2, sw - center),
                    }))));
            }
            // VPN переедет отдельным шагом / VPN moves over in its own step
            _ => {}
        }
    }

    // центры справа налево (зазор 8, отступ от края 12) / centres right to left (an 8 gap, 12 from the edge)
    let mut acc = ox + GAP_M;
    let mut centers = vec![0.0; slots.len()];
    for (i, sl) in slots.iter().enumerate().rev() {
        centers[i] = acc + sl.w / 2.0;
        acc += sl.w + GAP_S;
    }
    let right_w = if slots.is_empty() { 0.0 } else { acc - GAP_S - GAP_M - ox };
    let right_row = Row::new(slots.into_iter().zip(centers).map(|(sl, x)| (sl.make)(x)).collect()).gap(GAP_S).align(Center);

    // ═══ середина: панель задач (от левой зоны + 16 до правой − 16, лишнее обрезается) ═══
    // ═══ the middle: the taskbar (from the left zone + 16 to the right zone − 16, the rest is clipped) ═══
    let task_x0 = left_w + GAP_L;
    let task_w = (sw - task_x0 - GAP_L - right_w - GAP_M - ox).max(0.0);
    let tasks = {
        let m = crate::mango::Mango::read();
        let here: Vec<crate::mango::Client> = m.clients.iter().filter(|x| x.monitor == monitor.name || x.global).cloned().collect();
        let mut groups: Vec<(String, Vec<crate::mango::Client>, bool)> = m.pinned.iter()
            .map(|p| (p.clone(), here.iter().filter(|x| x.appid.eq_ignore_ascii_case(p)).cloned().collect(), true)).collect();
        for x in &here {
            if x.appid.is_empty() {
                continue;
            }
            if let Some(g) = groups.iter_mut().find(|(a, _, _)| a.eq_ignore_ascii_case(&x.appid)) {
                if !g.1.iter().any(|y| y.id == x.id) {
                    g.1.push(x.clone());
                }
                continue;
            }
            groups.push((x.appid.clone(), vec![x.clone()], false));
        }
        groups
    };
    let mut task_row: Vec<Box<dyn Widget>> = Vec::new();
    for (i, (appid, wins, pinned)) in tasks.into_iter().enumerate() {
        // центр значка от левого края экрана; на широком экране панель начинается с ox / the icon's centre from the screen's
        // left edge; on an ultrawide screen the bar starts at ox
        let center = ox + task_x0 + i as f32 * (TASK_W + 4.0) + TASK_W / 2.0;
        let from_right = sw - center;
        let active = wins.iter().any(|x| x.focused && !x.minimized);
        let running = !wins.is_empty();
        let all_min = running && wins.iter().all(|x| x.minimized);
        let hid = crate::ui::id(format!("task-{appid}"));
        let fade = if !running { 0.55 } else if all_min { 0.5 } else { 1.0 };
        let bare = |s: f32| {
            let pic = Rectangle::new().width(s).height(s);
            match crate::mango::icon_for(&appid) {
                Some(f) => pic.fill(Image::contain(f)),
                // своего значка нет — дискета с названием программы / no icon of its own: a floppy with the program's name
                None => pic.child(crate::floppy::floppy(&crate::mango::app_name(&appid), s)),
            }
        };
        // с формой значков — на её подложке, как в меню приложений (src/iconshape.rs) / with icon shapes, on their backing, as in
        // the app menu (src/iconshape.rs)
        let pic = match icon_plate {
            Some((sh, fill)) => crate::iconshape::on_plate(sh, 28.0, fill, bare(crate::iconshape::inset(sh, 28.0))),
            None => bare(28.0),
        }.opacity(fade);
        let n = wins.len().min(3);
        let marks = Row::new((0..n).map(|_| Box::new(Rectangle::new().width(if active { 8.0 } else { 4.0 }).height(3.0).radius(1.5)
            .fill(if active { c.accent.c() } else { c.text_dim.c() })) as Box<dyn Widget>).collect()).gap(3.0);
        let (a1, w1, a2) = (appid.clone(), wins.clone(), appid.clone());
        task_row.push(Box::new(
            Rectangle::new().width(TASK_W).height(BTN_H).radius(BTN_H / 2.0)
                .fill(if active { c.tonal_hi() } else if hov.is(hid) { c.hover() } else { Color::TRANSPARENT })
                .cursor(Pointer)
                .on_hover({
                    let tg = crate::peek::Target { appid: appid.clone(), monitor: monitor.name.clone(), center };
                    move |inside| {
                        Hover::set(hid, inside);
                        crate::peek::bar_hover(tg.clone(), inside);
                    }
                })
                .on_click(move |b| {
                    // щелчок по значку убирает превью / a click on the icon removes the preview
                    crate::peek::hide();
                    match b {
                        Button::Middle => crate::objects::launch_app(&a1),
                        Button::Right => crate::objects::task_app(&a1, &w1, pinned, from_right),
                        _ => task_primary(&a1, &w1),
                    }
                })
                // колесо — громкость этого приложения / the wheel: this app's volume
                .on_scroll(move |s| {
                    let n = crate::ui::steps("bar-task-volume", s.y);
                    if n == 0 {
                        return;
                    }
                    if let Some(st) = crate::mango::stream_for(&a2) {
                        let v = (st.volume as i32 - 5 * n).clamp(0, 100) as u8;
                        crate::sound::set_stream_volume(st.index, v);
                    }
                })
                .child(Stack::new(children![
                    Rectangle::new().width(TASK_W).height(BTN_H).align_child(Center, Center).child(pic),
                    // точки — у нижнего края, на пиксель ниже / the dots sit at the bottom edge, a pixel lower
                    Rectangle::new().width(TASK_W).height(BTN_H + 1.0).align_child(Center, amane::End).child(marks),
                ])),
        ));
    }
    let taskbar = Rectangle::new().width(task_w).height(bar_h).clip().align_child(amane::Start, Center)
        .child(Row::new(task_row).gap(4.0).align(Center));

    drop(hov);
    drop(audio);
    LayerWindow::new()
        .width(Full)
        .height(bar_h)
        .anchor_vertical(Vertical::Bottom)
        .layer(Layer::Top)
        .space(Zone::Reserve)
        .namespace("prismshell-bar")
        .child(desk_hide(bar_h, {
            let content = Row::new(children![
                gap(GAP_M, 1.0),
                Row::new(left).gap(GAP_M).align(Center),
                gap(GAP_L, 1.0),
                taskbar,
                gap(GAP_L, 1.0),
                right_row,
            ]).height(Parent).align(Center);
            // ПКМ по пустому месту панели — меню панели / right-click on empty bar space: the bar menu
            let root = Rectangle::new().width(Parent).height(Parent)
                .on_move(|p| POINTER_X.with(|x| x.set(p.x)))
                .on_click(move |b| if matches!(b, Button::Right) {
                    crate::objects::bar_menu(sw - POINTER_X.with(|x| x.get()));
                });
            if wide.is_some() {
                // отросток от нижней полоски рамки: скруглённый сверху, по бокам — вогнутые «уши», как у борда; полоску снизу
                // рисует рамка (frame.rs) / the outgrowth from the frame's bottom strip: rounded on top, concave "ears" on the
                // sides like the dashboard's; the strip below is drawn by the frame (frame.rs)
                let (r, ft) = (th_r, th_ft);
                let ear_box = |corner: crate::ui::Corner| Rectangle::new().width(r).height(bar_h).align_child(amane::Start, amane::End)
                    .padding(Padding { top: 0.0, right: 0.0, bottom: ft, left: 0.0 }).child(crate::ui::ear_c(c.frame, r, corner));
                root.fill(Color::TRANSPARENT).child(Row::new(children![
                    gap((ox - r).max(0.0), 1.0),
                    ear_box(crate::ui::Corner::BottomRight),
                    Rectangle::new().width(bw).height(bar_h).fill(c.frame.c()).radius_top_left(r).radius_top_right(r).child(content),
                    ear_box(crate::ui::Corner::BottomLeft),
                ]).height(Parent).align(amane::End))
            } else {
                root.fill(c.frame.c()).child(content)
            }
        }))
}

// правка рабочего стола: панель уезжает вниз — стол уменьшен под палитрой и ему нужно место (неко, 14.12)
// editing the desktop: the bar slides down, the desktop is shrunk under the palette and needs the room (neko, 14 Dec)
// насколько панель уехала из-за правки стола, 0…1; общая для панели и рамки (рамка тянется за ней) / how far the bar has slid
// away for desk editing, 0…1; shared by the bar and the frame (the frame stretches after it)
pub fn desk_hidden() -> f32 {
    // круг правки закрывает панель сам — уезжать ей незачем (неко, 16.12) / the editing circle covers the bar itself, it needn't
    // slide away (neko, 16 Dec)
    if !crate::motion::reduced() {
        return 0.0;
    }
    let on = crate::desk::editing();
    let raw = crate::motion::morph_soft("bar-desk-hide", on);
    if (raw - if on { 1.0 } else { 0.0 }).abs() > 0.002 {
        amane::request_frame();
    }
    raw.clamp(0.0, 1.0)
}

fn desk_hide(bar_h: f32, bar: Rectangle) -> Rectangle {
    if !crate::motion::reduced() {
        return bar;
    }
    let on = crate::desk::editing();
    let raw = crate::motion::morph_soft("bar-desk-hide", on);
    // панель сама ничем не анимирована — без запроса кадра пружина застывала на первом кадре и панель не уезжала (неко: «трей не
    // скрывается») / the bar has nothing else animating: without asking for a frame the spring froze on its first frame and the bar
    // never left (neko: "the tray doesn't hide")
    if (raw - if on { 1.0 } else { 0.0 }).abs() > 0.002 {
        amane::request_frame();
    }
    let k = raw.clamp(0.0, 1.0);
    if k < 0.001 {
        return bar;
    }
    Rectangle::new().width(Parent).height(bar_h).clip().child(bar.translate(0.0, (k * (bar_h + 2.0)).round()))
}

// широкий экран (21:9, 32:9): панель не во всю ширину, а отростком по центру — меню приложений и лоток рядом с рабочей
// областью, а не в углах за метр от глаз (ROADMAP, «Широкий экран»). Режим: wideMode = auto (сам, шире 2:1) | on | off;
// ширина — wideBarWidth, % экрана. Отдаёт (отступ слева, ширина панели)
// an ultrawide screen (21:9, 32:9): the bar isn't full width but an outgrowth in the middle, so the launcher and tray sit near the
// working area, not in corners a metre from your eyes (ROADMAP, "Ultrawide mode"). The mode: wideMode = auto (by itself, wider
// than 2:1) | on | off; the width: wideBarWidth, % of the screen. Returns (the left offset, the bar width)
pub fn wide_span(sw: f32, sh: f32) -> Option<(f32, f32)> {
    let mode = crate::theme::setting_str("wideMode", "auto");
    let on = match mode.as_str() {
        "on" => true,
        "off" => false,
        _ => sh > 0.0 && sw / sh >= 2.0,
    };
    if !on {
        return None;
    }
    let pct = (crate::theme::setting_num("wideBarWidth", 50.0) as f32 / 100.0).clamp(0.3, 0.95);
    let bw = (sw * pct).max(1100.0).min(sw).round();
    Some((((sw - bw) / 2.0).floor(), bw))
}

// ─── всплывашка «режим: …» над таблеткой страниц (как layoutToast в Bar.qml): 240×52, 80 % непрозрачности,
//     выезжает снизу на 10 и тает; живёт 1.4 с ───
// ─── the "layout: …" popup above the pages pill (as layoutToast in Bar.qml): 240×52, 80 % opacity,
//     slides up 10 px and fades; lives 1.4 s ───
#[derive(Default)]
pub struct LayoutToast {
    monitor: String,
    glyph: &'static str,
    name: &'static str,
    center: f32,
    until: Option<std::time::Instant>,
}

impl Service for LayoutToast {
    fn new() -> Self {
        LayoutToast::default()
    }
    fn interval() -> Duration {
        Duration::from_millis(100)
    }
    fn update(&mut self) -> bool {
        match self.until {
            Some(t) if std::time::Instant::now() >= t => {
                self.until = None;
                true
            }
            _ => false,
        }
    }
}

thread_local! {
    // по монитору: (появление 0…1 — fastSpatial для сдвига и масштаба, effects для прозрачности)
    // per monitor: (appearance 0…1, fastSpatial for the shift and scale, effects for the opacity)
    static LT_ANIM: RefCell<HashMap<String, (Animation, Animation)>> = RefCell::new(HashMap::new());
}

pub fn layout_toast(monitor: &Monitor) -> LayerWindow {
    let ns = "prismshell-layout-toast";
    let (on, glyph, name, center) = {
        let lt = LayoutToast::read();
        (lt.until.is_some() && lt.monitor == monitor.name, lt.glyph, lt.name, lt.center)
    };
    let (k, op) = LT_ANIM.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(monitor.name.clone()).or_insert_with(|| (crate::motion::fast_spatial(0.0), crate::motion::effects(0.0)));
        e.0.to(if on { 1.0 } else { 0.0 });
        e.1.to(if on { 1.0 } else { 0.0 });
        (e.0.value(), e.1.value())
    });
    if !on && op < 0.01 {
        return crate::popup::idle(ns);
    }
    let th = Theme::read();
    let card = Rectangle::new().width(240.0).height(42.0).radius(21.0).fill(th.frame.c()).border(1.0, th.accent.a(0.22))
        .opacity(0.8 * op.clamp(0.0, 1.0)).scale(lerp(0.9, 1.0, k)).translate(0.0, lerp(10.0, 0.0, k))
        .align_child(Center, Center)
        .child(Row::new(children![
            icon(glyph, 18.0, th.accent.c()),
            label(format!("{}{}", t("режим: "), t(name)), F_NORMAL, th.text.c()).weight(amane::Weight::Bold),
        ]).gap(10.0).align(Center));
    LayerWindow::new()
        .width(240.0)
        .height(52.0)
        .anchor_vertical(Vertical::Bottom)
        .anchor_horizontal(amane::Horizontal::Left)
        .margin(amane::Margin { top: 0, right: 0, bottom: th.bar_h as i32, left: (center - 120.0).max(0.0) as i32 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .click_through()
        .namespace(ns)
        .child(card)
}

// батарея по рисункам неко: корпус со скруглением и «пупочкой» справа, без рамки. Обычно — уровень заливкой слева (видный
// тон), пустое — приглушённый тон того же оттенка; полная — вся видная, с мордочкой ^w^; мало — красная с тёмной молнией;
// «не гасить» — глаз со звёздочкой-зрачком; без батареи — вилка; зарядка — уровень и тёмная молния поверх
// the battery after neko's drawings: a rounded body with a nub on the right, no outline. Normally the level fills from the left
// (the visible tone), the empty part is a muted tone of the same hue; full is all visible with a ^w^ face; low is red with a dark
// bolt; "keep awake" is an eye with a star pupil; no battery is a plug; charging is the level with a dark bolt on top
// размеры батареи: корпус постоянный — число подстраивается под батарею, а не батарея под число (неко). Корпус короче рисунка
// неко (1.55 высоты вместо 1.76: «чуть менее длинной»)
// the battery's sizes: the body is fixed, the number fits the battery and not the other way round (neko). The body is shorter than
// neko's drawing (1.55 of the height instead of 1.76: "a little less long")
const BAT_H: f32 = 14.0;
const BAT_W: f32 = BAT_H * 1.55;

fn battery_w() -> f32 {
    BAT_W + 64.0 * BAT_H / 404.0
}

// размер цифр, при котором «число + %» влезает в корпус с полями; «%» — 0.7 от цифр
// the digits' size at which "number + %" fits the body with margins; the "%" is 0.7 of the digits
// надпись внутри батареи — в точных пикселях, мимо «размера текста» (ui::fs прибавил бы к 9 px ещё 2–4, и число вылезало)
// the caption inside the battery is in exact pixels, past the "text size" setting (ui::fs would add 2–4 px to 9 and the number
// stuck out)
fn battery_text(s: &str, px: f32, c: Color) -> amane::Text {
    amane::Text::new(s.to_string()).font(crate::theme::font()).size(px).weight(amane::Weight::Bold).color(c)
}

fn battery_digits(pct: u8, tail: bool) -> f32 {
    let wide_at = |px: f32, s: &str| match battery_text(s, px, Color::BLACK).width() {
        amane::Size::Fixed(w) => w,
        amane::Size::Parent => 0.0,
    };
    let base = 9.5;
    let wide = wide_at(base, &pct.to_string()) + if tail { wide_at(base * 0.7, "%") + 0.5 } else { 0.0 };
    (base * ((BAT_W - 4.0) / wide.max(1.0)).min(1.0)).clamp(5.0, base)
}

fn battery_icon(c: &Colors, present: bool, pct: u8, charging: bool, caffeine: bool, bg: Color, inside: bool) -> Rectangle {
    use crate::theme::tone_of;
    // всё — в единицах рисунка неко (корпус 711 × 404), k переводит в пиксели / everything in neko's drawing units (the body
    // 711 × 404), k turns them into pixels
    const H: f32 = BAT_H;
    let k = H / 404.0;
    let (bw, r) = (BAT_W, 90.0 * k);
    let (nub_w, nub_h) = (64.0 * k, 165.5 * k);
    // окно значка поверх корпуса — квадрат 540 вокруг его середины / the glyph window over the body: a 540 square about its middle
    let side = (540.0 * k).round();
    let (w, h) = (bw + nub_w, side.max(H));
    let low = present && pct < 20 && !charging;
    let full = present && pct >= 98;
    let strong = c.accent.c();
    let muted = tone_of(c.accent, 0.42, 0.35);
    let red = c.danger.c();
    // (корпус, заливка до доли, значок и его цвет) / (the body, the fill up to a share, the glyph and its colour)
    let (body, fill, glyph): (Color, f32, Option<(&str, Color)>) = if inside {
        // число внутри: корпус — приглушённый тон (красный, когда мало), уровень заливкой остаётся под числом
        // the number inside: the body is the muted tone (red when low), the level stays as a fill under the number
        // пустая часть светлее обычной, чтобы тёмное число читалось и на ней / the empty part is lighter than usual so the dark
        // number reads on it too
        if low { (red, 0.0, None) } else { (tone_of(c.accent, 0.6, 0.3), pct as f32 / 100.0, None) }
    } else if !present && caffeine {
        (muted, 0.0, Some(("bat_eye", strong)))
    } else if !present {
        // от сети — батарея «полная», а вилка цветом подложки, как вырез: спокойно, без тревоги (неко)
        // on mains power the battery is "full" and the plug is the backing's colour, like a cut-out: calm, no alarm (neko)
        (strong, 1.0, Some(("bat_plug", bg)))
    } else if low {
        (red, 0.0, Some(("bat_bolt", tone_of(c.danger, 0.22, 0.9))))
    } else if full {
        // полная — просто полная, без мордочки (неко, 14.12: «больше не нравится»); на зарядке — молния
        // full is just full, no face (neko, 14 Dec: "don't like it any more"); a bolt while charging
        (strong, 1.0, charging.then_some(("bat_bolt", muted)))
    } else if caffeine {
        (muted, 0.0, Some(("bat_eye", strong)))
    } else if charging {
        (muted, pct as f32 / 100.0, Some(("bat_bolt", tone_of(c.accent, 0.2, 0.6))))
    } else {
        (muted, pct as f32 / 100.0, None)
    };
    let nub_c = if fill >= 1.0 { strong } else { body };
    let fw = (bw * fill).max(0.0);
    let top = (h - H) / 2.0;
    let at = |x: f32, y: f32, part: Rectangle| Rectangle::new().width(w).height(h)
        .padding(Padding { top: y, right: 0.0, bottom: 0.0, left: x }).child(part);
    let mut layers: Vec<Box<dyn Widget>> = vec![
        // «пупочка» заходит под корпус, видна только её круглая часть / the nub tucks under the body, only its round end shows
        Box::new(at(bw - r, top + (H - nub_h) / 2.0, Rectangle::new().width(nub_w + r).height(nub_h).radius(amane::Own(nub_h / 2.0)).fill(nub_c))),
        Box::new(at(0.0, top, Rectangle::new().width(bw).height(H).radius(amane::Own(r)).fill(body).clip().align_child(amane::Start, Center)
            .child(Rectangle::new().width(fw).height(H).radius(amane::Own(r.min(fw / 2.0))).fill(strong)))),
    ];
    if let Some((name, col)) = glyph {
        layers.push(Box::new(at(bw / 2.0 - side / 2.0, (h - side) / 2.0,
            Rectangle::new().width(side).height(side).child(amane::SvgIcon::new(crate::icons::get(name), side).color(col)))));
    }
    let _ = red;
    if inside {
        // тёмным по светлому уровню; заряжается — вместо «%» молния / dark on the light level; while charging a bolt replaces the "%"
        let ink = if low { tone_of(c.danger, 0.2, 0.9) } else { tone_of(c.accent, 0.16, 0.6) };
        let fs = battery_digits(pct, true);
        let tail: Box<dyn Widget> = if charging {
            Box::new(icon("bolt", (fs * 0.8).round(), ink))
        } else {
            Box::new(battery_text("%", fs * 0.7, ink))
        };
        layers.push(Box::new(at(0.0, top, Rectangle::new().width(bw).height(H).align_child(Center, Center)
            .child(Row::new(vec![Box::new(battery_text(&pct.to_string(), fs, ink)) as Box<dyn Widget>, tail]).gap(0.5).align(amane::End)))));
    }
    Rectangle::new().width(w).height(h).child(Stack::new(layers))
}

// фигуры страниц — порядок с рисунка неко (12.11): десятилучевой мягкий взрыв, очень солнечное, печенька-6, печенька-4,
// пилюля (наискось «\»), круг, печенька-7, печенька-9, печенька-12. У каждой страницы своя фигура навсегда: страница 1 —
// звезда, 6 — круг; после девятой ряд идёт сначала
// the pages' shapes in the order from neko's drawing (12 Nov): the ten-ray soft burst, very sunny, cookie-6, cookie-4, a pill
// (diagonal "\"), a circle, cookie-7, cookie-9, cookie-12. Each page keeps its own shape for good: page 1 is the star, 6 the
// circle; past the ninth the row starts over
const PAGE_SHAPES: [crate::shapes::M3; 9] = {
    use crate::shapes::M3::*;
    [SoftBurst, VerySunny, Cookie6, Cookie4, Pill, Circle, Cookie7, Cookie9, Cookie12]
};

// фигура страницы idx и её поворот; если выбрана одна фигура — она у всех
// the shape of page idx and its turn; with one shape chosen, every page has it
fn page_shape(idx: i64, mode: &str) -> (crate::shapes::M3, f32) {
    let shape = if mode == "vary" {
        PAGE_SHAPES[(idx - 1).rem_euclid(PAGE_SHAPES.len() as i64) as usize]
    } else {
        crate::iconshape::by_key(mode).unwrap_or(crate::shapes::M3::Circle)
    };
    // пилюля Material 3 и так наискось «/», неко рисует «\» — поворот на четверть / Material 3's pill is already diagonal "/",
    // neko draws "\": a quarter turn
    (shape, if shape == crate::shapes::M3::Pill { 90.0 } else { 0.0 })
}

// во сколько раз изменить фигуру, чтобы её площадь была как у печеньки-9 того же радиуса (в пределах ±20 %)
// how much to scale a shape so its area matches a cookie-9 of the same radius (within ±20 %)
fn optical(shape: crate::shapes::M3) -> f32 {
    thread_local! {
        static CACHE: RefCell<HashMap<crate::shapes::M3, f32>> = RefCell::new(HashMap::new());
    }
    let area = |s: crate::shapes::M3| {
        let p = crate::shapes::points(s, 0.0, 0.0, 1.0, 0.0);
        (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>().abs() / 2.0
    };
    CACHE.with(|c| *c.borrow_mut().entry(shape).or_insert_with(|| {
        (area(crate::shapes::M3::Cookie9) / area(shape).max(1e-4)).sqrt().clamp(0.8, 1.2)
    }))
}

// страницы для показа без mango (песочница, скриншоты): PRISM_DEMO_PAGES="3 1 3 4 7" — первая цифра текущая, дальше — с окнами
// pages for showing without mango (a sandbox, screenshots): PRISM_DEMO_PAGES="3 1 3 4 7", the first number is the current one,
// the rest have windows
fn demo_pages() -> Option<Vec<crate::mango::Tag>> {
    let spec = std::env::var("PRISM_DEMO_PAGES").ok()?;
    let mut nums = spec.split_whitespace().filter_map(|x| x.parse::<i64>().ok());
    let active = nums.next()?;
    let busy: Vec<i64> = nums.collect();
    Some((1..=9).map(|i| crate::mango::Tag { index: i, active: i == active, clients: usize::from(busy.contains(&i)) as _, ..Default::default() }).collect())
}

// цвет top с прозрачностью a поверх base — непрозрачный, чтобы «вырез» в значке совпадал с подложкой
// the colour top at alpha a over base, opaque, so a "cut-out" in a glyph matches the backing
fn over(base: crate::theme::Rgba, top: crate::theme::Rgba, a: f32) -> Color {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * a).round() as u8;
    Color::rgba(m(base.0, top.0), m(base.1, top.1), m(base.2, top.2), 255)
}

// градусник по рисунку неко: ножка с верхом колбы и делениями — видным тоном, низ колбы — приглушённым
// the thermometer after neko's drawing: the stem with the bulb's top and the marks in the visible tone, the bulb's bottom muted
fn thermo_icon(size: f32, strong: Color, muted: Color) -> Rectangle {
    let side = crate::ui::icon_side("thermo", size);
    let part = |name: &str, col: Color| Box::new(amane::SvgIcon::new(crate::icons::get(name), side).color(col)) as Box<dyn Widget>;
    Rectangle::new().width(side).height(side).child(Stack::new(vec![part("thermo_a", strong), part("thermo_b", muted)]))
}

// ячейка панели: ширина + как построить, зная свой центр от правого края экрана (окошку или меню — открыться ровно над ней)
// a bar slot: a width + how to build it knowing its centre from the screen's right edge (so a popup or menu opens right above)
struct Slot {
    w: f32,
    make: Box<dyn FnOnce(f32) -> Box<dyn Widget>>,
}

impl Slot {
    fn new(w: f32, make: impl FnOnce(f32) -> Box<dyn Widget> + 'static) -> Slot {
        Slot { w, make: Box::new(make) }
    }
}

// где кнопка — для меню и окошка её менеджера / where the button is, for its menu and its manager popup
fn at(monitor: &str, sw: f32, center: f32) -> crate::objects::At {
    crate::objects::At { monitor: monitor.to_string(), x: sw - center, from_right: center }
}
