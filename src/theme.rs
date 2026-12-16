// тема: палитра, размеры, язык и обои — файлы в своей папке шелла ~/.config/prismshell/ (palette.json, settings.json,
// wallpaper.txt…). Раньше шелл жил в папке старого (~/.config/quickshell/nyashell/) — при первом запуске оттуда переносятся
// данные (migrate_from_qs). Файлы перечитываются раз в секунду, только если изменились (сравниваем время изменения)
// the theme: palette, sizes, language and wallpaper, files in the shell's own folder ~/.config/prismshell/ (palette.json,
// settings.json, wallpaper.txt…). The shell used to live in the old one's folder (~/.config/quickshell/nyashell/): on the first
// start the data is moved over from there (migrate_from_qs). The files are re-read once a second, only if they changed

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use amane::{Color, Service};

// цвет с прозрачностью; у Аманэ поля цвета закрыты, поэтому держим свой и превращаем по месту
// a colour with alpha; Amane's colour fields are private, so we keep our own and convert where needed
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub fn c(self) -> Color {
        Color::rgba(self.0, self.1, self.2, self.3)
    }

    // тот же цвет с другой непрозрачностью (0…1) / the same colour with another opacity (0…1)
    pub fn a(self, k: f32) -> Color {
        Color::rgba(self.0, self.1, self.2, (k.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    // «#rrggbb», «#rrggbbaa» (как в CSS) и «#aarrggbb» (как пишет Qt в palette.json)
    // "#rrggbb", "#rrggbbaa" (as in CSS) and "#aarrggbb" (as Qt writes it into palette.json)
    pub fn parse(s: &str, qt_order: bool) -> Option<Rgba> {
        let h = s.trim().strip_prefix('#')?;
        let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        match h.len() {
            6 => Some(Rgba(byte(0)?, byte(2)?, byte(4)?, 255)),
            8 if qt_order => Some(Rgba(byte(2)?, byte(4)?, byte(6)?, byte(0)?)),
            8 => Some(Rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }
}

#[allow(dead_code)] // часть полей понадобится следующим модулям / some fields are for the next modules
#[derive(Clone)]
pub struct Theme {
    pub frame: Rgba,
    pub surface: Rgba,
    pub surface_hi: Rgba,
    pub line: Rgba,
    pub accent: Rgba,
    pub accent2: Rgba,
    pub on_accent: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub danger: Rgba,
    // Роли, выведенные из палитры (docs/dev/DESIGN.md, раздел 9 «Цвет»): неко — «очень скудная палитра, используются в основном
    // только два оттенка: акцент и нейтральный». Третий акцент и «коробки» (тёмные насыщенные подложки акцентов со своим
    // светлым текстом, как контейнеры Material 3) дают мелочам свои цвета; зоны делят экран: рамка, панель, трей и
    // мини-менеджеры — тёмный «задник», на который не смотрят, виджеты — светлее, чтобы глаз за них цеплялся. Всё
    // выводится из палитры при загрузке, поэтому palette.json (общий со старым шеллом) не меняется.
    // Roles derived from the palette (docs/dev/DESIGN.md, section 9 "Colour"): neko: "a very scant palette, mostly just two shades are
    // used: the accent and the neutral". A third accent and "boxes" (dark saturated backings of the accents with their own
    // light text, like Material 3 containers) give the small things their own colours; the zones split the screen: the frame,
    // the bar, the tray and the mini-managers are a dark "backdrop" nobody looks at, the widgets are lighter so the eye
    // catches on them. Everything is derived from the palette on load, so palette.json (shared with the old shell) stays as
    // it is.
    pub accent3: Rgba,
    pub box1: Rgba,
    pub on_box1: Rgba,
    pub box2: Rgba,
    pub on_box2: Rgba,
    pub box3: Rgba,
    pub on_box3: Rgba,
    // передняя зона: подложка виджетов и мелочи на ней / the front zone: the widgets' backing and the small things on it
    pub card: Rgba,
    pub card_hi: Rgba,
    // задняя зона: плашки на рамке (группы панели, трей) — темнее обычной поверхности / the back zone: plates on the frame
    // (the bar's groups, the tray), darker than the usual surface
    pub frame_hi: Rgba,
    pub lang: String,
    pub bar_h: f32,
    pub frame_r: f32,
    pub frame_t: f32,
    pub wallpaper: String,
    // приложения, от которых уведомления не показываем / apps whose notifications aren't shown
    pub muted_apps: Vec<String>,
    // все настройки как есть — для окна настроек и необязательных функций / every setting as is, for the settings window and optional features
    pub settings: serde_json::Value,
    stamp: Vec<Option<SystemTime>>,
}

// цвет ↔ HSL (оттенок в градусах, насыщенность и светлота 0…1) / a colour ↔ HSL (hue in degrees, saturation and lightness 0…1)
pub fn to_hsl(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (f32::from(c.0) / 255.0, f32::from(c.1) / 255.0, f32::from(c.2) / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx - mn < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, s, l)
}

pub fn from_hsl(h: f32, s: f32, l: f32) -> Rgba {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = l - c / 2.0;
    let k = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgba(k(r), k(g), k(b), 255)
}

// роли, выведенные из палитры (см. поля темы) / roles derived from the palette (see the theme's fields)
pub struct Roles {
    pub accent3: Rgba,
    // (коробка, текст на ней) для акцентов 1, 2, 3 / (box, text on it) for accents 1, 2, 3
    pub boxes: [(Rgba, Rgba); 3],
    pub card: Rgba,
    pub card_hi: Rgba,
    pub frame_hi: Rgba,
}

impl Roles {
    pub fn derive(frame: Rgba, surface: Rgba, accent: Rgba, accent2: Rgba) -> Roles {
        let (ah, asat, al) = to_hsl(accent);
        let (a2h, a2s, _) = to_hsl(accent2);
        // третий акцент — из ±60° к акценту (как третичный у Material 3) тот, что дальше от второго; у «выразительной» схемы
        // второй уже на +60° / the third accent: out of ±60° from the accent (like Material 3's tertiary) the one farther from
        // the second; the "expressive" scheme already has the second at +60°
        let dist = |a: f32, b: f32| { let d = (a - b).rem_euclid(360.0); d.min(360.0 - d) };
        let a3h = [ah + 60.0, ah - 60.0].into_iter()
            .max_by(|x, y| dist(*x, ah).min(dist(*x, a2h)).total_cmp(&dist(*y, ah).min(dist(*y, a2h)))).unwrap_or(ah + 60.0);
        // серая палитра («моно») остаётся серой / a grey palette ("mono") stays grey
        let grey = asat < 0.05;
        let a3s = if grey { asat } else { (asat.max(a2s) * 0.8).clamp(0.25, 0.55) };
        let lt = light();
        let accent3 = from_hsl(a3h, a3s, if lt { (1.0 - al).clamp(0.30, 0.42) } else { al.clamp(0.7, 0.82) });
        let boxed = |h: f32, sat: f32| {
            let s = if sat < 0.05 { sat } else { (sat * 0.75).clamp(0.2, 0.5) };
            (from_hsl(h, s, flip(0.27)), from_hsl(h, s.min(0.6), flip(0.88)))
        };
        let (sh, ss, sl) = to_hsl(surface);
        let (fh, fs, fl) = to_hsl(frame);
        // светлая: плашки белые, наведённая — чуть темнее, а не ещё светлее / light: plates white, a hovered one a touch darker
        // rather than lighter still
        let (card_l, card_hi_l) = if lt { ((sl + 0.01).min(1.0), sl - 0.045) } else { (sl + 0.045, sl + 0.095) };
        Roles {
            accent3,
            boxes: [boxed(ah, asat), boxed(a2h, a2s), boxed(a3h, a3s)],
            card: from_hsl(sh, (ss * 1.15).min(0.35), card_l),
            card_hi: from_hsl(sh, (ss * 1.1).min(0.35), card_hi_l),
            frame_hi: from_hsl(fh, fs, fl + 0.03),
        }
    }
}

// запасные цвета, пока palette.json нет, — монохром (палитра «neko» вырезана) / the fallback colours while there's no
// palette.json: monochrome (the "neko" palette is cut)
const NEKO: [(&str, &str); 9] = [
    ("frame", "#141414"),
    ("surface", "#1f1f1f"),
    ("surfaceHi", "#2a2a2a"),
    ("line", "#3d3d3d"),
    ("accent", "#e8e8e8"),
    ("accent2", "#b8b8b8"),
    ("onAccent", "#161616"),
    ("text", "#f2f2f2"),
    ("textDim", "#9c9c9c"),
];

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".config/prismshell")
}

// папка старого шелла на Quickshell — оттуда переносятся данные / the old Quickshell shell's folder: data is moved from there
pub fn old_config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".config/quickshell/nyashell")
}

// данные, которые шелл пишет сам (настройки, избранное, закреплённые, виджеты стола…) — их и переносим, а QML старого шелла нет
// the data the shell writes itself (settings, favourites, pinned apps, desktop widgets…): that's what moves, the old shell's QML doesn't
pub const DATA_FILES: [&str; 12] = [
    "settings.json", "favorites.json", "favorites-layout.json", "usage.json", "pinned.json", "layouts.json", "session.json",
    "palette.json", "accent.txt", "wallpaper.txt", "particles.txt", "widgets.json",
];

// первый запуск в своей папке: настроек ещё нет, а у старого шелла есть — копируем (не переносим: старый шелл, пока он
// стоит, не теряет своих). Своя папка уже с настройками — ничего не трогаем
// the first start in its own folder: no settings yet but the old shell has them: copy (not move: the old shell, while it's
// installed, keeps its own). Our folder already has settings: touch nothing
pub fn migrate_from_qs() {
    let (new, old) = (config_dir(), old_config_dir());
    if new.join("settings.json").exists() || !old.join("settings.json").exists() {
        return;
    }
    let _ = fs::create_dir_all(&new);
    let mut moved = 0;
    for name in DATA_FILES {
        let (from, to) = (old.join(name), new.join(name));
        if from.exists() && !to.exists() && fs::copy(&from, &to).is_ok() {
            moved += 1;
        }
    }
    eprintln!("prismshell: настройки перенесены из {} в {} ({moved} файлов) / settings copied from the old shell's folder", old.display(), new.display());
}

fn files() -> [PathBuf; 3] {
    let d = config_dir();
    [d.join("palette.json"), d.join("settings.json"), d.join("wallpaper.txt")]
}

fn stamps() -> Vec<Option<SystemTime>> {
    files().iter().map(|p| fs::metadata(p).and_then(|m| m.modified()).ok()).collect()
}

fn read_json(p: &PathBuf) -> serde_json::Value {
    fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::Value::Null)
}

// цвета темы отдельной копией — для замыканий кнопок, которым нужно владеть своими данными
// the theme's colours as a separate copy, for button closures that have to own their data
#[derive(Clone)]
#[allow(dead_code)] // полный набор — для следующих кнопок / the full set, for the next buttons
pub struct Colors {
    pub frame: Rgba,
    pub surface: Rgba,
    pub surface_hi: Rgba,
    pub line: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub danger: Rgba,
    pub accent2: Rgba,
    pub accent3: Rgba,
    pub box1: Rgba,
    pub on_box1: Rgba,
    pub box2: Rgba,
    pub on_box2: Rgba,
    pub box3: Rgba,
    pub on_box3: Rgba,
    pub card: Rgba,
    pub card_hi: Rgba,
    pub frame_hi: Rgba,
}

impl Colors {
    pub fn tonal(&self) -> Color {
        self.accent.a(0.14)
    }
    pub fn tonal_hi(&self) -> Color {
        self.accent.a(0.24)
    }
    pub fn hover(&self) -> Color {
        self.text.a(0.07)
    }
}

// поменять одну настройку в settings.json, не трогая остальные (файл общий со старым шеллом).
// Пишем во временный файл и переименовываем — так файл никогда не бывает «наполовину записан»
// change one setting in settings.json without touching the rest (the file is shared with the old shell).
// Written to a temp file and renamed, so the file is never "half-written"
// список заглушённых приложений — копия вне сервиса темы. Сервис уведомлений читает её из своего обновления:
// если бы он читал саму тему, а вид панели держал тему и ждал уведомлений, потоки могли бы намертво ждать друг друга
// the muted apps list, a copy outside the theme service. The notification service reads it from its own update:
// if it read the theme itself while the bar view held the theme and waited for notifications, the threads could wait on each other forever
static MUTED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
// пороги батареи (низкий, критический) — тем же способом / battery thresholds (low, critical), the same way
static BATTERY: std::sync::Mutex<(u8, u8)> = std::sync::Mutex::new((15, 5));

// прочие настройки, нужные сервисам вне темы — тем же способом / other settings services outside the theme need, the same way
#[derive(Default, Clone)]
struct Extra {
    weather_city: String,
    weather_provider: String,
    dash_tabs: Vec<String>,
    user_name: String,
    clock24: bool,
    clock_seconds: bool,
    idle_dim: u32,
    idle_lock: u32,
    power_order: Vec<String>,
    confirm_power: bool,
    mpd_resume_logout: bool,
    mpd_resume_boot: bool,
}
static EXTRA: std::sync::Mutex<Option<Extra>> = std::sync::Mutex::new(None);

fn extra() -> Extra {
    EXTRA.lock().ok().and_then(|e| e.clone()).unwrap_or_default()
}
pub fn weather_city() -> String {
    extra().weather_city
}
pub fn weather_provider() -> String {
    let p = extra().weather_provider;
    if p.is_empty() { String::from("auto") } else { p }
}
// часы: 24 часа?, секунды? / the clock: 24 hours?, seconds?
pub fn clock_format() -> (bool, bool) {
    let e = EXTRA.lock().ok().and_then(|e| e.clone());
    e.map(|e| (e.clock24, e.clock_seconds)).unwrap_or((true, false))
}
// простой: через сколько минут гасить экран и блокировать (0 — никогда) / idle: minutes until the screen goes off and the lock (0 = never)
pub fn idle_minutes() -> (u32, u32) {
    let e = EXTRA.lock().ok().and_then(|e| e.clone());
    e.map(|e| (e.idle_dim, e.idle_lock)).unwrap_or((5, 10))
}
// меню питания: порядок кнопок, спрашивать ли подтверждение / the power menu: button order, whether to confirm
pub fn power_order() -> Vec<String> {
    extra().power_order
}
pub fn confirm_power() -> bool {
    EXTRA.lock().ok().and_then(|e| e.as_ref().map(|e| e.confirm_power)).unwrap_or(false)
}
// продолжить музыку после входа (выход / перезагрузка и выключение) / resume the music after login (logout / reboot and power off)
pub fn mpd_resume(logout: bool) -> bool {
    EXTRA.lock().ok().and_then(|e| e.as_ref().map(|e| if logout { e.mpd_resume_logout } else { e.mpd_resume_boot })).unwrap_or(true)
}
pub fn dash_tabs() -> Vec<String> {
    extra().dash_tabs
}
// имя в дашборде: из настроек, иначе имя пользователя системы / the name on the dashboard: from the settings, else the system user name
pub fn user_name() -> String {
    let n = extra().user_name;
    if !n.is_empty() {
        return n;
    }
    std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::sys::run(&["id", "-un"]).out.trim().to_string())
}
pub fn accent2(t: &Theme) -> Color {
    t.accent2.c()
}

pub fn battery_thresholds() -> (u8, u8) {
    BATTERY.lock().map(|b| *b).unwrap_or((15, 5))
}

pub fn muted_apps() -> Vec<String> {
    MUTED.lock().map(|m| m.clone()).unwrap_or_default()
}

// настройки целиком — для потоков вне окон (простой, logind…) / the whole settings, for threads outside windows (idle, logind…)
static RAW: std::sync::Mutex<serde_json::Value> = std::sync::Mutex::new(serde_json::Value::Null);

pub fn setting_bool(key: &str, def: bool) -> bool {
    RAW.lock().ok().and_then(|r| r.get(key).and_then(|v| v.as_bool())).unwrap_or(def)
}
pub fn setting_num(key: &str, def: f64) -> f64 {
    RAW.lock().ok().and_then(|r| r.get(key).and_then(|v| v.as_f64())).unwrap_or(def)
}
pub fn setting_value(key: &str) -> Option<serde_json::Value> {
    RAW.lock().ok().and_then(|r| r.get(key).cloned())
}
pub fn setting_str(key: &str, def: &str) -> String {
    RAW.lock().ok().and_then(|r| r.get(key).and_then(|v| v.as_str()).map(String::from)).unwrap_or_else(|| def.to_string())
}
// подсказки клавиш (буквы на кнопках, строки внизу окошек, сочетания в меню) — отключаемы целиком. По умолчанию выключены:
// строка мелкого текста внизу каждого окошка — это и есть «записано в каждый угол»; кто учит сочетания, включит
// key hints (letters on buttons, lines at the bottom of popups, shortcuts in menus): can be turned off altogether. Off by
// default: a line of small print at the bottom of every popup is exactly "something written in every corner"; whoever is
// learning the shortcuts turns them on
pub fn hints() -> bool {
    setting_bool("showHints", false)
}

impl Theme {
    pub fn b(&self, key: &str, def: bool) -> bool {
        self.settings.get(key).and_then(|v| v.as_bool()).unwrap_or(def)
    }
    pub fn n(&self, key: &str, def: f64) -> f64 {
        self.settings.get(key).and_then(|v| v.as_f64()).unwrap_or(def)
    }
    pub fn s(&self, key: &str) -> String {
        self.settings.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
    }
}

// ─── тема значков / the icon theme ───
// Один источник для всего шелла: значки приложений (Аманэ), трей, панель, уведомления. Сначала — выбранная в настройках
// (iconTheme, общий с QS settings.json), если она установлена; иначе — из GTK (gtk-3.0/settings.ini), иначе — из dconf.
// One source for the whole shell: app icons (Amane), the tray, the bar, notifications. First the one chosen in the settings
// (iconTheme, the settings.json shared with QS) if it's installed; else GTK's (gtk-3.0/settings.ini), else dconf's.
static ICON_THEME: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn icon_theme() -> Option<String> {
    ICON_THEME.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

fn icon_theme_from(chosen: &str) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let installed = |t: &str| !t.is_empty() && [format!("{home}/.local/share/icons/{t}"), format!("{home}/.icons/{t}"), format!("/usr/share/icons/{t}")]
        .iter().any(|d| std::path::Path::new(d).join("index.theme").is_file());
    if installed(chosen) {
        return Some(chosen.to_string());
    }
    let gtk = std::fs::read_to_string(format!("{home}/.config/gtk-3.0/settings.ini")).unwrap_or_default().lines()
        .filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "gtk-icon-theme-name").map(|(_, v)| v.trim().to_string());
    if let Some(t) = gtk.filter(|t| installed(t)) {
        return Some(t);
    }
    let dconf = crate::sys::run(&["dconf", "read", "/org/gnome/desktop/interface/icon-theme"]).out.trim().trim_matches('\'').to_string();
    installed(&dconf).then_some(dconf)
}

// перерисовать то, что читает тему (например, после системной настройки) / redraw what reads the theme (e.g. after a system setting)
pub fn touch() {
    let th = Theme::load();
    // то, что идёт за палитрой, — и здесь: раньше смена цветов самим шеллом (обои, монохром) обходила update, и тема kitty,
    // курсор и значки оставались прежними до следующей правки файлов руками / what follows the palette runs here too: a colour
    // change made by the shell itself (the wallpaper, mono) used to bypass update, and the kitty theme, the cursor and the icons
    // kept the old colours until the files were next edited by hand
    follow_palette(&th);
    *Theme::write() = th;
}

// всё, что красится палитрой вне самого шелла / everything outside the shell itself that takes the palette's colours
fn follow_palette(th: &Theme) {
    crate::cursor::refresh(th);
    crate::appicon::refresh(th);
    crate::kitty::refresh(th);
    crate::fish::refresh(th);
    crate::fish::keys(th);
    crate::fish::sudo_sound(th);
    crate::apptheme::refresh(th);
}

pub fn set_setting(key: &str, value: serde_json::Value) {
    let mut one = serde_json::Map::new();
    one.insert(key.to_string(), value);
    set_settings(one);
}

// несколько настроек разом (наборы вида, перенос настроек): файл пишется один раз
// several settings at once (look presets, moving the settings): the file is written once
pub fn set_settings(values: serde_json::Map<String, serde_json::Value>) {
    // тема и схема цветов меняются кругом поверх снимка экрана (morph.rs) / the theme and the colour scheme change as a circle
    // over a shot of the screen (morph.rs)
    let looks = ["themeMode", "scheme", "seedHue"];
    let set = read_json(&config_dir().join("settings.json"));
    if values.iter().any(|(k, v)| looks.contains(&k.as_str()) && set.get(k) != Some(v)) && !crate::morph::busy() {
        crate::morph::run(move || write_settings(values));
        return;
    }
    write_settings(values);
}

// без круга: обои сами меняются своим кругом (wallpaper.rs) / without the circle: the wallpaper changes with its own circle
pub fn set_setting_now(key: &str, value: serde_json::Value) {
    let mut one = serde_json::Map::new();
    one.insert(key.to_string(), value);
    write_settings(one);
}

fn write_settings(values: serde_json::Map<String, serde_json::Value>) {
    let path = config_dir().join("settings.json");
    let mut set = read_json(&path);
    if !set.is_object() {
        set = serde_json::json!({});
    }
    for (k, v) in &values {
        set[k.as_str()] = v.clone();
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(text) = serde_json::to_string_pretty(&set) {
        let _ = fs::create_dir_all(config_dir());
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
    // перечитать сразу, не дожидаясь опроса раз в секунду / reload right away instead of waiting for the once-a-second poll
    *Theme::write() = Theme::load();
    // что из этих настроек живёт в конфиге mango / what of these settings lives in the mango config
    for key in values.keys() {
        crate::mangocfg::on_setting(key);
        crate::palette::on_setting(key);
        crate::mpd::on_setting(key);
    }
}

// все настройки из settings.json как есть (для экспорта) / every setting from settings.json as it is (for the export)
pub fn all_settings() -> serde_json::Value {
    read_json(&config_dir().join("settings.json"))
}

impl Theme {
    fn load() -> Theme {
        let [pal_path, set_path, wall_path] = files();
        let pal = read_json(&pal_path);
        let set = read_json(&set_path);
        // поля ввода — тем же шрифтом и начертанием, что весь интерфейс (неко: «текст пользователя как будто стандартный»)
        // inputs use the same family and weight as the whole UI (neko: "typed text looks like the default font")
        amane::set_input_font(font(), base_weight());
        // «отзывчивые кнопки» (патч Аманэ 45); при «Меньше движения» — тоже нет / "responsive buttons" (Amane patch 45); off
        // with "Less motion" too
        amane::set_feel(set.get("uiFeel").and_then(|v| v.as_bool()).unwrap_or(true) && !set.get("reduceMotion").and_then(|v| v.as_bool()).unwrap_or(false));
        TEXT_STEP.store(match set.get("textSize").and_then(|v| v.as_str()).unwrap_or("") { "compact" => 0, "large" => 2, _ => 1 },
            std::sync::atomic::Ordering::Relaxed);
        // тема значков — та же, что выбрана в старом шелле (iconTheme в общем settings.json); значки приложений ищутся в ней
        // the icon theme: the one chosen in the old shell (iconTheme in the shared settings.json); app icons are looked up in it
        let it = icon_theme_from(set.get("iconTheme").and_then(|v| v.as_str()).unwrap_or(""));
        amane::set_icon_theme(it.as_deref().unwrap_or(""));
        *ICON_THEME.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = it;
        let is_light = set.get("themeMode").and_then(|v| v.as_str()) == Some("light");
        // амолед: тёмная тема, только фоны — настоящий чёрный (неко, 20.11) / amoled: the dark theme with truly black backgrounds
        // (neko, 20 Nov)
        let is_amoled = set.get("themeMode").and_then(|v| v.as_str()) == Some("amoled");
        LIGHT.store(is_light, std::sync::atomic::Ordering::Relaxed);
        let pick = |key: &str| -> Rgba {
            let default = NEKO.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or("#ff00ff");
            let c = pal.get(key).and_then(|v| v.as_str()).and_then(|s| Rgba::parse(s, true))
                .or_else(|| Rgba::parse(default, false))
                .unwrap_or(Rgba(255, 0, 255, 255));
            if is_light { lighten_role(key, c) } else if is_amoled { amoled_role(key, c) } else { c }
        };
        let num = |key: &str, def: f64| set.get(key).and_then(|v| v.as_f64()).unwrap_or(def) as f32;
        let lang = set.get("lang").and_then(|v| v.as_str()).unwrap_or("ru").to_string();
        crate::l10n::set_english(lang == "en");
        // стиль подписей: «игривый» или «строгий» (старый ключ voice — на случай прежних настроек)
        // the caption style: "playful" or "strict" (the old voice key, for earlier settings)
        crate::l10n::set_voice(match set.get("voiceStyle").and_then(|v| v.as_str()) {
            Some("strict") => false,
            Some(_) => true,
            None => set.get("voice").and_then(|v| v.as_bool()).unwrap_or(true),
        });
        crate::l10n::set_address(set.get("address").and_then(|v| v.as_str()).unwrap_or("n"));
        crate::l10n::write_script_strings();
        let muted: Vec<String> = set.get("mutedApps").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if let Ok(mut m) = MUTED.lock() {
            *m = muted.clone();
        }
        if let Ok(mut e) = EXTRA.lock() {
            let st = |k: &str| set.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            *e = Some(Extra {
                weather_city: st("weatherCity"),
                weather_provider: st("weatherProvider"),
                dash_tabs: set.get("dashTabs").and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                user_name: st("userName"),
                clock24: set.get("clock24").and_then(|v| v.as_bool()).unwrap_or(true),
                clock_seconds: set.get("clockSeconds").and_then(|v| v.as_bool()).unwrap_or(false),
                power_order: set.get("powerOrder").and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                confirm_power: set.get("confirmPower").and_then(|v| v.as_bool()).unwrap_or(false),
                mpd_resume_logout: set.get("mpdResumeLogout").and_then(|v| v.as_bool()).unwrap_or(true),
                mpd_resume_boot: set.get("mpdResumeBoot").and_then(|v| v.as_bool()).unwrap_or(true),
                idle_dim: num("idleDim", 5.0).max(0.0) as u32,
                idle_lock: num("idleLock", 10.0).max(0.0) as u32,
            });
        }
        if let Ok(mut r) = RAW.lock() {
            *r = set.clone();
        }
        if let Ok(mut b) = BATTERY.lock() {
            *b = (num("batteryLow", 15.0) as u8, num("batteryCritical", 5.0) as u8);
        }
        // равное скругление: окна, рамка, панели, карточки и кнопки — одним радиусом, как у окон (круги остаются кругами)
        // equal rounding: windows, the frame, panels, cards and buttons share one radius, the windows' one (circles stay circles)
        let equal = set.get("radiusFollow").and_then(|v| v.as_bool()).unwrap_or(true);
        // по умолчанию — 20: так система выглядит, как её задумал неко (и в версии для выкладки) / 20 by default: that's how neko
        // means the system to look (in the public version too)
        let win_r = num("windowRadius", 20.0).max(0.0);
        amane::set_radius_equal(if equal { Some(win_r) } else { None });
        let roles = Roles::derive(pick("frame"), pick("surface"), pick("accent"), pick("accent2"));
        crate::tint::configure(set.get("iconTint").and_then(|v| v.as_bool()).unwrap_or(false), pick("accent"), is_light);
        Theme {
            frame: pick("frame"),
            surface: pick("surface"),
            surface_hi: pick("surfaceHi"),
            line: pick("line"),
            accent: pick("accent"),
            accent2: pick("accent2"),
            on_accent: pick("onAccent"),
            text: pick("text"),
            text_dim: pick("textDim"),
            danger: if is_light { Rgba(0xc6, 0x3a, 0x3a, 255) } else { Rgba(0xef, 0x6f, 0x6f, 255) },
            accent3: roles.accent3,
            box1: roles.boxes[0].0,
            on_box1: roles.boxes[0].1,
            box2: roles.boxes[1].0,
            on_box2: roles.boxes[1].1,
            box3: roles.boxes[2].0,
            on_box3: roles.boxes[2].1,
            card: roles.card,
            card_hi: roles.card_hi,
            frame_hi: roles.frame_hi,
            lang,
            bar_h: num("barHeight", 60.0),
            frame_r: if equal { win_r } else { num("frameRadius", 24.0) },
            frame_t: 8.0,
            wallpaper: fs::read_to_string(&wall_path).map(|s| s.trim().to_string()).unwrap_or_default(),
            muted_apps: muted,
            settings: set.clone(),
            stamp: stamps(),
        }
    }

    // «заливка поверх»: акцент поверх фона с прозрачностью — как tonal/hover в старом шелле
    // a "tint on top": the accent over the background with alpha, like tonal/hover in the old shell
    pub fn clone_colors(&self) -> Colors {
        Colors {
            frame: self.frame,
            surface: self.surface,
            surface_hi: self.surface_hi,
            line: self.line,
            accent: self.accent,
            on_accent: self.on_accent,
            text: self.text,
            text_dim: self.text_dim,
            danger: self.danger,
            accent2: self.accent2,
            accent3: self.accent3,
            box1: self.box1,
            on_box1: self.on_box1,
            box2: self.box2,
            on_box2: self.on_box2,
            box3: self.box3,
            on_box3: self.on_box3,
            card: self.card,
            card_hi: self.card_hi,
            frame_hi: self.frame_hi,
        }
    }

    pub fn tonal(&self) -> Color {
        self.accent.a(0.14)
    }
    pub fn tonal_hi(&self) -> Color {
        self.accent.a(0.24)
    }
    pub fn hover(&self) -> Color {
        self.text.a(0.07)
    }

    // тон оттенка акцента: светлота l (0…1), насыщенность — насыщенность акцента × k. Из таких тонов собраны плоские
    // предметы (минималистичная кассета по рисунку неко: тело, грань, окошко, плёнка — один оттенок, разные светлоты)
    // a tone of the accent's hue: lightness l (0…1), saturation the accent's times k. The flat objects are built from such
    // tones (the minimalist cassette from neko's drawing: the body, the top face, the window, the tape are one hue at different
    // lightnesses)
    pub fn tone(&self, l: f32, k: f32) -> Color {
        tone_of(self.accent, l, k)
    }
    pub fn tone2(&self, l: f32, k: f32) -> Color {
        tone_of(self.accent2, l, k)
    }
    pub fn tone3(&self, l: f32, k: f32) -> Color {
        tone_of(self.accent3, l, k)
    }
    // тихая коробка: оттенок акцента, сдвинутый к серому и чуть светлее коробки акцента — для плашек-заголовков и выбранного в
    // списке (неко: «менее выделяющийся и режущий глаза цвет, к серому немного сдвинуть и взять оттенок чуть светлее»)
    // the quiet box: the accent's hue shifted towards grey and a bit lighter than the accent box, for heading pills and the
    // chosen item in a list (neko: "a less standing-out colour that doesn't sting the eyes, shifted a bit towards grey and a
    // shade lighter")
    pub fn quiet(&self) -> Color {
        tone_of(self.accent, 0.34, 0.38)
    }
    pub fn on_quiet(&self) -> Color {
        tone_of(self.accent, 0.92, 0.3)
    }
}

pub fn tone_of(base: Rgba, l: f32, k: f32) -> Color {
    let (h, s, _) = to_hsl(base);
    from_hsl(h, (s * k).min(0.95), flip(l)).c()
}

// ─── светлая тема / the light theme ───
// Светлая тема (неко: «в самом конце»; «виджет светлее» — белый на сероватой рамке). Палитра из palette.json (тёмная, от обоев
// или монохром) пересчитывается по ролям: рамка — светло-серая, плашки — белые, акцент — темнее (иначе на белом не читается),
// текст — почти чёрный. А тона, заданные в коде абсолютной светлотой (tone_of: «светлая подпись на тёмной плашке»), в светлой
// теме зеркалятся — l → 1 − l, так весь шелл переворачивается одним местом, а не правкой каждой плашки
// the light theme (neko: "at the very end"; "the widget is lighter" means white on a greyish frame). The palette from
// palette.json (dark, from the wallpaper or mono) is recomputed by role: the frame light grey, the plates white, the accent darker
// (otherwise it doesn't read on white), the text near black. And tones given in code by absolute lightness (tone_of: "a light
// caption on a dark plate") are mirrored in the light theme, l → 1 − l, so the whole shell flips in one place instead of every
// plate being edited
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn light() -> bool {
    LIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

// светлота для тёмной темы → для текущей / a lightness for the dark theme → for the current one
pub fn flip(l: f32) -> f32 {
    if light() { 1.0 - l } else { l }
}

// цвет роли палитры в амолед-теме: рамка и подложка — чистый чёрный (на OLED пиксели просто гаснут), плашки — почти чёрные с
// лёгким оттенком палитры, чтобы края читались; акцент и текст не трогаются
// a palette role's colour in the amoled theme: the frame and the backdrop are pure black (OLED pixels simply go dark), the cards
// nearly black with a light tint of the palette so their edges read; the accent and the text stay as they are
fn amoled_role(key: &str, c: Rgba) -> Rgba {
    let (h, s, _) = to_hsl(c);
    let lum = match key {
        "frame" | "bg" => return Rgba(0, 0, 0, c.3),
        "surface" => 0.055,
        "surfaceHi" => 0.095,
        "line" => 0.17,
        _ => return c,
    };
    let x = from_hsl(h, (s * 0.7).min(0.35), lum);
    Rgba(x.0, x.1, x.2, c.3)
}

// витрина: цвета палитры (palette.json или схемы) в выбранной теме — так, как их покажет шелл
// the showcase: a palette's colours (palette.json or a scheme's) in a given theme, as the shell would show them
pub struct Preview {
    pub frame: Color,
    pub surface: Color,
    pub surface_hi: Color,
    pub accent: Color,
    pub accent2: Color,
    pub text: Color,
    pub text_dim: Color,
}

pub fn palette_json() -> serde_json::Value {
    let [pal_path, _, _] = files();
    read_json(&pal_path)
}

pub fn preview_colors(pal: &serde_json::Value, mode: &str) -> Preview {
    let pick = |key: &str| -> Color {
        let default = NEKO.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or("#ff00ff");
        let c = pal.get(key).and_then(|v| v.as_str()).and_then(|s| Rgba::parse(s, true))
            .or_else(|| Rgba::parse(default, false))
            .unwrap_or(Rgba(255, 0, 255, 255));
        let c = match mode { "light" => lighten_role(key, c), "amoled" => amoled_role(key, c), _ => c };
        Color::rgb(c.0, c.1, c.2)
    };
    Preview {
        frame: pick("frame"), surface: pick("surface"), surface_hi: pick("surfaceHi"), accent: pick("accent"),
        accent2: pick("accent2"), text: pick("text"), text_dim: pick("textDim"),
    }
}

// цвет роли палитры в светлой теме / a palette role's colour in the light theme
fn lighten_role(key: &str, c: Rgba) -> Rgba {
    let (h, s, l) = to_hsl(c);
    let grey = s < 0.05;
    let (sat, lum) = match key {
        "frame" => (s * 0.35, 0.90),
        "surface" => (s * 0.25, 0.985),
        "surfaceHi" => (s * 0.3, 0.94),
        "line" => (s * 0.3, 0.80),
        // акцент — темнее и чуть насыщеннее, чтобы читался на белом / the accent darker and a bit richer so it reads on white
        "accent" => (if grey { 0.0 } else { (s * 1.1).min(0.75) }, if grey { 0.22 } else { (1.0 - l).clamp(0.30, 0.42) }),
        "accent2" => (if grey { 0.0 } else { (s * 1.05).min(0.7) }, if grey { 0.36 } else { (1.0 - l).clamp(0.34, 0.48) }),
        "onAccent" => (s * 0.2, 0.98),
        "text" => (s * 0.3, 0.10),
        "textDim" => (s * 0.3, 0.40),
        _ => (s, l),
    };
    from_hsl(h, sat, lum)
}

impl Service for Theme {
    fn new() -> Self {
        let th = Theme::load();
        crate::kitty::refresh(&th);
        crate::fish::refresh(&th);
        crate::fish::keys(&th);
        crate::fish::sudo_sound(&th);
        crate::apptheme::refresh(&th);
        th
    }

    fn interval() -> Duration {
        Duration::from_secs(1)
    }

    fn update(&mut self) -> bool {
        let now = stamps();
        if now == self.stamp {
            return false;
        }
        *self = Theme::load();
        // курсор Nya идёт за палитрой, как папки nyacoins / the Nya cursor follows the palette, like the nyacoins folders
        follow_palette(self);
        true
    }
}

// шрифт один — PrismFont, свой шрифт шелла (неко, 14.12: «удалим возможность смены шрифта, сделаем свой шрифт единственным»):
// текст, заголовки и часы; моноширинный Prismspace Type — только для мини-консоли. fonts.rs ставит оба сам
// there is one font, PrismFont, the shell's own (neko, 14 Dec: "drop the font choice, make our font the only one"): text,
// headings and clocks; the monospace Prismspace Type is only for the mini console. fonts.rs installs both
pub const DEFAULT_FONT: &str = "PrismFont";
pub const MONO_FONT: &str = "Prismspace Type";

pub fn base_weight() -> amane::Weight {
    amane::Weight::Regular
}

// размер текста: 0 — компактный (как было до «воздуха»), 1 — обычный, 2 — крупный. Сам пересчёт — ui::fs
// the text size: 0 is compact (as it was before the "air" pass), 1 normal, 2 large. The conversion itself is ui::fs
static TEXT_STEP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn text_step() -> u8 {
    TEXT_STEP.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn font() -> &'static str {
    DEFAULT_FONT
}

pub fn head_font() -> &'static str {
    DEFAULT_FONT
}

// часы — тем же PrismFont, жирным; цифры стоят в ячейках одной ширины (ui::clock_tab) / clocks use the same PrismFont in bold;
// the digits sit in equal cells (ui::clock_tab)
pub fn clock_font() -> &'static str {
    DEFAULT_FONT
}

#[cfg(test)]
mod roles_tests {
    use super::*;

    #[test]
    fn hsl_round_trip() {
        for c in [Rgba(0xe5, 0xd0, 0xb3, 255), Rgba(0x19, 0x17, 0x15, 255), Rgba(10, 200, 90, 255), Rgba(128, 128, 128, 255)] {
            let (h, s, l) = to_hsl(c);
            let b = from_hsl(h, s, l);
            assert!((i16::from(c.0) - i16::from(b.0)).abs() <= 1 && (i16::from(c.1) - i16::from(b.1)).abs() <= 1
                && (i16::from(c.2) - i16::from(b.2)).abs() <= 1, "{c:?} → {b:?}");
        }
    }

    // зоны: задник темнее поверхности, виджеты светлее; текст на коробке читается
    // zones: the backdrop darker than the surface, the widgets lighter; the text on a box is readable
    #[test]
    fn zones_and_boxes() {
        let r = Roles::derive(Rgba(0x19, 0x17, 0x15, 255), Rgba(0x27, 0x23, 0x1e, 255), Rgba(0xe5, 0xd0, 0xb3, 255), Rgba(0xd0, 0xd7, 0xad, 255));
        let l = |c: Rgba| to_hsl(c).2;
        assert!(l(r.frame_hi) < l(Rgba(0x27, 0x23, 0x1e, 255)));
        assert!(l(r.card) > l(Rgba(0x27, 0x23, 0x1e, 255)) && l(r.card_hi) > l(r.card));
        for (b, on) in r.boxes {
            assert!(l(on) - l(b) > 0.5);
        }
    }
}

