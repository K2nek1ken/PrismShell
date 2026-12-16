// приложения по умолчанию и автозапуск (неко, 15.11: сверка с KDE).
// По умолчанию — через xdg-mime: чем открывать ссылки, папки, картинки… Кандидаты — программы, которые в своём .desktop
// говорят, что умеют этот тип (MimeType=). Автозапуск — папка ~/.config/autostart, как у всех сред: mango её сам не читает,
// поэтому её запускает шелл — один раз за сеанс. Системные записи (/etc/xdg/autostart) показываются, но работают, только если
// их включить: тогда копия ложится в свою папку (иначе после перехода на шелл внезапно поднялось бы всё, что ставили пакеты)
// default apps and autostart (neko, 15 Nov: compared with KDE).
// Defaults go through xdg-mime: what opens links, folders, pictures… The candidates are the programs whose .desktop says they
// handle the type (MimeType=). Autostart is the ~/.config/autostart folder, as in every desktop: mango doesn't read it, so the
// shell runs it, once per session. System entries (/etc/xdg/autostart) are shown but only run when switched on: then a copy goes
// into the user's folder (otherwise moving to the shell would suddenly start everything packages installed)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::l10n::t;
use crate::sys;

// (ключ, подпись, типы) — первый тип главный: по нему видно, что выбрано сейчас / (key, label, types): the first type is the main
// one, it shows what's chosen now
pub const KINDS: [(&str, &str, &[&str]); 8] = [
    ("browser", "Браузер", &["x-scheme-handler/https", "x-scheme-handler/http", "text/html", "application/xhtml+xml"]),
    ("files", "Файлы", &["inode/directory"]),
    ("text", "Текст", &["text/plain", "text/markdown", "application/x-shellscript"]),
    ("image", "Картинки", &["image/png", "image/jpeg", "image/webp", "image/gif", "image/bmp", "image/svg+xml"]),
    ("video", "Видео", &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/x-msvideo"]),
    ("audio", "Музыка", &["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-wav", "audio/mp4"]),
    ("pdf", "PDF", &["application/pdf"]),
    ("mail", "Почта", &["x-scheme-handler/mailto"]),
];

// поля .desktop одним разбором (только [Desktop Entry]) / a .desktop's fields in one pass (only [Desktop Entry])
pub fn fields(path: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else { return out };
    let mut inside = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            inside = l == "[Desktop Entry]";
            continue;
        }
        if inside {
            if let Some((k, v)) = l.split_once('=') {
                out.entry(k.trim().to_string()).or_insert_with(|| v.trim().to_string());
            }
        }
    }
    out
}

// списки читаются с диска раз в несколько секунд, а не каждый кадр окна настроек / the lists are read from disk every few
// seconds, not on every frame of the settings window
static CAND: Mutex<Option<(std::time::Instant, HashMap<String, Vec<(String, String)>>)>> = Mutex::new(None);
static ENTRIES: Mutex<Option<(std::time::Instant, Vec<Entry>)>> = Mutex::new(None);

pub fn forget_cache() {
    if let Ok(mut c) = CAND.lock() { *c = None; }
    if let Ok(mut c) = ENTRIES.lock() { *c = None; }
    if let Ok(mut c) = CURRENT.lock() { *c = None; }
}

pub fn candidates(kind: &str) -> Vec<(String, String)> {
    let mut c = CAND.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if c.as_ref().is_none_or(|(t, _)| t.elapsed() > std::time::Duration::from_secs(30)) {
        *c = Some((std::time::Instant::now(), KINDS.iter().map(|(k, ..)| (k.to_string(), read_candidates(k))).collect()));
    }
    c.as_ref().and_then(|(_, m)| m.get(kind).cloned()).unwrap_or_default()
}

// кто умеет этот вид: (id .desktop, имя) по имени / who handles this kind: (.desktop id, name) by name
fn read_candidates(kind: &str) -> Vec<(String, String)> {
    let Some((_, _, types)) = KINDS.iter().find(|(k, ..)| *k == kind) else { return Vec::new() };
    let apps = <amane::Apps as amane::Service>::read();
    let mut v: Vec<(String, String)> = apps.list().iter().filter_map(|a| {
        let f = fields(a.path());
        let mime = f.get("MimeType")?;
        types.iter().any(|t| mime.split(';').any(|m| m == *t)).then(|| (desktop_id(a.path()), a.name().to_string()))
    }).collect();
    v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

fn desktop_id(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

static CURRENT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

// что выбрано сейчас: вид → id .desktop (запоминается; xdg-mime медленный) / what's chosen now: kind → .desktop id (cached;
// xdg-mime is slow)
pub fn current(kind: &str) -> String {
    let mut c = CURRENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = c.get_or_insert_with(|| {
        KINDS.iter().map(|(k, _, types)| {
            (k.to_string(), sys::run(&["timeout", "2", "xdg-mime", "query", "default", types[0]]).out.trim().to_string())
        }).collect()
    });
    map.get(kind).cloned().unwrap_or_default()
}

pub fn set(kind: &str, id: &str) {
    let Some((_, _, types)) = KINDS.iter().find(|(k, ..)| *k == kind) else { return };
    if let Ok(mut c) = CURRENT.lock() {
        if let Some(m) = c.as_mut() {
            m.insert(kind.to_string(), id.to_string());
        }
    }
    let mut args: Vec<String> = vec!["xdg-mime".into(), "default".into(), id.to_string()];
    args.extend(types.iter().map(|t| t.to_string()));
    let browser = kind == "browser";
    let id = id.to_string();
    sys::bg(move || {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        sys::run(&a);
        if browser {
            sys::run(&["xdg-settings", "set", "default-web-browser", &id]);
        }
    });
}

// ─── автозапуск / autostart ───

#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub on: bool,
    pub system: bool,
}

fn user_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config/autostart")
}

const SYSTEM_DIR: &str = "/etc/xdg/autostart";

fn entry_on(f: &HashMap<String, String>) -> bool {
    f.get("Hidden").map(String::as_str) != Some("true") && f.get("X-GNOME-Autostart-enabled").map(String::as_str) != Some("false")
}

// записи: свои (как есть) и системные, у которых своей копии нет (выключены, пока не включишь)
// the entries: the user's own (as they are) and system ones without a user copy (off until switched on)
pub fn entries() -> Vec<Entry> {
    let mut c = ENTRIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if c.as_ref().is_none_or(|(t, _)| t.elapsed() > std::time::Duration::from_secs(2)) {
        *c = Some((std::time::Instant::now(), read_entries()));
    }
    c.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
}

fn read_entries() -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let read = |dir: &Path, system: bool, out: &mut Vec<Entry>| {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("desktop") {
                continue;
            }
            let id = desktop_id(&p);
            if out.iter().any(|x| x.id == id) {
                continue;
            }
            let f = fields(&p);
            let name = f.get("Name").cloned().unwrap_or_else(|| id.trim_end_matches(".desktop").to_string());
            out.push(Entry { id, name, exec: f.get("Exec").cloned().unwrap_or_default(), on: !system && entry_on(&f), system });
        }
    };
    read(&user_dir(), false, &mut out);
    read(Path::new(SYSTEM_DIR), true, &mut out);
    out.sort_by(|a, b| a.system.cmp(&b.system).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

// включить/выключить: своя запись — строка Hidden; системная — копия в свою папку / switch on/off: a user entry gets the Hidden
// line; a system one gets a copy in the user's folder
pub fn toggle(e: &Entry) {
    if let Ok(mut c) = ENTRIES.lock() { *c = None; }
    let _ = std::fs::create_dir_all(user_dir());
    let mine = user_dir().join(&e.id);
    if e.system && !mine.exists() {
        if let Ok(text) = std::fs::read_to_string(Path::new(SYSTEM_DIR).join(&e.id)) {
            let _ = std::fs::write(&mine, set_key(&text, "Hidden", "false"));
        }
        return;
    }
    if let Ok(text) = std::fs::read_to_string(&mine) {
        let text = set_key(&text, "Hidden", if e.on { "true" } else { "false" });
        let text = if e.on { text } else { set_key(&text, "X-GNOME-Autostart-enabled", "true") };
        let _ = std::fs::write(&mine, text);
    }
}

pub fn remove(e: &Entry) {
    if let Ok(mut c) = ENTRIES.lock() { *c = None; }
    let _ = std::fs::remove_file(user_dir().join(&e.id));
}

// добавить программу из меню приложений / add a program from the app menu
pub fn add(app: &amane::DesktopApp) {
    if let Ok(mut c) = ENTRIES.lock() { *c = None; }
    let _ = std::fs::create_dir_all(user_dir());
    let dst = user_dir().join(desktop_id(app.path()));
    if let Ok(text) = std::fs::read_to_string(app.path()) {
        let _ = std::fs::write(dst, set_key(&text, "Hidden", "false"));
    }
}

// поставить ключ в [Desktop Entry] / set a key in [Desktop Entry]
pub fn set_key(text: &str, key: &str, val: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut done) = (false, false);
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            if inside && !done {
                out.push(format!("{key}={val}"));
                done = true;
            }
            inside = l == "[Desktop Entry]";
        } else if inside && l.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            if !done {
                out.push(format!("{key}={val}"));
                done = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if inside && !done {
        out.push(format!("{key}={val}"));
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

// команда без полей %f %U… / the command without the %f %U… field codes
pub fn clean_exec(exec: &str) -> String {
    exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect::<Vec<_>>().join(" ")
}

// запустить автозапуск один раз за сеанс (метка в XDG_RUNTIME_DIR); уже запущенное (по имени программы) — не дублируем
// run the autostart once per session (a marker in XDG_RUNTIME_DIR); what's already running (by program name) isn't doubled
pub fn run_once() {
    if !crate::theme::setting_bool("autostart", true) {
        return;
    }
    let mark = PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"))).join("prismshell-autostart.done");
    if mark.exists() {
        return;
    }
    let _ = std::fs::write(&mark, "");
    sys::bg(|| {
        // дать сеансу подняться (трей, сеть) / let the session come up (the tray, the network)
        std::thread::sleep(std::time::Duration::from_secs(3));
        for e in read_entries().into_iter().filter(|e| e.on && !e.system) {
            let f = fields(&user_dir().join(&e.id));
            // только для других сред (OnlyShowIn=KDE;) — не наше / only for other desktops (OnlyShowIn=KDE;): not ours
            let ours = |v: &str| v.split(';').any(|d| matches!(d.to_lowercase().as_str(), "mango" | "prismshell" | "wlroots"));
            if f.get("OnlyShowIn").is_some_and(|v| !ours(v)) || f.get("NotShowIn").is_some_and(|v| ours(v)) {
                continue;
            }
            if let Some(test) = f.get("TryExec") {
                if !sys::run(&["sh", "-c", &format!("command -v '{}'", test.replace('\'', ""))]).ok {
                    continue;
                }
            }
            let cmd = clean_exec(&e.exec);
            let prog = cmd.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
            if cmd.is_empty() || (!prog.is_empty() && sys::run(&["pgrep", "-x", &prog]).ok) {
                continue;
            }
            eprintln!("prismshell: {} {}", t("автозапуск:"), e.name);
            sys::run(&["sh", "-c", &format!("setsid -f {cmd} >/dev/null 2>&1")]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_set_inside_the_entry() {
        let t = "[Desktop Entry]\nName=A\nHidden=true\n[Desktop Action x]\nName=B\n";
        assert_eq!(set_key(t, "Hidden", "false"), "[Desktop Entry]\nName=A\nHidden=false\n[Desktop Action x]\nName=B\n");
        assert_eq!(set_key("[Desktop Entry]\nName=A\n", "Hidden", "true"), "[Desktop Entry]\nName=A\nHidden=true\n");
        assert_eq!(set_key("[Desktop Entry]\nName=A\n[Desktop Action x]\nName=B\n", "Hidden", "true"),
            "[Desktop Entry]\nName=A\nHidden=true\n[Desktop Action x]\nName=B\n");
    }

    #[test]
    fn exec_codes_go() {
        assert_eq!(clean_exec("telegram-desktop -startintray -- %u"), "telegram-desktop -startintray --");
    }
}
