// окна и раскладка из mango: подписки `watch all-clients` и `watch keyboardlayout` (по событиям), действия — `dispatch …`,
// всё через сокет mango напрямую (mangoipc.rs). Из этого собираются панель задач, меню окна, меню страниц и переключатель раскладки.
// Закреплённые на панели приложения — pinned.json, общий со старым шеллом
// windows and the keyboard layout from mango: `watch all-clients` and `watch keyboardlayout` subscriptions (event-driven), actions
// via `dispatch …`, all straight through mango's socket (mangoipc.rs). The taskbar, the window menu, the page menu and the layout switcher are built from this.
// Apps pinned to the bar: pinned.json, shared with the old shell

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use amane::{Apps, DesktopApp, Service};
use serde_json::Value;

use crate::l10n::t;
use crate::sys::{self, bg};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Client {
    pub id: i64,
    pub pid: i64,
    pub title: String,
    pub appid: String,
    pub monitor: String,
    pub tags: Vec<i64>,
    pub focused: bool,
    pub fullscreen: bool,
    pub floating: bool,
    pub maximized: bool,
    pub global: bool,
    pub overlay: bool,
    pub minimized: bool,
    pub urgent: bool,
    // где окно в раскладке (общие координаты всех экранов) и видно ли оно сейчас — для виджетов, что гаснут под окнами
    // where the window is in the layout (shared coordinates of all screens) and whether it's visible now, for widgets fading under windows
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub visible: bool,
    // id окна для ext-foreign-toplevel-list (`grim -T`): снимок одного окна, даже накрытого / the window's
    // ext-foreign-toplevel-list id (`grim -T`): a capture of one window, even a covered one
    pub toplevel: String,
}

// страница (тег mango) на мониторе / a page (mango tag) on a monitor
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tag {
    pub index: i64,
    pub active: bool,
    pub urgent: bool,
    // символ режима: S — лента, F — сетка, T — мастер + стек… / the layout symbol: S scroller, F grid, T tile…
    pub layout: String,
    pub clients: i64,
}

#[derive(Default)]
pub struct Mango {
    // страницы по мониторам / pages per monitor
    pub tags: std::collections::HashMap<String, Vec<Tag>>,
    pub clients: Vec<Client>,
    // левый верхний угол каждого экрана в раскладке / each screen's top-left corner in the layout
    pub origins: std::collections::HashMap<String, (i64, i64)>,
    pub layout: String,
    pub pinned: Vec<String>,
    pinned_stamp: Option<SystemTime>,
}

impl Service for Mango {
    fn new() -> Self {
        let mut m = Mango::default();
        m.load_pinned();
        m
    }

    fn listen() {
        // начальное состояние: watch молчит, пока ничего не поменялось / the initial state: watch stays silent until something changes
        bg(|| {
            let o = crate::mangoipc::run(&["get", "all-clients"]);
            if let Ok(v) = serde_json::from_str::<Value>(&o.out) {
                set_clients(&v);
            }
            let o = crate::mangoipc::run(&["get", "keyboardlayout"]);
            if let Ok(v) = serde_json::from_str::<Value>(&o.out) {
                set_layout(&v);
            }
            let o = crate::mangoipc::run(&["get", "all-tags"]);
            if let Ok(v) = serde_json::from_str::<Value>(&o.out) {
                set_tags(&v);
            }
        });
        bg(|| watch("all-tags", set_tags));
        bg(|| watch("keyboardlayout", set_layout));
        bg(|| watch("all-clients", set_clients));
        // закреплённые — по изменению файла / pinned apps: on file change
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let mut m = Mango::write();
            if !m.load_pinned() {
                m.quiet();
            }
        }
    }
}

impl Mango {
    fn load_pinned(&mut self) -> bool {
        let path = crate::theme::config_dir().join("pinned.json");
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if stamp == self.pinned_stamp {
            return false;
        }
        self.pinned_stamp = stamp;
        self.pinned = std::fs::read_to_string(&path).ok()
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).unwrap_or_default();
        true
    }
}

fn watch(what: &str, on: fn(&Value)) {
    crate::mangoipc::watch(what, on);
}

fn set_clients(v: &Value) {
    let Some(arr) = v["clients"].as_array() else { return };
    let b = |c: &Value, k: &str| c[k].as_bool().unwrap_or(false);
    let list: Vec<Client> = arr.iter().map(|c| Client {
        id: c["id"].as_i64().unwrap_or(0),
        pid: c["pid"].as_i64().unwrap_or(0),
        title: c["title"].as_str().unwrap_or("").to_string(),
        appid: c["appid"].as_str().unwrap_or("").to_string(),
        monitor: c["monitor"].as_str().unwrap_or("").to_string(),
        tags: c["tags"].as_array().map(|t| t.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default(),
        focused: b(c, "is_focused"),
        fullscreen: b(c, "is_fullscreen"),
        floating: b(c, "is_floating"),
        maximized: b(c, "is_maximized"),
        global: b(c, "is_global"),
        overlay: b(c, "is_overlay"),
        minimized: b(c, "is_minimized"),
        urgent: b(c, "is_urgent"),
        x: c["x"].as_i64().unwrap_or(0),
        y: c["y"].as_i64().unwrap_or(0),
        w: c["width"].as_i64().unwrap_or(0),
        h: c["height"].as_i64().unwrap_or(0),
        visible: c.get("is_visible").and_then(|v| v.as_bool()).unwrap_or(true),
        toplevel: match &c["foreign_toplevel_id"] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        },
    }).collect();
    // экраны — заодно, их немного и меняются они редко / the screens too: there are few and they change rarely
    load_origins();
    overflow(&list);
    let mut m = Mango::write();
    if m.clients == list {
        m.quiet();
        return;
    }
    m.clients = list;
}

// ─── предел окон на странице / a window limit per page ───
// Неко, 19.11: «нет ограничений на количество окон на одной странице — создаются до 20 окон, после чего шелл умирает». Новое
// обычное (не плавающее) окно сверх предела (pageLimit, по умолчанию 6; 0 — без предела) уезжает на ближайшую следующую
// страницу, где есть место, и экран идёт за ним. Окна, которых ждёт восстановление сеанса, не трогаем (session::restoring)
// Neko, 19 Nov: "there's no limit on windows per page: up to 20 windows pile up, then the shell dies". A new ordinary (not floating)
// window over the limit (pageLimit, 6 by default; 0: no limit) moves to the nearest next page with room, and the screen follows
// it. Windows the session restore is waiting for are exempt (session::restoring): it lays them out on their own pages itself
static SEEN: std::sync::Mutex<Option<std::collections::HashSet<i64>>> = std::sync::Mutex::new(None);

fn overflow(list: &[Client]) {
    let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let first = seen.is_none();
    let set = seen.get_or_insert_with(Default::default);
    let fresh: Vec<&Client> = list.iter().filter(|c| !set.contains(&c.id)).collect();
    set.retain(|id| list.iter().any(|c| c.id == *id));
    set.extend(list.iter().map(|c| c.id));
    drop(seen);
    let limit = crate::theme::setting_num("pageLimit", 6.0) as usize;
    if first || limit == 0 {
        return;
    }
    let tiled_on = |mon: &str, tag: i64| list.iter()
        .filter(|c| c.monitor == mon && c.tags.contains(&tag) && !c.floating && !c.minimized && !c.global).count();
    for c in fresh {
        if c.floating || c.global || c.tags.len() != 1 || c.appid.starts_with("prismshell") || crate::session::restoring(&c.appid) {
            continue;
        }
        let tag = c.tags[0];
        // лента, стопка и плавающий режим бесконечные — предел только для раскладок-сеток (неко, 11.12)
        // the strip, the stack and floating are endless: the limit is only for grid-like layouts (neko, 11 Dec)
        let endless = Mango::read().tags.get(&c.monitor).and_then(|t| t.iter().find(|x| x.index == tag))
            .is_some_and(|x| matches!(x.layout.as_str(), "S" | "VS" | "FL"));
        if endless || tiled_on(&c.monitor, tag) <= limit {
            continue;
        }
        let total = Mango::read().tags.get(&c.monitor).map(|t| t.len() as i64).unwrap_or(9).max(1);
        let Some(to) = (1..total).map(|k| (tag - 1 + k).rem_euclid(total) + 1).find(|t| tiled_on(&c.monitor, *t) < limit) else { continue };
        let id = c.id;
        bg(move || {
            crate::mangoipc::run(&["dispatch", &format!("tagsilent,{to}"), &format!("client,{id}")]);
            crate::mangoipc::run(&["dispatch", &format!("view,{to}")]);
            crate::mangoipc::run(&["dispatch", "focusid", &format!("client,{id}")]);
        });
    }
}

fn load_origins() {
    // не чаще раза в 10 секунд: события окон идут часто, а экраны меняются редко
    // no more than once in 10 seconds: window events come often, screens change rarely
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let o = crate::mangoipc::run(&["get", "all-monitors"]);
    let Ok(v) = serde_json::from_str::<Value>(&o.out) else { return };
    let list = v.as_array().cloned().or_else(|| v.as_object().and_then(|m| m.values().find_map(|x| x.as_array().cloned()))).unwrap_or_default();
    let map: std::collections::HashMap<String, (i64, i64)> = list.iter().filter_map(|m| {
        Some((m["name"].as_str()?.to_string(), (m["x"].as_i64().unwrap_or(0), m["y"].as_i64().unwrap_or(0))))
    }).collect();
    if map.is_empty() {
        return;
    }
    let mut m = Mango::write();
    if m.origins == map {
        m.quiet();
    } else {
        m.origins = map;
    }
}

// окна на видимой странице экрана — прямоугольники в координатах этого экрана
// the windows on a screen's visible page, as rectangles in that screen's coordinates
// prismshell: окно настроек шелла не считается: «гасить под окнами» — про окна программ, а не про Super+I (неко, 19.11)
// the shell's settings window doesn't count: "fade under windows" is about program windows, not Super+I (neko, 19 Nov)
pub fn counts_as_window(c: &Client) -> bool {
    c.appid != crate::settings::ID
}

pub fn window_rects(m: &Mango, monitor: &str) -> Vec<(f32, f32, f32, f32)> {
    let (ox, oy) = m.origins.get(monitor).copied().unwrap_or((0, 0));
    m.clients.iter().filter(|c| c.monitor == monitor && c.visible && !c.minimized && c.w > 0 && counts_as_window(c))
        .map(|c| ((c.x - ox) as f32, (c.y - oy) as f32, c.w as f32, c.h as f32)).collect()
}

fn set_tags(v: &Value) {
    let Some(arr) = v["all_tags"].as_array() else { return };
    let mut map = std::collections::HashMap::new();
    for m in arr {
        let name = m["monitor"].as_str().unwrap_or("").to_string();
        let tags: Vec<Tag> = m["tags"].as_array().map(|t| t.iter().map(|x| Tag {
            index: x["index"].as_i64().unwrap_or(0),
            active: x["is_active"].as_bool().unwrap_or(false),
            urgent: x["is_urgent"].as_bool().unwrap_or(false),
            layout: x["layout"].as_str().unwrap_or("").to_string(),
            clients: x["client_count"].as_i64().unwrap_or(0),
        }).collect()).unwrap_or_default();
        map.insert(name, tags);
    }
    let mut m = Mango::write();
    if m.tags == map {
        m.quiet();
        return;
    }
    m.tags = map;
}

// перейти на страницу / go to a page
// соседняя страница по кругу на мониторе в фокусе / the neighbouring page round on the focused monitor
pub fn step_tag(dir: i64) {
    let m = Mango::read();
    let mon = m.clients.iter().find(|c| c.focused).map(|c| c.monitor.clone())
        .or_else(|| m.tags.keys().next().cloned()).unwrap_or_default();
    let Some(tags) = m.tags.get(&mon) else { return };
    let n = tags.len() as i64;
    if n == 0 {
        return;
    }
    let cur = tags.iter().find(|t| t.active).map(|t| t.index).unwrap_or(1);
    let next = (cur - 1 + dir).rem_euclid(n) + 1;
    drop(m);
    view_tag(next);
}

pub fn view_tag(n: i64) {
    let n = n.to_string();
    bg(move || {
        crate::mangoipc::run(&["dispatch", &format!("view,{n}")]);
    });
}

fn set_layout(v: &Value) {
    let l = v["layout"].as_str().or(v["keyboardlayout"].as_str()).unwrap_or("").to_string();
    if l.is_empty() {
        return;
    }
    let mut m = Mango::write();
    if m.layout == l {
        m.quiet();
        return;
    }
    m.layout = l;
}

// ─── действия / actions ───

pub fn dispatch(cmd: &str, id: Option<i64>) {
    let cmd = cmd.to_string();
    bg(move || {
        match id {
            Some(i) => crate::mangoipc::run(&["dispatch", &cmd, &format!("client,{i}")]),
            None => crate::mangoipc::run(&["dispatch", &cmd]),
        };
    });
}

// показать окно: снимает «свёрнуто» и переключает на его страницу / show a window: restores it and switches to its page
pub fn focus(id: i64) {
    dispatch("focusid", Some(id));
}

pub fn minimize(id: i64) {
    dispatch("minimized", Some(id));
}

pub fn close(id: i64) {
    dispatch("killclient", Some(id));
}

// завершить приложение целиком — своим скриптом шелла (он знает про Steam и прочих) / kill the whole app with the shell's own
// script (it knows about Steam and others)
pub fn kill(pid: i64) {
    let script = crate::sys::script("kill-app.sh");
    bg(move || {
        if std::path::Path::new(&script).exists() {
            sys::run(&["sh", &script, &pid.to_string()]);
        } else {
            sys::run(&["kill", "-TERM", &pid.to_string()]);
        }
    });
}

// закрыть окно в фокусе (whole_app — завершить приложение целиком). Полноэкранное — только двойным быстрым
// нажатием: случайный Alt+Q в игре не должен стоить прогресса. Логика в шелле, а не в клавише, так что работает
// с любым переназначенным сочетанием
// close the focused window (whole_app: kill the whole app). A fullscreen one only on a quick double press:
// a stray Alt+Q in a game mustn't cost progress. The logic lives in the shell, not in the key, so it works
// with any remapped shortcut
static LAST_CLOSE: std::sync::Mutex<Option<(i64, bool, std::time::Instant)>> = std::sync::Mutex::new(None);
const AGAIN: std::time::Duration = std::time::Duration::from_millis(1000);

// окно в фокусе — прямо сейчас, у самого mango. Список окон шелла обновляется по событиям и может на мгновение отставать от
// фокуса: тогда закрывалось прошлое окно вместо того, что под рукой (неко, 15.11: «закрывается другое»)
// the focused window right now, from mango itself. The shell's window list follows events and can lag behind the focus for
// a moment: the previous window used to close instead of the one at hand (neko, 15 Nov: "a different one closes")
fn focused_now() -> Option<Client> {
    let o = crate::mangoipc::run(&["get", "focusing-client"]);
    let v: Value = serde_json::from_str(&o.out).ok()?;
    let id = v["id"].as_i64()?;
    let known = Mango::read().clients.iter().find(|c| c.id == id).cloned();
    let mut c = known.unwrap_or_else(|| Client { id, pid: v["pid"].as_i64().unwrap_or(0), appid: v["appid"].as_str().unwrap_or("").to_string(), ..Default::default() });
    c.fullscreen = v["is_fullscreen"].as_bool().unwrap_or(c.fullscreen);
    c.focused = true;
    Some(c)
}

pub fn close_focused(whole_app: bool) -> String {
    let Some(c) = focused_now().or_else(|| Mango::read().clients.iter().find(|c| c.focused).cloned()) else {
        return String::from("no focused window");
    };
    if c.fullscreen && crate::theme::setting_bool("closeTwice", true) {
        let mut last = LAST_CLOSE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let again = matches!(*last, Some((id, app, at)) if id == c.id && app == whole_app && at.elapsed() < AGAIN);
        if !again {
            *last = Some((c.id, whole_app, std::time::Instant::now()));
            drop(last);
            let key = crate::binds::hint(if whole_app { "kill" } else { "close" });
            let what = if whole_app { t("завершить") } else { t("закрыть") };
            let name = app_name(&c.appid);
            let press = if key.is_empty() { t("ещё раз").to_string() } else { format!("{key}{}", t(" ещё раз")) };
            crate::toast::show(if whole_app { "power" } else { "close" }, format!("{press} — {what} {name}"), AGAIN);
            return String::from("press again");
        }
        *last = None;
        drop(last);
        crate::toast::hide();
    }
    // окна самого шелла (настройки, музыка, «Файлы»…) живут в его процессе: «завершить» их убивало весь шелл (неко, 15.12) —
    // для них «завершить» = просто закрыть окно / the shell's own windows (settings, music, "Files"…) live in its process:
    // "kill" took the whole shell down (neko, 15 Dec), so for them "kill" just closes the window
    if whole_app && c.pid != i64::from(std::process::id()) {
        kill(c.pid);
    } else {
        close(c.id);
    }
    String::from("ok")
}

pub fn toggle_pin(appid: &str) {
    let mut list = Mango::read().pinned.clone();
    if let Some(i) = list.iter().position(|p| p == appid) {
        list.remove(i);
    } else {
        list.push(appid.to_string());
    }
    let path = crate::theme::config_dir().join("pinned.json");
    let _ = std::fs::write(path, serde_json::to_string(&list).unwrap_or_default());
}

pub fn next_layout() {
    dispatch("switch_keyboard_layout", None);
}

// раскладки из конфига mango (xkb_rules_layout=us,ru) / the layouts from the mango config (xkb_rules_layout=us,ru)
pub fn layouts() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let text = std::fs::read_to_string(format!("{home}/.config/mango/config.conf")).unwrap_or_default();
    text.lines().find_map(|l| l.trim().strip_prefix("xkb_rules_layout=").map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()))
        .unwrap_or_default()
}

// «Russian» → «RU», «English (US)» → «EN» / "Russian" → "RU", "English (US)" → "EN"
pub fn short_layout(name: &str) -> String {
    let n = name.to_lowercase();
    if n.starts_with("russian") {
        String::from("RU")
    } else if n.starts_with("english") {
        String::from("EN")
    } else if n.starts_with("ukrain") {
        String::from("UA")
    } else {
        name.chars().take(2).collect::<String>().to_uppercase()
    }
}

// ─── окно → приложение / window → app ───

// найденные ярлыки по app_id; помнится вместе с числом ярлыков, по которому искали. Список ярлыков Аманэ собирает в фоне,
// и первые кадры панели приходят раньше него: раньше промах «ярлыка нет» запоминался навсегда, и открытые до старта окна
// (игры Steam, Factorio…) так и оставались дискетами. Теперь пустой список не запоминается, а новый список — новый поиск
// the shortcuts found by app_id, remembered together with the number of shortcuts searched. Amane gathers the shortcut list
// in the background, and the bar's first frames come before it: a miss used to be remembered forever, and windows open before
// the start (Steam games, Factorio…) stayed floppies. Now an empty list isn't remembered, and a new list means a new search
static APP_CACHE: Mutex<(usize, Vec<(String, Option<DesktopApp>)>)> = Mutex::new((0, Vec::new()));

fn flat(s: &str) -> String {
    let s = s.to_lowercase();
    let s = s.strip_suffix(".exe").unwrap_or(&s).to_string();
    // «osu! (stable)» → «osu!» ; пробелы, точки, дефисы — долой / brackets go; spaces, dots, dashes go
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ' ' | '.' | '_' | '-' if depth == 0 => {}
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

// ярлык приложения по app_id окна (как в старом TaskApp.qml) / the app's launcher entry by the window's app_id (as in the old TaskApp.qml)
pub fn app_for(appid: &str) -> Option<DesktopApp> {
    // список читается всегда: так окно подписано на него и перерисуется, когда ярлыки соберутся / the list is always read:
    // that subscribes the window to it, so it redraws once the shortcuts are gathered
    let apps = Apps::read();
    let list = apps.list();
    let n = list.len();
    if let Ok(mut c) = APP_CACHE.lock() {
        if c.0 != n {
            *c = (n, Vec::new());
        }
        if let Some((_, a)) = c.1.iter().find(|(k, _)| k == appid) {
            return a.clone();
        }
    }
    let low = appid.to_lowercase();
    let exec_bin = |a: &DesktopApp| a.exec().split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_lowercase();
    let found = list.iter().find(|a| a.wm_class().is_some_and(|w| w.to_lowercase() == low))
        .or_else(|| list.iter().find(|a| a.icon().map(|i| i.to_lowercase() == low).unwrap_or(false)))
        .or_else(|| list.iter().find(|a| a.id().to_lowercase() == low || a.id().rsplit('.').next().is_some_and(|x| x.to_lowercase() == low)))
        .or_else(|| list.iter().find(|a| exec_bin(a) == low))
        .or_else(|| list.iter().find(|a| flat(a.name()) == flat(&low)))
        .or_else(|| {
            // игры Steam: окно steam_app_<номер>, ярлык запускает steam://rungameid/<номер>
            // Steam games: the window is steam_app_<id>, the shortcut runs steam://rungameid/<id>
            low.strip_prefix("steam_app_").and_then(|n| list.iter().find(|a| a.exec().contains(&format!("rungameid/{n}"))))
        })
        .or_else(|| list.iter().find(|a| low.len() > 3 && a.exec().to_lowercase().contains(&low)))
        .cloned();
    drop(apps);
    if n > 0 {
        if let Ok(mut c) = APP_CACHE.lock() {
            c.1.push((appid.to_string(), found.clone()));
        }
    }
    found
}

// значок ярлыка: что нашла Аманэ, иначе наш поиск по имени значка / a shortcut's icon: what Amane found, else our search by
// the icon's name
pub fn desktop_icon(a: &DesktopApp) -> Option<String> {
    let p = a.icon_path().map(|p| p.to_string_lossy().into_owned()).or_else(|| a.icon().and_then(crate::tray::find_icon_cached))?;
    // значки в цвет акцента (src/tint.rs) / icons in the accent colour (src/tint.rs)
    Some(crate::tint::icon(p))
}

pub fn icon_for(appid: &str) -> Option<String> {
    let p = icon_for_plain(appid)?;
    Some(crate::tint::icon(p))
}

fn icon_for_plain(appid: &str) -> Option<String> {
    let app = app_for(appid);
    app.as_ref().and_then(|a| a.icon_path().map(|p| p.to_string_lossy().into_owned()))
        // имя значка из ярлыка, но Аманэ его не нашла — ещё раз нашим поиском по темам / the shortcut's icon name that Amane
        // didn't find: once more with our own search through the themes
        .or_else(|| app.as_ref().and_then(|a| a.icon()).and_then(crate::tray::find_icon_cached))
        .or_else(|| crate::tray::find_icon_cached(appid))
        .or_else(|| crate::tray::find_icon_cached(&appid.to_lowercase()))
        // игра Steam без ярлыка: значок Steam кладёт как steam_icon_<номер> / a Steam game without a shortcut: Steam stores the
        // icon as steam_icon_<id>
        .or_else(|| appid.strip_prefix("steam_app_").and_then(|n| crate::tray::find_icon_cached(&format!("steam_icon_{n}"))))
}

pub fn app_name(appid: &str) -> String {
    app_for(appid).map(|a| a.name().to_string()).unwrap_or_else(|| appid.to_string())
}

// поток звука приложения (по имени или файлу программы) / the app's sound stream (by name or program file)
pub fn stream_for(appid: &str) -> Option<crate::sound::Stream> {
    let a = flat(appid);
    let name = flat(&app_name(appid));
    let s = crate::sound::Sound::read();
    s.streams.iter().find(|st| {
        let l = flat(&st.label);
        let i = flat(&st.icon);
        l == a || i == a || l == name || (!a.is_empty() && (l.contains(&a) || a.contains(&l) && l.len() > 3))
    }).cloned()
}
