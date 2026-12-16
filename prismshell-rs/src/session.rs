// сохранение сеанса (как Session.qml старого шелла): перед выходом, перезагрузкой или выключением из меню питания шелл
// запоминает, какие программы были открыты и на каких страницах, а после следующего входа запускает их снова и разводит по
// тем же страницам. Файл одноразовый: прочитан — удалён, так что перезапуск самого шелла ничего не запускает повторно.
// Программа без ярлыка (.desktop) не запоминается — её нечем запустить. Выключается в настройках («Восстанавливать окна»)
// saving the session (like the old shell's Session.qml): before logging out, rebooting or powering off from the power menu
// the shell remembers which programs were open and on which pages, and after the next login launches them again and moves them
// to the same pages. The file is one-shot: read means removed, so restarting the shell itself launches nothing twice. A
// program without a launcher (.desktop) isn't remembered: there's nothing to launch it with. Off in the settings ("Restore
// windows")

use std::time::{Duration, Instant};

use amane::Service;
use serde_json::{Value, json};

use crate::sys;

fn file() -> String {
    let state = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()));
    format!("{state}/prismshell/session.json")
}

fn enabled() -> bool {
    crate::theme::setting_bool("sessionRestore", true)
}

// запомнить открытые программы: по одной записи на программу — её страница и монитор (по первому окну)
// remember the open programs: one entry per program, its page and monitor (from its first window)
pub fn save() {
    if !enabled() {
        return;
    }
    let m = crate::mango::Mango::read();
    let mut list: Vec<Value> = Vec::new();
    for c in &m.clients {
        if c.appid.is_empty() || c.appid.starts_with("prismshell") || list.iter().any(|e| e["appid"] == json!(c.appid)) {
            continue;
        }
        if crate::mango::app_for(&c.appid).is_none() {
            continue;
        }
        list.push(json!({ "appid": c.appid, "tag": c.tags.first().copied().unwrap_or(1), "monitor": c.monitor, "floating": c.floating }));
    }
    drop(m);
    if list.is_empty() {
        let _ = std::fs::remove_file(file());
        return;
    }
    let f = file();
    if let Some(dir) = std::path::Path::new(&f).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&f, serde_json::to_string_pretty(&json!({ "apps": list })).unwrap_or_default());
}

// после входа: запустить и развести по страницам / after login: launch and move to their pages
// программы, чьи окна восстановление ещё ждёт: им — короткая привилегия, предел окон на странице их не трогает
// (mango.rs, неко 19.11: «лучше отслеживать само восстановление… или давать восстанавливаемым окнам краткосрочные привилегии»)
// the programs whose windows the restore still waits for: they get a short privilege, the per-page window limit leaves them be
// (mango.rs, neko 19 Nov: "better track the restore itself… or give restored windows a short-term privilege")
static WAITING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn restoring(appid: &str) -> bool {
    WAITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|a| a.eq_ignore_ascii_case(appid))
}

fn publish(waiting: &[(String, i64)]) {
    *WAITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = waiting.iter().map(|(a, _)| a.clone()).collect();
}

// Steam — в фоне со входом в сеанс (неко, 16.12: «будем запускать стим с запуском сессии в фоне»): `steam -silent` сидит в
// трее без окна, и игра потом запускается без его главного окна. Только если Steam стоит и ещё не запущен
// Steam in the background with the login (neko, 16 Dec: "let's start Steam in the background with the session"): `steam
// -silent` sits in the tray without a window, so a game later starts without its main window. Only if Steam is installed and not
// running yet
pub fn steam_background() {
    sys::bg(|| {
        std::thread::sleep(Duration::from_secs(8));
        sys::sh("command -v steam >/dev/null || exit 0; pgrep -x steam >/dev/null && exit 0; setsid -f steam -silent >/dev/null 2>&1 </dev/null", &[]);
    });
}

pub fn restore_after_login() {
    let f = file();
    let Ok(text) = std::fs::read_to_string(&f) else { return };
    let _ = std::fs::remove_file(&f);
    if !enabled() {
        return;
    }
    let apps: Vec<Value> = serde_json::from_str::<Value>(&text).ok()
        .and_then(|v| v.get("apps").and_then(Value::as_array).cloned()).unwrap_or_default();
    if apps.is_empty() {
        return;
    }
    sys::bg(move || {
        // ярлыки читаются не сразу после старта — ждём их (до 15 с) / launchers aren't read right after start: wait for them (up to 15 s)
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15) && amane::Apps::read().list().is_empty() {
            std::thread::sleep(Duration::from_millis(300));
        }
        let before: Vec<i64> = crate::mango::Mango::read().clients.iter().map(|c| c.id).collect();
        let mut waiting: Vec<(String, i64)> = Vec::new();
        for a in &apps {
            let appid = a.get("appid").and_then(Value::as_str).unwrap_or("").to_string();
            if appid.is_empty() {
                continue;
            }
            // уже открыта (автозапуск) — не дублируем / already open (autostart): don't duplicate
            if crate::mango::Mango::read().clients.iter().any(|c| c.appid.eq_ignore_ascii_case(&appid)) {
                continue;
            }
            waiting.push((appid.clone(), a.get("tag").and_then(Value::as_i64).unwrap_or(1)));
            publish(&waiting);
            crate::objects::launch_app(&appid);
            std::thread::sleep(Duration::from_millis(350));
        }
        // новое окно программы — на её страницу, тихо (без перехода) / a program's new window goes to its page, quietly (no
        // switching)
        let start = Instant::now();
        while !waiting.is_empty() && start.elapsed() < Duration::from_secs(40) {
            std::thread::sleep(Duration::from_millis(500));
            let fresh: Vec<(i64, String)> = crate::mango::Mango::read().clients.iter()
                .filter(|c| !before.contains(&c.id)).map(|c| (c.id, c.appid.clone())).collect();
            waiting.retain(|(appid, tag)| {
                match fresh.iter().find(|(_, a)| a.eq_ignore_ascii_case(appid)) {
                    Some((id, _)) => {
                        crate::mango::dispatch(&format!("tagsilent,{tag}"), Some(*id));
                        false
                    }
                    None => true,
                }
            });
            publish(&waiting);
        }
        publish(&[]);
    });
}
