// настройки, которые живут в конфиге mango (~/.config/mango/config.conf): скругление и прозрачность окон, размытие,
// курсор, раскладки, число страниц, режимы Super+Tab, мышь и тачпад. Как в старом ShellState.qml: значение сразу
// уходит в работающий mango (setoption), а правка конфига — строго по очереди одной цепочкой (несколько правок разом
// затирали друг друга) и в конце перечитать. Через пару секунд после старта всё прописывается ещё раз: обновление
// кладёт свежий config.conf со значениями по умолчанию
// settings that live in the mango config (~/.config/mango/config.conf): window rounding and opacity, blur, the cursor,
// layouts, the page count, the Super+Tab modes, mouse and touchpad. As in the old ShellState.qml: the value goes into the
// running mango right away (setoption), while config edits go strictly one after another in one chain (several at once
// overwrote each other), with a reload at the end. A couple of seconds after start everything is written again: an update
// puts a fresh config.conf with defaults in place

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::Value;

use crate::sys;

static QUEUE: Mutex<Option<Sender<(String, String, bool)>>> = Mutex::new(None);

fn config() -> String {
    format!("{}/.config/mango/config.conf", std::env::var("HOME").unwrap_or_default())
}

// одна цепочка правок: поток берёт их по очереди; когда очередь затихла на 200 мс — перечитать конфиг
// one chain of edits: a thread takes them in turn; once the queue is quiet for 200 ms, reload the config
fn sender() -> Sender<(String, String, bool)> {
    let mut q = QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(s) = q.as_ref() {
        return s.clone();
    }
    let (tx, rx) = channel::<(String, String, bool)>();
    std::thread::spawn(move || {
        let mut dirty = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok((key, val, reload)) => {
                    let f = config();
                    let key = crate::mangodialect::key(&key);
                    // есть строка — заменить, нет — дописать / a line exists: replace it; none: append
                    sys::sh(r#"[ -f "$3" ] || exit 0; grep -q "^$1=" "$3" && sed -i "s|^$1=.*|$1=$2|" "$3" || echo "$1=$2" >> "$3""#,
                            &[&key, &val, &f]);
                    dirty |= reload;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if dirty {
                        dirty = false;
                        crate::mangoipc::run(&["dispatch", "reload_config"]);
                    }
                }
                Err(_) => return,
            }
        }
    });
    *q = Some(tx.clone());
    tx
}

// ключ и значение — только безопасные символы (они уходят в sed) / the key and value: safe characters only (they go into sed)
fn safe(key: &str, val: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        && !val.is_empty() && val.chars().all(|c| c.is_ascii_alphanumeric() || "-._,:()+".contains(c))
}

// в конфиг (и перечитать) / into the config (and reload)
pub fn write(key: &str, val: &str) {
    if safe(key, val) {
        let _ = sender().send((key.to_string(), val.to_string(), true));
    }
}

// в работающий mango и в конфиг, но без перечитывания: значение уже применено, файл — для следующего входа (частицы: ползунок
// не должен перечитывать весь конфиг на каждый шаг) / into the running mango and the config, without a reload: the value is
// already applied, the file is for the next login (particles: a slider mustn't reload the whole config at every step)
pub fn keep(key: &str, val: &str) {
    live(key, val);
    if safe(key, val) {
        let _ = sender().send((key.to_string(), val.to_string(), false));
    }
}

// сразу в работающий mango / straight into the running mango
pub fn live(key: &str, val: &str) {
    if safe(key, val) {
        let arg = format!("setoption,{},{val}", crate::mangodialect::key(key));
        sys::bg(move || {
            crate::mangoipc::run(&["dispatch", &arg]);
        });
    }
}

fn both(key: &str, val: &str) {
    live(key, val);
    write(key, val);
}

fn s() -> Value {
    <crate::theme::Theme as amane::Service>::read().settings.clone()
}

fn num(set: &Value, key: &str, def: f64) -> f64 {
    set.get(key).and_then(|v| v.as_f64()).unwrap_or(def)
}

// ─── применение по ключу настроек / applying by settings key ───

fn window_radius(set: &Value) {
    both("border_radius", &(num(set, "windowRadius", 20.0).round() as i64).to_string());
    // своё скругление активного окна (патч mango 0.19); −1 — как у всех / the focused window's own rounding; −1 = like the rest
    if crate::mangodialect::installed().prism {
        let own = set.get("windowRadiusOwn").and_then(Value::as_bool).unwrap_or(false);
        let v = if own { num(set, "windowRadiusFocused", 10.0).round() as i64 } else { -1 };
        both("prism_radius_focused", &v.to_string());
    }
    focus_anim(set);
}

// смена фокуса — плавно: у mango по умолчанию animation_duration_focus=0, и скругление активного окна (и цвет рамки)
// менялись «было — стало» без промежуточных кадров (неко, 14.12). 260 мс, вслед за «Скоростью анимаций»; «Меньше движения» —
// сразу
// a focus change, smoothly: mango's default animation_duration_focus=0 made the focused window's rounding (and the border
// colour) jump "before, after" with no frames between (neko, 14 Dec). 260 ms, following "Animation speed"; "Less motion": at once
fn focus_anim(set: &Value) {
    let reduce = set.get("reduceMotion").and_then(Value::as_bool).unwrap_or(false);
    let speed = (num(set, "motionSpeed", 100.0) / 100.0).clamp(0.25, 3.0);
    let ms = if reduce { 0 } else { (260.0 / speed).round() as i64 };
    both("animation_duration_focus", &ms.to_string());
}

fn opacity(set: &Value) {
    let f = |k: &str| format!("{:.2}", num(set, k, 90.0).clamp(30.0, 100.0) / 100.0);
    both("focused_opacity", &f("winOpacity"));
    both("unfocused_opacity", &f("winOpacityInactive"));
}

// размытие: уровень 0…10 → проходы и радиус; пятно ≈ радиус × 2^проходов (как в старом шелле)
// blur: level 0…10 → passes and radius; the blur size ≈ radius × 2^passes (as in the old shell)
// сильное — не больше трёх проходов: на четвёртом картинка сжимается в 16 раз и проступают «ступеньки», как у JPEG (неко,
// 16.12); то же пятно — радиусом / a strong one takes at most three passes: on the fourth the picture shrinks 16 times and
// JPEG-like "steps" show (neko, 16 Dec); the same size comes from the radius instead
const BLUR: [(u32, u32); 11] = [(0, 0), (1, 1), (1, 2), (1, 3), (2, 2), (2, 3), (2, 4), (3, 3), (3, 4), (3, 5), (3, 6)];

pub fn blur_px(level: usize) -> u32 {
    let (p, r) = BLUR[level.min(10)];
    if p == 0 { 0 } else { r * 2u32.pow(p) }
}

fn blur(set: &Value) {
    let k = num(set, "blurStrength", 4.0).round().clamp(0.0, 10.0) as usize;
    let (p, r) = if k == 0 { (1, 1) } else { BLUR[k] };
    let real = set.get("realBlur").and_then(|v| v.as_bool()).unwrap_or(false);
    both("blur", if k > 0 { "1" } else { "0" });
    both("blur_optimized", if real { "0" } else { "1" });
    both("blur_params_radius", &r.to_string());
    both("blur_params_num_passes", &p.to_string());
    // чуть зерна поверх размытия: плавный переход не распадается на полосы / a little grain over the blur, so a smooth fade
    // doesn't break into bands
    both("blur_params_noise", if k >= 7 { "0.05" } else { "0.04" });
}

// mango умеет опцию нашего патча — в его файле есть её имя (без патча неизвестная опция сыпала бы ошибки конфига)
// mango knows an option of our patch: its name is in the binary (without the patch an unknown option would raise config errors)
pub fn mango_has(opt: &str) -> bool {
    use std::collections::HashMap;
    static SEEN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
    let mut s = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = s.get_or_insert_with(HashMap::new);
    *map.entry(opt.to_string()).or_insert_with(|| {
        let opt = crate::mangodialect::key(opt);
        sys::sh(r#"m=$(command -v mango) && grep -qa "$1" "$m""#, &[&opt]).ok
    })
}

// «стопка» (неко): вертикальная лента — окна во всю ширину, одно на весь экран, с двумя и больше — по половине высоты
// (опция nya_vstack_proportion из патча mango), листаются Ctrl+Shift+W/S. Сочетания дописываются, только если эти клавиши
// ещё ничем не заняты / the "stack" (neko): the vertical strip, windows full width, one fills the screen, two or more take half
// the height each (nya_vstack_proportion from the mango patch), scrolled with Ctrl+Shift+W/S. The shortcuts are added only if
// those keys aren't taken yet
fn stack_binds() {
    let f = config();
    sys::bg(move || {
        sys::sh(r#"[ -f "$1" ] || exit 0
            grep -qi "^bind=CTRL+SHIFT,w," "$1" || echo "bind=CTRL+SHIFT,w,focusdir,up" >> "$1"
            grep -qi "^bind=CTRL+SHIFT,s," "$1" || echo "bind=CTRL+SHIFT,s,focusdir,down" >> "$1"
            mmsg dispatch reload_config >/dev/null 2>&1; true"#, &[&f]);
    });
}

// режимы для Super+Tab и «два окна в ленте — по половине» / the Super+Tab modes and "two windows in the scroller at half each"
fn layouts(set: &Value) {
    let b = |k: &str, def: bool| set.get(k).and_then(|v| v.as_bool()).unwrap_or(def);
    let mut cycle = vec!["scroller", "fair"];
    if b("masterStack", false) {
        cycle.push("tile");
    }
    if b("stackLayout", false) {
        cycle.push("vertical_scroller");
        stack_binds();
        if mango_has("nya_vstack_proportion") {
            both("nya_vstack_proportion", "0.5");
        }
    }
    if b("floatLayout", true) {
        cycle.push("float");
    }
    write("circle_layout", &cycle.join(","));
    live("nya_scroller_half", if b("halfForTwo", true) { "1" } else { "0" });
    // плавающие окна помнят размер и место по приложению (патч mango) / floating windows remember size and place per app (mango patch)
    if mango_has("nya_float_remember_size") {
        both("nya_float_remember_size", if b("floatRememberSize", true) { "1" } else { "0" });
        both("nya_float_remember_pos", if b("floatRememberPos", false) { "1" } else { "0" });
    }
    // полноэкранное с порога — на свою страницу (неко, 11.12) / full-screen from the start: a page of its own (neko, 11 Dec)
    if mango_has("nya_fs_new_page") {
        both("nya_fs_new_page", if b("fsNewPage", true) { "1" } else { "0" });
    }
}

fn pages(set: &Value) {
    let n = num(set, "pageCount", 9.0).clamp(2.0, 31.0) as i64;
    write("tag_num", &n.to_string());
    // браузер борда «стоит» на последней странице / the dashboard browser "parks" on the last page
    let f = config();
    sys::bg(move || {
        sys::sh(r#"[ -f "$2" ] && sed -i "/nyash-browser/s/tags:[0-9]*/tags:$1/" "$2""#, &[&n.to_string(), &f]);
    });
}

pub fn keyboard(set: &Value) {
    let list: Vec<String> = set.get("kbLayouts").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_else(|| vec!["us".into()]);
    let ok: Vec<String> = list.into_iter().filter(|x| {
        let base = x.split('(').next().unwrap_or("");
        (2..=3).contains(&base.len()) && base.chars().all(|c| c.is_ascii_lowercase())
    }).collect();
    if ok.is_empty() {
        return;
    }
    write("xkb_rules_layout", &ok.join(","));
    write("xkb_rules_options", set.get("kbToggle").and_then(|v| v.as_str()).unwrap_or("grp:alt_shift_toggle"));
}

// тема курсора; не выбрана — своя, Nya (cursor.rs) / the cursor theme; none chosen means our own, Nya (cursor.rs)
fn cursor(set: &Value) {
    let theme = set.get("cursorTheme").and_then(|v| v.as_str()).unwrap_or("");
    let theme = crate::cursor::chosen(theme);
    let size = (num(set, "cursorSize", 24.0) as i64).to_string();
    both("cursor_theme", &theme);
    both("cursor_size", &size);
    // и программам: GTK, KDE/Qt, запасной index.theme / and to apps: GTK, KDE/Qt, a fallback index.theme
    sys::bg(move || {
        sys::sh(r#"gsettings set org.gnome.desktop.interface cursor-theme "$1" 2>/dev/null; gsettings set org.gnome.desktop.interface cursor-size "$2" 2>/dev/null;
                  command -v kwriteconfig6 >/dev/null && { kwriteconfig6 --file kcminputrc --group Mouse --key cursorTheme "$1"; kwriteconfig6 --file kcminputrc --group Mouse --key cursorSize "$2"; };
                  mkdir -p "$HOME/.icons/default" && printf "[Icon Theme]\nInherits=%s\n" "$1" > "$HOME/.icons/default/index.theme"; true"#,
                &[&theme, &size]);
    });
}

// тема Nya пересобрана (новая палитра) — mango перечитывает курсор: setoption заново создаёт его набор курсоров
// the Nya theme was rebuilt (a new palette): mango reloads the cursor, setoption recreates its cursor set
pub fn reload_cursor() {
    cursor(&s());
}

// мышь, тачпад, клавиатура: settings.mango = { ключ: значение } / mouse, touchpad, keyboard: settings.mango = { key: value }
fn mango_map(set: &Value) {
    if let Some(m) = set.get("mango").and_then(|v| v.as_object()) {
        for (k, v) in m {
            let val = match v {
                Value::Number(n) => n.to_string(),
                Value::String(s) => s.clone(),
                Value::Bool(b) => if *b { "1".into() } else { "0".into() },
                _ => continue,
            };
            both(k, &val);
        }
    }
}

// одна опция mango из окна настроек (и запомнить в settings.mango) / one mango option from the settings window (remembered in settings.mango)
pub fn set_mango(key: &str, val: f64) {
    let mut m = s().get("mango").cloned().unwrap_or_else(|| serde_json::json!({}));
    if !m.is_object() {
        m = serde_json::json!({});
    }
    // целые — без «.0» / whole numbers without ".0"
    let v = if (val - val.round()).abs() < 1e-6 { serde_json::json!(val.round() as i64) } else { serde_json::json!((val * 100.0).round() / 100.0) };
    m[key] = v.clone();
    crate::theme::set_setting("mango", m);
    both(key, &match v { Value::Number(n) => n.to_string(), _ => return });
}

pub fn mango_opt(key: &str, def: f64) -> f64 {
    s().get("mango").and_then(|m| m.get(key)).and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok())).unwrap_or(def)
}

// после смены настройки: что из неё уходит в mango / after a setting changes: what of it goes to mango
pub fn on_setting(key: &str) {
    let set = s();
    match key {
        "windowRadius" | "windowRadiusOwn" | "windowRadiusFocused" => window_radius(&set),
        "motionSpeed" | "reduceMotion" => focus_anim(&set),
        "winOpacity" | "winOpacityInactive" => opacity(&set),
        "blurStrength" | "realBlur" => { blur(&set); picker_rule(); }
        "glass" => { glass(&set); picker_rule(); }
        "masterStack" | "floatLayout" | "halfForTwo" | "stackLayout" | "floatRememberSize" | "floatRememberPos" | "fsNewPage" => layouts(&set),
        "pageCount" => pages(&set),
        "kbLayouts" | "kbToggle" => keyboard(&set),
        "cursorTheme" | "cursorSize" => cursor(&set),
        "settingsFloat" => settings_float(&set),
        _ => {}
    }
}

// при старте (через 2.5 с) — всё ещё раз / at start (after 2.5 s), everything once more
pub fn start() {
    sys::bg(|| {
        std::thread::sleep(Duration::from_millis(2500));
        let set = s();
        window_radius(&set);
        layouts(&set);
        blur(&set);
        opacity(&set);
        cursor(&set);
        if set.get("kbLayouts").is_some() {
            keyboard(&set);
        }
        if set.get("pageCount").is_some() {
            pages(&set);
        }
        mango_map(&set);
        settings_float(&set);
        // свёрнутое окно уезжает вниз, к панели (наш патч mango) / a minimized window slides down towards the bar (our mango patch)
        if mango_has("nya_minimize_anim") {
            both("nya_minimize_anim", "1");
        }
        // фон самого mango (виден до старта шелла) — цвета рамки / mango's own background (seen before the shell starts): the frame colour
        let f = <crate::theme::Theme as amane::Service>::read().frame;
        write("rootcolor", &format!("0x{:02x}{:02x}{:02x}ff", f.0, f.1, f.2));
    });
}

// окно настроек — плавающее, по центру, около четверти экрана (неко: «super+I вызывала настройки в плавающем режиме по центру
// экрана, размером где-то с окно 1/4»): правило окна в конфиге mango, плавающие окна mango ставит по центру сам. Половина
// ширины и высоты, но не меньше 860×600 (иначе разделы не влезут) и не больше 92 % экрана. Выключается в настройках
// (settingsFloat); своё правило неко (запомненное через меню окна) не трогаем, пока оно не наше
// the settings window floats, centred, about a quarter of the screen (neko: "super+I should open settings floating in the centre
// of the screen, about a 1/4 window"): a window rule in the mango config; mango centres floating windows itself. Half the width
// and height, but no less than 860×600 (or the sections don't fit) and no more than 92 % of the screen. Switched off in the
// settings (settingsFloat)
fn settings_float(set: &Value) {
    let on = set.get("settingsFloat").and_then(Value::as_bool).unwrap_or(true);
    let (sw, sh) = crate::ui::screen();
    let w = (sw * 0.5).max(860.0).min(sw * 0.92).round();
    let h = (sh * 0.5).max(600.0).min(sh * 0.92).round();
    let want = on.then(|| format!("isfloating:1,width:{w},height:{h}"));
    let id = crate::settings::ID;
    // всё правило целиком (не только «isfloating:1»), чтобы смена размера экрана тоже переписала его; одинаковое — не трогаем
    // конфиг, иначе каждый старт дёргал бы reload_config / the whole rule (not just "isfloating:1"), so a new screen size rewrites
    // it too; the same one leaves the config alone, or every start would poke reload_config
    let text = crate::mangodialect::read().ok_or(()).unwrap_or_default();
    let (head, note) = (rule_head(id), rule_note(id));
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let now = lines.windows(2).find(|p| p[0] == note && p[1].starts_with(&format!("{head}isfloating:")))
        .map(|p| p[1][head.len()..].to_string());
    if now != want {
        set_app_rule(id, "isfloating", want);
    }
    // редактор скриншотов — тоже плавающим, побольше (70 % экрана) / the screenshot editor floats too, bigger (70 % of the screen)
    let (ew, eh) = ((sw * 0.7).max(900.0).min(sw * 0.95).round(), (sh * 0.7).max(600.0).min(sh * 0.95).round());
    let want_e = Some(format!("isfloating:1,width:{ew},height:{eh}"));
    let id_e = crate::shotedit::ID;
    let (head_e, note_e) = (rule_head(id_e), rule_note(id_e));
    let now_e = lines.windows(2).find(|p| p[0] == note_e && p[1].starts_with(&format!("{head_e}isfloating:")))
        .map(|p| p[1][head_e.len()..].to_string());
    if now_e != want_e {
        set_app_rule(id_e, "isfloating", want_e);
    }
}

// ─── сочетания: старый шелл → новый / shortcuts: the old shell → the new one ───
// В конфиге mango сочетания звали только старый шелл (`qs -c nyashell ipc call …`). Переписываем их так, чтобы
// сначала спрашивался новый, а если его нет — старый (`prismshell ipc … || qs …`). Клавиши не трогаем — переназначенные
// остаются как есть. Запуск при входе — новый шелл, если он установлен (вернуться: ~/.config/prismshell/use-qs)
// The mango config's shortcuts only called the old shell (`qs -c nyashell ipc call …`). We rewrite them to ask the new one
// first and the old one if it's missing (`prismshell ipc … || qs …`). Keys stay untouched, reassigned ones remain as they are.
// Start at login: the new shell if it's installed (to go back: ~/.config/prismshell/use-qs)
const CALLS: &[(&str, &str)] = &[
    ("pages prev", "pages prev"), ("pages next", "pages next"), ("pages prevPage", "pages prevPage"), ("pages nextPage", "pages nextPage"),
    ("dashboard toggle", "dashboard"), ("launcher toggle", "launcher"), ("lock lock", "lock"), ("session logout", "logout"),
    ("widgets clipboard", "clipboard"), ("widgets calc", "soon calc"), ("widgets monitor", "monitor"), ("widgets wallpaper", "wallpaper"),
    ("widgets lang", "lang"), ("widgets gifs", "soon gifs"), ("widgets edit", "widgets"), ("widgets power", "power"),
    ("widgets settings", "settings"), ("widgets killApp", "kill"),
    ("widgets record", "record full"), ("widgets recordArea", "record area"), ("widgets recordMic", "record full both"),
    ("widgets recordAreaMic", "record area both"),
    ("osd volume_up", "osd volume_up"), ("osd volume_down", "osd volume_down"), ("osd mute", "osd mute"),
    ("osd brightness_up", "osd brightness_up"), ("osd brightness_down", "osd brightness_down"),
];

// журнал дописывается (>>), а не пишется заново: лишний запуск (тот сразу уходит, «уже запущен») стирал журнал, и в записи о
// падении не оставалось причины (неко, 16.12) / the log is appended to (>>), not rewritten: a stray start (which leaves at once,
// "already running") wiped the log, and the crash note was left without its cause (neko, 16 Dec)
const START: &str = r#"exec-once=sh -c '[ -x "$HOME/.local/bin/prismshell" ] && [ ! -e "$HOME/.config/prismshell/use-qs" ] && exec "$HOME/.local/bin/prismshell" >>"${XDG_RUNTIME_DIR:-/tmp}/prismshell.log" 2>&1; exec qs -c nyashell'"#;
const OLD_START: &str = r#"exec-once=sh -c '[ -x "$HOME/.local/bin/prismshell" ] && [ ! -e "$HOME/.config/prismshell/use-qs" ] && exec "$HOME/.local/bin/prismshell" >"${XDG_RUNTIME_DIR:-/tmp}/prismshell.log" 2>&1; exec qs -c nyashell'"#;

fn migrate_line(line: &str) -> Option<String> {
    let t = line.trim_start();
    if t.starts_with('#') || t.contains("prismshell ipc ") && !t.contains("ipc call") {
        return None;
    }
    if t == "exec-once=qs -c nyashell" || t.trim_end() == OLD_START {
        return Some(START.to_string());
    }
    // скрипты из папки старого шелла — на свои места у нового (Немо — files/, MPD — scripts/); работают и без старого
    // scripts from the old shell's folder go to the new one's places (Nemo: files/, MPD: scripts/); they work without the old one
    if line.contains("/.config/quickshell/nyashell/") {
        let fixed = line.replace("/.config/quickshell/nyashell/files/", "/.local/share/prismshell/files/")
            .replace("/.config/quickshell/nyashell/mpd-skip.sh", "/.local/share/prismshell/scripts/mpd-skip.sh")
            .replace("/.config/quickshell/nyashell/mpd-shuffle.sh", "/.local/share/prismshell/scripts/mpd-shuffle.sh");
        if fixed != line {
            return Some(fixed);
        }
    }
    if t.contains("prismshell ipc ") && t.contains(" || ") {
        return None;
    }
    // «…,spawn,qs -c nyashell ipc call A B» / "…,spawn,qs -c nyashell ipc call A B"
    if let Some(i) = line.find(",spawn,qs -c nyashell ipc call ") {
        let call = line[i + ",spawn,qs -c nyashell ipc call ".len()..].trim();
        let (_, rs) = CALLS.iter().find(|(q, _)| *q == call)?;
        return Some(format!("{},spawn_shell,prismshell ipc {rs} || qs -c nyashell ipc call {call}", &line[..i]));
    }
    // скриншоты и перезапуск через скрипты старого шелла / screenshots and restart via the old shell's scripts
    for (script, ipc) in [("screenshot.sh full", "shot full"), ("screenshot.sh area", "shot area"), ("restart.sh", "restart")] {
        let pat = format!(",spawn,sh -c 'sh $HOME/.config/quickshell/nyashell/{script}'");
        if let Some(i) = line.find(&pat) {
            return Some(format!("{},spawn_shell,prismshell ipc {ipc}", &line[..i]));
        }
    }
    None
}

// наши слои mango не должен ни анимировать, ни размывать, ни обводить тенью: шелл анимирует всё сам. Без этого правила
// mango тянет «спящее» окно 1×1 из центра экрана к месту меню (и обратно при закрытии), а тень и блюр рисует вокруг
// всего прямоугольника окна, и вокруг закруглённых панелей видны ореолы с рамкой. Правила применяются при появлении
// слоя, поэтому дописываем их и перечитываем конфиг до того, как откроется первое окно
// mango must not animate, blur or shadow our layers: the shell animates everything itself. Without this rule mango drags
// the 1×1 "sleeping" window from the screen centre to the menu's spot (and back on close), and draws the shadow and blur
// around the whole window rectangle, so rounded panels get halos with an outline. Rules apply when a layer appears, so
// they're written and the config reloaded before the first window opens
// копия конфига до первой правки нового шелла — только один раз, чтобы следующие правки её не затёрли
// a copy of the config before the new shell's first edit, made once so later edits don't overwrite it
fn backup(f: &str) {
    let b = format!("{f}.before-rs");
    if !std::path::Path::new(&b).exists() {
        let _ = std::fs::copy(f, b);
    }
}

// ─── переезд с имени nyashell / the move off the nyashell name ───
// Конфиг mango писал ещё шелл со старым именем: полный путь к программе в биндах и автозапуске, папки скриптов, имена слоёв
// и app_id в правилах, пометки над запомненными правилами. Всё это переводится на новое имя один раз при запуске, до остальных
// правок. Вызовы старого шелла на Quickshell (`qs -c nyashell …`, `quickshell/nyashell`) — это его настоящее имя, их не трогаем
// The mango config was written by the shell under its old name: the program's full path in binds and autostart, the script
// folders, layer names and app_ids in rules, the notes above remembered rules. All of it moves to the new name once at start,
// before the other edits. Calls to the old Quickshell shell (`qs -c nyashell …`, `quickshell/nyashell`) are its real name, left alone
fn renamed_line(line: &str) -> Option<String> {
    const OLD: &str = crate::rename::OLD;
    const NEW: &str = crate::rename::NEW;
    let t = line.trim_start();
    let out = if t.starts_with('#') {
        // только наши пометки / only our own notes
        if t.starts_with(&format!("# {OLD}: ")) || t.contains(&format!("{OLD} анимирует")) || t.contains(&format!("{OLD} animates")) {
            line.replace(OLD, NEW)
        } else {
            return None;
        }
    } else if t.starts_with("layerrule=") || t.starts_with("windowrule=") {
        line.replace(&format!("{OLD}-"), &format!("{NEW}-")).replace("Nyashell-X11", "Prismshell-X11")
    } else {
        let mut l = line.to_string();
        for (a, b) in [("/.local/bin/", ""), ("/.local/share/", "/"), ("/.config/", "/"), ("/", ".log")] {
            l = l.replace(&format!("{a}{OLD}{b}"), &format!("{a}{NEW}{b}"));
        }
        // голое «nyashell ipc» в бинде / a bare "nyashell ipc" in a bind
        l = l.replace(&format!(",spawn_shell,{OLD} ipc "), &format!(",spawn_shell,{NEW} ipc "));
        // строка автозапуска — сразу в нынешнем виде (журнал дописывается) / the autostart line straight in its current form
        // (the log is appended to)
        if l.trim() == OLD_START { START.to_string() } else { l }
    };
    (out != line).then_some(out)
}

pub fn rename_old_names() {
    let f = config();
    let Some(text) = crate::mangodialect::read() else { return };
    let mut changed = 0;
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for l in text.lines() {
        let line = match renamed_line(l) {
            Some(n) => {
                changed += 1;
                n
            }
            None => l.to_string(),
        };
        // правило слоёв могло оказаться дважды (старое переименовалось в уже дописанное новое) / the layer rule may now be there twice
        if line.trim() == LAYER_RULE && !seen.insert(line.trim().to_string()) {
            continue;
        }
        out.push(line);
    }
    if changed == 0 {
        return;
    }
    backup(&f);
    let _ = std::fs::copy(&f, format!("{f}.before-prismshell"));
    let mut body = out.join("\n");
    body.push('\n');
    if crate::mangodialect::save(&body).is_ok() {
        eprintln!("prismshell: в конфиге mango строк на новое имя: {changed} (копия — config.conf.before-prismshell) / mango config \
            lines moved to the new name: {changed}");
    }
}

// общее размытие (glass.rs) настоящим размытием mango: размываются слои шелла со стеклом — окошки панели, уведомления, виджеты
// (виджеты на нижнем слое — prism_blur из нашего патча). Правило стоит ниже общего «без размытия» и побеждает его. Маска
// размытия у scenefx — по пикселям окна, с патчем scenefx-prism.diff ещё и без почти прозрачных (сглаженные края, тени)
// the shared blur (glass.rs) with mango's real blur: the shell's glass layers get blurred, the bar popups, notifications and
// widgets (widgets sit on the bottom layer: prism_blur from our patch). The rule sits below the general "no blur" one and wins.
// scenefx masks the blur by the window's pixels, with scenefx-prism.diff also skipping near-transparent ones
// у mango каждое правило задаёт все свои свойства (и неуказанные — нулём), так что «без анимации и тени» повторены здесь
// in mango every rule sets all its properties (unnamed ones to zero), so "no animation and shadow" are repeated here
// во внутренних (старых) именах, как их отдаёт mangodialect::read: «nya_blur» на диске станет «prism_blur». Раньше строка была
// с «prism_blur», после чтения не совпадала сама с собой — и шелл при каждом запуске дописывал новую строку выше старой, а
// у mango побеждает нижняя, старая, без «без анимации и тени» (неко, 16.12: «мини-менеджеры идут из центра экрана, ореол-тень»)
// in the internal (old) names, as mangodialect::read gives them: "nya_blur" becomes "prism_blur" on disk. The line used to
// say "prism_blur", didn't match itself after a read, and the shell added a new line above the old one at every start, while
// in mango the lower one wins: the old one, without "no animation and shadow"
pub const GLASS_RULE: &str = "layerrule=layer_name:^prismshell-(barpop|notifs|widgets|launcher|dash|sysmon|peek|viz-bottom|viz-top)$,noanim:1,noblur:0,noshadow:1,nya_blur:1";

// прежние варианты строки стекла — убираются вместе с нынешней / earlier versions of the glass line, removed with the current one
fn is_glass_rule(line: &str) -> bool {
    let l = line.trim();
    l == GLASS_RULE || l.starts_with("layerrule=layer_name:^prismshell-(barpop|")
}

// mango умеет настоящее стекло: в нём есть опция нашего патча / mango can do real glass: it has our patch's option
pub fn real_glass() -> bool {
    mango_has("prism_blur")
}

fn glass(set: &Value) {
    let on = set.get("glass").and_then(Value::as_bool).unwrap_or(false) && real_glass();
    both("blur_layer", if on { "1" } else { "0" });
    if on {
        // размытию нужен и общий выключатель / blur needs the global switch too
        both("blur", "1");
    }
    let Some(text) = crate::mangodialect::read() else { return };
    let Some(body) = with_glass(&text, on) else { return };
    backup(&config());
    if crate::mangodialect::save(&body).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
}

// текст конфига со строкой стекла ровно одной (сразу после общего правила) или без неё; None — менять нечего
// the config's text with exactly one glass line (right after the general rule) or none; None: nothing to change
pub(crate) fn with_glass(text: &str, on: bool) -> Option<String> {
    let glass: Vec<&str> = text.lines().filter(|l| is_glass_rule(l)).collect();
    if (on && glass.len() == 1 && glass[0].trim() == GLASS_RULE) || (!on && glass.is_empty()) {
        return None;
    }
    let mut lines: Vec<String> = text.lines().filter(|l| !is_glass_rule(l)).map(str::to_string).collect();
    if on {
        // сразу после общего правила (ниже — значит сильнее) / right after the general rule (lower means stronger)
        let at = lines.iter().position(|l| l.trim() == LAYER_RULE).map(|i| i + 1).unwrap_or(lines.len());
        lines.insert(at, GLASS_RULE.to_string());
    }
    let mut body = lines.join("\n");
    body.push('\n');
    Some(body)
}

pub const LAYER_RULE: &str = "layerrule=layer_name:^prismshell-(?!widgets$),noanim:1,noblur:1,noshadow:1";

// окна выбора файлов — над слоями шелла (редактор виджетов, выбор обоев), а не под ними: редактору не нужно уходить, пока
// выбирают файл (неко, 16.12). nya_over_shell — из нашего патча mango (свой слой сцены над оверлеем слоёв)
// file choosers above the shell's layers (the widget editor, the wallpaper picker), not under them: the editor doesn't have to
// step aside while a file is chosen (neko, 16 Dec). nya_over_shell is from our mango patch (a scene layer of its own above the
// layer overlay)
pub const CHOOSER_RULE: &str = "windowrule=appid:^(zenity|kdialog|org\\.kde\\.kdialog|xdg-desktop-portal-gtk|xdg-desktop-portal-gnome|org\\.freedesktop\\.impl\\.portal\\.desktop\\.kde)$,isfloating:1,nya_over_shell:1";

pub fn chooser_over_shell() -> bool {
    mango_has("nya_over_shell")
}

// текст конфига со строкой для окон выбора (одна, в конце) или None, если менять нечего
// the config's text with the chooser line (one, at the end), or None if there's nothing to change
pub(crate) fn with_chooser(text: &str) -> Option<String> {
    let ours = |l: &str| l.trim() == CHOOSER_RULE || (l.trim_start().starts_with("windowrule=appid:^(zenity|") && l.contains("nya_over_shell"));
    let found: Vec<&str> = text.lines().filter(|l| ours(l)).collect();
    if found.len() == 1 && found[0].trim() == CHOOSER_RULE {
        return None;
    }
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_string).collect();
    lines.push(CHOOSER_RULE.to_string());
    let mut body = lines.join("\n");
    body.push('\n');
    Some(body)
}

// Steam в фоне (неко, 16.12: «чтобы стим при запуске игры запускался в фоне, а на экран выводились только его поп-апы»): его
// главное окно («Steam») открывается сразу свёрнутым, маленькие окна (вход, обновление, «запускаю игру») — как обычно. Своё
// правило патча mango; выключатель «steamBackground» в «Окнах»
// Steam in the background (neko, 16 Dec: "Steam should start in the background when a game launches, with only its pop-ups on
// screen"): its main window ("Steam") opens straight minimized, the small ones (sign-in, updating, "launching the game") as
// usual. A rule of our mango patch; the "steamBackground" switch under "Windows"
pub const STEAM_RULE: &str = "windowrule=appid:^(steam|Steam)$,title:^Steam$,nya_open_minimized:1";

pub(crate) fn with_steam(text: &str, on: bool) -> Option<String> {
    let ours = |l: &str| l.contains("nya_open_minimized") && l.contains("title:^Steam$");
    let found: Vec<&str> = text.lines().filter(|l| ours(l)).collect();
    if (on && found.len() == 1 && found[0].trim() == STEAM_RULE) || (!on && found.is_empty()) {
        return None;
    }
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_string).collect();
    if on {
        lines.push(STEAM_RULE.to_string());
    }
    let mut body = lines.join("\n");
    body.push('\n');
    Some(body)
}

pub fn steam_rule() {
    if !mango_has("nya_open_minimized") {
        return;
    }
    // правило «свёрнутым» больше не нужно: Steam сам запускается в фоне со входом (session.rs) — убираем прежнее
    // the "minimized" rule isn't needed any more: Steam starts in the background with the login itself (session.rs), so the old
    // one goes
    let on = false;
    let Some(text) = crate::mangodialect::read() else { return };
    let Some(body) = with_steam(&text, on) else { return };
    backup(&config());
    if crate::mangodialect::save(&body).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
}

// выбор обоев — живое размытие всего под ним (окна, виджеты, сама смена обоев), постоянное, около 6 пикселей, а не как в
// настройках (неко, 16.12). Сила — доля от общего размытия: при слабом общем меньше не станет
// the wallpaper picker: a live blur of everything under it (windows, widgets, the wallpaper change itself), fixed at about 6
// pixels rather than as set (neko, 16 Dec). The strength is a share of the shared blur: with a weak shared one it can't go below
pub fn picker_rule_line(blur_px: u32) -> String {
    let k = if blur_px == 0 { 100 } else { ((6.0 / blur_px as f32) * 100.0).round().clamp(5.0, 100.0) as u32 };
    format!("layerrule=layer_name:^prismshell-picker$,noanim:1,noblur:0,noshadow:1,nya_blur:0,nya_blur_live:1,nya_blur_strength:{k}")
}

pub fn picker_blur() -> bool {
    mango_has("nya_blur_live") && real_glass() && crate::glass::on()
}

pub(crate) fn with_picker(text: &str, line: Option<&str>) -> Option<String> {
    let ours = |l: &str| l.trim_start().starts_with("layerrule=layer_name:^prismshell-picker$,");
    let found: Vec<&str> = text.lines().filter(|l| ours(l)).collect();
    match line {
        Some(want) if found.len() == 1 && found[0].trim() == want => return None,
        None if found.is_empty() => return None,
        _ => {}
    }
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_string).collect();
    if let Some(want) = line {
        lines.push(want.to_string());
    }
    let mut body = lines.join("\n");
    body.push('\n');
    Some(body)
}

pub fn picker_rule() {
    if !mango_has("nya_blur_live") {
        return;
    }
    let set = s();
    let level = num(&set, "blurStrength", 4.0).round().clamp(0.0, 10.0) as usize;
    let on = set.get("glass").and_then(Value::as_bool).unwrap_or(false) && real_glass();
    let line = on.then(|| picker_rule_line(blur_px(level)));
    let Some(text) = crate::mangodialect::read() else { return };
    let Some(body) = with_picker(&text, line.as_deref()) else { return };
    backup(&config());
    if crate::mangodialect::save(&body).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
}

fn chooser_rule() {
    if !chooser_over_shell() {
        return;
    }
    let Some(text) = crate::mangodialect::read() else { return };
    let Some(body) = with_chooser(&text) else { return };
    backup(&config());
    if crate::mangodialect::save(&body).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
}

pub fn ensure_layer_rules() {
    general_layer_rule();
    chooser_rule();
    steam_rule();
    picker_rule();
    // стекло — после общего правила, чтобы встать ниже него / the glass after the general rule, so it lands below it
    glass(&s());
}

fn general_layer_rule() {
    let f = config();
    let Some(text) = crate::mangodialect::read() else { return };
    if text.lines().any(|l| l.trim() == LAYER_RULE) {
        return;
    }
    let block = format!(
        "# панели и меню prismshell анимирует сам шелл: без анимации, блюра и тени от mango\n\
         # prismshell animates its own panels and menus: no animation, blur or shadow from mango\n{LAYER_RULE}"
    );
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    // перед первым layerrule: у mango побеждает правило ниже, так что правило для виджетов (если есть) останется в силе
    // before the first layerrule: in mango the lower rule wins, so a widgets rule (if any) stays in force
    match lines.iter().position(|l| l.trim_start().starts_with("layerrule=")) {
        Some(i) => lines.insert(i, block),
        None => lines.push(block),
    }
    backup(&f);
    let mut body = lines.join("\n");
    body.push('\n');
    if crate::mangodialect::save(&body).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
}

// сочетания зовут шелл полным путём: mango запускает их без ~/.local/bin в PATH, и голое «prismshell ipc …» молча не
// находилось — работали только сочетания на программы из /usr/bin (неко: «работают только пара кейбиндов… super+A/D»).
// У старого шелла это не всплывало: `qs` лежит в /usr/bin. «spawn_shell,prismshell ipc X» → «spawn_shell,~/.local/bin/prismshell
// ipc X»; путь другой копии шелла тоже заменяется на нынешний
// shortcuts call the shell by its full path: mango runs them without ~/.local/bin in PATH, and a bare "prismshell ipc …" was
// silently not found, so only shortcuts to programs in /usr/bin worked (neko: "only a couple of keybinds work… super+A/D"). The
// old shell never hit this: `qs` lives in /usr/bin. "spawn_shell,prismshell ipc X" → "spawn_shell,~/.local/bin/prismshell ipc X";
// another copy's path is replaced with the current one too
fn fix_bin(line: &str, bin: &str) -> Option<String> {
    if line.trim_start().starts_with('#') {
        return None;
    }
    let i = line.find(",spawn_shell,")? + ",spawn_shell,".len();
    let cmd = &line[i..];
    let j = cmd.find(" ipc ")?;
    let head = &cmd[..j];
    let bare = head.trim_matches('"');
    let ours = |name: &str| bare == name || bare.ends_with(&format!("/{name}"));
    if head == bin || !(ours(crate::rename::NEW) || ours(crate::rename::OLD)) {
        return None;
    }
    Some(format!("{}{bin}{}", &line[..i], &cmd[j..]))
}

// действие сочетания с путём к шеллу (для новых строк: свои по умолчанию, переназначенные) / a shortcut's action with the
// shell's path (for new lines: our defaults, reassigned ones)
pub fn with_bin(action: &str) -> String {
    match action.strip_prefix("spawn_shell,prismshell ipc ") {
        Some(rest) => format!("spawn_shell,{} ipc {rest}", crate::guard::bin()),
        None => action.to_string(),
    }
}

pub fn migrate_binds() {
    let f = config();
    let Some(text) = crate::mangodialect::read() else { return };
    let mut changed = 0;
    let bin = crate::guard::bin();
    let out: Vec<String> = text.lines().map(|l| {
        let migrated = migrate_line(l);
        let line = migrated.clone().unwrap_or_else(|| l.to_string());
        match fix_bin(&line, &bin).or(migrated) {
            Some(n) => {
                changed += 1;
                n
            }
            None => l.to_string(),
        }
    }).collect();
    if changed == 0 {
        return;
    }
    backup(&f);
    let mut body = out.join("\n");
    body.push('\n');
    if crate::mangodialect::save(&body).is_ok() {
        eprintln!("prismshell: сочетаний переведено на новый шелл: {changed} / shortcuts moved to the new shell: {changed}");
        sys::bg(|| {
            crate::mangoipc::run(&["dispatch", "reload_config"]);
        });
    }
}

// ─── длинные строки / long lines ───
// mango не читает строки длиннее 255 байт (неко, 15.12: ошибки про exec_once со звуком и правило мелких окон). Длинную команду
// автозапуска шелл переносит в свой скрипт рядом с конфигом, а длинный список программ в правиле окна делит на несколько правил
// mango doesn't read lines over 255 bytes (neko, 15 Dec: errors about the sound exec_once and the small-windows rule). A long
// autostart command moves into a script next to the config, and a long list of apps in a window rule splits into several rules
const LINE_MAX: usize = 255;

fn split_rule(line: &str) -> Option<Vec<String>> {
    let (key, rest) = line.split_once('=')?;
    let (field, tail) = rest.split_once(":^(")?;
    let (alts, after) = tail.split_once(")$")?;
    if field.contains(',') {
        return None;
    }
    let head = format!("{key}={field}:^(");
    let tail = format!(")${after}");
    let room = LINE_MAX.saturating_sub(head.len() + tail.len());
    if room < 20 {
        return None;
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for a in alts.split('|') {
        if !cur.is_empty() && cur.len() + 1 + a.len() > room {
            out.push(format!("{head}{cur}{tail}"));
            cur.clear();
        }
        if !cur.is_empty() {
            cur.push('|');
        }
        cur.push_str(a);
    }
    if !cur.is_empty() {
        out.push(format!("{head}{cur}{tail}"));
    }
    (out.len() > 1 && out.iter().all(|l| l.len() <= LINE_MAX)).then_some(out)
}

fn exec_to_script(line: &str, home: &str) -> Option<String> {
    let (key, cmd) = line.split_once('=')?;
    if !matches!(key.trim(), "exec_once" | "exec-once" | "exec") {
        return None;
    }
    let cmd = cmd.trim();
    let body = cmd.strip_prefix("sh -c '").and_then(|c| c.strip_suffix('\'')).unwrap_or(cmd);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in body.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let path = format!("{home}/.config/mango/prism-exec-{:08x}.sh", h as u32);
    let script = format!("#!/bin/sh\n# prismshell: строка автозапуска была длиннее 255 символов — mango её не читал / the autostart line was over 255 characters: mango didn't read it\n{body}\n");
    std::fs::write(&path, script).ok()?;
    Some(format!("{key}=sh {path}"))
}

pub fn fix_long_lines() {
    let f = config();
    let Some(text) = crate::mangodialect::read() else { return };
    let home = std::env::var("HOME").unwrap_or_default();
    let mut changed = 0;
    let mut out: Vec<String> = Vec::new();
    for l in text.lines() {
        if l.len() <= LINE_MAX || l.trim_start().starts_with('#') {
            out.push(l.to_string());
            continue;
        }
        if let Some(n) = exec_to_script(l, &home) {
            out.push(n);
            changed += 1;
        } else if let Some(parts) = split_rule(l) {
            out.extend(parts);
            changed += 1;
        } else {
            eprintln!("prismshell: строка конфига mango длиннее 255 символов, не знаю, как её поделить / a mango config line is over 255 characters, can't split it: {}…", &l[..l.char_indices().nth(60).map_or(l.len(), |(i, _)| i)]);
            out.push(l.to_string());
        }
    }
    if changed == 0 {
        return;
    }
    backup(&f);
    let mut body = out.join("\n");
    body.push('\n');
    if crate::mangodialect::save(&body).is_ok() {
        eprintln!("prismshell: длинных строк в конфиге mango исправлено: {changed} / long mango config lines fixed: {changed}");
        sys::bg(|| {
            crate::mangoipc::run(&["dispatch", "reload_config"]);
        });
    }
}

#[cfg(test)]
mod long_tests {
    use super::*;

    #[test]
    fn a_long_app_list_splits_into_rules_that_fit() {
        let apps: Vec<String> = (0..40).map(|i| format!("org\\.example\\.app{i}")).collect();
        let line = format!("window_rule=app_id:^({})$,is_floating:1", apps.join("|"));
        let parts = split_rule(&line).expect("split");
        assert!(parts.len() > 1 && parts.iter().all(|p| p.len() <= LINE_MAX && p.ends_with(")$,is_floating:1")));
        let back: Vec<String> = parts.iter().flat_map(|p| p.split_once(":^(").unwrap().1.split_once(")$").unwrap().0.split('|').map(String::from).collect::<Vec<_>>()).collect();
        assert_eq!(back, apps);
    }
}

// ─── запомненное для приложения (меню окна → «запомнить для приложения») / remembered for an app ───
// Пишется правилами окон mango, своими строками с пометкой над ними: «всегда плавающее», «всегда на странице N», «без
// прозрачности». Своё правило узнаётся по началу строки и заменяется, чужие правила не трогаются
// Written as mango window rules, our own lines with a note above them: "always floating", "always on page N", "never
// transparent". Our rule is found by the start of its line and replaced; other rules aren't touched

fn rule_escape(appid: &str) -> String {
    let mut out = String::new();
    for ch in appid.chars() {
        if ".+*?()[]{}|^$\\".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn rule_head(appid: &str) -> String {
    format!("windowrule=appid:^{}$,", rule_escape(appid))
}

fn rule_note(appid: &str) -> String {
    format!("# prismshell: запомнено для {appid} / remembered for {appid}")
}

// свои правила приложения: ключ → значение (isfloating → 1, tags → 3, focused_opacity → 1.0)
// the app's own rules: key → value
pub fn app_rules(appid: &str) -> Vec<(String, String)> {
    crate::mangodialect::read().ok_or(()).map(|text| rules_in(&text, appid)).unwrap_or_default()
}

fn rules_in(text: &str, appid: &str) -> Vec<(String, String)> {
    let (head, note) = (rule_head(appid), rule_note(appid));
    let mut prev_note = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if prev_note {
            if let Some((k, v)) = l.strip_prefix(&head).and_then(|rest| rest.split(',').next()).and_then(|kv| kv.split_once(':')) {
                out.push((k.to_string(), v.to_string()));
            }
        }
        prev_note = l == note;
    }
    out
}

// текст конфига с поставленным (Some) или убранным (None) своим правилом / the config text with our rule set or removed
fn with_rule(text: &str, appid: &str, key: &str, rest: Option<String>) -> String {
    let (head, note) = (rule_head(appid), rule_note(appid));
    let ours = format!("{head}{key}:");
    let src: Vec<&str> = text.lines().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0;
    while i < src.len() {
        // своя пара «пометка + правило» с этим ключом выкидывается / our "note + rule" pair with this key is dropped
        if src[i].trim() == note && src.get(i + 1).is_some_and(|n| n.trim().starts_with(&ours)) {
            i += 2;
            continue;
        }
        lines.push(src[i].to_string());
        i += 1;
    }
    if let Some(rest) = rest {
        lines.push(note);
        lines.push(format!("{head}{rest}"));
    }
    let mut body = lines.join("\n");
    body.push('\n');
    body
}

// поставить (Some) или убрать (None) своё правило; rest — всё правило после «appid:…,» («isfloating:1»)
// set (Some) or remove (None) our rule; rest is the whole rule after "appid:…," ("isfloating:1")
pub fn set_app_rule(appid: &str, key: &str, rest: Option<String>) {
    let f = config();
    let Some(text) = crate::mangodialect::read() else { return };
    let body = with_rule(&text, appid, key, rest);
    backup(&f);
    if crate::mangodialect::save(&body).is_ok() {
        sys::bg(|| {
            crate::mangoipc::run(&["dispatch", "reload_config"]);
        });
    }
}

// все приложения, для которых что-то запомнено, с их правилами (для списка в настройках)
// every app that has something remembered, with its rules (for the list in the settings)
pub fn remembered() -> Vec<(String, Vec<(String, String)>)> {
    let Ok(text) = crate::mangodialect::read().ok_or(()) else { return Vec::new() };
    let mut ids: Vec<String> = Vec::new();
    for l in text.lines() {
        if let Some(rest) = l.trim().strip_prefix("# prismshell: запомнено для ") {
            if let Some((id, _)) = rest.split_once(" / ") {
                if !ids.iter().any(|x| x == id) {
                    ids.push(id.to_string());
                }
            }
        }
    }
    ids.into_iter().map(|id| { let r = rules_in(&text, &id); (id, r) }).filter(|(_, r)| !r.is_empty()).collect()
}

// забыть всё запомненное для приложения / forget everything remembered for the app
pub fn forget_app(appid: &str) {
    for (k, _) in app_rules(appid) {
        set_app_rule(appid, &k, None);
    }
}

#[cfg(test)]
mod rule_tests {
    use super::{CHOOSER_RULE, rule_escape, rules_in, with_chooser, with_rule};

    #[test]
    fn chooser_rule_once_at_the_end() {
        let a = with_chooser("bind=SUPER,i,spawn,x\n").unwrap();
        assert!(a.ends_with(&format!("{CHOOSER_RULE}\n")));
        assert!(with_chooser(&a).is_none());
        // старый вариант заменяется, а не копится / an old variant is replaced rather than piling up
        let old = "windowrule=appid:^(zenity|kdialog)$,nya_over_shell:1\nbind=x\n";
        let b = with_chooser(old).unwrap();
        assert_eq!(b.matches("nya_over_shell").count(), 1);
        assert!(b.contains("bind=x"));
        // в языке mango 0.19 с патчем / in mango 0.19's language with the patch
        let d = crate::mangodialect::Dialect { new_names: true, prism: true, particles: true };
        assert_eq!(crate::mangodialect::line_to(CHOOSER_RULE, d),
            "window_rule=app_id:^(zenity|kdialog|org\\.kde\\.kdialog|xdg-desktop-portal-gtk|xdg-desktop-portal-gnome|org\\.freedesktop\\.impl\\.portal\\.desktop\\.kde)$,is_floating:1,prism_over_shell:1");
    }

    #[test]
    fn app_ids_become_exact_patterns() {
        assert_eq!(rule_escape("org.gnome.Loupe"), "org\\.gnome\\.Loupe");
        assert_eq!(rule_escape("steam_app_1"), "steam_app_1");
    }

    #[test]
    fn our_rules_are_set_replaced_and_removed_leaving_others() {
        let base = "bind=SUPER,i,spawn,x\nwindowrule=appid:^mpv$,isfloating:1\n";
        let a = with_rule(base, "mpv", "isfloating", Some(String::from("isfloating:0")));
        assert_eq!(rules_in(&a, "mpv"), [(String::from("isfloating"), String::from("0"))]);
        // чужое правило про mpv осталось / the other mpv rule stayed
        assert!(a.contains("windowrule=appid:^mpv$,isfloating:1\n"));
        let b = with_rule(&a, "mpv", "isfloating", Some(String::from("isfloating:1")));
        assert_eq!(rules_in(&b, "mpv"), [(String::from("isfloating"), String::from("1"))]);
        assert_eq!(b.matches("# prismshell: запомнено для mpv").count(), 1);
        let c = with_rule(&b, "mpv", "tags", Some(String::from("tags:3")));
        assert_eq!(rules_in(&c, "mpv").len(), 2);
        let d = with_rule(&c, "mpv", "isfloating", None);
        assert_eq!(rules_in(&d, "mpv"), [(String::from("tags"), String::from("3"))]);
        assert!(d.starts_with(base));
    }
}

#[cfg(test)]
mod bin_tests {
    use super::{LAYER_RULE, START, fix_bin, migrate_line, renamed_line};

    const BIN: &str = "~/.local/bin/prismshell";

    // голое «prismshell ipc» и чужой путь получают полный путь; qs, комментарии и прочее не трогаются
    // a bare "prismshell ipc" and another path get the full path; qs, comments and the rest are left alone
    #[test]
    fn the_old_name_moves_in_the_mango_config() {
        let l = "bind=SUPER,s,spawn_shell,~/.local/bin/nyashell ipc dashboard || qs -c nyashell ipc call dashboard toggle";
        assert_eq!(renamed_line(l).as_deref(),
            Some("bind=SUPER,s,spawn_shell,~/.local/bin/prismshell ipc dashboard || qs -c nyashell ipc call dashboard toggle"));
        let start = r#"exec-once=sh -c '[ -x "$HOME/.local/bin/nyashell" ] && [ ! -e "$HOME/.config/nyashell/use-qs" ] && exec "$HOME/.local/bin/nyashell" >"${XDG_RUNTIME_DIR:-/tmp}/nyashell.log" 2>&1; exec qs -c nyashell'"#;
        assert_eq!(renamed_line(start).as_deref(), Some(START));
        assert_eq!(renamed_line("layerrule=layer_name:^nyashell-(?!widgets$),noanim:1,noblur:1,noshadow:1").as_deref(), Some(LAYER_RULE));
        assert_eq!(renamed_line("windowrule=appid:^nyashell-settings$,isfloating:1").as_deref(),
            Some("windowrule=appid:^prismshell-settings$,isfloating:1"));
        assert_eq!(renamed_line("# nyashell: запомнено для mpv / remembered for mpv").as_deref(),
            Some("# prismshell: запомнено для mpv / remembered for mpv"));
        assert_eq!(renamed_line("bindl=CTRL+ALT,a,spawn,sh -c 'sh $HOME/.local/share/nyashell/scripts/mpd-skip.sh prev'").as_deref(),
            Some("bindl=CTRL+ALT,a,spawn,sh -c 'sh $HOME/.local/share/prismshell/scripts/mpd-skip.sh prev'"));
        // старый шелл и чужие комментарии — как были / the old shell and other comments stay as they were
        assert_eq!(renamed_line("bind=SUPER,v,spawn,qs -c nyashell ipc call widgets clipboard"), None);
        assert_eq!(renamed_line("# мой nyashell-конфиг"), None);
        assert_eq!(fix_bin("bind=SUPER,s,spawn_shell,/opt/nyashell ipc x", BIN).as_deref(), Some("bind=SUPER,s,spawn_shell,~/.local/bin/prismshell ipc x"));
    }

    #[test]
    fn shortcuts_get_the_full_path() {
        assert_eq!(fix_bin("bind=SUPER,s,spawn_shell,prismshell ipc dashboard || qs -c nyashell ipc call dashboard toggle", BIN).as_deref(),
            Some("bind=SUPER,s,spawn_shell,~/.local/bin/prismshell ipc dashboard || qs -c nyashell ipc call dashboard toggle"));
        assert_eq!(fix_bin("bindr=Super,Super_L,spawn_shell,/opt/x/prismshell ipc launcher", BIN).as_deref(),
            Some("bindr=Super,Super_L,spawn_shell,~/.local/bin/prismshell ipc launcher"));
        assert_eq!(fix_bin("bind=SUPER,s,spawn_shell,~/.local/bin/prismshell ipc dashboard", BIN), None);
        assert_eq!(fix_bin("bind=SUPER,a,spawn,kitty", BIN), None);
        assert_eq!(fix_bin("# bind=SUPER,s,spawn_shell,prismshell ipc dashboard", BIN), None);
        assert_eq!(fix_bin("bind=SUPER,x,spawn_shell,qs -c nyashell ipc call widgets calc", BIN), None);
    }

    // старое qs-сочетание переводится и сразу получает путь / an old qs shortcut is moved over and gets the path at once
    #[test]
    fn old_qs_shortcut_moves_with_the_path() {
        let l = "bind=SUPER,v,spawn,qs -c nyashell ipc call widgets clipboard";
        let m = migrate_line(l).unwrap();
        assert_eq!(fix_bin(&m, BIN).as_deref(), Some("bind=SUPER,v,spawn_shell,~/.local/bin/prismshell ipc clipboard || qs -c nyashell ipc call widgets clipboard"));
    }

    #[test]
    fn old_shell_script_paths_move() {
        assert_eq!(migrate_line("bind=SUPER,d,spawn_shell,sh ~/.config/quickshell/nyashell/files/nemo-open.sh").as_deref(),
            Some("bind=SUPER,d,spawn_shell,sh ~/.local/share/prismshell/files/nemo-open.sh"));
        assert_eq!(migrate_line("bindl=CTRL+ALT,a,spawn,sh -c 'pgrep -x mpd >/dev/null && sh $HOME/.config/quickshell/nyashell/mpd-skip.sh prev || playerctl previous'").as_deref(),
            Some("bindl=CTRL+ALT,a,spawn,sh -c 'pgrep -x mpd >/dev/null && sh $HOME/.local/share/prismshell/scripts/mpd-skip.sh prev || playerctl previous'"));
        assert_eq!(migrate_line("# bind=SUPER,d,spawn_shell,sh ~/.config/quickshell/nyashell/files/nemo-open.sh"), None);
    }
}

