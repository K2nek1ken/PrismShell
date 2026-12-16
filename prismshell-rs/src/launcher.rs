// меню приложений — «ящик» из левого нижнего угла рамки (стыкуется с левым краем и панелью вогнутыми уголками), как в
// старом Launcher.qml: слева категории (избранное, недавние, все, интернет, игры…), справа — сетка больших значков
// (избранное и недавние) или список. Печатать можно сразу — это поиск: нечёткий, как в старом шелле (начало названия →
// начало слова → где угодно → описание и ключевые слова → буквы по порядку → с опечатками). Избранное и счётчик
// запусков — общие со старым шеллом (favorites.json, usage.json). ЛКМ — запустить, СКМ — в избранное, ПКМ — меню.
// the app menu: a "drawer" out of the frame's bottom-left corner (joining the left edge and the bar with concave corners), as in
// the old Launcher.qml: categories on the left (favourites, recent, all, internet, games…), on the right a grid of big icons
// (favourites and recent) or a list. You can type right away: that's search, fuzzy like in the old shell (name start → word
// start → anywhere → description and keywords → letters in order → with typos). Favourites and the launch counter are shared
// with the old shell (favorites.json, usage.json). Left click launches, middle click favourites, right click opens the menu.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

use amane::{
    Apps, Button, Center, Color, Column, DesktopApp, Image, InputArea, Key, Keyboard, Layer, LayerWindow, Margin,
    Padding, Parent, Pointer, Rectangle, Row, Service, TextInput, Vertical, Widget, Zone, children,
};
use serde_json::{Value, json};

use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{Corner, ear, gap, icon, label};

const INPUT: &str = "launcher";
// размеры — из Launcher.qml / sizes from Launcher.qml
const W: f32 = 700.0;
const FULL_H: f32 = 540.0;
const PAD: f32 = 16.0;
const CAT_W: f32 = 176.0;
const ROW_H: f32 = 54.0;
const CELL_H: f32 = 104.0;
const BOTTOM_H: f32 = 48.0;
// запас по высоте окна на «пружинку» при выезде / spare window height for the spring overshoot when sliding out
const OVERSHOOT: f32 = 1.08;

// ─── категории (порядок как в KDE Kickoff) / categories (the order as in KDE Kickoff) ───

struct Cat {
    key: &'static str,
    title: &'static str,
    glyph: &'static str,
    // None — «Прочее»: всё, что не попало в основные / None is "Other": whatever didn't land in the main ones
    xdg: Option<&'static [&'static str]>,
}

const CATS: &[Cat] = &[
    Cat { key: "fav", title: "Избранное", glyph: "pushpin", xdg: Some(&[]) },
    Cat { key: "recent", title: "Недавние", glyph: "history", xdg: Some(&[]) },
    Cat { key: "all", title: "Все приложения", glyph: "apps", xdg: Some(&[]) },
    Cat { key: "net", title: "Интернет", glyph: "public", xdg: Some(&["Network"]) },
    Cat { key: "game", title: "Игры", glyph: "sports_esports", xdg: Some(&["Game"]) },
    Cat { key: "util", title: "Утилиты", glyph: "build", xdg: Some(&["Utility"]) },
    Cat { key: "office", title: "Офис", glyph: "description", xdg: Some(&["Office"]) },
    Cat { key: "dev", title: "Разработка", glyph: "code", xdg: Some(&["Development"]) },
    Cat { key: "gfx", title: "Графика", glyph: "palette", xdg: Some(&["Graphics"]) },
    Cat { key: "av", title: "Мультимедиа", glyph: "movie", xdg: Some(&["AudioVideo", "Audio", "Video"]) },
    Cat { key: "sys", title: "Система", glyph: "memory", xdg: Some(&["System", "Settings"]) },
    Cat { key: "other", title: "Прочее", glyph: "apps", xdg: None },
];

const MAIN: [&str; 11] = ["Network", "Game", "Utility", "Office", "Development", "Graphics", "AudioVideo", "Audio", "Video", "System", "Settings"];

fn in_cat(a: &DesktopApp, c: &Cat) -> bool {
    match c.xdg {
        None => !a.categories().iter().any(|x| MAIN.contains(&x.as_str())),
        Some(list) => a.categories().iter().any(|x| list.contains(&x.as_str())),
    }
}

// ─── избранное и счётчик запусков (общие со старым шеллом) / favourites and launch counts (shared with the old shell) ───

#[derive(Default)]
struct Store {
    fav: Vec<String>,
    // порядок и папки избранного (favorites-layout.json, только новый шелл) / the favourites' order and folders (new shell only)
    layout: Vec<crate::favs::Fav>,
    usage: HashMap<String, (u64, u64)>, // id → (сколько раз, когда последний раз, мс) / id → (how many times, last time, ms)
    stamps: (Option<SystemTime>, Option<SystemTime>, Option<SystemTime>),
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn fav_path() -> std::path::PathBuf {
    crate::theme::config_dir().join("favorites.json")
}
fn layout_path() -> std::path::PathBuf {
    crate::theme::config_dir().join("favorites-layout.json")
}
fn usage_path() -> std::path::PathBuf {
    crate::theme::config_dir().join("usage.json")
}
fn stamp(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = STORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let s = g.get_or_insert_with(Store::default);
    let now = (stamp(&fav_path()), stamp(&usage_path()), stamp(&layout_path()));
    if now != s.stamps {
        s.stamps = now;
        s.fav = std::fs::read_to_string(fav_path()).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).unwrap_or_default();
        let layout = std::fs::read_to_string(layout_path()).map(|t| crate::favs::parse(&t)).unwrap_or_default();
        s.layout = crate::favs::reconcile(layout, &s.fav);
        s.usage.clear();
        if let Some(Value::Object(m)) = std::fs::read_to_string(usage_path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            for (k, v) in m {
                // старый формат — просто число / the old format is just a number
                let (c, l) = match v {
                    Value::Number(n) => (n.as_u64().unwrap_or(0), 0),
                    Value::Object(o) => (o.get("count").and_then(|x| x.as_u64()).unwrap_or(0), o.get("last").and_then(|x| x.as_f64()).unwrap_or(0.0) as u64),
                    _ => (0, 0),
                };
                s.usage.insert(k, (c, l));
            }
        }
    }
    f(s)
}

pub fn is_fav(id: &str) -> bool {
    with_store(|s| s.fav.iter().any(|x| x == id))
}

pub fn toggle_fav(id: &str) {
    let layout = fav_layout();
    let now = if crate::favs::flat(&layout).iter().any(|x| x == id) { crate::favs::remove(layout, id) } else { crate::favs::add(layout, id) };
    set_layout(now);
}

// избранное по порядку, с папками / the favourites in order, with folders
pub fn fav_layout() -> Vec<crate::favs::Fav> {
    with_store(|s| s.layout.clone())
}

// новая раскладка избранного: пишется и она, и плоский список (для старого шелла) / a new favourites layout: both it and the flat
// list (for the old shell) are written
pub fn set_layout(layout: Vec<crate::favs::Fav>) {
    let layout = crate::favs::tidy(layout);
    let list = crate::favs::flat(&layout);
    with_store(|s| {
        s.fav = list.clone();
        s.layout = layout.clone();
    });
    let _ = std::fs::write(fav_path(), serde_json::to_string(&list).unwrap_or_default());
    let _ = std::fs::write(layout_path(), crate::favs::to_json(&layout));
    // перерисовать / redraw
    Hover::set("launcher-fav", true);
    Hover::set("launcher-fav", false);
}

// общая категория программ (её название) — имя для новой папки / the programs' shared category (its title), a new folder's name
pub fn shared_category(apps: &[&DesktopApp]) -> Option<&'static str> {
    if apps.is_empty() {
        return None;
    }
    CATS.iter().filter(|c| c.xdg.is_some_and(|x| !x.is_empty())).find(|c| apps.iter().all(|a| in_cat(a, c))).map(|c| t(c.title))
}

fn note_launch(id: &str) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let all = with_store(|s| {
        let e = s.usage.entry(id.to_string()).or_insert((0, 0));
        e.0 += 1;
        e.1 = now;
        s.usage.clone()
    });
    let obj: serde_json::Map<String, Value> = all.into_iter().map(|(k, (c, l))| (k, json!({ "count": c, "last": l }))).collect();
    let _ = std::fs::write(usage_path(), serde_json::to_string(&Value::Object(obj)).unwrap_or_default());
}

// ─── нечёткий поиск / fuzzy search ───

// Дамерау–Левенштейн: перестановка соседних букв — одна ошибка / Damerau–Levenshtein: swapping neighbouring letters is one error
pub(crate) fn edit_dist(a: &[char], b: &[char]) -> usize {
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let c = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + c);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[n][m]
}

fn words(name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    let mut out: Vec<String> = lower.split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == '.').filter(|s| !s.is_empty()).map(String::from).collect();
    // «горбы» CamelCase: DeltaChat → delta, chat / CamelCase humps
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in name.chars() {
        if ch.is_uppercase() && prev_lower && !cur.is_empty() {
            out.push(cur.to_lowercase());
            cur.clear();
        }
        if ch.is_alphanumeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(cur.to_lowercase());
            cur.clear();
        }
        prev_lower = ch.is_lowercase();
    }
    if !cur.is_empty() {
        out.push(cur.to_lowercase());
    }
    out
}

// меньше — лучше; None — не подходит / lower is better; None means no match
pub fn score(a: &DesktopApp, q: &str) -> Option<f32> {
    let n = a.name().to_lowercase();
    let ws = words(a.name());
    if n.starts_with(q) {
        return Some(0.0);
    }
    if ws.iter().any(|w| w.starts_with(q)) {
        return Some(1.0);
    }
    if let Some(at) = n.find(q) {
        return Some(2.0 + at as f32 / 100.0);
    }
    let extra = format!("{} {} {} {} {}", a.generic().unwrap_or(""), a.description().unwrap_or(""), a.keywords().join(" "), a.id(), a.exec()).to_lowercase();
    if extra.contains(q) {
        return Some(3.0);
    }
    // буквы запроса по порядку, с пропусками («dch» → DeltaChat) / the query's letters in order, with gaps
    let qc: Vec<char> = q.chars().collect();
    let nc: Vec<char> = n.chars().collect();
    let (mut i, mut gaps, mut last) = (0usize, 0usize, None::<usize>);
    for (k, ch) in nc.iter().enumerate() {
        if i < qc.len() && *ch == qc[i] {
            if let Some(l) = last {
                gaps += k - l - 1;
            }
            last = Some(k);
            i += 1;
        }
    }
    if i == qc.len() && qc.len() >= 2 {
        return Some(4.0 + gaps as f32 / 50.0);
    }
    // опечатки: с началом каждого слова той же длины / typos: against the start of each word of the same length
    if qc.len() >= 3 {
        let tol = if qc.len() >= 6 { 2 } else { 1 };
        let best = ws.iter().chain(std::iter::once(&n)).map(|w| {
            let wc: Vec<char> = w.chars().take(qc.len()).collect();
            edit_dist(&qc, &wc)
        }).min().unwrap_or(99);
        if best <= tol {
            return Some(5.0 + best as f32);
        }
    }
    None
}

// ─── что показывать / what to show ───

// скрытые из меню (ПКМ → «скрыть из меню»; вернуть — там же или в настройках) / hidden from the menu (right-click → "hide from
// the menu"; brought back the same way or in the settings)
pub fn hidden() -> Vec<String> {
    let th = <crate::theme::Theme as amane::Service>::read();
    th.settings.get("launcherHidden").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

pub fn is_hidden(id: &str) -> bool {
    hidden().iter().any(|h| h == id)
}

pub fn toggle_hidden(id: &str) {
    let mut list = hidden();
    if let Some(i) = list.iter().position(|h| h == id) {
        list.remove(i);
    } else {
        list.push(id.to_string());
    }
    crate::theme::set_setting("launcherHidden", serde_json::json!(list));
}

fn shown(apps: &[DesktopApp], query: &str, cat: &str) -> Vec<DesktopApp> {
    let hide = hidden();
    let kept: Vec<DesktopApp>;
    let apps: &[DesktopApp] = if hide.is_empty() {
        apps
    } else {
        kept = apps.iter().filter(|a| !hide.iter().any(|h| h == a.id())).cloned().collect();
        &kept
    };
    let q = query.trim().to_lowercase();
    if !q.is_empty() {
        let usage = with_store(|s| s.usage.clone());
        // не та раскладка — как опечатка: то же, но чуть ниже набранного как есть / the wrong layout counts as a typo: the
        // same, ranked a little below what was typed as is
        let swapped = crate::l10n::other_layout(&q);
        let best = |a: &DesktopApp| -> Option<f32> {
            let alt = swapped.as_deref().and_then(|w| score(a, w)).map(|s| s + 0.5);
            match (score(a, &q), alt) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (x, y) => x.or(y),
            }
        };
        let mut v: Vec<(f32, u64, &DesktopApp)> = apps.iter().filter_map(|a| best(a).map(|s| (s, usage.get(a.id()).map(|u| u.0).unwrap_or(0), a))).collect();
        v.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(y.1.cmp(&x.1)));
        return v.into_iter().map(|x| x.2.clone()).collect();
    }
    match cat {
        "fav" => {
            let fav = with_store(|s| s.fav.clone());
            fav.iter().filter_map(|id| apps.iter().find(|a| a.id() == id)).cloned().collect()
        }
        "recent" => {
            let usage = with_store(|s| s.usage.clone());
            let mut v: Vec<(&DesktopApp, u64)> = apps.iter().filter_map(|a| usage.get(a.id()).filter(|u| u.1 > 0).map(|u| (a, u.1))).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            v.into_iter().take(20).map(|x| x.0.clone()).collect()
        }
        "all" => apps.to_vec(),
        key => match CATS.iter().find(|c| c.key == key) {
            Some(c) => apps.iter().filter(|a| in_cat(a, c)).cloned().collect(),
            None => apps.to_vec(),
        },
    }
}

fn cats(apps: &[DesktopApp]) -> Vec<&'static Cat> {
    let hidden = hidden_cats();
    CATS.iter().filter(|c| c.key == "all" || !hidden.iter().any(|h| h == c.key))
        .filter(|c| matches!(c.key, "fav" | "recent" | "all") || apps.iter().any(|a| in_cat(a, c))).collect()
}

// группы, спрятанные в настройках меню (`menuHiddenCats`); «все приложения» спрятать нельзя / the groups hidden in the menu's
// settings (`menuHiddenCats`); "all apps" can't be hidden
pub fn hidden_cats() -> Vec<String> {
    Theme::read().settings.get("menuHiddenCats").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

// группы для настроек: (ключ, название, значок) / the groups for the settings: (key, title, glyph)
pub fn cat_list() -> Vec<(&'static str, &'static str, &'static str)> {
    CATS.iter().filter(|c| c.key != "all").map(|c| (c.key, c.title, c.glyph)).collect()
}

fn grid_mode(ui: &Ui) -> bool {
    ui.launcher_query.trim().is_empty() && (ui.launcher_cat == "fav" || ui.launcher_cat == "recent")
}

const COLS: usize = 4;

// нижний ряд: поиск виден, когда печатаешь (или всегда — launcherSearchAlways), кнопки питания — launcherPower.
// Если не нужно ни то, ни другое, ряда нет вовсе и списки тянутся до низа
// the bottom row: the search shows while you type (or always, launcherSearchAlways), the power buttons with launcherPower.
// If neither is needed, the row is gone entirely and the lists stretch to the bottom
fn bottom_flags(query: &str) -> (bool, bool) {
    let search = crate::theme::setting_bool("launcherSearchAlways", false) || !query.is_empty();
    let power = crate::theme::setting_bool("launcherPower", true);
    (search, power)
}

// кнопки питания живут внизу колонки категорий (там было пусто), так что список справа тянется до низа, пока не печатаешь
// the power buttons live at the bottom of the categories column (it was empty there), so the list on the right reaches the
// bottom until you type
fn body_h(query: &str) -> f32 {
    let (s, _) = bottom_flags(query);
    let inner = FULL_H - PAD * 2.0;
    if s { inner - BOTTOM_H - 12.0 } else { inner }
}

fn rows_fit(query: &str, grid: bool) -> usize {
    let h = body_h(query);
    let g = crate::parts::TILE_GAP;
    if grid { (h / CELL_H).floor().max(1.0) as usize } else { ((h + g) / (ROW_H + g)).floor().max(1.0) as usize }
}

pub fn toggle() {
    OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // меню могли закрыть чем угодно (другая панель, клик мимо), не только close(): открытая папка и перетаскивание не должны
    // пережить закрытие — сбрасываем их здесь, при каждом открытии и закрытии
    // the menu could have been closed by anything (another panel, a click outside), not only close(): an open folder and a drag
    // mustn't outlive the closing, so they're reset here, on every opening and closing
    crate::favgrid::reset();
    let open = !Ui::read().launcher;
    let has_fav = with_store(|s| !s.fav.is_empty());
    let mut ui = Ui::write();
    ui.close_all();
    if open {
        ui.launcher_to(true);
        ui.launcher_sel = 0;
        ui.launcher_top = 0;
        ui.launcher_query.clear();
        ui.launcher_cat = String::from(if has_fav { "fav" } else { "all" });
    }
}

pub fn close() {
    Ui::write().launcher_to(false);
    crate::favgrid::reset();
}

pub(crate) fn launch(a: &DesktopApp) {
    launch_app(a);
}

fn launch_app(a: &DesktopApp) {
    note_launch(a.id());
    a.launch();
    close_after_sparkle();
}

// меню закрывается, когда блеск доиграет (а если меню за это время открыли заново — не закрывается)
// the menu closes once the sparkle has played (and stays if it was opened again meanwhile)
static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn close_after_sparkle() {
    let ms = crate::sparkle::left_ms();
    if ms == 0 {
        close();
        return;
    }
    let opened = OPENED.load(std::sync::atomic::Ordering::Relaxed);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        if OPENED.load(std::sync::atomic::Ordering::Relaxed) == opened {
            close();
        }
    });
}

// для меню приложения / for the app's menu
pub fn launch_named(name: &str) {
    let app = Apps::read().list().iter().find(|a| a.name() == name).cloned();
    if let Some(a) = app {
        launch_app(&a);
    }
}

fn current() -> (Vec<DesktopApp>, bool, String) {
    let apps = Apps::read();
    let ui = Ui::read();
    let list = shown(apps.list(), &ui.launcher_query, &ui.launcher_cat);
    (list, grid_mode(&ui), ui.launcher_query.clone())
}

fn set_cat(key: &str) {
    TextInput::set_text(INPUT, "");
    let mut ui = Ui::write();
    ui.launcher_query.clear();
    ui.launcher_cat = key.to_string();
    ui.launcher_sel = 0;
    ui.launcher_top = 0;
}

// верх списка на экране — дробный, доезжает до целого top; прыжок больше экрана (другая категория, открытие) — сразу
// the list's top on screen, fractional, gliding to the whole top; a jump bigger than a screen (another category, opening): at once
fn glide(t: f32, rows: usize) -> f32 {
    GLIDE.with(|g| {
        let mut g = g.borrow_mut();
        if (g.1 - t).abs() > 0.001 {
            let now = g.0.value();
            g.0 = if (now - t).abs() > rows as f32 { amane::Animation::new(t) } else { crate::motion::glide(now) };
            g.0.to(t);
            g.1 = t;
        }
        g.0.value().max(0.0)
    })
}

// верх, который показываем: только тот, что задали колесо и стрелки (они сами держат выделение видимым). Раньше список сам
// доезжал до выделения, а наведение на обрезанную нижнюю строку делало её выделенной — и список листался под курсором
// (неко, 16.12: «автоматическое пролистывание, бесит»)
// the top shown: only the one the wheel and the arrows set (they keep the selection visible themselves). The list used to glide
// to the selection by itself, and hovering the cut-off bottom row selected it, so the list scrolled under the pointer (neko,
// 16 Dec: "the automatic scrolling is annoying")
fn shown_top(top: usize, count: usize, rows: usize, per: usize) -> usize {
    top.min(count.div_ceil(per).saturating_sub(rows))
}

fn top_for(sel: usize, top: usize, count: usize, rows: usize, per: usize) -> usize {
    let row = sel / per;
    let total = count.div_ceil(per);
    let mut t = top.min(total.saturating_sub(rows));
    if row < t {
        t = row;
    }
    if row >= t + rows {
        t = row + 1 - rows;
    }
    t
}

fn on_key(key: Key) {
    let (list, grid, query) = current();
    // избранное с папками отвечает за себя само / the favourites with folders answer for themselves
    if grid && Ui::read().launcher_cat == "fav" && crate::favgrid::on_key(key, rows_fit(&query, true)) {
        return;
    }
    let count = list.len();
    let per = if grid { COLS } else { 1 };
    let rows = rows_fit(&query, grid);
    match key {
        Key::Escape => if !crate::menu::esc_first() { close() },
        Key::Enter => {
            let sel = Ui::read().launcher_sel;
            if let Some(a) = list.get(sel) {
                // prismshell: блеск и с клавиатуры, из середины выбранного значка (неко: «блеска при открытии больше нет» — с Enter
                // его не было вовсе) / the sparkle from the keyboard too, from the selected icon's middle (neko: "the opening
                // sparkle is gone": with Enter there was none at all)
                if let Some((cx, cy, size)) = CENTRES.with(|c| c.borrow().get(a.id()).copied()) {
                    crate::sparkle::start(&format!("a:{}", a.id()), cx, cy, size * 0.4);
                }
                launch_app(a);
            }
        }
        // Tab — следующая категория (пока ничего не ищем) / Tab: the next category (while not searching)
        Key::Tab if query.trim().is_empty() => {
            let apps = Apps::read();
            let cs = cats(apps.list());
            let cur = Ui::read().launcher_cat.clone();
            let i = cs.iter().position(|c| c.key == cur).unwrap_or(0);
            let next = cs[(i + 1) % cs.len()].key;
            drop(apps);
            set_cat(next);
        }
        _ => {
            KEYNAV.with(|k| k.set(true));
            let mut ui = Ui::write();
            let sel = ui.launcher_sel;
            let new = match key {
                Key::Down => (sel + per).min(count.saturating_sub(1)),
                Key::Up => sel.saturating_sub(per),
                Key::Right if grid => (sel + 1).min(count.saturating_sub(1)),
                Key::Left if grid => sel.saturating_sub(1),
                _ => sel,
            };
            ui.launcher_sel = new;
            ui.launcher_top = top_for(new, ui.launcher_top, count, rows, per);
        }
    }
}

thread_local! {
    // где курсор в ящике — для меню по ПКМ / where the cursor is in the drawer, for right-click menus
    static PTR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
    // стрелками уже ходили (с открытия) / the arrows have been used (since opening)
    static KEYNAV: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // «лесенка» появления значков (StaggerIn): когда началась и для какой категории / the staggered icon entrance (StaggerIn): when it began and for which category
    static STAGGER: std::cell::RefCell<(Option<std::time::Instant>, String, bool)> = const { std::cell::RefCell::new((None, String::new(), false)) };
    // плавная прокрутка: где сейчас верх списка (в строках, дробно) и к какой строке едем / smooth scrolling: where the list's
    // top is now (in rows, fractional) and which row it's heading to
    static GLIDE: std::cell::RefCell<(amane::Animation, f32)> = std::cell::RefCell::new((amane::Animation::new(0.0), 0.0));
    // значок под курсором чуть подрастает (×1.1, fastSpatial) / the icon under the cursor grows a little (×1.1, fastSpatial)
    static GROW: std::cell::RefCell<HashMap<&'static str, amane::Animation>> = std::cell::RefCell::new(HashMap::new());
    // прозрачность содержимого (effects) и поля поиска (180 мс) / the content's opacity (effects) and the search field's (180 ms)
    static FADE: std::cell::RefCell<(amane::Animation, amane::Animation)> = std::cell::RefCell::new((
        crate::motion::effects(0.0),
        amane::Animation::new(0.0).duration(std::time::Duration::from_millis(180)).easing(amane::Easing::Out),
    ));
}

// i-й значок «лесенки»: (прозрачность, сдвиг по y) — пауза 45 мс на номер (не больше 12), затем effects и spatial с −12
// the i-th icon of the staircase: (opacity, y shift): a 45 ms pause per index (12 at most), then effects and spatial from −12
fn stagger(i: usize) -> (f32, f32) {
    let Some(t0) = STAGGER.with(|s| s.borrow().0) else { return (1.0, 0.0) };
    let ms = t0.elapsed().as_secs_f32() * 1000.0 - i.min(12) as f32 * 45.0;
    if ms < 0.0 {
        amane::request_frame();
        return (0.0, -12.0);
    }
    if ms < 500.0 {
        amane::request_frame();
    }
    let op = amane::Easing::Bezier(0.34, 0.8, 0.34, 1.0).apply((ms / 200.0).min(1.0));
    let y = -12.0 * (1.0 - amane::Easing::Bezier(0.38, 1.21, 0.22, 1.0).apply((ms / 500.0).min(1.0)));
    (op, y)
}

pub(crate) fn keynav() -> bool {
    KEYNAV.with(|k| k.get())
}

pub(crate) fn set_keynav() {
    KEYNAV.with(|k| k.set(true));
}

pub(crate) fn anchor() -> crate::menu::Anchor {
    let (px, py) = PTR.with(|c| c.get());
    let th = Theme::read();
    let (sw, _) = crate::ui::screen();
    // ящик прижат к низу над панелью, высота FULL_H / the drawer sits at the bottom above the bar, FULL_H tall
    crate::menu::Anchor::BottomLeft { left: th.frame_t + px, bottom: th.bar_h + FULL_H - py, screen_w: sw }
}

// значок приложения (AppIcon): нет картинки — дискета с подписанным названием / an app icon (AppIcon): no picture, a floppy
// with the name written on it
// значок программы размером size: на подложке выбранной формы или как есть (src/iconshape.rs)
// an app's icon size across: on the chosen shape's backing or as it is (src/iconshape.rs)
pub(crate) fn app_icon(th: &Theme, a: &DesktopApp, size: f32) -> Rectangle {
    crate::iconshape::shaped(th, size, |s| bare_icon(th, a, s)).unwrap_or_else(|| bare_icon(th, a, size))
}

// сам значок, без подложки / the icon itself, without a backing
pub(crate) fn bare_icon(th: &Theme, a: &DesktopApp, size: f32) -> Rectangle {
    let r = Rectangle::new().width(size).height(size);
    match crate::mango::desktop_icon(a) {
        Some(p) => r.fill(Image::contain(p)),
        // своего значка нет — дискета с названием / no icon of its own: a floppy with the name
        None => { let _ = th; r.child(crate::floppy::floppy(a.name(), size)) }
    }
}

// клик по значку в сетке или списке: (cx, cy) — середина значка в координатах правой колонки, size — его размер
// a click on an icon in the grid or list: (cx, cy) is the icon's middle in the right column's coordinates, size its size
thread_local! {
    // где в последнем кадре была середина значка каждой программы (и его размер) — для блеска с клавиатуры
    // where each program's icon middle was in the last frame (and its size), for the keyboard sparkle
    static CENTRES: std::cell::RefCell<HashMap<String, (f32, f32, f32)>> = std::cell::RefCell::new(HashMap::new());
}

fn click_at(a: DesktopApp, b: Button, (cx, cy): (f32, f32), size: f32) {
    match b {
        Button::Right => crate::objects::app(&a, anchor()),
        Button::Middle => toggle_fav(a.id()),
        _ => {
            crate::sparkle::start(&format!("a:{}", a.id()), cx, cy, size * 0.4);
            launch_app(&a);
        }
    }
}

pub fn view() -> LayerWindow {
    let th = crate::glass::themed(&Theme::read());
    let ui = Ui::read();
    let k = ui.launcher_k.value();
    let open = ui.launcher;
    let (op, search_op) = FADE.with(|f| {
        let mut f = f.borrow_mut();
        f.0.to(if open { 1.0 } else { 0.0 });
        let (s, _) = bottom_flags(&ui.launcher_query);
        f.1.to(if open && s { 1.0 } else { 0.0 });
        (f.0.value(), f.1.value())
    });
    if !open && k < 0.01 {
        STAGGER.with(|s| s.borrow_mut().2 = false);
        return crate::popup::park(base_window(&th, false));
    }
    let hov = Hover::read();
    let apps = Apps::read();

    // открыли заново — поле пустое (текст поля живёт в Аманэ отдельно) / reopened: the field is empty (the text lives in Amane apart)
    if TextInput::text(INPUT) != ui.launcher_query {
        TextInput::set_text(INPUT, &ui.launcher_query);
    }

    let list = shown(apps.list(), &ui.launcher_query, &ui.launcher_cat);
    let grid = grid_mode(&ui) && !list.is_empty();
    // лесенка играет при открытии и при переходе в избранное/недавние / the staircase plays on opening and on entering favourites/recent
    STAGGER.with(|s| {
        let mut s = s.borrow_mut();
        let key = if grid { ui.launcher_cat.clone() } else { String::new() };
        if open && !s.2 {
            KEYNAV.with(|k| k.set(false));
        }
        if open && (!s.2 || s.1 != key) {
            s.0 = if grid { Some(std::time::Instant::now()) } else { None };
            s.1 = key;
        }
        s.2 = open;
    });
    let searching = !ui.launcher_query.trim().is_empty();
    let (search_on, power_on) = bottom_flags(&ui.launcher_query);
    let body_h = body_h(&ui.launcher_query);
    let right_w = W - PAD * 2.0 - CAT_W - 12.0;
    let fav_ids = with_store(|s| s.fav.clone());

    // ── категории — своей зоной, как колонка разделов в настройках и «Музыке»: плитки разделов (выбранная — акцентом) во всю
    //    высоту ящика; все влезают всегда, высота плитки — по их числу ──
    // ── categories as their own zone, like the sections column in the settings and "Music": section tiles (the chosen one in
    //    the accent) the drawer's full height; all always fit, the tile height follows their number ──
    let inner_h = FULL_H - PAD * 2.0;
    let sz = crate::parts::Sz { s: 0.85, k: 1.0 };
    let (zone_pad, cat_gap) = (8.0, 4.0);
    let all_cats = cats(apps.list());
    let n = all_cats.len().max(1) as f32;
    let power_h = if power_on { BOTTOM_H + 8.0 } else { 0.0 };
    let cat_h = (((inner_h - 2.0 * zone_pad - power_h + cat_gap) / n - cat_gap).floor()).clamp(28.0, 46.0);
    let mut cat_rows: Vec<Box<dyn Widget>> = Vec::new();
    for c in all_cats {
        let on = !searching && ui.launcher_cat == c.key;
        let id = crate::ui::id(format!("lc-{}", c.key));
        let key = c.key;
        cat_rows.push(Box::new(crate::parts::nav_h(&th, &hov, sz, cat_h, id, c.glyph, t(c.title), on, false, None, move || set_cat(key))));
    }
    let mut cat_parts: Vec<Box<dyn Widget>> = vec![Box::new(Column::new(cat_rows).gap(cat_gap)), Box::new(gap(1.0, Parent))];
    if power_on {
        // выход / ребут / выкл — одной связанной группой внизу колонки / log out / reboot / power off as one connected group at
        // the column's bottom
        use crate::parts::Side;
        use crate::powermenu::{Act, run};
        let bw = ((CAT_W - 2.0 * zone_pad - 2.0 * crate::parts::TILE_GAP) / 3.0).floor();
        let acts = [("logout", Act::Logout, Side::Left), ("restart_alt", Act::Reboot, Side::Middle), ("power_settings_new", Act::Poweroff, Side::Right)];
        let mut group: Vec<Box<dyn Widget>> = Vec::new();
        for (n, (glyph, act, side)) in acts.into_iter().enumerate() {
            let id = crate::ui::id(format!("lp-{n}"));
            let danger = n == 2;
            group.push(Box::new(crate::motion::pressable(crate::parts::joined(Rectangle::new().width(bw).height(BOTTOM_H), BOTTOM_H, side)
                .fill(if hov.is(id) { if danger { th.danger.a(0.3) } else { th.accent.a(0.34) } } else { th.tonal_hi() }).cursor(Pointer)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |_| {
                    close();
                    run(act);
                })
                .align_child(Center, Center)
                .child(icon(glyph, 16.0, if danger { th.danger.c() } else { th.accent.c() })), id)));
        }
        cat_parts.push(Box::new(Row::new(group).gap(crate::parts::TILE_GAP)));
    }
    let cat_col = Rectangle::new().width(CAT_W).height(inner_h).radius(20.0).fill(th.surface.c()).padding(zone_pad)
        .child(Column::new(cat_parts).height(inner_h - 2.0 * zone_pad));

    // ── приложения: сетка или список / apps: a grid or a list ──
    let content: Box<dyn Widget> = if list.is_empty() {
        let msg = if apps.list().is_empty() { "…" }
            else if ui.launcher_cat == "fav" && !searching { t("СКМ по приложению — в избранное") }
            else if ui.launcher_cat == "recent" && !searching { t("тут появятся приложения, которые ты недавно запускал{а}") }
            else { crate::l10n::v("ничего не найдено", "ничего не найдено. ты уверен{а}, что оно было?") };
        Box::new(Rectangle::new().width(right_w).height(body_h).align_child(Center, Center).child(label(msg, 12.0, th.text_dim.c())))
    } else if grid && ui.launcher_cat == "fav" {
        // избранное: значки и папки, переставляются руками / favourites: icons and folders, rearranged by hand
        let rows = rows_fit(&ui.launcher_query, true);
        let n = fav_layout().len();
        let top = shown_top(ui.launcher_top, n, rows, COLS);
        Box::new(crate::favgrid::view(&th, &hov, apps.list(), right_w, body_h, CELL_H, top, rows, ui.launcher_sel, stagger))
    } else if grid {
        // сетка: 4 в ряд, ячейка 104; карточка с отступом 4, значок 52; нажатый значок приседает / the grid: 4 per row, 104 cells; a
        // card inset 4, a 52 icon; a pressed icon squats
        let cw = (right_w / COLS as f32).floor();
        let rows = rows_fit(&ui.launcher_query, true);
        let target = shown_top(ui.launcher_top, list.len(), rows, COLS);
        // в самом конце последний ряд прижат к низу / at the very end the last row sits on the bottom
        let end = (list.len().div_ceil(COLS) as f32 - body_h / CELL_H).max(0.0);
        let pos = glide((target as f32).min(end), rows);
        let top = pos.floor() as usize;
        let shift = (pos - top as f32) * CELL_H;
        let mut lines: Vec<Box<dyn Widget>> = Vec::new();
        // строкой больше: нижняя видна наполовину — сразу понятно, что список идёт дальше / one row more: the bottom one shows
        // half-cut, so it's clear the list goes on
        for (r, chunk) in list.chunks(COLS).enumerate().skip(top).take(rows + 2) {
            let cells: Vec<Box<dyn Widget>> = chunk.iter().enumerate().map(|(c, a)| -> Box<dyn Widget> {
                let i = r * COLS + c;
                let id = crate::ui::id(format!("lg-{i}"));
                // в QML у сетки нет выделения — подсвечиваем наведённое, а выбранное стрелками — только после стрелок
                // the QML grid has no selection: highlight the hovered one, and the arrow-selected one only after arrows were used
                let hot = hov.is(id) || i == ui.launcher_sel && KEYNAV.with(|k| k.get()) && !hov.any_prefix("lg-");
                let grow = GROW.with(|g| {
                    let mut g = g.borrow_mut();
                    let an = g.entry(id).or_insert_with(|| crate::motion::fast_spatial(0.0));
                    an.to(if hov.is(id) { 1.0 } else { 0.0 });
                    an.value()
                });
                let (o, dy) = stagger(i - top * COLS);
                let a2 = a.clone();
                let key = format!("a:{}", a.id());
                // значок исчезает под блеском, а квадрат подсветки приседает — от нажатия и вместе с блеском
                // the icon vanishes under the sparkle while the highlight square squats, on the press and with the sparkle
                let size = 52.0 * (1.0 + 0.1 * grow) * crate::sparkle::icon_scale(&key);
                let card = crate::motion::press_scale(id) * crate::sparkle::card_scale(&key);
                let centre = (c as f32 * cw + cw / 2.0, (r - top) as f32 * CELL_H - shift + 4.0 + ((CELL_H - 8.0) - 73.0) / 2.0 + 26.0);
                CENTRES.with(|cs| cs.borrow_mut().insert(a.id().to_string(), (centre.0, centre.1, 52.0)));
                Box::new(Rectangle::new().width(cw).height(CELL_H).padding(4.0).opacity(o).translate(0.0, dy)
                    .child(Rectangle::new().width(cw - 8.0).height(CELL_H - 8.0).radius(16.0).scale(card)
                        .fill(if hot { th.surface.c() } else { Color::TRANSPARENT }).cursor(Pointer)
                        .on_hover(move |inside| Hover::set(id, inside))
                        .on_drag(move |_| if crate::motion::press_scale(id) >= 0.999 { crate::motion::press(id, true) })
                        .on_release(move || crate::motion::press(id, false))
                        .on_click(move |b| click_at(a2.clone(), b, centre, 52.0))
                        .align_child(Center, Center)
                        .child(Column::new(children![
                            Rectangle::new().width(cw - 8.0).height(52.0).align_child(Center, Center).child(app_icon(&th, a, size)),
                            gap(1.0, 6.0),
                            // название — до двух строк по центру / the name: up to two lines, centred
                            crate::ui::para_c(a.name().to_string(), 11.0, th.text.c(), cw - 12.0, 2),
                        ]))))
            }).collect();
            lines.push(Box::new(Row::new(cells)));
        }
        let count = list.len();
        Box::new(Rectangle::new().width(right_w).height(body_h).clip()
            .on_scroll(move |s| scroll(s.y, count, COLS, rows))
            .child(Rectangle::new().width(right_w).height(body_h + 2.0 * CELL_H).translate(0.0, -shift).child(Column::new(lines))))
    } else {
        // список — строки плитками, как списки Material 3 (крайние скруглены сильнее); выбранная — тихим цветом, как играющий
        // трек в «Музыке»; значок 38, название 13 и общее имя 11
        // the list as row tiles, like Material 3 lists (the outer ones rounded more); the chosen one in the quiet colour, like the
        // playing track in "Music"; a 38 icon, the name at 13 and the generic name at 11
        let rows = rows_fit(&ui.launcher_query, false);
        let target = shown_top(ui.launcher_top, list.len(), rows, 1);
        let pitch = ROW_H + crate::parts::TILE_GAP;
        let total = list.len();
        let end = (total as f32 - (body_h + crate::parts::TILE_GAP) / pitch).max(0.0);
        let pos = glide((target as f32).min(end), rows);
        let top = pos.floor() as usize;
        let shift = (pos - top as f32) * pitch;
        let mut lines: Vec<Box<dyn Widget>> = Vec::new();
        // строкой-двумя больше: нижняя обрезана краем — видно, что список продолжается, а не кончился пустотой (неко, 14.12);
        // сильнее скруглены только настоящие первая и последняя строки
        // a row or two more: the bottom one is cut by the edge, so it's clear the list goes on instead of ending in emptiness
        // (neko, 14 Dec); only the real first and last rows are rounded more
        for (k, (i, a)) in list.iter().enumerate().skip(top).take(rows + 2).enumerate() {
            let sel = i == ui.launcher_sel;
            let a2 = a.clone();
            let sub = a.generic().unwrap_or("").to_string();
            let fav = fav_ids.iter().any(|x| x == a.id());
            let id = crate::ui::id(format!("ll-{i}"));
            let key = format!("a:{}", a.id());
            let text_w = right_w - 12.0 - 38.0 - 12.0 - 40.0;
            let (ink, dim) = if sel { (th.on_quiet(), th.on_quiet()) } else { (th.text.c(), th.text_dim.c()) };
            let mut names: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(text_w).height(18.0).align_child(amane::Start, Center)
                .child(label(a.name().to_string(), 13.0, ink).weight(if sel { amane::Weight::Bold } else { crate::theme::base_weight() }).elide()))];
            if !sub.is_empty() {
                names.push(Box::new(Rectangle::new().width(text_w).height(15.0).align_child(amane::Start, Center)
                    .child(label(sub, 11.0, dim).elide())));
            }
            let size = 38.0 * crate::sparkle::icon_scale(&key);
            // строка приседает чуть-чуть: она широкая / the row squats just a little: it's wide
            let card = 1.0 - (1.0 - crate::motion::press_scale(id) * crate::sparkle::card_scale(&key)) * 0.3;
            let centre = (12.0 + 19.0, k as f32 * pitch - shift + ROW_H / 2.0);
            CENTRES.with(|c| c.borrow_mut().insert(a.id().to_string(), (centre.0, centre.1, 38.0)));
            lines.push(Box::new(crate::parts::tile(Rectangle::new().width(right_w).height(ROW_H), crate::parts::tile_corners(i, total, 18.0))
                .fill(if sel { th.quiet() } else { th.surface.c() }).scale(card)
                .padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center).cursor(Pointer)
                // наведение двигает выделение, как onEntered в QML / hovering moves the selection, like onEntered in QML
                .on_hover(move |inside| {
                    if inside {
                        Ui::write().launcher_sel = i;
                    }
                })
                .on_drag(move |_| if crate::motion::press_scale(id) >= 0.999 { crate::motion::press(id, true) })
                .on_release(move || crate::motion::press(id, false))
                .on_click(move |b| click_at(a2.clone(), b, centre, 38.0))
                .child(Row::new(children![
                    Rectangle::new().width(38.0).height(38.0).align_child(Center, Center).child(app_icon(&th, a, size)),
                    gap(12.0, 1.0),
                    Column::new(names),
                    gap(Parent, 1.0),
                    amane::Row::new(vec![if fav { Box::new(icon("pushpin", 13.0, if sel { th.on_quiet() } else { th.accent.c() })) as Box<dyn Widget> } else { Box::new(label("", 12.0, th.text.c())) }]),
                ]).align(Center))));
        }
        let count = list.len();
        Box::new(Rectangle::new().width(right_w).height(body_h).clip()
            .on_scroll(move |s| scroll(s.y, count, 1, rows))
            .child(Rectangle::new().width(right_w).height(body_h + 2.0 * pitch).translate(0.0, -shift).child(Column::new(lines).gap(crate::parts::TILE_GAP))))
    };
    // блеск по клику — поверх значков / the click sparkle, above the icons
    let content: Box<dyn Widget> = match crate::sparkle::layer(&th, right_w, body_h) {
        Some(spark) => Box::new(Rectangle::new().width(right_w).height(body_h).child(amane::Stack::new(vec![content, spark]))),
        None => content,
    };
    // ПКМ по пустому месту меню — «настроить меню…» (неко); слой под значками, у них свои меню
    // a right click on the menu's empty space: "set up the menu…" (neko); a layer under the icons, which have menus of their own
    let content: Box<dyn Widget> = Box::new(Rectangle::new().width(right_w).height(body_h).child(amane::Stack::new(vec![
        Box::new(Rectangle::new().width(right_w).height(body_h).on_click(|b| {
            if b == Button::Right {
                crate::objects::launcher_menu(anchor());
            }
        })) as Box<dyn Widget>,
        content,
    ])));

    // ── низ правой колонки: поиск таблеткой (появляется с первой буквой) и выход / ребут / выкл одной связанной группой ──
    // ── the right column's bottom: a search pill (appears with the first letter) and log out / reboot / power off as one
    //    connected group ──
    let mut right: Vec<Box<dyn Widget>> = vec![content];
    if search_on {
        // пока открыта папка, клавиатура — у её имени, а не у поиска / while a folder is open the keyboard belongs to its name,
        // not the search
        let input = TextInput::new(INPUT).size(crate::ui::fs(15.0)).color(th.text.c());
        let input = if crate::favgrid::folder_open() { input } else { input.focused() };
        let input = input
            .placeholder(t("поиск…   Tab — категории"))
            .on_change(|text| {
                let mut ui = Ui::write();
                ui.launcher_query = text;
                ui.launcher_sel = 0;
                ui.launcher_top = 0;
            })
            .on_submit(|_| on_key(Key::Enter));
        let search = Rectangle::new().width(Parent).height(BOTTOM_H).radius(BOTTOM_H / 2.0).fill(th.surface.c())
            .opacity(search_op).scale(0.96 + 0.04 * search_op)
            .padding(Padding { top: 0.0, right: 18.0, bottom: 0.0, left: 18.0 }).align_child(amane::Start, Center)
            .child(Row::new(children![icon("search", 15.0, th.text_dim.c()), gap(12.0, 1.0), input]).align(Center).width(Parent));
        let bottom: Vec<Box<dyn Widget>> = vec![Box::new(search)];
        right.push(Box::new(gap(1.0, 12.0)));
        right.push(Box::new(Row::new(bottom).width(right_w).height(BOTTOM_H).align(Center)));
    } else {
        // ряда нет, но печатать всё равно можно — поле живёт невидимым / no row, but typing still works: the field lives invisibly
        right.push(Box::new(Rectangle::new().width(1.0).height(1.0).opacity(0.0)
            .child({ let i = TextInput::new(INPUT).size(crate::ui::fs(1.0)); if crate::favgrid::folder_open() { i } else { i.focused() } }
                .on_change(|text| {
                    let mut ui = Ui::write();
                    ui.launcher_query = text;
                    ui.launcher_sel = 0;
                    ui.launcher_top = 0;
                })
                .on_submit(|_| on_key(Key::Enter)))));
    }
    let inside = Row::new(children![cat_col, gap(12.0, 1.0), Column::new(right).width(right_w)]).height(inner_h);

    // ── ящик: сверху слева — вогнутый уголок к левой рамке, справа сверху — большое скругление 28, справа снизу —
    //    вогнутый уголок к панели. Содержимое прибито к верху и обрезается, пока ящик растёт ──
    // ── the drawer: a concave corner to the left frame at the top left, a big 28 rounding at the top right, a concave
    //    corner to the bar at the bottom right. The content is pinned to the top and clipped while the drawer grows ──
    let r = th.frame_r;
    let big_r = (28.0 * th.n("uiRound", 100.0) as f32 / 100.0).round();
    let hh = (FULL_H * k).max(0.0);
    let cr = r.min(hh / 2.0);
    let cur = big_r.min(hh / 2.0);
    // широкий экран: ящик растёт из левого края отростка панели — скруглён с обеих сторон, «уши» к панели слева и справа
    // an ultrawide screen: the drawer grows from the left end of the bar's outgrowth, rounded on both sides, "ears" to the bar on
    // the left and right
    let wide = wide_left().is_some();
    let card = Rectangle::new().width(W).height(hh).radius_top_right(cur)
        .radius_top_left(if wide { cur } else { 0.0 }).clip()
        .align_child(amane::Start, amane::Start)
        .on_move(|p| PTR.with(|c| c.set((p.x, p.y))));
    // стекло: у левой рамки и панели однотонно, свечение — в правом верхнем углу (на широком экране — вверху посередине)
    // glass: solid by the left frame and the bar, the glow in the top right corner (on an ultrawide screen, the top middle)
    let at = (wide_left().map(|l| l + cr).unwrap_or(th.frame_t), crate::ui::screen().1 - th.bar_h - hh);
    let card = crate::glass::dress_grow(&th, card, W, hh, FULL_H, at, if wide { crate::glass::Spot::Top } else { crate::glass::Spot::Corner(W, 0.0) },
        Rectangle::new().width(W).height(FULL_H).padding(PAD).opacity(op).child(inside));
    let shape = if wide {
        Column::new(children![
            Row::new(children![ear(&th, cr, Corner::BottomRight), card, ear(&th, cr, Corner::BottomLeft)]).align(amane::End),
        ])
    } else {
        Column::new(children![
            Row::new(children![ear(&th, cr, Corner::BottomLeft)]),
            Row::new(children![card, ear(&th, cr, Corner::BottomLeft)]).align(amane::End),
        ])
    };
    let win_h = FULL_H * OVERSHOOT + r;
    drop(apps);
    drop(hov);
    drop(ui);
    base_window(&th, open)
        .input_region(vec![InputArea { x: 0, y: (win_h - hh - cr).max(0.0) as i32, width: (W + 2.0 * cr).ceil() as i32, height: (hh + cr).ceil() as i32 }])
        .child(Rectangle::new().width(Parent).height(Parent).align_child(amane::Start, amane::End).child(shape))
}

// окно меню — одно и то же открытым и закрытым, см. popup::park / the menu window, the same open and closed, see popup::park
fn base_window(th: &Theme, open: bool) -> LayerWindow {
    let r = th.frame_r;
    let left = wide_left().unwrap_or(th.frame_t);
    LayerWindow::new()
        .width(W + 2.0 * r)
        .height(FULL_H * OVERSHOOT + r)
        .anchor_vertical(Vertical::Bottom)
        .anchor_horizontal(amane::Horizontal::Left)
        .margin(Margin { top: 0, right: 0, bottom: th.bar_h as i32, left: left as i32 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if open { Keyboard::Exclusive } else { Keyboard::None })
        .namespace("prismshell-launcher")
        .on_key(on_key)
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
}

// широкий экран: левый край отростка панели (bar::wide_span) / an ultrawide screen: the left end of the bar's outgrowth
fn wide_left() -> Option<f32> {
    let (sw, sh) = crate::ui::screen();
    crate::bar::wide_span(sw, sh).map(|(ox, _)| ox)
}

pub(crate) fn scroll_rows(dy: f32, count: usize, per: usize, rows: usize) {
    scroll(dy, count, per, rows);
}

fn scroll(dy: f32, count: usize, per: usize, rows: usize) {
    // тачпад копит кусочки до целой строки, «пальцы остановились» — не шаг (ui::steps) / the touchpad adds bits up to a
    // whole row, "fingers stopped" isn't a step (ui::steps)
    let n = crate::ui::steps("launcher", dy);
    if n == 0 {
        return;
    }
    let mut ui = Ui::write();
    let total = count.div_ceil(per);
    if n > 0 {
        ui.launcher_top = (ui.launcher_top + n as usize).min(total.saturating_sub(rows));
    } else {
        ui.launcher_top = ui.launcher_top.saturating_sub(n.unsigned_abs() as usize);
    }
    // выделение остаётся видимым / the selection stays visible
    let first = ui.launcher_top * per;
    let last = ((ui.launcher_top + rows) * per).min(count).saturating_sub(1);
    ui.launcher_sel = ui.launcher_sel.clamp(first, last.max(first));
}
