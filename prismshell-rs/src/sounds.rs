// звуки системы (неко, 15.11: сверка с KDE). Тема звуков freedesktop (/usr/share/sounds/freedesktop) и pw-play / paplay:
// уведомление, подключили и вынули носитель, скриншот. По умолчанию выключено; «не беспокоить» глушит и звук уведомлений
// system sounds (neko, 15 Nov: compared with KDE). The freedesktop sound theme (/usr/share/sounds/freedesktop) and pw-play /
// paplay: a notification, a drive plugged in and pulled out, a screenshot. Off by default; "do not disturb" mutes the
// notification sound too

use std::path::Path;

const DIRS: [&str; 2] = ["/usr/share/sounds/freedesktop/stereo", "/usr/share/sounds/ocean/stereo"];

// событие → имена файлов по порядку предпочтения / an event → file names in order of preference
fn files(event: &str) -> &'static [&'static str] {
    match event {
        "notify" => &["message-new-instant", "message", "bell"],
        "plug" => &["device-added"],
        "unplug" => &["device-removed"],
        "shot" => &["camera-shutter", "screen-capture"],
        // запрос прав: окно polkit и пароль sudo в fish (неко, 16.12) / a request for rights: the polkit window and the sudo
        // password in fish (neko, 16 Dec)
        "auth" => &["dialog-warning", "dialog-question", "dialog-information", "bell"],
        _ => &[],
    }
}

pub fn find(event: &str) -> Option<String> {
    for name in files(event) {
        for d in DIRS {
            for ext in ["oga", "ogg", "wav"] {
                let p = format!("{d}/{name}.{ext}");
                if Path::new(&p).exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn play(event: &str) {
    // подключение и извлечение — одним выключателем / plugging in and out share one switch
    let key = if event == "unplug" { "plug" } else { event };
    // запрос прав — только если включили его отдельно / a request for rights only if switched on separately
    let own_default = key != "auth";
    if !crate::theme::setting_bool("systemSounds", false) || !crate::theme::setting_bool(&format!("sound_{key}"), own_default) {
        return;
    }
    let Some(f) = find(event) else { return };
    crate::sys::bg(move || {
        if !crate::sys::run(&["pw-play", &f]).ok {
            crate::sys::run(&["paplay", &f]);
        }
    });
}

pub fn has_theme() -> bool {
    find("notify").is_some()
}
