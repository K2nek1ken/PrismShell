// значки интерфейса — свои svg, а не шрифт: их можно править, перекрашивать и анимировать. Встроены в шелл
// (assets/icons, свои плоские формы — генератор tools/icons), а свой файл ~/.config/prismshell/icons/<имя>.svg
// заменяет встроенный. Рисуются как буквы: один раз в нужном размере, дальше любым цветом (патч Аманэ 11)
// the interface icons: our own svgs instead of a font: they can be edited, recoloured and animated. Built into the shell
// (assets/icons, our own flat forms: the generator is tools/icons), and your own ~/.config/prismshell/icons/<name>.svg
// replaces the built-in one. Drawn like letters: once at the needed size, then in any colour (Amane patch 11)

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use amane::IconData;

// сгенерировано по assets/icons / generated from assets/icons
const BUILTIN: &[(&str, &[u8])] = &[
    ("align_left", include_bytes!("../assets/icons/align_left.svg")),
    ("align_right", include_bytes!("../assets/icons/align_right.svg")),
    ("align_center", include_bytes!("../assets/icons/align_center.svg")),
    ("align_top", include_bytes!("../assets/icons/align_top.svg")),
    ("align_bottom", include_bytes!("../assets/icons/align_bottom.svg")),
    ("align_middle", include_bytes!("../assets/icons/align_middle.svg")),
    ("distribute_h", include_bytes!("../assets/icons/distribute_h.svg")),
    ("distribute_v", include_bytes!("../assets/icons/distribute_v.svg")),
    ("apps", include_bytes!("../assets/icons/apps.svg")),
    ("archive", include_bytes!("../assets/icons/archive.svg")),
    ("arrow_down", include_bytes!("../assets/icons/arrow_down.svg")),
    ("arrow_right", include_bytes!("../assets/icons/arrow_right.svg")),
    ("backspace", include_bytes!("../assets/icons/backspace.svg")),
    ("arrow_up", include_bytes!("../assets/icons/arrow_up.svg")),
    ("bat_bolt", include_bytes!("../assets/icons/bat_bolt.svg")),
    ("bat_eye", include_bytes!("../assets/icons/bat_eye.svg")),
    ("bat_plug", include_bytes!("../assets/icons/bat_plug.svg")),
    ("battery_3", include_bytes!("../assets/icons/battery_3.svg")),
    ("battery_alert", include_bytes!("../assets/icons/battery_alert.svg")),
    ("battery_full", include_bytes!("../assets/icons/battery_full.svg")),
    ("bell", include_bytes!("../assets/icons/bell.svg")),
    ("bell_off", include_bytes!("../assets/icons/bell_off.svg")),
    ("bin", include_bytes!("../assets/icons/bin.svg")),
    ("bluetooth", include_bytes!("../assets/icons/bluetooth.svg")),
    ("bolt", include_bytes!("../assets/icons/bolt.svg")),
    ("build", include_bytes!("../assets/icons/build.svg")),
    ("calendar", include_bytes!("../assets/icons/calendar.svg")),
    ("cell", include_bytes!("../assets/icons/cell.svg")),
    ("chat", include_bytes!("../assets/icons/chat.svg")),
    ("check", include_bytes!("../assets/icons/check.svg")),
    ("chevron_down", include_bytes!("../assets/icons/chevron_down.svg")),
    ("chevron_left", include_bytes!("../assets/icons/chevron_left.svg")),
    ("chevron_right", include_bytes!("../assets/icons/chevron_right.svg")),
    ("chevron_up", include_bytes!("../assets/icons/chevron_up.svg")),
    ("clipboard", include_bytes!("../assets/icons/clipboard.svg")),
    ("clock", include_bytes!("../assets/icons/clock.svg")),
    ("close", include_bytes!("../assets/icons/close.svg")),
    ("code", include_bytes!("../assets/icons/code.svg")),
    ("colorize", include_bytes!("../assets/icons/colorize.svg")),
    ("marker", include_bytes!("../assets/icons/marker.svg")),
    ("counter", include_bytes!("../assets/icons/counter.svg")),
    ("copy", include_bytes!("../assets/icons/copy.svg")),
    ("dashboard", include_bytes!("../assets/icons/dashboard.svg")),
    ("description", include_bytes!("../assets/icons/description.svg")),
    ("eco", include_bytes!("../assets/icons/eco.svg")),
    ("ethernet", include_bytes!("../assets/icons/ethernet.svg")),
    ("eye", include_bytes!("../assets/icons/eye.svg")),
    ("eye_off", include_bytes!("../assets/icons/eye_off.svg")),
    ("file", include_bytes!("../assets/icons/file.svg")),
    ("folder", include_bytes!("../assets/icons/folder.svg")),
    ("folder_open", include_bytes!("../assets/icons/folder_open.svg")),
    ("fullscreen", include_bytes!("../assets/icons/fullscreen.svg")),
    ("gamepad", include_bytes!("../assets/icons/gamepad.svg")),
    ("hand_pointer", include_bytes!("../assets/icons/hand_pointer.svg")),
    ("hdd", include_bytes!("../assets/icons/hdd.svg")),
    ("headphones", include_bytes!("../assets/icons/headphones.svg")),
    ("history", include_bytes!("../assets/icons/history.svg")),
    ("image", include_bytes!("../assets/icons/image.svg")),
    ("info", include_bytes!("../assets/icons/info.svg")),
    ("key", include_bytes!("../assets/icons/key.svg")),
    ("keyboard", include_bytes!("../assets/icons/keyboard.svg")),
    ("l_float", include_bytes!("../assets/icons/l_float.svg")),
    ("l_grid", include_bytes!("../assets/icons/l_grid.svg")),
    ("l_scroller", include_bytes!("../assets/icons/l_scroller.svg")),
    ("l_stack", include_bytes!("../assets/icons/l_stack.svg")),
    ("l_tile", include_bytes!("../assets/icons/l_tile.svg")),
    ("laptop", include_bytes!("../assets/icons/laptop.svg")),
    ("list", include_bytes!("../assets/icons/list.svg")),
    ("lock", include_bytes!("../assets/icons/lock.svg")),
    ("edit", include_bytes!("../assets/icons/edit.svg")),
    ("more_vert", include_bytes!("../assets/icons/more_vert.svg")),
    ("note_add", include_bytes!("../assets/icons/note_add.svg")),
    ("vpn", include_bytes!("../assets/icons/vpn.svg")),
    ("logout", include_bytes!("../assets/icons/logout.svg")),
    ("memory", include_bytes!("../assets/icons/memory.svg")),
    ("mic", include_bytes!("../assets/icons/mic.svg")),
    ("mic_off", include_bytes!("../assets/icons/mic_off.svg")),
    ("microchip", include_bytes!("../assets/icons/microchip.svg")),
    ("minimize", include_bytes!("../assets/icons/minimize.svg")),
    ("minus", include_bytes!("../assets/icons/minus.svg")),
    ("moon", include_bytes!("../assets/icons/moon.svg")),
    ("mouse", include_bytes!("../assets/icons/mouse.svg")),
    ("movie", include_bytes!("../assets/icons/movie.svg")),
    ("music", include_bytes!("../assets/icons/music.svg")),
    ("newest", include_bytes!("../assets/icons/newest.svg")),
    ("oldest", include_bytes!("../assets/icons/oldest.svg")),
    ("open_in_browser", include_bytes!("../assets/icons/open_in_browser.svg")),
    ("open_in_full", include_bytes!("../assets/icons/open_in_full.svg")),
    ("palette", include_bytes!("../assets/icons/palette.svg")),
    ("pause", include_bytes!("../assets/icons/pause.svg")),
    ("pets", include_bytes!("../assets/icons/pets.svg")),
    ("phone", include_bytes!("../assets/icons/phone.svg")),
    ("pin", include_bytes!("../assets/icons/pin.svg")),
    ("place", include_bytes!("../assets/icons/place.svg")),
    ("play_arrow", include_bytes!("../assets/icons/play_arrow.svg")),
    ("playlist_add", include_bytes!("../assets/icons/playlist_add.svg")),
    ("plug", include_bytes!("../assets/icons/plug.svg")),
    ("plus", include_bytes!("../assets/icons/plus.svg")),
    ("power", include_bytes!("../assets/icons/power.svg")),
    ("power_settings_new", include_bytes!("../assets/icons/power_settings_new.svg")),
    ("public", include_bytes!("../assets/icons/public.svg")),
    ("pushpin", include_bytes!("../assets/icons/pushpin.svg")),
    ("queue", include_bytes!("../assets/icons/queue.svg")),
    ("ram", include_bytes!("../assets/icons/ram.svg")),
    ("refresh", include_bytes!("../assets/icons/refresh.svg")),
    ("repeat", include_bytes!("../assets/icons/repeat.svg")),
    ("repeat_one", include_bytes!("../assets/icons/repeat_one.svg")),
    ("restart", include_bytes!("../assets/icons/restart.svg")),
    ("restart_alt", include_bytes!("../assets/icons/restart_alt.svg")),
    ("search", include_bytes!("../assets/icons/search.svg")),
    ("settings", include_bytes!("../assets/icons/settings.svg")),
    ("start_gear", include_bytes!("../assets/icons/start_gear.svg")),
    ("shuffle", include_bytes!("../assets/icons/shuffle.svg")),
    ("skip_next", include_bytes!("../assets/icons/skip_next.svg")),
    ("skip_previous", include_bytes!("../assets/icons/skip_previous.svg")),
    ("sliders", include_bytes!("../assets/icons/sliders.svg")),
    ("snowflake", include_bytes!("../assets/icons/snowflake.svg")),
    ("sparkle", include_bytes!("../assets/icons/sparkle.svg")),
    ("sports_esports", include_bytes!("../assets/icons/sports_esports.svg")),
    ("star", include_bytes!("../assets/icons/star.svg")),
    ("sun", include_bytes!("../assets/icons/sun.svg")),
    ("thermo", include_bytes!("../assets/icons/thermo.svg")),
    ("thermo_a", include_bytes!("../assets/icons/thermo_a.svg")),
    ("thermo_b", include_bytes!("../assets/icons/thermo_b.svg")),
    ("tv", include_bytes!("../assets/icons/tv.svg")),
    ("usb", include_bytes!("../assets/icons/usb.svg")),
    ("videocam", include_bytes!("../assets/icons/videocam.svg")),
    ("vol_down", include_bytes!("../assets/icons/vol_down.svg")),
    ("vol_off", include_bytes!("../assets/icons/vol_off.svg")),
    ("vol_up", include_bytes!("../assets/icons/vol_up.svg")),
    ("w_cloudy", include_bytes!("../assets/icons/w_cloudy.svg")),
    ("w_drop", include_bytes!("../assets/icons/w_drop.svg")),
    ("w_fog", include_bytes!("../assets/icons/w_fog.svg")),
    ("w_night", include_bytes!("../assets/icons/w_night.svg")),
    ("w_partly", include_bytes!("../assets/icons/w_partly.svg")),
    ("w_rain", include_bytes!("../assets/icons/w_rain.svg")),
    ("w_snow", include_bytes!("../assets/icons/w_snow.svg")),
    ("w_sunny", include_bytes!("../assets/icons/w_sunny.svg")),
    ("w_thunder", include_bytes!("../assets/icons/w_thunder.svg")),
    ("w_wind", include_bytes!("../assets/icons/w_wind.svg")),
    ("wallpaper", include_bytes!("../assets/icons/wallpaper.svg")),
    ("wifi", include_bytes!("../assets/icons/wifi.svg")),
    ("window", include_bytes!("../assets/icons/window.svg")),
    ("wrench", include_bytes!("../assets/icons/wrench.svg")),
];

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Arc<IconData>>>> = RefCell::new(HashMap::new());
}

fn user_file(name: &str) -> String {
    format!("{}/.config/prismshell/icons/{name}.svg", std::env::var("HOME").unwrap_or_default())
}

// значок по имени: свой файл, иначе встроенный; неизвестное имя — пусто (место остаётся)
// an icon by name: your own file, else the built-in one; an unknown name is empty (its place stays)
pub fn get(name: &str) -> Option<Arc<IconData>> {
    CACHE.with(|c| {
        if let Some(i) = c.borrow().get(name) {
            return i.clone();
        }
        let own = std::fs::read(user_file(name)).ok().and_then(|b| amane::parse_icon(&b));
        let icon = own.or_else(|| BUILTIN.iter().find(|(n, _)| *n == name).and_then(|(_, b)| amane::parse_icon(b)));
        if icon.is_none() {
            eprintln!("prismshell: нет значка «{name}» / no icon \"{name}\"");
        }
        c.borrow_mut().insert(name.to_string(), icon.clone());
        icon
    })
}

// перечитать свои значки (после правки файлов) / reread your own icons (after editing the files)
#[allow(dead_code)]
pub fn reload() {
    CACHE.with(|c| c.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_builtin_parses() {
        for (name, bytes) in super::BUILTIN {
            assert!(amane::parse_icon(bytes).is_some(), "{name}");
        }
    }
}
