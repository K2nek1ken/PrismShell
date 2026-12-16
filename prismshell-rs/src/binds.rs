// хоткеи из конфига mango — чтобы показывать их в меню справа серым (договор: «хоткей виден»).
// Понимает и новые бинды (`prismshell ipc launcher`), и старые (`qs -c nyashell ipc call launcher toggle`)
// hotkeys from the mango config, to show them in menus on the right in grey (the contract: "the hotkey is visible").
// Understands both the new binds (`prismshell ipc launcher`) and the old ones (`qs -c nyashell ipc call launcher toggle`)

use std::sync::Mutex;
use std::time::SystemTime;

struct Cache {
    stamp: Option<SystemTime>,
    binds: Vec<(String, String)>, // действие → сочетание / action → shortcut
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn file() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(".config/mango/config.conf")
}

// «SUPER+SHIFT», «s» → «Super+Shift+S»; отпускание одного Super (bindr Super,Super_L) → «Super»
// "SUPER+SHIFT", "s" → "Super+Shift+S"; releasing Super alone (bindr Super,Super_L) → "Super"
fn pretty(mods: &str, key: &str) -> String {
    let cap = |s: &str| {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
    };
    let mods: Vec<String> = mods.split('+').filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("none")).map(cap).collect();
    let key_l = key.to_lowercase();
    if key_l.starts_with("super_") || key_l.starts_with("alt_") || key_l.starts_with("ctrl_") {
        return mods.join("+");
    }
    let key = if key.chars().count() == 1 { key.to_uppercase() } else { cap(key) };
    let mut all = mods;
    all.push(key);
    all.join("+")
}

// что делает команда бинда — на языке действий шелла / what a bind's command does, in the shell's action words
fn action_of(cmd: &str) -> Option<String> {
    if let Some(rest) = cmd.split("prismshell ipc ").nth(1) {
        if !cmd.contains("ipc call") {
            return rest.split_whitespace().next().map(String::from);
        }
    }
    let rest = cmd.split("ipc call ").nth(1)?;
    let mut w = rest.split_whitespace();
    let (a, b) = (w.next()?, w.next().unwrap_or(""));
    Some(match (a, b) {
        ("widgets", x) => x.to_string(),
        ("notifs", "dnd") => String::from("dnd"),
        (a, _) => a.to_string(),
    })
}

fn load() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((kind, rest)) = line.split_once('=') else { continue };
        if !kind.trim().starts_with("bind") {
            continue;
        }
        let parts: Vec<&str> = rest.splitn(4, ',').collect();
        if parts.len() < 4 || !parts[2].trim().starts_with("spawn") {
            continue;
        }
        if let Some(a) = action_of(parts[3]) {
            if !out.iter().any(|(x, _): &(String, String)| *x == a) {
                out.push((a, pretty(parts[0].trim(), parts[1].trim())));
            }
        }
    }
    out
}

// сочетание для действия шелла («launcher», «clipboard», «dashboard», «dnd»…) или пусто
// the shortcut for a shell action ("launcher", "clipboard", "dashboard", "dnd"…) or empty
pub fn hint(action: &str) -> String {
    let stamp = std::fs::metadata(file()).and_then(|m| m.modified()).ok();
    let mut c = match CACHE.lock() {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    if c.as_ref().map(|c| c.stamp != stamp).unwrap_or(true) {
        *c = Some(Cache { stamp, binds: load() });
    }
    c.as_ref().and_then(|c| c.binds.iter().find(|(a, _)| a == action).map(|(_, k)| k.clone())).unwrap_or_default()
}
