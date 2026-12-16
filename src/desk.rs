// виджеты рабочего стола — как Widgets.qml + WidgetLayer.qml + WidgetFrame.qml + WidgetOptions.qml старого шелла.
// Список — в widgets.json (общий со старым шеллом), положение и размер — долями экрана, так что смена разрешения
// раскладку не ломает. Слой виджетов — над обоями, под окнами; клики проходят мимо виджетов на стол.
// Ctrl+Super+F (или ПКМ по панели → «виджеты») — правка: тянешь по пустому месту — рамка будущего виджета, отпускаешь —
// выбор заготовки; виджеты двигаются, растягиваются за углы, настраиваются шестерёнкой, удаляются крестиком; сетка
// примагничивает края. Виджеты «заднего плана» рисуются в окне обоев под частицами. «Гаснуть под окнами» — виджет
// прячется, когда на него наезжает окно
// desktop widgets, like the old shell's Widgets.qml + WidgetLayer.qml + WidgetFrame.qml + WidgetOptions.qml. The list lives in
// widgets.json (shared with the old shell), position and size as fractions of the screen, so a resolution change doesn't
// break the layout. The widget layer is above the wallpaper, below windows; clicks past the widgets go to the desktop.
// Ctrl+Super+F (or right-click the bar → "widgets") is edit mode: drag across empty space for a future widget's frame, release
// to pick a template; widgets move, resize by the corners, right-click opens their menu (configure, duplicate, remove); the grid
// snaps edges. "Background" widgets are drawn in the wallpaper window under the particles. "Fade under windows": the widget
// hides when a window covers it

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use amane::{
    Center, Color, Column, Full, InputArea, Key, Keyboard, Layer, LayerWindow, Monitor, Padding, Pointer, Rectangle,
    Row, Service, Stack, TextInput, Widget, Zone, children,
};
use serde_json::{Value, json};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const MIN: f32 = 48.0;

#[derive(Clone, Copy)]
enum Grip {
    Move,
    Corner(bool, bool), // справа?, снизу? / right?, bottom?
    // ручка на стороне: по горизонтали ли (левая/правая), дальняя ли (правая/нижняя) / a handle on a side: horizontal (left/right)
    // or not, the far one (right/bottom) or not
    Side(bool, bool),
}

#[derive(Clone, Copy)]
struct Drag {
    grip: Grip,
    start: (f32, f32),
    orig: (f32, f32, f32, f32),
    cur: (f32, f32, f32, f32),
}

// заготовка в руке: экран, вид, где на столе её центр (в координатах экрана) и над сценой ли она
// a template in hand: the screen, the kind, where its centre is on the desktop (in screen coordinates) and whether it's over the stage
#[derive(Clone)]
struct Carry {
    mon: String,
    kind: &'static str,
    x: f32,
    y: f32,
    on_stage: bool,
}

#[derive(Default)]
pub struct Desk {
    list: Vec<Value>,
    pub editing: bool,
    options_for: String,
    drag: Option<(String, Drag)>,
    // виджет, который тянут из палитры (неко, 16.12: «отказаться от черчения формы и перейти на обычный drag-and-drop»)
    // the widget being dragged out of the palette (neko, 16 Dec: "drop drawing the shape, go for plain drag-and-drop")
    carry: Option<Carry>,
    // выделенные виджеты и рамка выделения (начало и конец, в координатах экрана) / the selected widgets and the selection
    // frame (start and end, in screen coordinates)
    sel: Vec<String>,
    lasso: Option<(f32, f32, f32, f32)>,
    tick: u64,
}

fn file() -> String {
    crate::theme::config_dir().join("widgets.json").to_string_lossy().into_owned()
}

impl Service for Desk {
    fn new() -> Self {
        let list = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok()).unwrap_or_default();
        Desk { list, ..Desk::default() }
    }
}

// часы с секундами и идущие таймеры просят перерисовку раз в секунду / clocks with seconds and running timers ask for a redraw every second
static NEED: AtomicBool = AtomicBool::new(false);

pub fn need_ticks() {
    NEED.store(true, Ordering::Relaxed);
}

#[derive(Default)]
pub struct Tick;

impl Service for Tick {
    fn new() -> Self {
        Tick
    }
    fn interval() -> Duration {
        Duration::from_secs(1)
    }
    fn update(&mut self) -> bool {
        NEED.swap(false, Ordering::Relaxed)
    }
}

// перерисовать виджеты (из потоков: вывод консоли и т. п.) / redraw the widgets (from threads: console output and so on)
pub fn poke() {
    Desk::write().tick += 1;
}

fn save(list: &[Value]) {
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(file(), s);
    }
}

// Ctrl+S в любой раскладке / Ctrl+S in any layout
fn editing_save_chord() -> bool {
    amane::last_chord().is_some_and(|c| c.ctrl && !c.alt && crate::fm::letter(&c.key.to_lowercase()) == "s")
}

pub fn editing() -> bool {
    Desk::read().editing
}

thread_local! {
    // насколько раскрыт круг правки, 0…1 (desk::view) / how far the editing circle has opened, 0…1 (desk::view)
    static REVEAL: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

// правка закрыла собой весь экран (круг раскрылся) / editing covers the whole screen (the circle has opened)
pub fn edit_covers() -> bool {
    REVEAL.with(|r| r.get()) >= 0.999 || crate::motion::reduced()
}

pub fn toggle_edit() {
    let mut d = Desk::write();
    d.editing = !d.editing;
    if !d.editing {
        d.options_for.clear();
        d.carry = None;
        d.sel.clear();
        d.lasso = None;
    }
}

fn update(id: &str, f: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut d = Desk::write();
    if let Some(Value::Object(m)) = d.list.iter_mut().find(|w| w["id"] == id) {
        f(m);
    }
    save(&d.list);
}

// текст настройки виджета как есть сейчас (блокнот читает его в обработчиках) / a widget option's text as it is now (the
// notepad reads it in its handlers)
pub fn opt_text(id: &str, key: &str) -> String {
    Desk::read().list.iter().find(|w| w["id"] == id).and_then(|w| w["opts"][key].as_str().map(String::from)).unwrap_or_default()
}

pub fn set_opt(id: &str, key: &str, v: Value) {
    let (id, key) = (id.to_string(), key.to_string());
    update(&id, move |m| {
        let opts = m.entry("opts").or_insert_with(|| json!({}));
        if let Value::Object(o) = opts {
            o.insert(key, v);
        }
    });
}

// правка без немедленной записи: блокнот меняет текст на каждую букву (с автоповтором — десятки раз в секунду), а файл
// пишется после 0.6 с тишины или сразу по flush_soon (конец правки)
// an edit without writing at once: the notepad changes its text on every letter (with key repeat, dozens of times a second), and
// the file is written after 0.6 s of quiet or at once by flush_soon (the end of editing)
static SAVE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn set_opt_soon(id: &str, key: &str, v: Value) {
    {
        let mut d = Desk::write();
        if let Some(Value::Object(m)) = d.list.iter_mut().find(|w| w["id"] == id) {
            let opts = m.entry("opts").or_insert_with(|| json!({}));
            if let Value::Object(o) = opts {
                o.insert(key.to_string(), v);
            }
        }
    }
    let g = SAVE_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    crate::sys::bg(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        if SAVE_GEN.load(std::sync::atomic::Ordering::Relaxed) == g {
            save(&Desk::read().list);
        }
    });
}

pub fn flush_soon(_id: &str) {
    SAVE_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    save(&Desk::read().list);
}

// сдвиг виджета (в долях экрана) с удержанием в пределах экрана над панелью / a widget's shift (in screen shares), kept on
// screen above the bar
fn shift_by(v: &mut Value, dx: f32, dy: f32, sh: f32) {
    let (x, y, w, h) = (num(v, "x", 0.0), num(v, "y", 0.0), num(v, "w", 0.1), num(v, "h", 0.1));
    let bottom = 1.0 - Theme::read().bar_h / sh.max(1.0);
    if let Value::Object(m) = v {
        m.insert("x".into(), json!((x + dx).clamp(0.0, (1.0 - w).max(0.0))));
        m.insert("y".into(), json!((y + dy).clamp(0.0, (bottom - h).max(0.0))));
    }
}

// клавиши правки: стрелки двигают выделенные на 1 px (Shift — на 10), Ctrl+D — копии, Ctrl+A — выделить все
// editing keys: the arrows move the selected by 1 px (Shift: 10), Ctrl+D copies them, Ctrl+A selects all
fn edit_keys(k: Key) -> bool {
    let chord = amane::last_chord();
    let ctrl_letter = |l: &str| chord.as_ref().is_some_and(|c| c.ctrl && !c.alt && crate::fm::letter(&c.key.to_lowercase()) == l);
    if ctrl_letter("a") {
        let all: Vec<String> = RECTS.with(|r| r.borrow().iter().map(|(id, _)| id.clone()).collect());
        Desk::write().sel = all;
        return true;
    }
    if ctrl_letter("d") {
        let sel = Desk::read().sel.clone();
        for id in &sel {
            duplicate(id);
        }
        return !sel.is_empty();
    }
    let step = if amane::held().shift { 10.0 } else { 1.0 };
    let (dx, dy) = match k {
        Key::Left => (-step, 0.0),
        Key::Right => (step, 0.0),
        Key::Up => (0.0, -step),
        Key::Down => (0.0, step),
        _ => return false,
    };
    let (sw, sh) = SCREEN.get();
    let mut d = Desk::write();
    if d.sel.is_empty() {
        return false;
    }
    let sel = d.sel.clone();
    for v in d.list.iter_mut().filter(|v| sel.iter().any(|o| v["id"] == o.as_str())) {
        shift_by(v, dx / sw, dy / sh, sh);
    }
    save(&d.list);
    true
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    SpreadX,
    SpreadY,
}

// выровнять выделенные по общей рамке или распределить с равными промежутками (в долях экрана)
// align the selected ones to their common frame or spread them with equal gaps (in screen shares)
fn align_sel(how: Align) {
    let mut d = Desk::write();
    let sel = d.sel.clone();
    let rect = |v: &Value| (num(v, "x", 0.0), num(v, "y", 0.0), num(v, "w", 0.1), num(v, "h", 0.1));
    let rs: Vec<(f32, f32, f32, f32)> = d.list.iter().filter(|v| sel.iter().any(|o| v["id"] == o.as_str())).map(rect).collect();
    if rs.len() < 2 {
        return;
    }
    let (l, t, r, b) = rs.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(l, t, r, b), (x, y, w, h)| (l.min(*x), t.min(*y), r.max(x + w), b.max(y + h)));
    // для распределения: порядок по оси и равный промежуток / for spreading: the order along the axis and an equal gap
    let spread = |horizontal: bool| -> Vec<(String, f32)> {
        let mut items: Vec<(String, f32, f32)> = d.list.iter().filter(|v| sel.iter().any(|o| v["id"] == o.as_str()))
            .map(|v| { let (x, y, w, h) = rect(v); (s(v, "id").to_string(), if horizontal { x } else { y }, if horizontal { w } else { h }) }).collect();
        items.sort_by(|a, b| a.1.total_cmp(&b.1));
        let total: f32 = items.iter().map(|i| i.2).sum();
        let (from, to) = if horizontal { (l, r) } else { (t, b) };
        let gap = ((to - from) - total) / (items.len() as f32 - 1.0);
        let mut at = from;
        items.into_iter().map(|(id, _, len)| { let p = at; at += len + gap; (id, p) }).collect()
    };
    let spread_x = matches!(how, Align::SpreadX).then(|| spread(true)).unwrap_or_default();
    let spread_y = matches!(how, Align::SpreadY).then(|| spread(false)).unwrap_or_default();
    for v in d.list.iter_mut().filter(|v| sel.iter().any(|o| v["id"] == o.as_str())) {
        let (x, y, w, h) = rect(v);
        let id = s(v, "id").to_string();
        let (nx, ny) = match how {
            Align::Left => (l, y),
            Align::Center => ((l + r) / 2.0 - w / 2.0, y),
            Align::Right => (r - w, y),
            Align::Top => (x, t),
            Align::Middle => (x, (t + b) / 2.0 - h / 2.0),
            Align::Bottom => (x, b - h),
            Align::SpreadX => (spread_x.iter().find(|p| p.0 == id).map_or(x, |p| p.1), y),
            Align::SpreadY => (x, spread_y.iter().find(|p| p.0 == id).map_or(y, |p| p.1)),
        };
        if let Value::Object(m) = v {
            m.insert("x".into(), json!(nx));
            m.insert("y".into(), json!(ny));
        }
    }
    save(&d.list);
}

fn remove(id: &str) {
    let mut d = Desk::write();
    d.list.retain(|w| w["id"] != id);
    if d.options_for == id {
        d.options_for.clear();
    }
    save(&d.list);
}

/*
 * prismshell (patch 63): what a new widget takes from the previous one (the last on the list), so that every widget can have one
 * look without repeating the same steps: the backing and its opacity (not between a backing-less widget, a mini weather or an
 * app, and a card), "fade under windows", and, from a widget of the same kind, the options that are a look (a choice or a
 * switch; never a text, a file, a command or an app). Off with the "widgetInherit" setting
 */
fn inherit(prev: &Value, kind: &str, opts: &[Opt], w: &mut Value) {
    let bare = |k: &str| k == "wmini" || k == "app";
    let prev_kind = prev["type"].as_str().unwrap_or_default();

    if let Some(v) = prev.get("adaptive") {
        w["adaptive"] = v.clone();
    }

    if bare(prev_kind) == bare(kind) {
        for key in ["bg", "alpha"] {
            if let Some(v) = prev.get(key) {
                w[key] = v.clone();
            }
        }
    }

    if prev_kind != kind {
        return;
    }

    for o in opts.iter().filter(|o| o.kind == "choice" || o.kind == "bool") {
        if let Some(v) = prev["opts"].get(o.key) {
            w["opts"][o.key] = v.clone();
        }
    }
}

fn add(kind: &str, screen: &str, page: i64, r: (f32, f32, f32, f32)) {
    let tpl = templates().into_iter().find(|t| t.kind == kind);
    let tpl_opts = tpl.map(|t| t.opts).unwrap_or_default();
    let mut opts = serde_json::Map::new();
    for o in &tpl_opts {
        opts.insert(o.key.to_string(), o.def.clone());
    }
    let per_page = Theme::read().b("widgetsPerPage", false);
    let id = format!("w{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), rand_id());
    let w = json!({
        "id": id, "type": kind, "screen": screen, "page": if per_page { page } else { -1 },
        // у мини-погоды фон — её же таблетка, карточка не нужна / the mini weather's backing is its own pill, no card needed
        "x": r.0, "y": r.1, "w": r.2, "h": r.3, "adaptive": true, "bg": if kind == "wmini" || kind == "app" { "none" } else { "card" }, "opts": opts,
    });
    let mut w = w;
    let mut d = Desk::write();
    if Theme::read().b("widgetInherit", true) {
        if let Some(prev) = d.list.last().cloned() {
            inherit(&prev, kind, &tpl_opts, &mut w);
        }
    }
    d.list.push(w);
    // картинке, кнопке и приложению без настроек смысла нет — сразу открываем их / a picture, a button or an app is useless
    // unconfigured: open their options
    if kind == "image" || kind == "action" || kind == "app" {
        d.options_for = id;
    }
    save(&d.list);
}

fn rand_id() -> u32 {
    std::process::id() ^ (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0))
}

// ─── заготовки / templates ───

pub struct Opt {
    key: &'static str,
    label: &'static str,
    kind: &'static str, // text | bool | choice | icon | file | number
    def: Value,
    choices: Vec<(&'static str, &'static str)>,
}

pub struct Tpl {
    kind: &'static str,
    icon: &'static str,
    name: &'static str,
    opts: Vec<Opt>,
}

fn o(key: &'static str, label: &'static str, kind: &'static str, def: Value, choices: Vec<(&'static str, &'static str)>) -> Opt {
    Opt { key, label, kind, def, choices }
}

pub fn templates() -> Vec<Tpl> {
    vec![
        Tpl { kind: "clock", icon: "clock", name: t("Часы"), opts: vec![
            o("style", t("вид"), "choice", json!("you"), vec![("you", "Material You"), ("plain", t("строгие"))]),
            o("seconds", t("секунды"), "bool", json!(false), vec![]),
            o("date", t("дата под временем"), "bool", json!(true), vec![]),
        ] },
        Tpl { kind: "date", icon: "calendar", name: t("Дата"), opts: vec![] },
        Tpl { kind: "player", icon: "music", name: t("Плеер"), opts: vec![
        ] },
        Tpl { kind: "action", icon: "bolt", name: t("Кнопка"), opts: vec![
            o("label", t("подпись"), "text", json!(""), vec![]),
            o("command", t("команда"), "text", json!(""), vec![]),
            o("icon", t("значок"), "icon", json!("bolt"), ["bolt", "code", "folder", "public", "music", "sports_esports", "settings", "pets", "star", "power"]
                .iter().map(|i| (*i, *i)).collect()),
        ] },
        Tpl { kind: "image", icon: "image", name: t("Картинка"), opts: vec![
            o("file", t("файл (картинка, гифка или видео)"), "file", json!(""), vec![]),
            o("fit", t("заполнение"), "choice", json!("crop"), vec![("crop", t("обрезать края")), ("fit", t("целиком"))]),
        ] },
        Tpl { kind: "timer", icon: "history", name: t("Таймер"), opts: vec![o("minutes", t("минут по умолчанию"), "number", json!(5), vec![])] },
        Tpl { kind: "calc", icon: "plus", name: t("Калькулятор"), opts: vec![] },
        Tpl { kind: "console", icon: "code", name: t("Консоль"), opts: vec![] },
        // блокнот: «живой» пишется прямо на столе, «только чтение» — карточка, писать в этой панели (src/note.rs)
        // the notepad: "live" is written right on the desktop, "read only" is a card written in this panel (src/note.rs)
        Tpl { kind: "note", icon: "edit", name: t("Блокнот"), opts: vec![
            o("mode", t("вид"), "choice", json!("live"), vec![("live", t("живой")), ("read", t("только чтение"))]),
            o("highlight", t("подсветка строки, которую правишь"), "bool", json!(true), vec![]),
            o("text", t("текст: «[]» — галочка, «- » — пункт, # заголовок, **жирный**, __курсив__, `код`; Ctrl+S — готово"), "note", json!(""), vec![]),
        ] },
        Tpl { kind: "weather", icon: "w_partly", name: t("Погода"), opts: vec![] },
        Tpl { kind: "wmini", icon: "w_night", name: t("Мини-погода"), opts: vec![] },
        Tpl { kind: "app", icon: "apps", name: t("Приложение"), opts: vec![o("app", t("приложение"), "app", json!(""), vec![])] },
        Tpl { kind: "glance", icon: "eye", name: t("Обзор"), opts: vec![] },
        Tpl { kind: "eq", icon: "sliders", name: t("Эквалайзер"), opts: vec![] },
        // каркасная фигура (model3d.rs): тянешь — крутится, отпустил — по инерции и дальше со своей скоростью
        // a wireframe shape (model3d.rs): drag to turn, let go and it carries on, then at its own speed
        Tpl { kind: "model", icon: "sparkle", name: t("3D-фигура"), opts: vec![
            o("shape", t("фигура"), "choice", json!("tetra"), vec![("tetra", t("тетраэдр")), ("cube", t("куб")), ("sphere", t("шар из треугольников"))]),
            o("file", t("своя модель: .obj, .gltf, .glb, .bbmodel (Blockbench); пусто — фигура выше"), "file", json!(""), vec![]),
            o("speed_x", t("скорость по X, °/с (0 — стоит)"), "number", json!(18), vec![]),
            o("speed_y", t("скорость по Y, °/с (0 — стоит)"), "number", json!(28), vec![]),
        ] },
        Tpl { kind: "system", icon: "memory", name: t("Система"), opts: vec![
            o("metric", t("что показывать"), "choice", json!("ram"), vec![("ram", t("память")), ("cpu", t("процессор")), ("disk", t("диск")),
                ("battery", t("батарея")), ("temp", t("температура"))]),
            o("look", t("вид"), "choice", json!("graph"), vec![("graph", t("с графиком")), ("ring", t("кольцо"))]),
        ] },
    ]
}

// ─── что где / what goes where ───

fn num(v: &Value, k: &str, def: f64) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(def) as f32
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

// виджеты этого экрана (без экрана — на первом), этой страницы в режиме «по страницам» и нужного плана
// this screen's widgets (those without a screen go on the first), this page's in per-page mode, and of the wanted plane
fn mine(d: &Desk, th: &Theme, monitor: &str, page: i64, plane: Option<&str>) -> Vec<Value> {
    let m = crate::mango::Mango::read();
    let mut screens: Vec<&String> = m.tags.keys().collect();
    screens.sort();
    let first = screens.first().is_none_or(|f| f.as_str() == monitor);
    let per_page = th.b("widgetsPerPage", false);
    d.list.iter().filter(|w| {
        let scr = s(w, "screen");
        let here = scr == monitor || (first && !screens.iter().any(|x| x.as_str() == scr));
        let wp = w.get("page").and_then(|p| p.as_i64()).unwrap_or(-1);
        // план один — задний (неко, 16.12: «опция "передний план" по сути ненужная»): все виджеты под частицами, в своём окне
        // над обоями; старое поле layer больше не читается / there's one plane, the back one (neko, 16 Dec: "the front plane
        // option is pretty much useless"): every widget under the particles, in its own window over the wallpaper; the old layer
        // field isn't read any more
        let _ = s(w, "layer");
        let pl = "back";
        here && (!per_page || wp < 0 || wp == page) && plane.is_none_or(|p| p == pl)
    }).cloned().collect()
}

fn active_page(monitor: &str) -> i64 {
    crate::mango::Mango::read().tags.get(monitor).and_then(|tags| tags.iter().find(|t| t.active).map(|t| t.index)).unwrap_or(1)
}

pub(crate) fn fullscreen(monitor: &str) -> bool {
    let m = crate::mango::Mango::read();
    let Some(active) = m.tags.get(monitor).and_then(|tags| tags.iter().find(|t| t.active)) else { return false };
    m.clients.iter().any(|c| c.monitor == monitor && c.fullscreen && !c.minimized && c.tags.contains(&active.index))
}

// ─── прилипание (как у Noctalia и Плазмы): к краям экрана с отступом, его середине и к соседям — их краям, серединам и
// краям с тем же отступом; рядом с целью (12 px экрана) край встаёт точно и видна направляющая
// ─── snapping (as in Noctalia and Plasma): to the screen's edges with a margin, its middle and to the neighbours, their
// edges, middles and edges plus the same margin; near a target (12 screen px) the edge lands exactly and a guide shows
const SNAP_PX: f32 = 12.0;
const SNAP_GAP: f32 = 16.0;

fn snap_targets(th: &Theme, id: &str, vertical: bool, sw: f32, sh: f32) -> Vec<f32> {
    let m = th.frame_t + SNAP_GAP;
    let mut t = if vertical { vec![m, sw / 2.0, sw - m] } else { vec![m, (sh - th.bar_h) / 2.0, sh - th.bar_h - SNAP_GAP] };
    RECTS.with(|r| for (oid, (x, y, w, h)) in r.borrow().iter() {
        if oid == id {
            continue;
        }
        let (a, l) = if vertical { (*x, *w) } else { (*y, *h) };
        t.extend([a, a + l / 2.0, a + l, a - SNAP_GAP, a + l + SNAP_GAP]);
    });
    t
}

fn nearest(v: f32, targets: &[f32]) -> Option<f32> {
    let reach = SNAP_PX / STAGE_K.get().max(0.2);
    targets.iter().copied().filter(|t| (t - v).abs() <= reach)
        .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
}

// перенос: левый край, середина или правый — что ближе к цели / a move: the left edge, the middle or the right, whichever is
// nearest a target
fn smart_move(th: &Theme, id: &str, r: (f32, f32, f32, f32), sw: f32, sh: f32) -> ((f32, f32), Vec<(bool, f32)>) {
    let (x, y, w, h) = r;
    let mut guides = Vec::new();
    let mut axis = |vertical: bool, a: f32, l: f32| -> f32 {
        let targets = snap_targets(th, id, vertical, sw, sh);
        let best = [0.0, l / 2.0, l].iter().filter_map(|k| nearest(a + k, &targets).map(|t| (t - (a + k), t)))
            .min_by(|p, q| p.0.abs().total_cmp(&q.0.abs()));
        match best {
            Some((d, t)) => { guides.push((vertical, t)); a + d }
            None => a,
        }
    };
    let nx = axis(true, x, w);
    let ny = axis(false, y, h);
    ((nx, ny), guides)
}

// край при растяжении / an edge while resizing
fn smart_edge(th: &Theme, id: &str, v: f32, vertical: bool, sw: f32, sh: f32) -> Option<f32> {
    nearest(v, &snap_targets(th, id, vertical, sw, sh))
}

// размер нового виджета: естественный, но не больше трети экрана / a new widget's size: its natural one, but at most a third of the screen
fn place_size(kind: &str, sw: f32, sh: f32) -> (f32, f32) {
    let (w, h) = natural(kind);
    let k = (sw / 1920.0).clamp(0.6, 2.0);
    ((w * k).min(sw / 3.0).max(MIN), (h * k).min(sh / 3.0).max(MIN))
}

fn carry_rect(th: &Theme, c: &Carry, sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let (w, h) = place_size(c.kind, sw, sh);
    let x = (c.x - w / 2.0).clamp(0.0, (sw - w).max(0.0));
    let y = (c.y - h / 2.0).clamp(0.0, (sh - th.bar_h - h).max(0.0));
    (x, y, w, h)
}

// свободное место: первое по строкам слева сверху, где виджет никого не задевает (с отступом); нет — середина экрана
// a free spot: the first, row by row from the top left, where the widget touches nobody (with the margin); none: the screen's middle
fn free_spot(th: &Theme, w: f32, h: f32, sw: f32, sh: f32) -> (f32, f32) {
    let m = th.frame_t + SNAP_GAP;
    let taken: Vec<(f32, f32, f32, f32)> = RECTS.with(|r| r.borrow().iter().map(|(_, r)| *r).collect());
    let free = |x: f32, y: f32| taken.iter().all(|(ox, oy, ow, oh)|
        x + w + SNAP_GAP <= *ox || *ox + ow + SNAP_GAP <= x || y + h + SNAP_GAP <= *oy || *oy + oh + SNAP_GAP <= y);
    let step = 24.0;
    let mut y = m;
    while y + h <= sh - th.bar_h - SNAP_GAP {
        let mut x = m;
        while x + w <= sw - m {
            if free(x, y) {
                return (x, y);
            }
            x += step;
        }
        y += step;
    }
    (((sw - w) / 2.0).round(), ((sh - th.bar_h - h) / 2.0).round())
}

fn snap(th: &Theme, v: f32, w: f32) -> f32 {
    if th.b("widgetGrid", false) {
        let cell = w / th.n("widgetGridCols", 24.0) as f32;
        (v / cell).round() * cell
    } else {
        v
    }
}

// ─── рамка виджета / a widget's frame ───

struct Built {
    widget: Box<dyn Widget>,
    area: Option<InputArea>,
}

fn frame(th: &Theme, hov: &Hover, d: &Desk, wd: &Value, sw: f32, sh: f32, wins: &[(f32, f32, f32, f32)], interactive: bool) -> Option<Built> {
    let id = s(wd, "id").to_string();
    let mut r = (num(wd, "x", 0.1) * sw, num(wd, "y", 0.1) * sh, (num(wd, "w", 0.2) * sw).max(MIN), (num(wd, "h", 0.2) * sh).max(MIN));
    if let Some((did, drag)) = &d.drag {
        if *did == id {
            r = drag.cur;
        } else if matches!(drag.grip, Grip::Move) && d.sel.contains(did) && d.sel.contains(&id) {
            // выделенные едут вместе с тем, за кого тянут / the selected ones ride along with the one being dragged
            r.0 += drag.cur.0 - drag.orig.0;
            r.1 += drag.cur.1 - drag.orig.1;
        }
    }
    let (x, y, w, h) = r;
    let editing = d.editing && interactive;
    let adaptive = wd.get("adaptive").and_then(|v| v.as_bool()).unwrap_or(true);
    // «прятаться под окнами» (неко, 15.12): окна не видят виджет — там, где лежит окно, в виджете вырезана дырка по форме окна,
    // и полупрозрачное окно показывает обои, а не виджет; где окна нет, виджет виден как обычно. Целиком под окном — не рисуем
    // "hide under windows" (neko, 15 Dec): windows don't see the widget: where a window lies, a hole the window's shape is cut
    // in the widget, so a translucent window shows the wallpaper, not the widget; where there's no window the widget shows as
    // usual. Wholly under a window: not drawn at all
    let over: Vec<(f32, f32, f32, f32)> = if !d.editing && adaptive {
        wins.iter().copied().filter(|(wx, wy, ww, wh)| *wx < x + w && wx + ww > x && *wy < y + h && wy + wh > y).collect()
    } else {
        Vec::new()
    };
    if over.iter().any(|(wx, wy, ww, wh)| *wx <= x && *wy <= y && wx + ww >= x + w && wy + wh >= y + h) {
        return None;
    }
    let u = w.min(h);
    let corner = th.frame_r.min(u / 4.0);
    let kind = s(wd, "type").to_string();
    // подложка — карточка; без неё — только у виджетов, которым она не нужна по устройству (мини-погода, кнопка-значок).
    // Режимы «стекло» и «без фона» убраны (неко, 15.12: не стыкуются с направлением), вместо них — общее размытие
    // the backing is a card; none only for widgets that don't need one by design (mini weather, the icon button). The "glass"
    // and "no backing" modes are gone (neko, 15 Dec: they don't fit the direction), the shared blur replaces them
    let bare = s(wd, "bg") == "none" && (kind == "wmini" || kind == "app");
    let pad = if kind == "image" { 0.0 } else { (u * 0.08).max(8.0) };
    let opts = wd.get("opts").cloned().unwrap_or_else(|| json!({}));
    let ctx = crate::desk_w::Ctx { th, hov, id: &id, opts: &opts, w: w - 2.0 * pad, h: h - 2.0 * pad, pad, corner, editing, still: !wins.is_empty() };
    let content = crate::desk_w::render(&kind, &ctx);
    // подложка: карточка, стекло (полупрозрачная, mango размывает под ней) или ничего
    // the backing: a card, glass (translucent, mango blurs under it) or nothing
    let back = Rectangle::new().width(w).height(h).radius(corner);
    let back_plane = true;
    let glass = (!bare && crate::glass::on()).then(|| if back_plane { crate::glass::own_backdrop(th, x, y) } else { crate::glass::backdrop(th, x, y) }).flatten();
    // общее размытие: размытые обои под виджетом и ровная полупрозрачность — отдельным слоем под содержимым
    // shared blur: the blurred wallpaper under the widget and an even translucency, a layer of its own under the content
    let under: Option<Box<dyn Widget>> = glass.map(|bg| Box::new(Rectangle::new().width(w).height(h).radius(corner).clip()
        .child(Stack::new(vec![
            Box::new(bg) as Box<dyn Widget>,
            Box::new(Rectangle::new().width(w).height(h).fill(crate::glass::even(th))),
        ]))) as Box<dyn Widget>);
    // мини-погода без карточки: размытые обои — под самой таблеткой. Повёрнутая капсула обрезает, внутри — обратно повёрнутый
    // кусок стола размером с виджет, так что обои стоят ровно (неко, 16.12: «у мини-погоды нет размытия, только прозрачность»)
    // the mini weather has no card: the blurred wallpaper goes under the pill itself. A turned capsule clips, and inside it a
    // piece of the desk the widget's size turned back, so the wallpaper stays straight (neko, 16 Dec: "no blur, only transparency")
    let under = if bare && kind == "wmini" && crate::glass::on() {
        crate::glass::own_backdrop(th, x, y).map(|bg| {
            let u = w.min(h);
            let (pl, pw) = (u * 1.09, u * 0.78);
            Box::new(Rectangle::new().width(w).height(h).align_child(amane::Start, amane::Start)
                .child(Rectangle::new().width(pl).height(pw).radius(pw / 2.0).translate((w - pl) / 2.0, (h - pw) / 2.0)
                    .rotate(-45.0).clip().align_child(amane::Start, amane::Start)
                    .child(Rectangle::new().width(w).height(h).translate((pl - w) / 2.0, (pw - h) / 2.0).rotate(45.0)
                        .align_child(amane::Start, amane::Start).child(bg)))) as Box<dyn Widget>
        })
    } else {
        under
    };
    let back = match (bare, &under) {
        (true, _) | (false, Some(_)) => back,
        // передняя зона: светлее рамки и панели, чтобы глаз цеплялся за виджеты (docs/dev/DESIGN.md, раздел 9) / the front zone:
        // lighter than the frame and the bar, so the eye catches on the widgets (docs/dev/DESIGN.md, section 9)
        (false, None) => back.fill(th.card.c()),
    };
    // блокнот обрезается по скруглённым углам карточки: его полосы идут до краёв / the notepad is clipped to the card's rounded
    // corners: its bands reach the edges
    let back = if kind == "note" { back.clip() } else { back };
    let mut layers: Vec<Box<dyn Widget>> = under.into_iter().collect();
    layers.push(Box::new(back.padding(pad).child(Row::new(vec![content]))));
    if editing {
        layers.push(Box::new(edit_overlay(th, d, &id, (x, y, w, h), corner, sw, sh)));
    }
    let wr = th.n("windowRadius", 20.0) as f32;
    for (wx, wy, ww, wh) in &over {
        layers.push(Box::new(Rectangle::new().width(*ww).height(*wh).translate((wx - x).round(), (wy - y).round())
            .radius(amane::Own(wr)).fill(amane::Mask)));
    }
    let widget = Box::new(Rectangle::new().width(w).height(h).translate(x.round(), y.round()).child(Stack::new(layers)));
    let area = Some(InputArea { x: x as i32, y: y as i32, width: w.ceil() as i32, height: h.ceil() as i32 });
    Some(Built { widget, area })
}

thread_local! {
    // где нажали, пока сдвиг ещё не дотянул до переноса / where the press landed while the shift hasn't grown into a move
    static PRESS: std::cell::Cell<Option<(f32, f32)>> = const { std::cell::Cell::new(None) };
    // прямоугольники виджетов стола и направляющие прилипания / the desktop widgets' rectangles and the snapping guides
    static RECTS: std::cell::RefCell<Vec<(String, (f32, f32, f32, f32))>> = const { std::cell::RefCell::new(Vec::new()) };
    static GUIDES: std::cell::RefCell<Vec<(bool, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
    static STAGE_K: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static DRAGGED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    static LASSO_AT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    static SCREEN: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((1920.0, 1080.0)) };
    // нажатие на карточку палитры: где и сдвинули ли / a press on a palette card: where, and whether it moved
    static PAL_PRESS: std::cell::Cell<Option<(f32, f32, bool)>> = const { std::cell::Cell::new(None) };
    // курсор над рамкой виджета (в координатах стола) — для меню по ПКМ / the pointer over a widget's outline (in desktop
    // coordinates), for the right-click menu
    static OVER: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };

}

// первый вызов (само нажатие) запоминает точку; перенос начинается, когда указатель ушёл дальше 4 px — тогда отдаёт точку нажатия
// the first call (the press itself) remembers the point; a move starts once the pointer goes past 4 px, then the press point is returned
fn moved_from(x: f32, y: f32) -> Option<(f32, f32)> {
    match PRESS.get() {
        None => {
            PRESS.set(Some((x, y)));
            None
        }
        Some((px, py)) if (x - px).hypot(y - py) > 4.0 => Some((px, py)),
        Some(_) => None,
    }
}

// правка: рамка, перенос, углы, шестерёнка и крестик / editing: the outline, moving, corners, the gear and the cross
fn edit_overlay(th: &Theme, d: &Desk, id: &str, r: (f32, f32, f32, f32), corner: f32, sw: f32, sh: f32) -> Stack {
    let (x, y, w, h) = r;
    let selected = d.options_for == id || d.sel.iter().any(|s| s == id);
    let bar_h = th.bar_h;
    let grab = |grip: Grip, ox: f32, oy: f32| {
        let id = id.to_string();
        move |p: amane::Point| {
            let (gx, gy) = (ox + p.x, oy + p.y);
            let th = Theme::read();
            let mut d = Desk::write();
            let drag = match &d.drag {
                Some((did, dr)) if *did == id => *dr,
                _ => {
                    // перенос начинается со сдвига, а не с нажатия: простой клик ничего не трогает и не пишет файл
                    // a move starts with a shift, not a press: a plain click touches nothing and writes no file
                    let Some(start) = moved_from(gx, gy) else { return };
                    let dr = Drag { grip, start, orig: (x, y, w, h), cur: (x, y, w, h) };
                    d.drag = Some((id.clone(), dr));
                    d.options_for.clear();
                    // тянут невыделенный — выделение переходит на него / a non-selected one is dragged: the selection moves to it
                    if !d.sel.contains(&id) {
                        d.sel = vec![id.clone()];
                    }
                    dr
                }
            };
            let (mx, my) = (gx - drag.start.0, gy - drag.start.1);
            let (ox, oy, ow, oh) = drag.orig;
            let grid = th.b("widgetGrid", false);
            // Shift — без прилипания, как у Noctalia и в графических редакторах / Shift: no snapping, as in Noctalia and
            // graphics editors
            let loose = amane::held().shift;
            let mut guides = Vec::new();
            let cur = match drag.grip {
                Grip::Move => {
                    let (nx, ny) = if loose {
                        (ox + mx, oy + my)
                    } else if grid {
                        (snap(&th, ox + mx, sw), snap(&th, oy + my, sw))
                    } else {
                        let ((nx, ny), g) = smart_move(&th, &id, (ox + mx, oy + my, ow, oh), sw, sh);
                        guides = g;
                        (nx, ny)
                    };
                    let (mut nx, mut ny) = (nx.clamp(0.0, (sw - ow).max(0.0)), ny.clamp(0.0, (sh - bar_h - oh).max(0.0)));
                    // группа целиком остаётся на экране: сдвиг ограничен общей рамкой выделенных / the whole group stays on
                    // screen: the shift is bounded by the selected ones' common frame
                    if d.sel.len() > 1 && d.sel.contains(&id) {
                        let (mut bx0, mut by0, mut bx1, mut by1) = (ox, oy, ox + ow, oy + oh);
                        RECTS.with(|r| for (rid, (rx, ry, rw, rh)) in r.borrow().iter() {
                            if d.sel.contains(rid) {
                                bx0 = bx0.min(*rx); by0 = by0.min(*ry); bx1 = bx1.max(rx + rw); by1 = by1.max(ry + rh);
                            }
                        });
                        nx = ox + (nx - ox).clamp(-bx0, sw - bx1);
                        ny = oy + (ny - oy).clamp(-by0, sh - bar_h - by1);
                    }
                    (nx, ny, ow, oh)
                }
                Grip::Corner(..) | Grip::Side(..) => {
                    let (xs, ys) = match drag.grip {
                        Grip::Corner(r, b) => (Some(r), Some(b)),
                        Grip::Side(true, far) => (Some(far), None),
                        Grip::Side(false, far) => (None, Some(far)),
                        Grip::Move => (None, None),
                    };
                    let (mut x1, mut y1, mut x2, mut y2) = (ox, oy, ox + ow, oy + oh);
                    let edge = |v: f32, vertical: bool, guides: &mut Vec<(bool, f32)>| -> f32 {
                        if loose {
                            return v;
                        }
                        if grid {
                            return snap(&th, v, sw);
                        }
                        match smart_edge(&th, &id, v, vertical, sw, sh) {
                            Some(t) => { guides.push((vertical, t)); t }
                            None => v,
                        }
                    };
                    match xs { Some(true) => x2 = edge(x2 + mx, true, &mut guides), Some(false) => x1 = edge(x1 + mx, true, &mut guides), None => {} }
                    match ys { Some(true) => y2 = edge(y2 + my, false, &mut guides), Some(false) => y1 = edge(y1 + my, false, &mut guides), None => {} }
                    x1 = x1.clamp(0.0, x2 - MIN);
                    y1 = y1.clamp(0.0, y2 - MIN);
                    x2 = x2.clamp(x1 + MIN, sw);
                    y2 = y2.clamp(y1 + MIN, sh - bar_h);
                    (x1, y1, x2 - x1, y2 - y1)
                }
            };
            if let Some((_, dr)) = &mut d.drag {
                dr.cur = cur;
            }
            GUIDES.with(|g| *g.borrow_mut() = guides);
        }
    };
    let commit = move || {
        PRESS.set(None);
        GUIDES.with(|g| g.borrow_mut().clear());
        let mut d = Desk::write();
        let Some((id, dr)) = d.drag.take() else { return };
        DRAGGED.set(Some(std::time::Instant::now()));
        let (x, y, w, h) = dr.cur;
        // остальные выделенные — на тот же сдвиг / the other selected ones by the same shift
        if matches!(dr.grip, Grip::Move) && d.sel.contains(&id) {
            let (dx, dy) = ((dr.cur.0 - dr.orig.0) / sw, (dr.cur.1 - dr.orig.1) / sh);
            let others: Vec<String> = d.sel.iter().filter(|s| **s != id).cloned().collect();
            for v in d.list.iter_mut().filter(|v| others.iter().any(|o| v["id"] == o.as_str())) {
                shift_by(v, dx, dy, sh);
            }
        }
        if let Some(Value::Object(m)) = d.list.iter_mut().find(|v| v["id"] == id.as_str()) {
            m.insert("x".into(), json!(x / sw));
            m.insert("y".into(), json!(y / sh));
            m.insert("w".into(), json!(w / sw));
            m.insert("h".into(), json!(h / sh));
        }
        save(&d.list);
    };
    let mut parts: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(w).height(h).radius(corner)
        .border(2.0, if selected { th.accent.c() } else { th.accent.a(0.55) })
        .cursor(Pointer)
        // пустой клик: в правке нажатие не должно доходить до содержимого (таймер не стартует, кнопка не жмётся)
        // an empty click: while editing a press must not reach the contents (the timer doesn't start, the button isn't pressed)
        // ПКМ — меню виджета: настроить, удалить (неко, 15.12: крестик и шестерёнка на самом виджете — лишнее); ЛКМ — выбрать
        // right-click: the widget's menu, configure or remove (neko, 15 Dec: a cross and a gear on the widget itself are too
        // much); left-click selects it
        .on_move(move |p| OVER.with(|c| c.set((x + p.x, y + p.y))))
        .on_click({
            let id = id.to_string();
            move |b| {
                if b == amane::Button::Right {
                    widget_menu(&id, sw, sh);
                } else {
                    // клик, которым закончился перенос, — не клик / the click that ended a move isn't a click
                    if DRAGGED.take().is_some_and(|t| t.elapsed().as_millis() < 300) {
                        return;
                    }
                    let mut d = Desk::write();
                    if d.options_for != id {
                        d.options_for.clear();
                    }
                    // клик выделяет, Shift+клик добавляет или убирает / a click selects, Shift+click adds or removes
                    if amane::held().shift {
                        if let Some(i) = d.sel.iter().position(|s| *s == id) { d.sel.remove(i); } else { d.sel.push(id.clone()); }
                    } else {
                        d.sel = vec![id.clone()];
                    }
                }
            }
        })
        .on_drag(grab(Grip::Move, x, y))
        .on_release(commit))];
    for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
        let (cx, cy) = (if right { w - 13.0 } else { -5.0 }, if bottom { h - 13.0 } else { -5.0 });
        parts.push(Box::new(Rectangle::new().width(18.0).height(18.0).radius(9.0).fill(th.accent.c()).border(2.0, th.frame.c())
            .translate(cx, cy).cursor(Pointer)
            .on_drag(grab(Grip::Corner(right, bottom), x + cx, y + cy))
            .on_release(commit)));
    }
    // ручки на сторонах — тянуть одну сторону (у выбранного; у крошечных — нет, им хватает углов)
    // handles on the sides, to pull one side (on the selected one; tiny ones have none, the corners are enough)
    if selected && w >= 72.0 && h >= 72.0 {
        for (horizontal, far) in [(true, false), (true, true), (false, false), (false, true)] {
            let (hw, hh) = if horizontal { (8.0, 26.0) } else { (26.0, 8.0) };
            let (cx, cy) = if horizontal { (if far { w - hw / 2.0 - 2.0 } else { -hw / 2.0 + 2.0 }, (h - hh) / 2.0) }
                else { ((w - hw) / 2.0, if far { h - hh / 2.0 - 2.0 } else { -hh / 2.0 + 2.0 }) };
            parts.push(Box::new(Rectangle::new().width(hw).height(hh).radius(4.0).fill(th.accent.c()).border(1.5, th.frame.c())
                .translate(cx, cy).cursor(Pointer)
                .on_drag(grab(Grip::Side(horizontal, far), x + cx, y + cy))
                .on_release(commit)));
        }
    }
    Stack::new(parts)
}

fn widget_menu(id: &str, sw: f32, sh: f32) {
    let th = Theme::read();
    let kind = Desk::read().list.iter().find(|v| v["id"] == id).map(|v| s(v, "type").to_string()).unwrap_or_default();
    let tpl = templates().into_iter().find(|tp| tp.kind == kind);
    let name = tpl.as_ref().map(|tp| tp.name).unwrap_or("");
    let (k, x0, y0) = stage(&th, sw, sh, 1.0);
    drop(th);
    let (px, py) = OVER.with(|c| c.get());
    let anchor = crate::menu::Anchor::BottomLeft { left: x0 + px * k, bottom: sh - (y0 + py * k), screen_w: sw };
    let (i1, i2, i3) = (id.to_string(), id.to_string(), id.to_string());
    let group: Vec<String> = { let d = Desk::read(); if d.sel.len() > 1 && d.sel.iter().any(|s| s == id) { d.sel.clone() } else { Vec::new() } };
    if !group.is_empty() {
        // выделено несколько: выровнять и распределить / several selected: align and distribute
        let mut items = vec![crate::menu::header(format!("{} {}", group.len(), t("виджета")), t("выделение"))];
        for (icon_name, text, how) in [
            ("align_left", t("по левому краю"), Align::Left), ("align_center", t("по центру"), Align::Center),
            ("align_right", t("по правому краю"), Align::Right), ("align_top", t("по верху"), Align::Top),
            ("align_middle", t("по середине"), Align::Middle), ("align_bottom", t("по низу"), Align::Bottom),
        ] {
            items.push(crate::menu::item(icon_name, text, move || align_sel(how)));
        }
        if group.len() > 2 {
            items.push(crate::menu::sep());
            items.push(crate::menu::item("distribute_h", t("распределить по ширине"), || align_sel(Align::SpreadX)));
            items.push(crate::menu::item("distribute_v", t("распределить по высоте"), || align_sel(Align::SpreadY)));
        }
        items.push(crate::menu::sep());
        items.push(crate::menu::item("copy", t("дублировать"), || { let sel = Desk::read().sel.clone(); for i in &sel { duplicate(i) } }).hint("Ctrl+D"));
        items.push(crate::menu::item("bin", t("удалить"), || { let sel = Desk::read().sel.clone(); for i in &sel { remove(i) } Desk::write().sel.clear(); }).hint("Delete").danger());
        crate::menu::open_inline(items, anchor);
        return;
    }
    let mut items = vec![crate::menu::header(name.to_string(), t("виджет"))];
    items.push(crate::menu::item("settings", t("настроить"), move || Desk::write().options_for = i1.clone()));
    items.push(crate::menu::item("copy", t("дублировать"), move || duplicate(&i2)));
    items.push(crate::menu::sep());
    items.push(crate::menu::item("bin", t("удалить"), move || remove(&i3)).hint("Delete").danger());
    crate::menu::open_inline(items, anchor);
}

// копия рядом, со всеми настройками; не влезает правее — ниже / a copy next to it with all its settings; doesn't fit to the
// right, then below
fn duplicate(id: &str) {
    let mut d = Desk::write();
    let Some(src) = d.list.iter().find(|v| v["id"] == id).cloned() else { return };
    let mut w = src.clone();
    let (x, y, ww, hh) = (num(&src, "x", 0.0), num(&src, "y", 0.0), num(&src, "w", 0.1), num(&src, "h", 0.1));
    let (nx, ny) = if x + 2.0 * ww + 0.01 <= 1.0 { (x + ww + 0.01, y) } else if y + 2.0 * hh + 0.01 <= 0.95 { (x, y + hh + 0.01) } else { ((x + 0.03).min(1.0 - ww), (y + 0.03).min(0.95 - hh)) };
    if let Value::Object(m) = &mut w {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        m.insert("id".into(), json!(format!("w{ms}-{}", rand_id())));
        m.insert("x".into(), json!(nx));
        m.insert("y".into(), json!(ny));
    }
    d.list.push(w);
    save(&d.list);
}

// ─── задний план — в окне обоев / the background plane, in the wallpaper window ───

pub fn back_layer(th: &Theme, monitor: &Monitor) -> Option<(Box<dyn Widget>, Vec<InputArea>)> {
    let d = Desk::read();
    let _tick = Tick::read();
    // в правке задний план рисует сам редактор — но только когда круг правки раскрылся целиком / in edit mode the editor draws
    // the background plane itself, but only once the editing circle has fully opened
    if (d.editing && edit_covers()) || fullscreen(&monitor.name) {
        return None;
    }
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    let page = active_page(&monitor.name);
    let list = mine(&d, th, &monitor.name, page, Some("back"));
    if list.is_empty() {
        return None;
    }
    let wins = crate::mango::window_rects(&crate::mango::Mango::read(), &monitor.name);
    let hov = Hover::read();
    let mut areas = Vec::new();
    let items: Vec<Box<dyn Widget>> = list.iter().filter_map(|wd| frame(th, &hov, &d, wd, sw, sh, &wins, false)).map(|b| {
        areas.extend(b.area);
        b.widget
    }).collect();
    Some((Box::new(Stack::new(items).width(sw).height(sh)), areas))
}

// prismshell: виджеты заднего плана — своё окно размером ровно с их общую рамку, над обоями и под частицами. Раньше они
// рисовались в окне обоев во весь экран, и крутящаяся кассета перерисовывала 1920×1080 тридцать раз в секунду, а с ней и
// картинку (замер неко, 19.11: окно обоев 39 кадров/с, 78 сцен vello, главный поток шелла 20–45 %)
// background widgets are their own window exactly the size of their shared box, over the wallpaper and under the particles. They
// used to be drawn in the full-screen wallpaper window, and a spinning cassette repainted 1920×1080 thirty times a second, the
// picture with it (neko's profile, 19 Nov: the wallpaper window at 39 fps, 78 vello scenes, the shell's main thread at 20–45 %)
pub fn back_view(monitor: &Monitor) -> LayerWindow {
    let th = Theme::read();
    let (_, token) = crate::videowall::for_window(&monitor.name);
    let base = LayerWindow::new();
    let found = back_layer(&th, monitor);
    let bbox = found.as_ref().and_then(|(_, areas)| {
        let x0 = areas.iter().map(|a| a.x).min()?;
        let y0 = areas.iter().map(|a| a.y).min()?;
        let x1 = areas.iter().map(|a| a.x + a.width).max()?;
        let y1 = areas.iter().map(|a| a.y + a.height).max()?;
        Some((x0.max(0), y0.max(0), (x1 - x0.max(0)).max(1), (y1 - y0.max(0)).max(1)))
    });
    let win = match (found, bbox) {
        (Some((layer, areas)), Some((bx, by, bw, bh))) => {
            let areas: Vec<InputArea> = areas.into_iter().map(|a| InputArea { x: a.x - bx, y: a.y - by, ..a }).collect();
            base.width(bw as f32).height(bh as f32)
                .anchor_horizontal(amane::Horizontal::Left)
                .anchor_vertical(amane::Vertical::Top)
                .margin(amane::Margin { top: by, right: 0, bottom: 0, left: bx })
                .layer(Layer::Background)
                .space(Zone::Ignore)
                .input_region(areas)
                .namespace("prismshell-backwidgets")
                .child(Rectangle::new().width(bw as f32).height(bh as f32).clip()
                    .child(Rectangle::new().width(monitor.width as f32).height(monitor.height as f32).translate(-bx as f32, -by as f32).child(Stack::new(vec![layer]))))
        }
        _ => base.width(1.0).height(1.0).layer(Layer::Background).space(Zone::Ignore).click_through()
            .namespace("prismshell-backwidgets").visible(false).child(Rectangle::new().width(1.0).height(1.0)),
    };
    if token > 0 { win.raise(token) } else { win }
}

// ─── слой виджетов / the widget layer ───

pub fn view(monitor: &Monitor) -> LayerWindow {
    let th = Theme::read();
    let d = Desk::read();
    let _tick = Tick::read();
    let hov = Hover::read();
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    let mon = monitor.name.clone();
    let editing = d.editing;
    let page = active_page(&mon);
    // правка уходит так же, как пришла (неко, 15.12): пока анимация не кончилась, редактор ещё рисуется / edit mode leaves the
    // way it came (neko, 15 Dec): until the animation is over the editor is still drawn
    let ek_raw = crate::motion::morph_soft("desk-edit", editing);
    if (ek_raw - if editing { 1.0 } else { 0.0 }).abs() > 0.002 {
        amane::request_frame();
    }
    let showing = editing || ek_raw > 0.004;
    let choosing = CHOOSING.load(std::sync::atomic::Ordering::Acquire);
    let hidden = fullscreen(&mon) && !showing;
    // prismshell: правка появляется плавно — затемнение проявляется, полоса подсказки съезжает сверху (неко, 19.11: «у
    // редактора нет анимации появления») / edit mode comes in smoothly: the dimming fades in, the hint bar slides down from the
    // top (neko, 19 Nov: "the editor has no appear animation")
    // появление — кругом из левого нижнего угла, как смена обоев (неко, 16.12: «чтобы не было этого резкого перемещения
    // окон»): внутри круга редактор сразу в готовом виде, снаружи — живой стол; выход — задом наперёд
    // the appearance is a circle from the bottom left corner, like changing the wallpaper (neko, 16 Dec: "so there's no abrupt
    // jump of the windows"): inside the circle the editor is already in its final state, outside it the live desktop; leaving
    // runs backwards
    let reveal = ek_raw.clamp(0.0, 1.0);
    let ek = if showing && !crate::motion::reduced() { 1.0 } else { reveal };
    // в правке стол поверх окон (окна разъезжаются плашками), иначе — под ними / while editing the desktop is above the windows
    // (they slide apart as plates), otherwise below them
    let win = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(if showing && !(choosing && !crate::mangocfg::chooser_over_shell()) { Layer::Overlay } else { Layer::Bottom })
        .space(Zone::Ignore)
        .namespace("prismshell-widgets")
        .keyboard(if editing && !choosing { Keyboard::Exclusive } else { Keyboard::OnDemand })
        .on_key(|k| if crate::note::on_key(k) {
            // стрелки и Ctrl+Z/Y в блокноте / the arrows and Ctrl+Z/Y in the notepad
        } else if editing_save_chord() {
            // Ctrl+S — «готово» (неко, 15.12) / Ctrl+S is "done" (neko, 15 Dec)
            if Desk::read().editing { toggle_edit() }
        } else if k == Key::Delete && Desk::read().editing && (!Desk::read().options_for.is_empty() || !Desk::read().sel.is_empty()) {
            let (one, many) = { let d = Desk::read(); (d.options_for.clone(), d.sel.clone()) };
            for id in if many.is_empty() { vec![one] } else { many } {
                remove(&id);
            }
            Desk::write().sel.clear();
        } else if Desk::read().editing && edit_keys(k) {
            // стрелки, Ctrl+D, Ctrl+A / the arrows, Ctrl+D, Ctrl+A
        } else if k == Key::Escape {
            let mut d = Desk::write();
            if d.carry.is_some() { d.carry = None } else if !d.options_for.is_empty() { d.options_for.clear() } else if !d.sel.is_empty() { d.sel.clear() } else if d.editing { drop(d); toggle_edit() }
        });
    if hidden {
        // в полноэкранной игре — пусто и без кликов (окно не прячем: так надёжнее) / in a full-screen game: empty and click-through (the window isn't hidden: safer)
        return win.click_through().child(Rectangle::new().width(1.0).height(1.0));
    }
    let wins = crate::mango::window_rects(&crate::mango::Mango::read(), &mon);
    let list = mine(&d, &th, &mon, page, if showing { None } else { Some("front") });
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    let mut areas: Vec<InputArea> = Vec::new();
    // в правке стол — уменьшенной «сценой» под палитрой (неко, 14.12): всё на ней в координатах настоящего экрана, сцена лишь
    // масштабирована (Аманэ пересчитывает щелчки сама) / while editing the desktop is a shrunk "stage" under the palette (neko,
    // 14 Dec): everything on it is in the real screen's coordinates, the stage is only scaled (Amane maps the clicks itself)
    let (stage_k, stage_x, stage_y) = stage(&th, sw, sh, ek);
    let mut stage_layers: Vec<Box<dyn Widget>> = Vec::new();

    if showing {
        // фон правки — размытые обои под лёгкой вуалью цвета рамки (рисунок неко, 14.12): сцена отделяется от фона, а не тонет в
        // сплошной заливке / the editing backdrop is the blurred wallpaper under a light veil of the frame colour (neko's drawing,
        // 14 Dec): the stage stands apart from it instead of sinking into a flat fill
        let pic = crate::wallpaper::still(&th.wallpaper);
        let ka = crate::motion::alpha(ek);
        if pic.is_empty() {
            layers.push(Box::new(Rectangle::new().width(sw).height(sh).fill(th.frame.a(ka))));
        } else {
            layers.push(Box::new(Rectangle::new().width(sw).height(sh).opacity(ka)
                .fill(amane::Image::cover(pic.clone()).thumbnail(480, 270).blurred(10))
                .child(Rectangle::new().width(sw).height(sh).fill(th.frame.a(0.35)))));
        }
        // холст: клик по пустому месту закрывает настройки / the canvas: a click on empty space closes the options
        let canvas = Rectangle::new().width(sw).height(sh);
        let canvas = if pic.is_empty() { canvas.fill(th.surface.c()) } else { canvas.fill(crate::ui::small_cover(pic, sw * stage_k, sh * stage_k)) };
        let dim = Rectangle::new().width(sw).height(sh).fill(Color::rgba(0, 0, 0, 50));
        // клик по пустому месту снимает выделение и закрывает настройки; протяжка — рамка выделения
        // a click on empty space drops the selection and closes the options; a drag draws the selection frame
        stage_layers.push(Box::new(canvas.child(dim)
            .on_click(|_| {
                // клик, которым закончилась рамка, — не клик / the click that ended a frame isn't a click
                if LASSO_AT.take().is_some_and(|t| t.elapsed().as_millis() < 300) || Desk::read().lasso.is_some() {
                    return;
                }
                let mut d = Desk::write();
                d.options_for.clear();
                if !amane::held().shift {
                    d.sel.clear();
                }
            })
            .on_drag(|p| {
                let Some((x0, y0)) = moved_from(p.x, p.y) else { return };
                Desk::write().lasso = Some((x0, y0, p.x, p.y));
            })
            .on_release(|| {
                PRESS.set(None);
                let mut d = Desk::write();
                let Some((x0, y0, x1, y1)) = d.lasso.take() else { return };
                LASSO_AT.set(Some(std::time::Instant::now()));
                let (lx, ly, rx, ry) = (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
                let hit: Vec<String> = RECTS.with(|r| r.borrow().iter()
                    .filter(|(_, (x, y, w, h))| *x < rx && x + w > lx && *y < ry && y + h > ly)
                    .map(|(id, _)| id.clone()).collect());
                if !amane::held().shift {
                    d.sel.clear();
                }
                for id in hit {
                    if !d.sel.contains(&id) {
                        d.sel.push(id);
                    }
                }
            })));
        if th.b("widgetGrid", false) {
            stage_layers.push(Box::new(Rectangle::new().width(sw).height(sh).opacity(crate::motion::alpha(ek)).child(grid_dots(&th, sw, sh))));
        }
        areas.push(InputArea { x: 0, y: 0, width: sw as i32, height: sh as i32 });
    }

    // где стоят виджеты — для прилипания к соседям / where the widgets stand, for snapping to the neighbours
    RECTS.with(|r| *r.borrow_mut() = list.iter().map(|wd| (s(wd, "id").to_string(),
        (num(wd, "x", 0.0) * sw, num(wd, "y", 0.0) * sh, num(wd, "w", 0.2) * sw, num(wd, "h", 0.2) * sh))).collect());
    STAGE_K.set(stage_k);
    SCREEN.set((sw, sh));
    for wd in &list {
        if let Some(b) = frame(&th, &hov, &d, wd, sw, sh, &wins, true) {
            if showing {
                stage_layers.push(b.widget);
            } else {
                layers.push(b.widget);
                if let Some(a) = b.area {
                    areas.push(a);
                }
            }
        }
    }

    if showing {
        // виджет в руке — призраком в натуральную величину, где он встанет / the widget in hand as a life-size ghost where it
        // will land
        if let Some(c) = d.carry.as_ref().filter(|c| c.mon == mon && c.on_stage) {
            let (x, y, w, h) = carry_rect(&th, c, sw, sh);
            let opts = templates().into_iter().find(|t| t.kind == c.kind).map(|t| template_opts(&t)).unwrap_or_else(|| json!({}));
            let bg = if c.kind == "wmini" || c.kind == "app" { "none" } else { "card" };
            stage_layers.push(Box::new(Rectangle::new().width(w).height(h).translate(x, y).opacity(0.85)
                .child(Stack::new(vec![
                    Box::new(miniature(&th, &hov, &format!("ghost-{}", c.kind), c.kind, &opts, bg, 1.0, w, h, w, h)) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(w).height(h).radius(th.frame_r.min(w.min(h) / 4.0)).border(2.0 / stage_k, th.accent.c())),
                ]))));
        }
        // рамка выделения / the selection frame
        if let Some((x0, y0, x1, y1)) = d.lasso {
            let (x, y, w, h) = (x0.min(x1), y0.min(y1), (x1 - x0).abs().max(1.0), (y1 - y0).abs().max(1.0));
            stage_layers.push(Box::new(Rectangle::new().width(w).height(h).translate(x, y).radius(8.0 / stage_k)
                .fill(th.accent.a(0.12)).border(1.5 / stage_k, th.accent.a(0.8))));
        }
        // направляющие прилипания / the snapping guides
        for (vertical, at) in GUIDES.with(|g| g.borrow().clone()) {
            let t = (2.0 / stage_k).max(1.0);
            let line = if vertical { Rectangle::new().width(t).height(sh).translate(at - t / 2.0, 0.0) } else { Rectangle::new().width(sw).height(t).translate(0.0, at - t / 2.0) };
            stage_layers.push(Box::new(line.fill(th.accent.a(0.9))));
        }
        // сцена: уменьшенный стол со скруглёнными углами / the stage: the shrunk desktop with rounded corners
        layers.push(Box::new(Rectangle::new().width(sw).height(sh).origin(0.0, 0.0).scale(stage_k).translate(stage_x, stage_y)
            .radius(amane::Own(24.0 / stage_k)).clip().child(Stack::new(std::mem::take(&mut stage_layers)).width(sw).height(sh))));
        // светлая кайма, как у фотографии на столе: поверх сцены, в экранных координатах / a light rim, like a photo lying on a
        // desk: over the stage, in screen coordinates
        layers.push(Box::new(Rectangle::new().width(sw * stage_k).height(sh * stage_k).translate(stage_x, stage_y)
            .radius(amane::Own(24.0)).border(6.0, th.text.a(0.9 * ek))));
        // окна разъезжаются плашками к ближнему краю и возвращаются при выходе (неко, 15.12: «окна остаются сверху»); настоящие
        // окна в это время под редактором / the windows slide apart as plates to the nearer edge and come back on leaving (neko,
        // 15 Dec: "the windows stay on top"); the real ones are under the editor meanwhile
        let e = ek * ek * (3.0 - 2.0 * ek);
        let wr = th.n("windowRadius", 20.0) as f32;
        for &(x, y, w, h) in &wins {
            let left = x + w / 2.0 < sw / 2.0;
            let dx = if left { -(x + w + 40.0) } else { sw - x + 40.0 };
            layers.push(Box::new(Rectangle::new().width(w).height(h).translate((x + dx * e).round(), y)
                .radius(amane::Own(wr)).fill(th.surface.c()).border(1.0, th.line.c())));
        }
        // своя рамка экрана: снизу она тянется вслед за уехавшей панелью и замыкается тонкой полосой (рисунок неко, 15.12)
        // our own screen frame: at the bottom it stretches after the departed bar and closes with a thin band (neko's drawing)
        let ft = th.frame_t;
        let bottom = (th.bar_h + (ft - th.bar_h) * e).round();
        layers.push(Box::new(Rectangle::new().width(sw).height(sh).fill(th.frame.c())
            .padding(Padding { top: ft, right: ft, bottom, left: ft })
            .child(Rectangle::new().width(amane::Parent).height(amane::Parent).radius(th.frame_r).fill(amane::Mask))));
        // палитра сверху / the palette on top
        let carrying = d.carry.as_ref().filter(|c| c.mon == mon).map(|c| c.kind);
        layers.push(Box::new(palette(&th, &hov, &mon, page, carrying, sw, sh, ek, (stage_k, stage_x, stage_y))));
        layers.push(Box::new(dock(&th, &hov, carrying.is_some(), d.sel.len(), sw * stage_k, sw, sh, ek)));
        // настройки виджета — листом снизу / a widget's options as a sheet at the bottom
        // уезжает вниз так же, как выехал (неко, 16.12: «у настроек виджетов нет анимаций появления и исчезновения»): пока
        // лист не скрылся, рисуется последний открытый / slides down the way it came (neko, 16 Dec: "the widget options have no
        // appear and disappear animations"): until the sheet is gone, the last open one is drawn
        if let Some(wd) = list.iter().find(|w| s(w, "id") == d.options_for).filter(|_| editing) {
            LAST_SHEET.with(|l| *l.borrow_mut() = Some(wd.clone()));
            layers.push(Box::new(options(&th, &hov, wd, page, sw, sh, true)));
        } else if let Some(wd) = LAST_SHEET.with(|l| l.borrow().clone()) {
            let k = SHEET.with(|a| { let mut a = a.borrow_mut(); a.1.to(0.0); a.1.value() });
            if k > 0.004 {
                layers.push(Box::new(options(&th, &hov, &wd, page, sw, sh, false)));
            } else {
                LAST_SHEET.with(|l| *l.borrow_mut() = None);
            }
        }
        // меню виджета по ПКМ — внутри окна редактора / the widget's right-click menu, inside the editor window
        if let Some(m) = crate::menu::inline_view(sw, sh) {
            layers.push(m);
        }
    }
    // рамка выделения на столе — над виджетами (неко, 16.12) / the desktop selection frame, above the widgets (neko, 16 Dec)
    if !showing && let Some(sel) = crate::wallpaper::selection(&th, monitor) {
        layers.push(Box::new(sel));
    }
    let all = Stack::new(layers).width(sw).height(sh);
    REVEAL.set(if showing { reveal } else { 0.0 });
    if showing && reveal < 0.999 && !crate::motion::reduced() {
        let (cx, cy, far) = crate::wallpaper::corner(&th, sw, sh);
        // пружина правки уже плавная — без второго смягчения / the editing spring is smooth already, no second easing
        let k = reveal;
        // снаружи круга — стол как обычно: виджеты переднего плана, без правки / outside the circle the desktop as usual: the
        // front widgets, not in edit mode
        let plain: Vec<Box<dyn Widget>> = mine(&d, &th, &mon, page, Some("front")).iter()
            .filter_map(|wd| frame(&th, &hov, &d, wd, sw, sh, &wins, false)).map(|b| b.widget).collect();
        drop(d);
        return win.input_region(areas).child(Stack::new(vec![
            Box::new(Stack::new(plain).width(sw).height(sh)) as Box<dyn Widget>,
            Box::new(crate::wallpaper::circle(cx, cy, far * k, sw, sh, all)),
        ]).width(sw).height(sh));
    }
    drop(d);
    win.input_region(areas).child(all)
}

fn grid_dots(th: &Theme, sw: f32, sh: f32) -> Stack {
    let cell = sw / th.n("widgetGridCols", 24.0) as f32;
    let mut dots: Vec<Box<dyn Widget>> = Vec::new();
    let mut y = 0.0;
    while y <= sh + 1.0 {
        let mut x = 0.0;
        while x <= sw + 1.0 {
            dots.push(Box::new(Rectangle::new().width(3.0).height(3.0).radius(1.5).fill(th.text.a(0.35)).translate(x - 1.5, y - 1.5)));
            x += cell;
        }
        y += cell;
    }
    Stack::new(dots)
}

// ─── палитра правки / the editing palette ───
// Сверху — карточки заготовок с живым предпросмотром (в нынешних цветах и шрифтах), под ними — точки сетки, способ выделения
// и «готово»; стол под палитрой уменьшен (stage). Два пути (неко, 14.12): выбрал карточку — рисуешь рамку, и она сразу
// становится виджетом; или сначала рамка — сцена темнеет, палитра светится и ждёт выбора
// On top, template cards with a live preview (in the current colours and fonts), under them the grid dots, the selection mode
// and "done"; the desktop under the palette is shrunk (stage). Two ways (neko, 14 Dec): pick a card, then draw a frame and it
// becomes the widget at once; or draw the frame first: the stage darkens, the palette glows and waits for a pick

const PAL_CARD_W: f32 = 176.0;
const PAL_PREV_H: f32 = 104.0;
const PAL_CARD_H: f32 = PAL_PREV_H + 40.0;
const PAL_CTL_H: f32 = 40.0;
// палитра прилегает к верхнему краю, док с управлением и «готово» — к нижнему (рисунок неко, 14.12) / the palette hugs the top
// edge, the dock with the controls and "done" the bottom one (neko's drawing, 14 Dec)
const PAL_H: f32 = 18.0 + PAL_CARD_H + 18.0;
const DOCK_H: f32 = 18.0 + PAL_CTL_H + 18.0;

// масштаб и место уменьшенного стола под палитрой (ek — насколько правка открыта) / the shrunk desktop's scale and place under
// the palette (ek: how far edit mode is open)
fn stage(th: &Theme, sw: f32, sh: f32, ek: f32) -> (f32, f32, f32) {
    let _ = th;
    let top = PAL_H + 20.0;
    let full = ((sh - top - DOCK_H - 20.0) / sh).min((sw - 48.0) / sw).clamp(0.3, 1.0);
    let k = 1.0 + (full - 1.0) * ek;
    ((k), ((sw - sw * k) / 2.0).round(), (top * ek).round())
}

// у каждого вида — свой естественный размер для предпросмотра / each kind has its natural size for the preview
fn natural(kind: &str) -> (f32, f32) {
    match kind {
        "clock" | "date" => (280.0, 150.0),
        "player" => (320.0, 170.0),
        "weather" | "glance" => (320.0, 180.0),
        "wmini" | "app" => (230.0, 84.0),
        "calc" => (220.0, 300.0),
        "console" | "note" => (320.0, 210.0),
        "model" => (200.0, 200.0),
        _ => (250.0, 165.0),
    }
}

// виджет в миниатюре: построен в размере vw×vh и уменьшен в коробку bw×bh / a widget in miniature: built at vw×vh and shrunk
// into a bw×bh box
#[allow(clippy::too_many_arguments)]
fn miniature(th: &Theme, hov: &Hover, id: &str, kind: &str, opts: &Value, bg: &str, alpha: f32, vw: f32, vh: f32, bw: f32, bh: f32) -> Rectangle {
    let u = vw.min(vh);
    let corner = th.frame_r.min(u / 4.0);
    let pad = if kind == "image" { 0.0 } else { (u * 0.08).max(8.0) };
    let ctx = crate::desk_w::Ctx { th, hov, id, opts, w: vw - 2.0 * pad, h: vh - 2.0 * pad, pad, corner, editing: false, still: true };
    let content = crate::desk_w::render(kind, &ctx);
    let card = Rectangle::new().width(vw).height(vh).radius(corner);
    let _ = alpha;
    let card = if bg == "none" && (kind == "wmini" || kind == "app") { card } else { card.fill(th.card.c()) };
    let k = (bw / vw).min(bh / vh);
    // сверху — пустой щелчок: кнопки превью (плеер, таймер) не жмутся по-настоящему (неко, 16.12); перенос карточки идёт
    // своим чередом — он у карточки, а не у щелчка / on top an empty click: the preview's buttons (the player, the timer) aren't
    // really pressed (neko, 16 Dec); dragging the card goes on as usual, that belongs to the card, not to the click
    Rectangle::new().width(bw).height(bh).clip().align_child(Center, Center)
        .child(Stack::new(vec![
            Box::new(Rectangle::new().width(bw).height(bh).align_child(Center, Center)
                .child(card.clip().padding(pad).child(Row::new(vec![content])).scale(k))) as Box<dyn Widget>,
            Box::new(Rectangle::new().width(bw).height(bh).on_click(|_| {})),
        ]))
}

fn template_opts(tp: &Tpl) -> Value {
    let mut m = serde_json::Map::new();
    for o in &tp.opts {
        m.insert(o.key.to_string(), o.def.clone());
    }
    Value::Object(m)
}

thread_local! {
    // прокрутка ленты карточек: (анимация, куда едем) / the card strip's scroll: (the animation, where it's heading)
    static PAL_SCROLL: std::cell::RefCell<(amane::Animation, f32)> = std::cell::RefCell::new((amane::Animation::new(0.0), 0.0));
}

fn pal_scroll_to(target: f32) {
    PAL_SCROLL.with(|p| {
        let mut p = p.borrow_mut();
        if (p.1 - target).abs() > 0.5 {
            let now = p.0.value();
            p.0 = crate::motion::glide(now);
            p.0.to(target);
            p.1 = target;
        }
    });
    amane::request_frame();
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn palette(th: &Theme, hov: &Hover, mon: &str, page: i64, carrying: Option<&'static str>, sw: f32, sh: f32, ek: f32,
           stage: (f32, f32, f32)) -> Rectangle {
    let w = (sw - 48.0).min(1500.0);
    let inner = w - 32.0;
    let tpls = templates();
    let n = tpls.len() as f32;
    let strip_w = n * PAL_CARD_W + (n - 1.0) * 10.0;
    let max_scroll = (strip_w - inner).max(0.0);
    let scroll = PAL_SCROLL.with(|p| p.borrow().0.value()).clamp(0.0, max_scroll);
    let px = ((sw - w) / 2.0).round();
    let cards: Vec<Box<dyn Widget>> = tpls.iter().enumerate().map(|(i, tp)| -> Box<dyn Widget> {
        let id = crate::ui::id(format!("desk-pal-{}", tp.kind));
        let on = carrying == Some(tp.kind);
        let lit = crate::motion::morph_soft(crate::ui::id(format!("desk-pal-{}-lit", tp.kind)), hov.is(id) || on).clamp(0.0, 1.0);
        let fill = crate::parts::mix_color(th.card.c(), if on { th.accent.c() } else { th.text.c() }, if on { 0.22 } else { 0.06 } * lit);
        let opts = template_opts(tp);
        let bg = if tp.kind == "wmini" || tp.kind == "app" { "none" } else { "card" };
        let (vw, vh) = natural(tp.kind);
        let pv = miniature(th, hov, &format!("pv-{}", tp.kind), tp.kind, &opts, bg, 1.0, vw, vh, PAL_CARD_W - 16.0, PAL_PREV_H - 12.0);
        // карточка в координатах окна: тянется прямо на стол; клик — поставить в свободное место
        // the card in window coordinates: dragged straight onto the desktop; a click puts it in a free spot
        let (ox, oy) = (px + 16.0 + i as f32 * (PAL_CARD_W + 10.0) - scroll, 18.0);
        let (kind, m_drag, m_rel) = (tp.kind, mon.to_string(), mon.to_string());
        let (stage_k, stage_x, stage_y) = stage;
        let r = Rectangle::new().width(PAL_CARD_W).height(PAL_CARD_H).radius(20.0).fill(fill).cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_drag(move |p| {
                let (wx, wy) = (ox + p.x, oy + p.y);
                match PAL_PRESS.get() {
                    None => { PAL_PRESS.set(Some((wx, wy, false))); return; }
                    Some((x0, y0, false)) if (wx - x0).hypot(wy - y0) <= 6.0 => return,
                    Some((x0, y0, _)) => PAL_PRESS.set(Some((x0, y0, true))),
                }
                let (dx, dy) = ((wx - stage_x) / stage_k, (wy - stage_y) / stage_k);
                let on_stage = wy > PAL_H && wy < sh - DOCK_H && wx > stage_x && wx < stage_x + sw * stage_k;
                let mut c = Carry { mon: m_drag.clone(), kind, x: dx, y: dy, on_stage };
                let th = Theme::read();
                let (cx, cy, cw, ch) = carry_rect(&th, &c, sw, sh);
                let g = if on_stage && !th.b("widgetGrid", false) && !amane::held().shift {
                    let ((nx, ny), g) = smart_move(&th, "", (cx, cy, cw, ch), sw, sh);
                    c.x += nx - cx;
                    c.y += ny - cy;
                    g
                } else { Vec::new() };
                GUIDES.with(|gg| *gg.borrow_mut() = g);
                Desk::write().carry = Some(c);
            })
            .on_release(move || {
                let press = PAL_PRESS.take();
                GUIDES.with(|g| g.borrow_mut().clear());
                let carry = Desk::write().carry.take();
                let th = Theme::read();
                match (press, carry) {
                    (Some((_, _, true)), Some(c)) if c.on_stage => {
                        let (x, y, w, h) = carry_rect(&th, &c, sw, sh);
                        drop(th);
                        add(c.kind, &c.mon, page, (x / sw, y / sh, w / sw, h / sh));
                    }
                    (Some((_, _, false)), _) => {
                        let (w, h) = place_size(kind, sw, sh);
                        let (x, y) = free_spot(&th, w, h, sw, sh);
                        drop(th);
                        add(kind, &m_rel, page, (x / sw, y / sh, w / sw, h / sh));
                    }
                    _ => {}
                }
            })
            .padding(8.0)
            .child(Column::new(children![
                Rectangle::new().width(PAL_CARD_W - 16.0).height(PAL_PREV_H).radius(14.0).fill(th.frame.a(0.6)).align_child(Center, Center).child(pv),
                gap(1.0, 8.0),
                Rectangle::new().width(PAL_CARD_W - 16.0).height(18.0).align_child(Center, Center)
                    .child(label(tp.name, 12.5, if on { th.accent.c() } else { th.text.c() }).weight(amane::Weight::Bold).elide()),
            ]));
        Box::new(crate::motion::pressable(r, id))
    }).collect();
    let strip = Rectangle::new().width(inner).height(PAL_CARD_H).clip()
        .on_scroll(move |s| {
            let cur = PAL_SCROLL.with(|p| p.borrow().1);
            // строка колеса — полкарточки, а не 4 пикселя (неко, 16.12: «туго идёт») / a wheel line is half a card, not 4 px (neko, 16 Dec: "it's stiff")
            pal_scroll_to((cur + (s.y + s.x) * (PAL_CARD_W * 0.5)).clamp(0.0, max_scroll));
        })
        .child(Rectangle::new().width(strip_w).height(PAL_CARD_H).translate(-scroll.round(), 0.0).child(Row::new(cards).gap(10.0)));

    let x = px;
    let y = 0.0;
    let card = Rectangle::new().width(w).height(PAL_H).radius_bottom_left(28.0).radius_bottom_right(28.0).fill(th.surface.c())
        .padding(Padding { top: 18.0, right: 16.0, bottom: 18.0, left: 16.0 })
        .on_click(|_| {})
        .child(strip);
    // место — внешней рамкой: сдвиг самой карточки забирает анимация появления / the place comes from an outer box: the card's
    // own shift belongs to the entrance animation
    Rectangle::new().width(sw).height(y + PAL_H).translate(0.0, -((1.0 - ek) * (y + PAL_H + 20.0)).round())
        .padding(Padding { top: y, right: 0.0, bottom: 0.0, left: x }).child(card)
}

// док снизу: способ выделения, точки сетки, подсказка и «готово» в правом углу (рисунок неко, 14.12); шириной со сцену
// the dock at the bottom: the selection mode, the grid dots, a hint and "done" in the right corner (neko's drawing, 14 Dec);
// as wide as the stage
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn dock(th: &Theme, hov: &Hover, carrying: bool, sel_n: usize, stage_w: f32, sw: f32, sh: f32, ek: f32) -> Rectangle {
    let w = stage_w.max(640.0).min(sw - 24.0).round();
    let inner = w - 40.0;
    // управление: способ выделения, точки сетки, подсказка и «готово» / the controls: the selection mode, the grid dots, a hint
    // and "done"
    let grid = th.b("widgetGrid", false);
    let cols = th.n("widgetGridCols", 24.0) as i64;
    let c = PAL_CTL_H;
    let fs = 13.0;
    use crate::parts::Side;
    let seg = |id: &'static str, text: &str, side: Side, on: bool, f: Box<dyn Fn()>| -> Box<dyn Widget> {
        let w = crate::ui::text_width(text, fs) + 36.0;
        Box::new(crate::parts::seg_button(th, hov, id, text, fs, w.max(c * 1.3), c, side, on, move || f()))
    };
    let mut ctl: Vec<Box<dyn Widget>> = vec![
        Box::new(label(t("прилипание"), 12.0, th.text_dim.c())),
        Box::new(gap(10.0, 1.0)),
        seg("desk-mode-grid", t("сетка"), Side::Left, grid, Box::new(|| crate::theme::set_setting("widgetGrid", json!(true)))),
        Box::new(gap(crate::parts::seg_gap(c), 1.0)),
        seg("desk-mode-free", t("по соседям"), Side::Right, !grid, Box::new(|| crate::theme::set_setting("widgetGrid", json!(false)))),
    ];
    if grid {
        ctl.push(Box::new(gap(22.0, 1.0)));
        ctl.push(Box::new(label(t("точек в ряд"), 12.0, th.text_dim.c())));
        ctl.push(Box::new(gap(10.0, 1.0)));
        let ns = [12i64, 16, 24, 32];
        for (i, n) in ns.iter().enumerate() {
            let side = if i == 0 { Side::Left } else if i + 1 == ns.len() { Side::Right } else { Side::Middle };
            let n = *n;
            if i > 0 {
                ctl.push(Box::new(gap(crate::parts::seg_gap(c), 1.0)));
            }
            ctl.push(seg(crate::ui::id(format!("desk-cols-{n}")), &n.to_string(), side, cols == n,
                Box::new(move || crate::theme::set_setting("widgetGridCols", json!(n)))));
        }
    }
    let hint = if carrying { t("отпусти над столом, чтобы поставить · Esc — передумать") }
        else if sel_n > 1 { t("выделено несколько: тяни любой, стрелки двигают, Ctrl+D — копии, Delete — удалить") }
        else { t("перетащи виджет сверху на стол или щёлкни по нему · Shift — без прилипания · ПКМ — меню") };
    ctl.push(Box::new(gap(22.0, 1.0)));
    ctl.push(Box::new(label(hint, 12.0, if carrying { th.accent.c() } else { th.text_dim.c() })));
    ctl.push(Box::new(gap(amane::Parent, 1.0)));
    let done_w = crate::ui::text_width(t("готово"), 14.0) + 44.0;
    ctl.push(Box::new(crate::motion::pressable(Rectangle::new().width(done_w).height(c).radius(amane::Own(c / 2.0))
        .fill(if hov.is("desk-done") { crate::parts::mix_color(th.accent.c(), th.on_accent.c(), 0.12) } else { th.accent.c() }).cursor(Pointer)
        .on_hover(|inside| Hover::set("desk-done", inside))
        .on_click(|_| toggle_edit())
        .align_child(Center, Center)
        .child(label(t("готово"), 14.0, th.on_accent.c()).weight(amane::Weight::Bold)), "desk-done")));

    let card = Rectangle::new().width(w).height(DOCK_H).radius_top_left(28.0).radius_top_right(28.0).fill(th.surface.c())
        .padding(Padding { top: 18.0, right: 20.0, bottom: 18.0, left: 20.0 })
        .on_click(|_| {})
        .child(Row::new(ctl).width(inner).height(c).align(Center));
    let x = ((sw - w) / 2.0).round();
    let y = sh - DOCK_H;
    // коробка только в высоту дока: на сцену щелчки идут мимо неё / the box is only the dock's height: clicks on the stage miss it
    Rectangle::new().width(sw).height(DOCK_H).translate(0.0, (y + (1.0 - ek) * (DOCK_H + 20.0)).round())
        .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: x }).child(card)
}

thread_local! {
    // в какие поля настроек уже вписали значение / which options fields already got their value
    static FILLED: std::cell::RefCell<HashSet<&'static str>> = std::cell::RefCell::new(HashSet::new());
}

fn chip(th: &Theme, hov: &Hover, id: &'static str, text: &str, glyph: &str, on: bool, f: impl Fn() + 'static) -> Rectangle {
    let w = if glyph.is_empty() { crate::ui::text_width(text, 11.0) + 22.0 } else { 34.0 };
    let r = Rectangle::new().width(w).height(30.0).radius(15.0)
        .fill(if on { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.surface_hi.c() })
        .cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f());
    let fg = if on { th.on_accent.c() } else { th.text.c() };
    if glyph.is_empty() { r.child(label(text.to_string(), 11.0, fg)) } else { r.child(icon(glyph, 13.0, fg)) }
}

// ряды чипов, переносятся по ширине / rows of chips, wrapping to the width
fn flow(items: Vec<Rectangle>, w: f32) -> (Column, f32) {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut row: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0.0;
    for it in items {
        let iw = match it.width() { amane::Size::Fixed(v) => v, _ => 40.0 };
        if used > 0.0 && used + iw > w {
            rows.push(Box::new(Row::new(std::mem::take(&mut row)).gap(6.0)));
            used = 0.0;
        }
        used += iw + 6.0;
        row.push(Box::new(it));
    }
    if !row.is_empty() {
        rows.push(Box::new(Row::new(row).gap(6.0)));
    }
    let h = rows.len() as f32 * 36.0 - 6.0;
    (Column::new(rows).gap(6.0), h.max(0.0))
}

// настройки виджета: свои (из заготовки) и общие — подложка, план, «гаснуть под окнами», страница
// a widget's options: its own (from the template) and the common ones: backing, plane, "fade under windows", page
fn options(th: &Theme, hov: &Hover, wd: &Value, page: i64, sw: f32, sh: f32, open: bool) -> Rectangle {
    let id = s(wd, "id").to_string();
    let kind = s(wd, "type");
    let tpl = templates().into_iter().find(|t| t.kind == kind);
    // лист снизу во всю ширину (неко, 14.12): слева — виджет как он есть, справа — его настройки / a full-width sheet at the
    // bottom (neko, 14 Dec): the widget as it is on the left, its options on the right
    let w = (sw - 48.0).min(1100.0);
    let pv_w = (w * 0.3).clamp(220.0, 340.0);
    let inner = w - 28.0 - pv_w - 20.0;
    let opts = wd.get("opts").cloned().unwrap_or_else(|| json!({}));
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    let mut h = 0.0;
    let mut push = |wgt: Box<dyn Widget>, hh: f32| {
        if !col.is_empty() {
            col.push(Box::new(gap(1.0, 10.0)));
            h += 10.0;
        }
        col.push(wgt);
        h += hh;
    };
    if let Some(tp) = &tpl {
        push(Box::new(Row::new(children![icon(tp.icon, 16.0, th.accent.c()), gap(10.0, 1.0), label(tp.name, 15.0, th.text.c()).weight(amane::Weight::Bold)]).align(Center).height(22.0)), 22.0);
        for op in &tp.opts {
            let val = opts.get(op.key).cloned().unwrap_or_else(|| op.def.clone());
            if op.kind != "bool" {
                push(Box::new(label(op.label, 10.0, th.text_dim.c())), 14.0);
            }
            let key = op.key;
            match op.kind {
                "text" => {
                    let fid = crate::ui::id(format!("desk-opt-{id}-{key}"));
                    let cur = val.as_str().unwrap_or("").to_string();
                    FILLED.with(|f| if f.borrow_mut().insert(fid) { TextInput::set_text(fid, &cur) });
                    let id2 = id.clone();
                    push(Box::new(Rectangle::new().width(inner).height(36.0).radius(12.0).border(1.0, th.line.c())
                        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
                        .child(TextInput::new(fid).size(crate::ui::fs(11.0)).color(th.text.c()).on_change(move |v| set_opt(&id2, key, json!(v))))), 36.0);
                }
                "note" => {
                    // тот же редактор, что и на столе, — для записок «только чтение» / the same editor as on the desktop, for
                    // read-only notes
                    let eh = 240.0;
                    push(Box::new(Rectangle::new().width(inner).height(eh + 16.0).radius(12.0).border(1.0, th.line.c()).padding(8.0).clip()
                        .child(crate::note::view(crate::note::Note { th, key: format!("{id}@opt"), id: id.clone(), text: val.as_str().unwrap_or("").to_string(),
                            w: inner - 16.0, h: eh, live: true, size: 12.0, highlight: opts.get("highlight").and_then(|v| v.as_bool()).unwrap_or(true), bleed: 8.0 }))), eh + 16.0);
                }
                "bool" => {
                    let on = val.as_bool().unwrap_or(false);
                    let id2 = id.clone();
                    push(Box::new(chip(th, hov, crate::ui::id(format!("desk-opt-{id}-{key}")), op.label, "", on, move || set_opt(&id2, key, json!(!on)))), 30.0);
                }
                "choice" | "icon" => {
                    let chips: Vec<Rectangle> = op.choices.iter().map(|(v, l)| {
                        let id2 = id.clone();
                        let v2 = v.to_string();
                        let glyph = if op.kind == "icon" { *v } else { "" };
                        chip(th, hov, crate::ui::id(format!("desk-opt-{id}-{key}-{v}")), l, glyph, val.as_str() == Some(v), move || set_opt(&id2, key, json!(v2)))
                    }).collect();
                    let (f, fh) = flow(chips, inner);
                    push(Box::new(f), fh);
                }
                "file" => {
                    let id2 = id.clone();
                    let name = val.as_str().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
                    push(Box::new(Row::new(children![
                        chip(th, hov, crate::ui::id(format!("desk-opt-{id}-{key}")), t("выбрать…"), "", true, move || pick_file(&id2, key)),
                        gap(8.0, 1.0),
                        crate::ui::para(if name.is_empty() { t("не выбран").to_string() } else { name }, 11.0, th.text_dim.c(), inner - 110.0, 1),
                    ]).align(Center)), 30.0);
                }
                "app" => {
                    // выбор программы: какая сейчас, поле поиска и до шести совпадений / picking a program: the current one, a
                    // search field and up to six matches
                    let apps = <amane::Apps as amane::Service>::read();
                    let cur = val.as_str().unwrap_or("").to_string();
                    let now = apps.list().iter().find(|a| a.id() == cur).map(|a| a.name().to_string()).unwrap_or_else(|| t("не выбрано").to_string());
                    push(Box::new(label(now, 12.0, th.text.c()).weight(amane::Weight::Bold)), 18.0);
                    let fid = crate::ui::id(format!("desk-opt-{id}-{key}-q"));
                    push(Box::new(Rectangle::new().width(inner).height(36.0).radius(amane::Own(18.0)).fill(th.surface_hi.c())
                        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
                        .child(TextInput::new(fid).size(crate::ui::fs(11.0)).color(th.text.c()).placeholder(t("найти приложение…")))), 36.0);
                    let q = TextInput::text(fid);
                    if !q.trim().is_empty() {
                        let mut found: Vec<(f32, &amane::DesktopApp)> = apps.list().iter().filter_map(|a| crate::launcher::score(a, &q).map(|s| (s, a))).collect();
                        found.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                        for (_, a) in found.into_iter().take(6) {
                            let rid = crate::ui::id(format!("desk-opt-{id}-app-{}", a.id()));
                            let (id2, aid) = (id.clone(), a.id().to_string());
                            push(Box::new(Rectangle::new().width(inner).height(36.0).radius(amane::Own(12.0))
                                .fill(if hov.is(rid) { th.surface_hi.c() } else { Color::TRANSPARENT }).cursor(amane::Pointer)
                                .on_hover(move |inside| Hover::set(rid, inside))
                                .on_click(move |_| set_opt(&id2, key, json!(aid)))
                                .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 }).align_child(amane::Start, Center)
                                .child(Row::new(children![crate::launcher::app_icon(th, a, 24.0), gap(10.0, 1.0), label(a.name().to_string(), 11.5, th.text.c())]).align(Center))), 36.0);
                        }
                    }
                }
                "number" => {
                    let n = val.as_f64().unwrap_or(5.0);
                    let (a, b) = (id.clone(), id.clone());
                    push(Box::new(Row::new(children![
                        chip(th, hov, crate::ui::id(format!("desk-opt-{id}-{key}-m")), "−", "", false, move || set_opt(&a, key, json!((n - 1.0).max(1.0)))),
                        Rectangle::new().width(48.0).height(30.0).align_child(Center, Center).child(label(format!("{n}"), 12.0, th.text.c())),
                        chip(th, hov, crate::ui::id(format!("desk-opt-{id}-{key}-p")), "+", "", false, move || set_opt(&b, key, json!(n + 1.0))),
                    ]).align(Center)), 30.0);
                }
                _ => {}
            }
        }
    }
    push(Box::new(Rectangle::new().width(inner).height(1.0).fill(th.line.c())), 1.0);
    let adaptive = wd.get("adaptive").and_then(|v| v.as_bool()).unwrap_or(true);
    let wp = wd.get("page").and_then(|p| p.as_i64()).unwrap_or(-1);
    let (i1, i2) = (id.clone(), id.clone());
    let mut tail = vec![chip(th, hov, crate::ui::id(format!("desk-ad-{id}")), t("гаснуть под окнами"), "", adaptive,
        move || update(&i1, move |m| { m.insert("adaptive".into(), json!(!adaptive)); }))];
    if th.b("widgetsPerPage", false) {
        tail.push(chip(th, hov, crate::ui::id(format!("desk-pg-{id}")), t("на всех страницах"), "", wp < 0,
            move || update(&i2, move |m| { m.insert("page".into(), json!(if wp < 0 { page } else { -1 })); })));
    }
    let (f, fh) = flow(tail, inner);
    push(Box::new(f), fh);

    let total = (sh * 0.46).clamp(260.0, 470.0);
    // выезжает снизу, при смене виджета — заново / slides up from the bottom, again when the widget changes
    let k = SHEET.with(|a| {
        let mut a = a.borrow_mut();
        if a.0 != id {
            a.0 = id.clone();
            a.1 = crate::motion::spatial(0.0);
        }
        a.1.to(if open { 1.0 } else { 0.0 });
        a.1.value()
    });
    let x = ((sw - w) / 2.0).round();
    let y = (sh - total - 16.0 + (1.0 - k) * (total + 24.0)).round();
    // предпросмотр: в пропорциях виджета на столе, с его настройками / the preview: in the widget's proportions on the desktop,
    // with its options
    let (vw, vh) = ((num(wd, "w", 0.2) * sw).max(MIN), (num(wd, "h", 0.2) * sh).max(MIN));
    let bgk = { let b = s(wd, "bg"); if b.is_empty() { "card" } else { b } };
    let alpha = wd.get("alpha").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(if bgk == "glass" { 0.25 } else { 1.0 });
    let pv = miniature(th, hov, &format!("pv-{id}"), kind, &opts, bgk, alpha, vw, vh, pv_w - 24.0, total - 28.0 - 24.0);
    let preview = Rectangle::new().width(pv_w).height(total - 28.0).radius(20.0).fill(th.surface.c()).align_child(Center, Center).child(pv);
    let body = amane::ScrollArea::new("desk-options", Column::new(col).width(inner)).width(inner).height(total - 28.0);
    Rectangle::new().width(w).height(total).radius(28.0).fill(th.frame.c()).border(1.0, th.line.c())
        .translate(x, y).padding(14.0)
        .on_click(|_| {})
        .child(Row::new(children![preview, gap(20.0, 1.0), body]))
}

thread_local! {
    // лист настроек: для какого виджета и как далеко выехал / the options sheet: for which widget and how far it has slid
    static SHEET: std::cell::RefCell<(String, amane::Animation)> = std::cell::RefCell::new((String::new(), amane::Animation::new(0.0)));
    // последний открытый лист — дорисовать, пока уезжает / the last open sheet, drawn while it slides away
    static LAST_SHEET: std::cell::RefCell<Option<Value>> = const { std::cell::RefCell::new(None) };
}

// идёт выбор файла: клавиатура — окну выбора. Окно выбора ложится над редактором правилом mango (mangocfg::CHOOSER_RULE);
// без нашего патча редактор, как раньше, уходит под окна, иначе выбора не видно (неко, 16.12)
// a file is being chosen: the keyboard goes to the chooser. The chooser lies above the editor by a mango rule
// (mangocfg::CHOOSER_RULE); without our patch the editor steps under the windows as before, or the chooser can't be seen
static CHOOSING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pick_file(id: &str, key: &'static str) {
    let id = id.to_string();
    CHOOSING.store(true, std::sync::atomic::Ordering::Release);
    Desk::write().tick += 1;
    std::thread::spawn(move || {
        struct Back;
        impl Drop for Back {
            fn drop(&mut self) {
                CHOOSING.store(false, std::sync::atomic::Ordering::Release);
                Desk::write().tick += 1;
            }
        }
        let _back = Back;
        let o = crate::sys::sh(r#"if command -v zenity >/dev/null; then zenity --file-selection --title="$1"; else kdialog --title "$1" --getopenfilename "$HOME"; fi"#, &[t("Файл для виджета")]);
        let path = o.out.trim().to_string();
        if !path.is_empty() {
            set_opt(&id, key, json!(path));
        }
    });
}

#[cfg(test)]
mod inherit_tests {
    use super::*;

    fn new_widget(kind: &str) -> Value {
        json!({ "id": "n", "type": kind, "adaptive": true, "bg": "card", "opts": { "style": "you", "seconds": false, "date": true } })
    }

    // the backing, its opacity and "fade under windows" move to the next widget, and from one of the same kind so do the look
    // options, but not a text, a file or a command
    #[test]
    fn a_new_widget_takes_the_previous_ones_look() {
        let prev = json!({ "type": "clock", "adaptive": false, "bg": "glass", "alpha": 40,
            "opts": { "style": "plain", "seconds": true, "date": false } });
        let tpl = templates();
        let clock = &tpl.iter().find(|t| t.kind == "clock").unwrap().opts;

        let mut w = new_widget("clock");
        inherit(&prev, "clock", clock, &mut w);

        assert_eq!(w["adaptive"], json!(false));
        assert_eq!(w["bg"], json!("glass"));
        assert_eq!(w["alpha"], json!(40));
        assert_eq!(w["opts"]["style"], json!("plain"));
        assert_eq!(w["opts"]["seconds"], json!(true));
        assert_eq!(w["opts"]["date"], json!(false));
    }

    // another kind takes only the common look, and a backing-less widget never hands "none" to a card
    #[test]
    fn another_kind_takes_only_the_common_look() {
        let tpl = templates();
        let player = &tpl.iter().find(|t| t.kind == "player").unwrap().opts;

        let prev = json!({ "type": "clock", "adaptive": false, "bg": "glass", "alpha": 40, "opts": { "style": "plain" } });
        let mut w = new_widget("player");
        w["opts"] = json!({ "style": "modern" });
        inherit(&prev, "player", player, &mut w);
        assert_eq!(w["bg"], json!("glass"));
        assert_eq!(w["opts"]["style"], json!("modern"), "the clock's style means nothing to a player");

        let bare = json!({ "type": "wmini", "adaptive": true, "bg": "none", "opts": {} });
        let mut card = new_widget("clock");
        inherit(&bare, "clock", &[], &mut card);
        assert_eq!(card["bg"], json!("card"));
    }

    // content never travels: a button's text and command stay its own
    #[test]
    fn content_stays_with_its_widget() {
        let tpl = templates();
        let action = &tpl.iter().find(|t| t.kind == "action").unwrap().opts;

        let prev = json!({ "type": "action", "bg": "card", "adaptive": true, "opts": { "label": "old", "command": "rm -rf /", "icon": "bolt" } });
        let mut w = json!({ "type": "action", "bg": "card", "adaptive": true, "opts": { "label": "", "command": "", "icon": "bolt" } });
        inherit(&prev, "action", action, &mut w);

        assert_eq!(w["opts"]["label"], json!(""));
        assert_eq!(w["opts"]["command"], json!(""));
    }
}
