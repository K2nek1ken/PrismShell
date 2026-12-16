// перенос настроек (docs/dev/DESIGN.md, раздел 4): один файл — все настройки, цвета (от обоев / монохром) и частицы. Обои — отдельно:
// это файл, а не настройка. Наборы вида убраны (неко, 14.12): у шелла один свой вид.
// moving the settings (docs/dev/DESIGN.md, section 4): one file with every setting, the colours (from the wallpaper / mono) and the
// particles. The wallpaper stays out: it's a file, not a setting. Look presets are gone (neko, 14 Dec): the shell has one look.

use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::l10n::{t, v};
use crate::theme::config_dir;

fn has_cmd(cmd: &str) -> bool {
    crate::sys::sh(r#"command -v "$1" >/dev/null"#, &[cmd]).ok
}

// ─── перенос / moving ───

fn particles_file() -> std::path::PathBuf {
    config_dir().join("particles.txt")
}

fn bundle() -> Value {
    let read = |name: &str| std::fs::read_to_string(config_dir().join(name)).map(|s| s.trim().to_string()).unwrap_or_default();
    let settings = crate::theme::all_settings();
    json!({
        "prismshell": 1,
        "settings": if settings.is_object() { settings } else { json!({}) },
        "accent": read("accent.txt"),
        "particles": std::fs::read_to_string(particles_file()).map(|s| s.trim().to_string()).unwrap_or_default(),
    })
}

// диалог выбора файла: zenity, иначе kdialog; пусто — отменили или диалога нет / a file dialog: zenity, else kdialog; empty
// means cancelled or no dialog
fn dialog(save: bool, title: &str, suggest: &str) -> Option<String> {
    let script = if save {
        r#"if command -v zenity >/dev/null; then zenity --file-selection --save --confirm-overwrite --title="$1" --filename="$2";
           elif command -v kdialog >/dev/null; then kdialog --title "$1" --getsavefilename "$2" "*.json"; else exit 3; fi"#
    } else {
        r#"if command -v zenity >/dev/null; then zenity --file-selection --title="$1" --file-filter="*.json";
           elif command -v kdialog >/dev/null; then kdialog --title "$1" --getopenfilename "$HOME" "*.json"; else exit 3; fi"#
    };
    let o = crate::sys::sh(script, &[title, suggest]);
    let path = o.out.trim().to_string();
    if !o.ok || path.is_empty() { None } else { Some(path) }
}

fn has_dialog() -> bool {
    has_cmd("zenity") || has_cmd("kdialog")
}

// сохранить все настройки в файл / save every setting to a file
pub fn export() {
    crate::sys::bg(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        let suggest = format!("{home}/prismshell-settings-{}.json", chrono::Local::now().format("%Y-%m-%d"));
        // без диалога — сразу в домашнюю папку / without a dialog: straight into the home folder
        let path = if has_dialog() { dialog(true, t("Куда сохранить настройки"), &suggest) } else { Some(suggest) };
        let Some(path) = path else { return };
        let ok = serde_json::to_string_pretty(&bundle()).ok().is_some_and(|text| std::fs::write(&path, text).is_ok());
        if ok {
            crate::toast::show("folder", format!("{} {path}", t("настройки сохранены:")), Duration::from_millis(3200));
        } else {
            crate::toast::show("info", crate::l10n::vs(format!("{} {path}", t("не удалось записать")),
                format!("{} {path}{}", t("не удалось записать"), t(". папка не даёт."))), Duration::from_millis(3200));
        }
    });
}

// загрузить настройки из файла (свой экспорт или просто settings.json) / load the settings from a file (our own export or a
// plain settings.json)
pub fn import() {
    crate::sys::bg(|| {
        if !has_dialog() {
            crate::toast::show("info", v("нужен zenity или kdialog", "выбрать файл нечем. поставь zenity или kdialog."), Duration::from_millis(3200));
            return;
        }
        let Some(path) = dialog(false, t("Файл с настройками"), "") else { return };
        let parsed: Option<Value> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok());
        let (settings, accent, particles) = match parsed {
            Some(Value::Object(mut o)) if o.contains_key("prismshell") => {
                let s = match o.remove("settings") { Some(Value::Object(s)) => s, _ => Map::new() };
                let a = o.get("accent").and_then(Value::as_str).unwrap_or("").to_string();
                let p = o.get("particles").and_then(Value::as_str).unwrap_or("").to_string();
                (s, a, p)
            }
            Some(Value::Object(o)) => (o, String::new(), String::new()),
            _ => {
                crate::toast::show("info", v("это не файл настроек", "это не файл настроек. ты точно тот выбрал{а}?"), Duration::from_millis(3200));
                return;
            }
        };
        let n = settings.len();
        crate::theme::set_settings(settings);
        if !particles.is_empty() {
            crate::particles::set_kind(&particles);
        }
        // старый экспорт с «neko» (тема вырезана) — это монохром / an old export with "neko" (the theme is cut) means monochrome
        if matches!(accent.as_str(), "neko" | "adaptive" | "mono") {
            crate::palette::set_accent(if accent == "neko" { "mono" } else { &accent });
        }
        crate::toast::show("check", format!("{} {n}", t("настроек загружено:")), Duration::from_millis(2400));
    });
}
