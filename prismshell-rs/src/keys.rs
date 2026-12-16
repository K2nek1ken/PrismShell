// сочетания клавиш для настроек: читаем все бинды из конфига mango и раскладываем по смыслу — группами и в
// продуманном порядке, а не по алфавиту и не в порядке строк конфига. Пары стоят рядом (громче / тише,
// закрыть / свернуть / завершить), одно действие на нескольких сочетаниях — одной строкой.
// key bindings for the settings: read every bind from the mango config and lay them out by meaning, in groups and in a
// thought-out order, not alphabetically and not in config-line order. Pairs sit together (louder / quieter,
// close / minimise / kill), one action on several shortcuts is a single row.

use crate::l10n::t;

#[derive(Clone, Debug)]
pub struct Bind {
    pub kind: String,
    pub mods: String,
    pub key: String,
    pub action: String,
    // строка конфига как есть — по ней строку и меняют / the config line as it is: the line is changed by it
    pub line: String,
}

impl Bind {
    // по-человечески: «Super + Shift + S», «Ctrl + ЛКМ», «Super + колесо ↑» / in human terms
    pub fn combo(&self) -> String {
        let mut parts: Vec<String> = if self.mods.eq_ignore_ascii_case("none") {
            Vec::new()
        } else {
            self.mods.split('+').map(|m| match m.to_uppercase().as_str() {
                "SUPER" | "LOGO" => String::from("Super"),
                "CTRL" | "CONTROL" => String::from("Ctrl"),
                "SHIFT" => String::from("Shift"),
                "ALT" => String::from("Alt"),
                other => other.to_string(),
            }).collect()
        };
        let key = match self.kind.as_str() {
            "mousebind" => match self.key.as_str() {
                "btn_left" => t("ЛКМ").to_string(),
                "btn_right" => t("ПКМ").to_string(),
                "btn_middle" => t("СКМ").to_string(),
                k => k.to_string(),
            },
            "axisbind" => format!("{} {}", t("колесо"), if self.key.eq_ignore_ascii_case("up") { "↑" } else { "↓" }),
            _ => {
                // мультимедийные клавиши — словами / media keys in words
                let media = match self.key.as_str() {
                    "XF86AudioRaiseVolume" => Some(t("громкость +")),
                    "XF86AudioLowerVolume" => Some(t("громкость −")),
                    "XF86AudioMute" => Some(t("клавиша «без звука»")),
                    "XF86MonBrightnessUp" => Some(t("яркость +")),
                    "XF86MonBrightnessDown" => Some(t("яркость −")),
                    "XF86AudioPlay" => Some("Play/Pause"),
                    "XF86AudioNext" => Some("Next"),
                    "XF86AudioPrev" => Some("Prev"),
                    _ => None,
                };
                if let Some(m) = media {
                    parts.push(m.to_string());
                    return parts.join(" + ");
                }
                let k = self.key.strip_prefix("XF86").unwrap_or(&self.key);
                // модификатор сам по себе (Super, отпустить) — не повторять его / a modifier on its own (Super, released): don't repeat it
                if k.eq_ignore_ascii_case("super_l") || k.eq_ignore_ascii_case("super_r") {
                    parts.clear();
                    String::from("Super")
                } else if k.chars().count() == 1 {
                    k.to_uppercase()
                } else {
                    // space → Space, Print, Tab… / space → Space, Print, Tab…
                    let mut c = k.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                }
            }
        };
        parts.push(key);
        let mut s = parts.join(" + ");
        if self.kind == "bindr" {
            s += t(" (отпустить)");
        }
        s
    }
}

pub fn file() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(".config/mango/config.conf")
}

pub fn load() -> Vec<Bind> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((kind, rest)) = line.split_once('=') else { continue };
        let kind = kind.trim();
        if !matches!(kind, "bind" | "bindr" | "bindl" | "bindlr" | "mousebind" | "axisbind") {
            continue;
        }
        let mut f = rest.splitn(3, ',');
        let (Some(mods), Some(key), Some(action)) = (f.next(), f.next(), f.next()) else { continue };
        // «глушить в программах» — не сочетания, а правила (как в старом шелле) / "mute in apps" are rules, not shortcuts
        if action.starts_with("blockfor") {
            continue;
        }
        out.push(Bind { kind: kind.to_string(), mods: mods.trim().to_string(), key: key.trim().to_string(), action: action.trim().to_string(),
                        line: line.to_string() });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Shell,
    Windows,
    Pages,
    Media,
    Shots,
    Apps,
    System,
    Other,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Shell => t("шелл"),
            Group::Windows => t("окна"),
            Group::Pages => t("страницы"),
            Group::Media => t("звук, музыка и яркость"),
            Group::Shots => t("скриншоты и запись"),
            Group::Apps => t("программы"),
            Group::System => t("система"),
            Group::Other => t("прочее"),
        }
    }
}

// каталог: порядок строк в настройках. Совпадение — по подстроке в действии (или клавише XF86), берём самое длинное
// the catalogue: the order of rows in the settings. Matching is by substring in the action (or the XF86 key); the longest match wins
const CATALOG: &[(Group, &str, &[&str])] = &[
    (Group::Shell, "Меню приложений", &["ipc launcher", "launcher toggle"]),
    (Group::Shell, "Буфер обмена", &["ipc clipboard", "widgets clipboard"]),
    (Group::Shell, "Дашборд", &["ipc dashboard", "dashboard toggle"]),
    (Group::Shell, "Меню питания", &["ipc power", "widgets power"]),
    (Group::Shell, "Заблокировать", &["ipc lock", "lock lock"]),
    (Group::Shell, "Настройки", &["ipc settings", "widgets settings"]),
    (Group::Shell, "Калькулятор", &["widgets calc"]),
    (Group::Shell, "Монитор системы", &["widgets monitor", "ipc monitor"]),
    (Group::Shell, "Выбор обоев", &["widgets wallpaper", "ipc wallpaper"]),
    (Group::Shell, "Язык интерфейса", &["widgets lang", "ipc lang"]),
    (Group::Shell, "Подписи приложений", &["ipc labels"]),
    (Group::Shell, "Редактировать виджеты", &["widgets edit"]),
    (Group::Shell, "Гифки: двигать и менять размер", &["widgets gifs"]),
    (Group::Shell, "Не беспокоить", &["ipc dnd"]),
    (Group::Shell, "«Не гасить»", &["ipc caffeine"]),
    (Group::Windows, "Закрыть окно", &["ipc close", "killclient"]),
    (Group::Windows, "Меню окна", &["ipc window"]),
    (Group::Windows, "Свернуть окно", &["minimized"]),
    (Group::Windows, "Завершить приложение целиком", &["ipc kill", "killApp"]),
    (Group::Windows, "На весь экран", &["togglefullscreen"]),
    (Group::Windows, "Развернуть", &["togglemaximize"]),
    (Group::Windows, "Плавающее окно", &["togglefloating"]),
    (Group::Windows, "Фокус влево", &["focusdir,left"]),
    (Group::Windows, "Фокус вправо", &["focusdir,right"]),
    (Group::Windows, "Фокус вверх", &["focusdir,up"]),
    (Group::Windows, "Фокус вниз", &["focusdir,down"]),
    (Group::Windows, "Окно влево", &["move_client,left"]),
    (Group::Windows, "Окно вправо", &["move_client,right"]),
    (Group::Windows, "Окно вверх", &["move_client,up"]),
    (Group::Windows, "Окно вниз", &["move_client,down"]),
    (Group::Windows, "Перетащить окно", &["moveresize,curmove"]),
    (Group::Windows, "Изменить размер окна", &["moveresize,curresize"]),
    (Group::Windows, "Лента ↔ сетка ↔ плавающие", &["switch_layout"]),
    (Group::Windows, "Ширина окна в ленте", &["switch_proportion_preset"]),
    (Group::Pages, "Назад: окно влево в ленте или страница", &["pages prev"]),
    (Group::Pages, "Вперёд: окно вправо в ленте или страница", &["pages next"]),
    (Group::Pages, "Страница назад", &["pages prevPage", "viewtoleft"]),
    (Group::Pages, "Страница вперёд", &["pages nextPage", "viewtoright"]),
    (Group::Pages, "Окно на страницу назад", &["tagtoleft"]),
    (Group::Pages, "Окно на страницу вперёд", &["tagtoright"]),
    (Group::Pages, "Перейти на страницу", &["view,"]),
    (Group::Pages, "Окно на страницу", &["tag,"]),
    (Group::Media, "Громче", &["volume_up", "AudioRaiseVolume"]),
    (Group::Media, "Тише", &["volume_down", "AudioLowerVolume"]),
    (Group::Media, "Без звука", &["osd mute", "AudioMute"]),
    (Group::Media, "Ярче", &["brightness_up", "MonBrightnessUp"]),
    (Group::Media, "Темнее", &["brightness_down", "MonBrightnessDown"]),
    (Group::Shell, "Музыка", &["ipc music"]),
    (Group::Media, "Пауза / играть", &["play-pause", "mpc -q toggle", "AudioPlay", "ipc music toggle"]),
    (Group::Media, "Следующий трек", &["mpd-skip.sh next", "playerctl next", "AudioNext", "ipc music next"]),
    (Group::Media, "Предыдущий трек", &["mpd-skip.sh prev", "playerctl previous", "AudioPrev", "ipc music prev"]),
    (Group::Media, "Перемешивание", &["player shuffle"]),
    (Group::Media, "Повтор", &["player repeat"]),
    (Group::Shots, "Скриншот экрана", &["screenshot.sh full", "ipc shot full"]),
    (Group::Shots, "Скриншот области", &["screenshot.sh area", "nya_shot_region", "ipc shot area"]),
    (Group::Shots, "Запись экрана", &["widgets record", "ipc record full"]),
    (Group::Shots, "Запись области", &["widgets recordArea", "ipc record area"]),
    (Group::Shots, "Запись экрана с микрофоном", &["widgets recordMic", "ipc record full mic"]),
    (Group::Shots, "Запись области с микрофоном", &["widgets recordAreaMic", "ipc record area mic"]),
    (Group::Apps, "Терминал", &["spawn,kitty", "spawn,foot", "spawn,alacritty"]),
    (Group::Apps, "Файлы", &["nemo-open.sh", "spawn,nemo", "spawn,thunar", "spawn,nautilus"]),
    (Group::System, "Перезапустить шелл", &["restart.sh", "ipc restart"]),
    (Group::System, "Замер производительности", &["ipc perf"]),
    (Group::Shell, "Следующая раскладка", &["ipc layout"]),
    (Group::Shell, "VPN", &["ipc vpn"]),
    (Group::Shell, "Wi-Fi", &["ipc open wifi"]),
    (Group::Shell, "Bluetooth", &["ipc open bt"]),
    (Group::Shell, "Звук", &["ipc open audio"]),
    (Group::Shell, "Уведомления", &["ipc open notifs"]),
    (Group::Shell, "Питание", &["ipc open power"]),
    (Group::Shell, "Волна", &["ipc wave"]),
    (Group::System, "Перечитать конфиг mango", &["reload_config"]),
    (Group::System, "Выйти из сеанса", &["session logout", ",quit", "ipc logout"]),
];

pub struct Entry {
    pub group: Group,
    pub label: String,
    pub combos: Vec<String>,
    // бинды под этой строкой (по одному на сочетание) / the binds under this row (one per shortcut)
    pub binds: Vec<Bind>,
    // строка каталога (для сочетания по умолчанию) / the catalogue row (for the default shortcut)
    pub row: Option<usize>,
}

// сочетание → строка каталога / a shortcut → a catalogue row
fn classify(b: &Bind) -> Option<usize> {
    let hay = format!(",{},{}", b.action, b.key);
    let mut best: Option<(usize, usize)> = None;
    for (i, (_, _, pats)) in CATALOG.iter().enumerate() {
        for p in *pats {
            if hay.contains(p) && best.is_none_or(|(_, l)| p.len() > l) {
                best = Some((i, p.len()));
            }
        }
    }
    best.map(|(i, _)| i)
}

pub fn entries() -> Vec<Entry> {
    let binds = load();
    let mut by_row: Vec<Vec<String>> = vec![Vec::new(); CATALOG.len()];
    let mut binds_of: Vec<Vec<Bind>> = vec![Vec::new(); CATALOG.len()];
    let mut other: Vec<Entry> = Vec::new();
    for b in &binds {
        match classify(b) {
            Some(i) => {
                // «перейти на страницу N» — номер в подписи сочетания уже есть / "go to page N": the number is in the shortcut already
                let c = b.combo();
                if !by_row[i].contains(&c) {
                    by_row[i].push(c);
                    binds_of[i].push(b.clone());
                }
            }
            None => {
                // неизвестное — как есть, но без «spawn,» и путей / unknown: as is, minus "spawn," and paths
                let a = b.action.trim_start_matches("spawn_shell,").trim_start_matches("spawn,");
                // запасной вызов старого шелла («… || qs …») — не часть названия / the old shell's fallback ("… || qs …") isn't
                // part of the name
                let a = a.split(" || ").next().unwrap_or(a).trim();
                // свой вызов шелла без строки в каталоге — «шелл: что просит», а не «prismshell ipc …» (неко, 19.11) / our own shell
                // call with no catalogue row: "shell: what it asks", not "prismshell ipc …" (neko, 19 Nov)
                let a = match a.find(" ipc ") {
                    Some(i) => format!("{}{}", t("шелл: "), a[i + 5..].trim_start_matches("call ").trim()),
                    None => a.rsplit('/').next().unwrap_or(a).to_string(),
                };
                other.push(Entry { group: Group::Other, label: a, combos: vec![b.combo()], binds: vec![b.clone()], row: None });
            }
        }
    }
    // строки шелла с сочетанием по умолчанию видны и без сочетания — чтобы его можно было назначить
    // the shell's rows with a default shortcut show even with no shortcut, so one can be assigned
    let mut out: Vec<Entry> = CATALOG.iter().enumerate()
        .filter(|(i, (_, l, _))| !by_row[*i].is_empty() || default_of(l).is_some())
        .map(|(i, (g, l, _))| Entry { group: *g, label: t(l).to_string(), combos: by_row[i].clone(), binds: binds_of[i].clone(), row: Some(i) })
        .collect();
    out.extend(other);
    out
}

// переназначения старого шелла хранятся по «подписи» сочетания (вид|действие). Когда бинд в конфиге начинает звать
// новый шелл, подпись меняется — переносим переназначение на новую, иначе своё сочетание (например, Super+T для
// настроек) пропадёт при следующем запуске старого шелла
// the old shell keeps reassignments by a shortcut's "signature" (kind|action). When a bind in the config starts calling
// the new shell, the signature changes, so the reassignment moves to the new one; otherwise your own shortcut (say,
// Super+T for the settings) would vanish the next time the old shell starts
const MOVED: &[(&str, &str)] = &[
    ("bind|spawn,qs -c nyashell ipc call widgets settings", "bind|spawn_shell,prismshell ipc settings || qs -c nyashell ipc call widgets settings"),
    ("bind|spawn,qs -c nyashell ipc call widgets power", "bind|spawn_shell,prismshell ipc power || qs -c nyashell ipc call widgets power"),
    ("bind|spawn,qs -c nyashell ipc call lock lock", "bind|spawn_shell,prismshell ipc lock || qs -c nyashell ipc call lock lock"),
    ("bind|spawn,qs -c nyashell ipc call widgets killApp", "bind|spawn_shell,prismshell ipc kill || qs -c nyashell ipc call widgets killApp"),
    ("bind|killclient", "bind|spawn_shell,prismshell ipc close || mmsg dispatch killclient"),
];

pub fn migrate_overrides() {
    let path = crate::theme::config_dir().join("settings.json");
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let Ok(set) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let Some(binds) = set.get("binds").and_then(|b| b.as_object()) else { return };
    let mut b = binds.clone();
    let mut changed = false;
    for (old, new) in MOVED {
        if let Some(v) = b.remove(*old) {
            b.entry(new.to_string()).or_insert(v);
            changed = true;
        }
    }
    if changed {
        crate::theme::set_setting("binds", serde_json::Value::Object(b));
    }
}

// конфликты в конфиге mango: одно сочетание на двух действиях (сработает только одно) и переключение раскладки по
// Super+Space при бинде на Super+Space (сочетание съедает раскладка). Раньше такое молча не работало
// conflicts in the mango config: one shortcut on two actions (only one fires) and switching layouts by Super+Space while
// Super+Space is bound (the layout eats the shortcut). Such things used to fail silently
pub fn conflicts() -> Vec<String> {
    let binds = load();
    let mut out = Vec::new();
    let mut seen: Vec<(String, String, String, String)> = Vec::new();
    for b in &binds {
        let kind = if b.kind.starts_with("bind") { String::from("bind") } else { b.kind.clone() };
        let key = (kind, norm_mods(&b.mods), b.key.to_lowercase(), b.action.clone());
        if let Some(prev) = seen.iter().find(|s| s.0 == key.0 && s.1 == key.1 && s.2 == key.2 && s.3 != key.3) {
            out.push(format!("{}: {} · {}", b.combo(), prev.3, b.action));
        }
        seen.push(key);
    }
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let win_space = text.lines().filter_map(|l| l.trim().strip_prefix("xkb_rules_options=")).any(|v| v.contains("grp:win_space_toggle"));
    if win_space {
        if let Some(b) = binds.iter().find(|b| b.kind.starts_with("bind") && norm_mods(&b.mods) == "SUPER" && b.key.eq_ignore_ascii_case("space")) {
            out.push(format!("{}: {} · {}", b.combo(), t("переключение раскладки"), b.action));
        }
    }
    out
}

// ─── переназначение / reassigning ───
// Неко: «что у нас по шорткатам?.. возможность изменения в настройках». Сочетания живут в конфиге mango (один источник
// правды и для композитора, и для настроек): поменять — значит переписать строку бинда, добавить — дописать рядом такую же
// с другим сочетанием, убрать — вычеркнуть строку. После правки mango перечитывает конфиг. Первая правка оставляет копию
// конфига (config.conf.before-rs), как и всё, что шелл пишет в конфиг.
// neko: "what's up with the shortcuts?.. being able to change them in the settings". Shortcuts live in the mango config (one
// source of truth for both the compositor and the settings): changing one rewrites the bind's line, adding writes a copy of it
// with another shortcut next to it, removing strikes the line out. After an edit mango reloads its config. The first edit
// leaves a copy of the config (config.conf.before-rs), like everything the shell writes into the config.

// модификаторы в одном виде: SUPER+CTRL+ALT+SHIFT по алфавиту, «NONE» — пусто / the modifiers in one form, sorted
pub fn norm_mods(m: &str) -> String {
    let mut v: Vec<String> = m.split('+').map(|x| match x.trim().to_uppercase().as_str() {
        "LOGO" => String::from("SUPER"),
        "CONTROL" => String::from("CTRL"),
        "NONE" => String::new(),
        o => o.to_string(),
    }).filter(|x| !x.is_empty()).collect();
    v.sort();
    v.join("+")
}

// модификаторы нажатого сочетания так, как их пишет конфиг / a pressed chord's modifiers the way the config writes them
pub fn mods_of(c: &amane::Chord) -> String {
    let mut v = Vec::new();
    if c.logo {
        v.push("SUPER");
    }
    if c.ctrl {
        v.push("CTRL");
    }
    if c.alt {
        v.push("ALT");
    }
    if c.shift {
        v.push("SHIFT");
    }
    if v.is_empty() { String::from("NONE") } else { v.join("+") }
}

// по-человечески — как в списке / in human terms, as in the list
pub fn pretty(mods: &str, key: &str) -> String {
    Bind { kind: String::from("bind"), mods: mods.to_string(), key: key.to_string(), action: String::new(), line: String::new() }.combo()
}

// какой бинд уже держит это сочетание (кроме строки skip) / which bind already holds this shortcut (other than the line skip)
pub fn taken(mods: &str, key: &str, skip: &str) -> Option<(Bind, String)> {
    let (m, k) = (norm_mods(mods), key.to_lowercase());
    let found = load().into_iter().find(|b| b.kind.starts_with("bind") && b.line != skip && norm_mods(&b.mods) == m && b.key.to_lowercase() == k)?;
    let label = classify(&found).map(|i| t(CATALOG[i].1).to_string()).unwrap_or_else(|| found.action.clone());
    Some((found, label))
}

// строка бинда / a bind line
pub fn line_of(kind: &str, mods: &str, key: &str, action: &str) -> String {
    format!("{kind}={mods},{key},{}", crate::mangocfg::with_bin(action))
}

// переписать конфиг: заменить строку old на new (None — вычеркнуть), add — дописать после строки after (или в конец)
// rewrite the config: replace the line old with new (None strikes it out), add writes after the line after (or at the end)
fn edit(f: impl FnOnce(&mut Vec<String>)) {
    let path = file();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    f(&mut lines);
    let backup = path.with_extension("conf.before-rs");
    if !backup.exists() {
        let _ = std::fs::copy(&path, &backup);
    }
    let mut body = lines.join("\n");
    body.push('\n');
    if std::fs::write(&path, body).is_ok() {
        crate::sys::bg(|| {
            crate::mangoipc::run(&["dispatch", "reload_config"]);
        });
    }
}

pub fn replace(old: &str, new: Option<String>) {
    let old = old.to_string();
    edit(move |lines| {
        if let Some(i) = lines.iter().position(|l| l.trim() == old) {
            match new {
                Some(n) => lines[i] = n,
                None => {
                    lines.remove(i);
                }
            }
        }
    });
}

pub fn add(after: Option<&str>, new: String) {
    let after = after.map(str::to_string);
    edit(move |lines| {
        match after.and_then(|a| lines.iter().position(|l| l.trim() == a)) {
            Some(i) => lines.insert(i + 1, new),
            None => lines.push(new),
        }
    });
}

// ─── сочетания по умолчанию / default shortcuts ───
// главное в шелле должно открываться с клавиатуры сразу (неко: «возможность открывать настройки через super+I»): если для
// действия в конфиге нет ни одного бинда, шелл дописывает своё — один раз (запоминается), чтобы убранное руками не
// возвращалось; занятое сочетание не трогает
// the shell's main things must open from the keyboard right away (neko: "being able to open the settings with super+I"): if
// the config has no bind for an action, the shell adds its own, once (remembered), so one removed by hand doesn't come
// back; a taken shortcut is left alone
const DEFAULTS: &[(&str, &str, &str, &str, &str)] = &[
    // (строка каталога, вид, модификаторы, клавиша, действие) / (catalogue row, kind, modifiers, key, action)
    ("Меню приложений", "bindr", "Super", "Super_L", "spawn_shell,prismshell ipc launcher"),
    ("Настройки", "bind", "SUPER", "i", "spawn_shell,prismshell ipc settings"),
    ("Дашборд", "bind", "SUPER", "s", "spawn_shell,prismshell ipc dashboard"),
    ("Заблокировать", "bind", "SUPER", "l", "spawn_shell,prismshell ipc lock"),
    ("Буфер обмена", "bind", "SUPER", "v", "spawn_shell,prismshell ipc clipboard"),
    ("Меню питания", "bind", "SUPER", "space", "spawn_shell,prismshell ipc power"),
    ("Музыка", "bind", "SUPER", "m", "spawn_shell,prismshell ipc music"),
    ("Закрыть окно", "bind", "ALT", "q", "spawn_shell,prismshell ipc close || mmsg dispatch killclient"),
    ("Меню окна", "bind", "SUPER+ALT", "space", "spawn_shell,prismshell ipc window"),
    ("Скриншот экрана", "bind", "NONE", "Print", "spawn_shell,prismshell ipc shot full"),
    ("Скриншот области", "bind", "SHIFT", "Print", "spawn_shell,prismshell ipc shot area"),
];

fn default_of(label: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str)> {
    DEFAULTS.iter().find(|d| d.0 == label)
}

// сочетание по умолчанию строки (по-человечески) и его строка конфига / a row's default shortcut (in human terms) and its line
pub fn default_for(row: usize) -> Option<(String, String)> {
    let d = default_of(CATALOG.get(row)?.1)?;
    let shown = Bind { kind: d.1.to_string(), mods: d.2.to_string(), key: d.3.to_string(), action: String::new(), line: String::new() }.combo();
    Some((shown, line_of(d.1, d.2, d.3, d.4)))
}

// части сочетания по умолчанию: (вид, модификаторы, клавиша, действие) / a default's parts: (kind, modifiers, key, action)
pub fn default_parts(row: usize) -> Option<(String, String, String, String)> {
    let d = default_of(CATALOG.get(row)?.1)?;
    Some((d.1.to_string(), d.2.to_string(), d.3.to_string(), d.4.to_string()))
}

pub fn ensure_defaults() {
    let done: Vec<String> = <crate::theme::Theme as amane::Service>::read().settings.get("bindDefaults").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let binds = load();
    if binds.is_empty() {
        return;
    }
    let mut added = Vec::new();
    let mut marked = done.clone();
    for d in DEFAULTS {
        if done.iter().any(|x| x == d.0) {
            continue;
        }
        marked.push(d.0.to_string());
        let Some(row) = CATALOG.iter().position(|c| c.1 == d.0) else { continue };
        if binds.iter().any(|b| classify(b) == Some(row)) {
            continue;
        }
        if binds.iter().any(|b| b.kind.starts_with("bind") && norm_mods(&b.mods) == norm_mods(d.2) && b.key.eq_ignore_ascii_case(d.3)) {
            continue;
        }
        added.push(line_of(d.1, d.2, d.3, d.4));
    }
    if !added.is_empty() {
        edit(move |lines| {
            lines.push(String::from("# prismshell: сочетания по умолчанию для того, что было без сочетания / default shortcuts for what had none"));
            lines.extend(added);
        });
    }
    if marked.len() != done.len() {
        crate::theme::set_setting("bindDefaults", serde_json::json!(marked));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mods_normalise() {
        assert_eq!(norm_mods("SHIFT+SUPER"), norm_mods("super+shift"));
        assert_eq!(norm_mods("NONE"), "");
        assert_eq!(norm_mods("logo+control"), "CTRL+SUPER");
    }

    #[test]
    fn chord_mods() {
        let c = amane::Chord { ctrl: true, alt: false, shift: true, logo: true, key: String::from("s") };
        assert_eq!(mods_of(&c), "SUPER+CTRL+SHIFT");
        assert_eq!(mods_of(&amane::Chord::default()), "NONE");
    }

    // у каждого сочетания по умолчанию есть строка каталога, и оно узнаётся как она / every default has a catalogue row and is
    // recognised as it
    #[test]
    fn defaults_classify_to_their_rows() {
        for d in DEFAULTS {
            let row = CATALOG.iter().position(|c| c.1 == d.0).unwrap_or_else(|| panic!("{} isn't in the catalogue", d.0));
            let b = Bind { kind: d.1.into(), mods: d.2.into(), key: d.3.into(), action: d.4.into(), line: String::new() };
            assert_eq!(classify(&b), Some(row), "{}", d.0);
        }
    }
}
