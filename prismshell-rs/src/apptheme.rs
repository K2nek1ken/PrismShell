// тема приложений в цвет палитры (неко, 15.11: сверка с KDE — «GTK/Qt в цвет палитры»). Как с kitty и fish, шелл пишет
// только свои файлы и по одной строке подключения:
//   GTK 4 / libadwaita и GTK 3 (adw-gtk3, Adwaita): ~/.config/gtk-{3,4}.0/prismshell.css с именованными цветами Adwaita
//     (accent_bg_color, window_bg_color, view_bg_color…) и строка @import в начале gtk.css — свои правила ниже её главнее;
//   светлая/тёмная — gsettings color-scheme (её же отдают порталы: браузеры и Electron-программы идут следом);
//   Qt через qt6ct/qt5ct: своя цветовая схема ~/.config/qt6ct/colors/prismshell.conf; сам qt6ct.conf правится, только если
//     в нём ещё не выбрана чужая схема; Qt-программы KDE — группы цветов в kdeglobals через kwriteconfig6 (если он есть).
// Выключается в настройках («Тема приложений»); файлы остаются, просто больше не обновляются. GTK-программы подхватывают
// цвета при следующем запуске (так устроен GTK), тёмная/светлая — сразу
// app theming in the palette's colours (neko, 15 Nov: compared with KDE, "GTK/Qt in the palette's colours"). As with kitty and
// fish, the shell writes only its own files and one include line each:
//   GTK 4 / libadwaita and GTK 3 (adw-gtk3, Adwaita): ~/.config/gtk-{3,4}.0/prismshell.css with Adwaita's named colours
//     (accent_bg_color, window_bg_color, view_bg_color…) and an @import line at the top of gtk.css: rules below it win;
//   light/dark goes through gsettings color-scheme (the portals hand it on too: browsers and Electron apps follow);
//   Qt through qt6ct/qt5ct: our own colour scheme ~/.config/qt6ct/colors/prismshell.conf; qt6ct.conf itself is edited only if no
//     other scheme is chosen there yet; KDE's Qt apps get colour groups in kdeglobals through kwriteconfig6 (if present).
// Off in the settings ("App theme"); the files stay and just stop being updated. GTK apps pick up the colours on their next start
// (that's how GTK works), light/dark applies at once

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::theme::{Rgba, Theme};

thread_local! {
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn config_home() -> PathBuf {
    PathBuf::from(std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", std::env::var("HOME").unwrap_or_default())))
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 255)
}

// именованные цвета Adwaita из палитры / Adwaita's named colours from the palette
pub fn gtk_css(th: &Theme) -> String {
    let c = |k: &str, v: Rgba| format!("@define-color {k} {};\n", hex(v));
    let mut s = String::from("/* prismshell: цвета из палитры шелла, файл переписывается сам — свои правила пиши в gtk.css ниже @import */\n\
                              /* prismshell: colours from the shell's palette, rewritten by itself: put your own rules in gtk.css below the @import */\n");
    // libadwaita (GTK 4) и adw-gtk3 / libadwaita (GTK 4) and adw-gtk3
    s += &c("accent_color", th.accent);
    s += &c("accent_bg_color", th.accent);
    s += &c("accent_fg_color", th.on_accent);
    s += &c("destructive_color", th.danger);
    s += &c("destructive_bg_color", th.danger);
    s += &c("window_bg_color", th.frame);
    s += &c("window_fg_color", th.text);
    s += &c("view_bg_color", th.surface);
    s += &c("view_fg_color", th.text);
    s += &c("headerbar_bg_color", th.frame);
    s += &c("headerbar_fg_color", th.text);
    s += &c("headerbar_backdrop_color", th.frame);
    s += &c("sidebar_bg_color", th.frame_hi);
    s += &c("sidebar_fg_color", th.text);
    s += &c("secondary_sidebar_bg_color", th.frame_hi);
    s += &c("card_bg_color", th.surface);
    s += &c("card_fg_color", th.text);
    s += &c("popover_bg_color", th.frame_hi);
    s += &c("popover_fg_color", th.text);
    s += &c("dialog_bg_color", th.frame);
    s += &c("dialog_fg_color", th.text);
    s += &c("thumbnail_bg_color", th.surface);
    // классические имена GTK 3 (Adwaita, многие темы) / the classic GTK 3 names (Adwaita, many themes)
    s += &c("theme_bg_color", th.frame);
    s += &c("theme_fg_color", th.text);
    s += &c("theme_base_color", th.surface);
    s += &c("theme_text_color", th.text);
    s += &c("theme_selected_bg_color", th.accent);
    s += &c("theme_selected_fg_color", th.on_accent);
    s += &c("insensitive_fg_color", th.text_dim);
    s += &c("borders", th.line);
    s
}

const IMPORT: &str = "@import url(\"prismshell.css\");";

// gtk.css: строка @import в начале (один раз), остальное — как было / gtk.css: the @import line at the top (once), the rest as it was
pub fn with_import(text: &str) -> String {
    if text.lines().any(|l| l.trim() == IMPORT) {
        return text.to_string();
    }
    format!("{IMPORT}\n{text}")
}

// Qt: 21 цвет палитры (порядок QPalette::ColorRole), #AARRGGBB / Qt: the palette's 21 colours (QPalette::ColorRole order)
fn qt_row(th: &Theme, dim: bool) -> String {
    let text = if dim { th.text_dim } else { th.text };
    let a = |c: Rgba| format!("#ff{:02x}{:02x}{:02x}", c.0, c.1, c.2);
    let light = mix(th.surface_hi, th.text, 0.15);
    [
        a(text),                       // WindowText
        a(th.surface_hi),              // Button
        a(light),                      // Light
        a(mix(th.surface_hi, th.text, 0.08)), // Midlight
        a(th.frame),                   // Dark
        a(th.surface),                 // Mid
        a(text),                       // Text
        a(th.on_accent),               // BrightText
        a(text),                       // ButtonText
        a(th.surface),                 // Base
        a(th.frame),                   // Window
        a(Rgba(0, 0, 0, 255)),         // Shadow
        a(th.accent),                  // Highlight
        a(th.on_accent),               // HighlightedText
        a(th.accent),                  // Link
        a(mix(th.accent, th.text, 0.4)), // LinkVisited
        a(th.frame_hi),                // AlternateBase
        a(th.frame),                   // NoRole
        a(th.frame_hi),                // ToolTipBase
        a(th.text),                    // ToolTipText
        a(th.text_dim),                // PlaceholderText
    ].join(", ")
}

// ключ в группе ini (группа появится, если её нет) / a key in an ini group (the group appears if missing)
pub fn ini_set(text: &str, group: &str, key: &str, val: &str) -> String {
    let head = format!("[{group}]");
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut done, mut seen) = (false, false, false);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if inside && !done { out.push(format!("{key}={val}")); done = true; }
            inside = t == head;
            seen |= inside;
        } else if inside && t.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            if !done { out.push(format!("{key}={val}")); done = true; }
            continue;
        }
        out.push(l.to_string());
    }
    if inside && !done { out.push(format!("{key}={val}")); done = true; }
    if !seen && !done { out.push(head); out.push(format!("{key}={val}")); }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

pub fn qt_scheme(th: &Theme) -> String {
    format!("[ColorScheme]\nactive_colors={}\ndisabled_colors={}\ninactive_colors={}\n", qt_row(th, false), qt_row(th, true), qt_row(th, false))
}

fn rgb(c: Rgba) -> String {
    format!("{},{},{}", c.0, c.1, c.2)
}

fn put(path: &Path, text: &str) -> bool {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return false;
    }
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(path, text).is_ok()
}

// qt6ct.conf: своя схема, только если там ещё ничего не выбрано или выбрана наша / qt6ct.conf: our scheme only if nothing is
// chosen there yet or ours is
fn point_qtct(dir: &Path, scheme: &Path) {
    let conf = dir.join(format!("{}.conf", dir.file_name().and_then(|n| n.to_str()).unwrap_or("qt6ct")));
    let text = std::fs::read_to_string(&conf).unwrap_or_default();
    let cur = text.lines().find_map(|l| l.trim().strip_prefix("color_scheme_path=")).unwrap_or("").to_string();
    // наша схема — и под старым именем (nyashell.conf): тогда путь переводится на новую / ours under the old name too
    if !cur.is_empty() && !cur.ends_with("/prismshell.conf") && !cur.ends_with("/nyashell.conf") {
        return;
    }
    let mut out: Vec<String> = Vec::new();
    let (mut in_app, mut put_path, mut put_custom, mut has_app) = (false, false, false, false);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if in_app {
                if !put_path { out.push(format!("color_scheme_path={}", scheme.display())); put_path = true; }
                if !put_custom { out.push(String::from("custom_palette=true")); put_custom = true; }
            }
            in_app = t == "[Appearance]";
            has_app |= in_app;
        } else if in_app && t.starts_with("color_scheme_path=") {
            out.push(format!("color_scheme_path={}", scheme.display()));
            put_path = true;
            continue;
        } else if in_app && t.starts_with("custom_palette=") {
            out.push(String::from("custom_palette=true"));
            put_custom = true;
            continue;
        }
        out.push(l.to_string());
    }
    if in_app {
        if !put_path { out.push(format!("color_scheme_path={}", scheme.display())); }
        if !put_custom { out.push(String::from("custom_palette=true")); }
    }
    if !has_app {
        out.push(String::from("[Appearance]"));
        out.push(format!("color_scheme_path={}", scheme.display()));
        out.push(String::from("custom_palette=true"));
    }
    let mut s = out.join("\n");
    s.push('\n');
    put(&conf, &s);
}

// Qt узнаёт про qt6ct только по переменной QT_QPA_PLATFORMTHEME (неко, 15.11: «вряд ли кто-то будет рад делать это
// вручную»). Поэтому шелл ставит её сам: себе (до потоков) — её унаследует всё, что запускается из шелла, — и строкой
// env= в конфиг mango — для запущенного кейбиндами и после следующего входа. Только если переменная ещё не задана
// (своя, например kde, остаётся) и qt6ct установлен; тема приложений выключена — не трогаем
// Qt learns about qt6ct only from the QT_QPA_PLATFORMTHEME variable (neko, 15 Nov: "hardly anyone will be happy to do it by
// hand"). So the shell sets it itself: for itself (before any threads), so everything launched from the shell inherits it, and
// as an env= line in the mango config, for what keybinds launch and after the next login. Only if the variable isn't set yet (one
// of your own, such as kde, stays) and qt6ct is installed; with the app theme off it's left alone
pub fn qt_env_early() {
    if std::env::var_os("QT_QPA_PLATFORMTHEME").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let settings = crate::theme::config_dir().join("settings.json");
    let on = std::fs::read_to_string(settings).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("appTheme").and_then(|b| b.as_bool())).unwrap_or(true);
    if !on || !has_qt6ct() {
        return;
    }
    // SAFETY: зовётся из main до того, как появились потоки / called from main before any threads exist
    unsafe { std::env::set_var("QT_QPA_PLATFORMTHEME", "qt6ct") };
    let conf = config_home().join("mango/config.conf");
    if let Ok(text) = std::fs::read_to_string(&conf) {
        if !text.lines().any(|l| l.trim_start().starts_with("env") && l.contains("QT_QPA_PLATFORMTHEME")) {
            let mut t = text;
            if !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str("# prismshell: Qt-программы берут цвета палитры через qt6ct / Qt apps take the palette's colours through qt6ct\n");
            t.push_str("env=QT_QPA_PLATFORMTHEME,qt6ct\n");
            let _ = std::fs::write(&conf, t);
        }
    }
}

fn has_qt6ct() -> bool {
    ["/usr/lib/qt6/plugins/platformthemes/libqt6ct.so", "/usr/lib/qt6/plugins/platformthemes/libqt6ct-qtplugin.so", "/usr/bin/qt6ct"]
        .iter().any(|p| Path::new(p).exists())
}

pub fn refresh(th: &Theme) {
    if !th.b("appTheme", true) {
        return;
    }
    let css = gtk_css(th);
    let qt = qt_scheme(th);
    let dark = !crate::theme::light();
    let key = format!("{css}{qt}{dark}");
    if LAST.with(|l| l.borrow().as_deref() == Some(key.as_str())) {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = Some(key));
    let kde: Vec<(String, String, String)> = {
        let mut v = Vec::new();
        for (group, bg, fg) in [("Colors:Window", th.frame, th.text), ("Colors:View", th.surface, th.text), ("Colors:Button", th.surface_hi, th.text),
                                ("Colors:Header", th.frame, th.text), ("Colors:Tooltip", th.frame_hi, th.text), ("Colors:Complementary", th.frame, th.text),
                                ("Colors:Selection", th.accent, th.on_accent)] {
            v.push((group.to_string(), "BackgroundNormal".to_string(), rgb(bg)));
            v.push((group.to_string(), "BackgroundAlternate".to_string(), rgb(mix(bg, fg, 0.04))));
            v.push((group.to_string(), "ForegroundNormal".to_string(), rgb(fg)));
            v.push((group.to_string(), "ForegroundInactive".to_string(), rgb(th.text_dim)));
            v.push((group.to_string(), "DecorationFocus".to_string(), rgb(th.accent)));
            v.push((group.to_string(), "DecorationHover".to_string(), rgb(th.accent)));
        }
        v.push(("General".to_string(), "AccentColor".to_string(), rgb(th.accent)));
        v
    };
    crate::sys::bg(move || {
        let home = config_home();
        for ver in ["gtk-3.0", "gtk-4.0"] {
            let d = home.join(ver);
            put(&d.join("prismshell.css"), &css);
            let main = d.join("gtk.css");
            let text = std::fs::read_to_string(&main).unwrap_or_default();
            put(&main, &with_import(&text));
        }
        crate::sys::run(&["gsettings", "set", "org.gnome.desktop.interface", "color-scheme", if dark { "prefer-dark" } else { "prefer-light" }]);
        // GTK без libadwaita смотрит не на color-scheme, а на settings.ini / GTK without libadwaita reads settings.ini, not color-scheme
        for ver in ["gtk-3.0", "gtk-4.0"] {
            let f = home.join(ver).join("settings.ini");
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            put(&f, &ini_set(&text, "Settings", "gtk-application-prefer-dark-theme", if dark { "1" } else { "0" }));
        }
        for ct in ["qt6ct", "qt5ct"] {
            let d = home.join(ct);
            let scheme = d.join("colors/prismshell.conf");
            put(&scheme, &qt);
            point_qtct(&d, &scheme);
        }
        if crate::sys::run(&["sh", "-c", "command -v kwriteconfig6"]).ok {
            for (g, k, v) in &kde {
                crate::sys::run(&["kwriteconfig6", "--file", "kdeglobals", "--group", g, "--key", k, v]);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_keys() {
        assert_eq!(ini_set("", "Settings", "a", "1"), "[Settings]\na=1\n");
        assert_eq!(ini_set("[Settings]\ngtk-theme-name=X\na=0\n", "Settings", "a", "1"), "[Settings]\ngtk-theme-name=X\na=1\n");
        assert_eq!(ini_set("[Other]\nb=2\n", "Settings", "a", "1"), "[Other]\nb=2\n[Settings]\na=1\n");
    }

    #[test]
    fn import_goes_on_top_once() {
        assert_eq!(with_import(""), format!("{IMPORT}\n"));
        let t = with_import("label { color: red; }\n");
        assert!(t.starts_with(IMPORT));
        assert_eq!(with_import(&t), t);
    }

    #[test]
    fn qtct_keeps_someone_elses_scheme() {
        let d = std::env::temp_dir().join(format!("prism-qtct-{}", std::process::id())).join("qt6ct");
        let _ = std::fs::create_dir_all(&d);
        let scheme = d.join("colors/prismshell.conf");
        std::fs::write(d.join("qt6ct.conf"), "[Appearance]\ncolor_scheme_path=/usr/share/qt6ct/colors/darker.conf\ncustom_palette=true\n").unwrap();
        point_qtct(&d, &scheme);
        assert!(std::fs::read_to_string(d.join("qt6ct.conf")).unwrap().contains("darker.conf"));
        std::fs::write(d.join("qt6ct.conf"), "[Appearance]\nstyle=Fusion\n[Fonts]\nfixed=x\n").unwrap();
        point_qtct(&d, &scheme);
        let t = std::fs::read_to_string(d.join("qt6ct.conf")).unwrap();
        assert!(t.contains("color_scheme_path=") && t.contains("custom_palette=true") && t.contains("style=Fusion") && t.contains("[Fonts]"));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
