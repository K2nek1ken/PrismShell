// меню всех объектов шелла — в одном месте, чтобы они были устроены одинаково (договор из docs/dev/SYSTEM.md):
// заголовок → действия → ползунок/чипы → связи (скопировать, открыть в…) → «настроить…» → опасное внизу.
// Модули (панель, менеджеры, уведомления, буфер…) только зовут отсюда нужное меню
// the menus of every shell object, in one place so they're all arranged the same way (the contract from docs/dev/SYSTEM.md):
// header → actions → slider/chips → links (copy, open in…) → "configure…" → dangerous things at the bottom.
// Modules (the bar, managers, notifications, the clipboard…) just call the right menu from here

use std::time::Duration;

use amane::{Apps, Audio, Battery, Notification, Notifications, Service};

use crate::bt::{self, Bt};
use crate::l10n::t;
use crate::menu::{self, Anchor, Item, chip, header, item, sep, slider, sub};
use crate::net::{self, Net};
use crate::notif::{self, NotifUi};
use crate::power::{self, Power};
use crate::sound::{self, Sound};
use crate::state::Pop;
use crate::sys::{self, bg};

// ─── общее / shared ───

// в буфер обмена / to the clipboard
pub fn copy(text: impl Into<String>) {
    let text = text.into();
    bg(move || {
        sys::run(&["wl-copy", "--", &text]);
    });
}

fn copy_item(label: &str, value: String) -> Item {
    let shown = format!("{label}: {}", short(&value, 28));
    item("copy", shown, move || copy(value.clone()))
}

fn short(s: &str, n: usize) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s }
}

// «настроить <это>…»: окошко менеджера над его кнопкой / "configure this…": the manager popup above its button
pub struct At {
    pub monitor: String,
    pub x: f32,          // центр кнопки от левого края / the button centre from the left edge
    pub from_right: f32, // он же от правого — для меню / the same from the right, for the menu
}

fn configure(label: &str, pop: Pop, at: &At) -> Item {
    let (m, x) = (at.monitor.clone(), at.x);
    item("settings", label.to_string(), move || crate::barpop::toggle(pop, &m, x))
}

// «настроить <это>…» — в окно настроек, сразу на нужный раздел / "configure <this>…": into the settings window, straight at its section
fn settings_item(label: &str, sec: crate::settings::Section) -> Item {
    item("settings", label.to_string(), move || crate::settings::open(Some(sec)))
}

// договор: у менеджера есть окно — пункт «открыть окном» рядом с «настроить…»
// the contract: a manager has a window, so "open as a window" sits next to "configure…"
fn window_item(app: crate::apps::App) -> Item {
    item("open_in_full", t("открыть окном"), move || crate::apps::open(app))
}

fn bar(items: Vec<Item>, at: &At) {
    menu::open(items, Anchor::Bar { right: at.from_right });
}

// ─── VPN ───

pub fn vpn_button(at: &At) {
    let (on, name) = crate::vpnui::short();
    let items = vec![
        header("VPN", name),
        item("vpn", if on { t("отключить") } else { t("подключить") }, crate::vpn::toggle),
        item("public", t("проверить задержку"), crate::vpn::test_current).enabled(on),
        sep(),
        configure(t("серверы…"), Pop::Vpn, at),
        window_item(crate::apps::App::Vpn),
    ];
    bar(items, at);
}

// ─── Wi-Fi ───

fn current_ip(dev: String) -> String {
    sys::run(&["nmcli", "-g", "IP4.ADDRESS", "dev", "show", &dev]).out.lines().next().unwrap_or("").split('/').next().unwrap_or("").to_string()
}

fn copy_ip() {
    let dev = Net::read().dev.clone();
    bg(move || {
        let ip = current_ip(dev);
        if !ip.is_empty() {
            sys::run(&["wl-copy", "--", &ip]);
        }
    });
}

fn copy_password(ssid: String) {
    bg(move || {
        let pw = net::password(&ssid);
        if !pw.is_empty() {
            sys::run(&["wl-copy", "--", &pw]);
        }
    });
}

// кнопка Wi-Fi на панели / the Wi-Fi button on the bar
pub fn wifi_button(at: &At) {
    let n = Net::read();
    let cur = net::current(&n).cloned();
    let title = match &cur {
        Some(c) => format!("Wi-Fi · {} · {}%", c.ssid, c.signal),
        None if !n.enabled => format!("Wi-Fi · {}", t("выключен")),
        None => format!("Wi-Fi · {}", t("не подключено")),
    };
    let wired = net::wired_up(&n).map(|w| format!("{} · {}", t("по проводу"), if w.con.is_empty() { &w.dev } else { &w.con })).unwrap_or_default();
    let mut items = vec![header(title, wired), item("wifi", "Wi-Fi", net::toggle).checked(n.enabled)];
    // знакомые сети рядом — подключиться сразу, без менеджера / known networks nearby: connect right away, no manager
    let known: Vec<net::Wifi> = n.nets.iter().filter(|w| w.saved && !w.active).take(5).cloned().collect();
    if n.enabled && !known.is_empty() {
        items.push(sep());
        for w in known {
            let w2 = w.clone();
            items.push(item("wifi", format!("{} · {}%", w.ssid, w.signal), move || net::choose(&w2)));
        }
    }
    if let Some(c) = cur {
        items.push(sep());
        let ssid = c.ssid.clone();
        items.push(sub("copy", t("скопировать"), vec![
            item("public", "IP", copy_ip),
            item("wifi", t("имя сети"), { let s = ssid.clone(); move || copy(s.clone()) }),
            item("key", t("пароль"), move || copy_password(ssid.clone())),
        ]));
    }
    items.push(sep());
    items.push(item("refresh", t("обновить сети"), net::refresh));
    items.push(configure(t("настроить Wi-Fi…"), Pop::Wifi, at));
    items.push(window_item(crate::apps::App::Wifi));
    drop(n);
    bar(items, at);
}

// сеть в менеджере / a network in the manager
pub fn wifi_network(w: &net::Wifi, anchor: Anchor) {
    let status = if w.active { t("подключено") } else if w.saved { t("сохранена") } else if w.secure { t("защищена") } else { t("открытая") };
    let w1 = w.clone();
    let mut items = vec![
        header(w.ssid.clone(), format!("{status} · {}%", w.signal)),
        item(if w.active { "close" } else { "wifi" }, if w.active { t("отключиться") } else { t("подключиться") }, move || net::choose(&w1)),
    ];
    if w.saved {
        let (s1, s2) = (w.ssid.clone(), w.ssid.clone());
        items.push(item("star", t("подключаться первой"), move || net::set_default(&s1, true)));
        items.push(item("counter", t("лимитная"), move || net::set_metered(&s2, true)));
    }
    items.push(sep());
    let mut copies = vec![item("wifi", t("имя сети"), { let s = w.ssid.clone(); move || copy(s.clone()) })];
    if w.saved {
        let s = w.ssid.clone();
        copies.push(item("key", t("пароль"), move || copy_password(s.clone())));
    }
    if w.active {
        copies.push(item("public", "IP", copy_ip));
    }
    items.push(sub("copy", t("скопировать"), copies));
    if w.saved {
        items.push(sep());
        let s = w.ssid.clone();
        items.push(item("settings", t("настроить сеть…"), move || net::open_info(&s)));
        items.push(sep());
        let s = w.ssid.clone();
        items.push(item("bin", t("забыть"), move || net::forget(&s)).danger());
    }
    menu::open(items, anchor);
}

// ─── Bluetooth ───

pub fn bt_button(at: &At) {
    let b = Bt::read();
    let conn = bt::connected(&b).len();
    let sub_line = if !b.powered { t("выключен").to_string() } else if conn > 0 { format!("{conn} {}", t("подключено")) } else { t("включён").to_string() };
    let mut items = vec![header("Bluetooth", sub_line), item("bluetooth", "Bluetooth", bt::toggle).checked(b.powered)];
    if b.powered && !b.devices.is_empty() {
        let devs: Vec<Item> = b.devices.iter().map(|d| {
            let d2 = d.clone();
            item("bluetooth", d.name.clone(), move || bt::choose(&d2)).checked(d.connected)
        }).collect();
        items.push(sub("headphones", t("устройства"), devs));
    }
    items.push(item("plus", t("искать устройства"), || bt::scan()).enabled(b.powered));
    items.push(sep());
    items.push(configure(t("настроить Bluetooth…"), Pop::Bt, at));
    items.push(window_item(crate::apps::App::Bt));
    drop(b);
    bar(items, at);
}

pub fn bt_device(d: &bt::Device, anchor: Anchor) {
    let d1 = d.clone();
    let (m1, m2, m3, m4) = (d.mac.clone(), d.mac.clone(), d.mac.clone(), d.mac.clone());
    let items = vec![
        header(d.name.clone(), if d.connected { t("подключено") } else { t("сопряжено") }),
        item(if d.connected { "close" } else { "bluetooth" }, if d.connected { t("отключить") } else { t("подключить") }, move || bt::choose(&d1)),
        item("star", t("подключаться автоматически"), move || bt::trust(&m1, true)),
        sep(),
        item("copy", format!("{}: {}", t("скопировать адрес"), d.mac), move || copy(m2.clone())),
        sep(),
        item("settings", t("сведения…"), move || bt::open_info(&m3)),
        sep(),
        item("bin", t("забыть"), move || bt::forget(&m4)).danger(),
    ];
    menu::open(items, anchor);
}

// ─── звук / sound ───

pub fn volume_button(at: &At) {
    let (vol, muted, mic_muted) = {
        let a = Audio::read();
        (a.volume(), a.muted(), a.microphone_muted())
    };
    let s = Sound::read();
    let mut items = vec![
        header(t("Звук"), sound::sink_label(&s)),
        slider(crate::ui::volume_icon(vol, muted), if muted { 0 } else { vol }, crate::qs::set_volume),
        item("vol_off", t("без звука"), || Audio::toggle_mute()).checked(muted),
    ];
    if s.sinks.len() > 1 {
        items.push(sep());
        for d in &s.sinks {
            let name = d.name.clone();
            items.push(item("vol_up", d.label.clone(), move || sound::use_sink(&name)).checked(d.name == s.default_sink));
        }
    }
    if !s.sources.is_empty() {
        let mut mics: Vec<Item> = s.sources.iter().map(|d| {
            let name = d.name.clone();
            item("mic", d.label.clone(), move || sound::use_source(&name)).checked(d.name == s.default_source)
        }).collect();
        mics.push(sep());
        mics.push(item("mic_off", t("выключить микрофон"), || Audio::toggle_microphone_mute()).checked(mic_muted));
        items.push(sub("music", t("микрофоны"), mics));
    }
    if !s.streams.is_empty() {
        let apps: Vec<Item> = s.streams.iter().map(|st| {
            let idx = st.index;
            item("play_arrow", format!("{} · {}%", st.label, st.volume), move || sound::toggle_stream_mute(idx)).checked(!st.muted)
        }).collect();
        items.push(sub("play_arrow", t("сейчас играет"), apps));
    }
    items.push(sep());
    items.push(configure(t("настроить звук…"), Pop::Audio, at));
    items.push(window_item(crate::apps::App::Audio));
    drop(s);
    bar(items, at);
}

// приложение в менеджере звука: громкость, без звука, на какой выход / an app in the sound manager: volume, mute, which output
pub fn stream(st: &sound::Stream, anchor: Anchor) {
    let s = Sound::read();
    let idx = st.index;
    let outs: Vec<Item> = s.sinks.iter().map(|d| {
        let name = d.name.clone();
        item("vol_up", d.label.clone(), move || sound::move_stream(idx, &name))
    }).collect();
    drop(s);
    let mut items = vec![
        header(st.label.clone(), format!("{}%", st.volume)),
        slider("music", st.volume, move |v| sound::set_stream_volume(idx, v)),
        item("vol_off", t("без звука"), move || sound::toggle_stream_mute(idx)).checked(st.muted),
    ];
    if outs.len() > 1 {
        items.push(sub("headphones", t("вывести на"), outs));
    }
    menu::open(items, anchor);
}

pub fn sink(d: &sound::Dev, current: bool, anchor: Anchor) {
    let (n1, n2) = (d.name.clone(), d.name.clone());
    let items = vec![
        header(d.label.clone(), if current { t("используется") } else { "" }),
        item("check", t("использовать"), move || sound::use_sink(&n1)).checked(current),
        slider("vol_up", d.volume, move |v| sound::set_sink_volume(&n2, v)),
    ];
    menu::open(items, anchor);
}

// ─── питание / power ───

pub fn battery_button(at: &At) {
    let p = Power::read();
    let (present, pct, charging, full) = {
        let b = Battery::read();
        (b.present(), b.percent(), b.charging(), b.full())
    };
    let title = if present { format!("{}{pct}%", t("Батарея · ")) } else { t("Питание").to_string() };
    let mut items = vec![header(title, power::state_text(&p, present, charging, full))];
    if !p.profiles.is_empty() {
        items.push(Item::Row(p.profiles.iter().map(|name| {
            let n = name.clone();
            chip("bolt", power::profile_label(name), *name == p.profile, move || power::set_profile(&n))
        }).collect()));
    }
    drop(p);
    // меню питания здесь, а не во всплывашке батареи: заряд и профиль — одно, выключить компьютер — другое.
    // Выход, перезагрузка и выключение спрашивают подтверждение (если оно включено) — через то же меню питания
    // the power menu lives here, not in the battery popup: the charge and the profile are one thing, turning the computer
    // off is another. Log out, restart and power off ask for confirmation (if it's on) through the same power menu
    use crate::powermenu::{Act, open_with, run};
    items.push(sep());
    for (a, label) in [(Act::Lock, t("заблокировать")), (Act::Sleep, t("сон")), (Act::Logout, t("выйти")),
                       (Act::Reboot, t("перезагрузить")), (Act::Poweroff, t("выключить"))] {
        items.push(item(a.glyph(), label, move || match a {
            Act::Lock | Act::Sleep => run(a),
            _ => open_with(Some(a)),
        }));
    }
    items.push(sep());
    items.push(window_item(crate::apps::App::Power));
    items.push(settings_item(t("настроить питание…"), crate::settings::Section::Power));
    bar(items, at);
}

// ─── уведомления / notifications ───

pub fn bell(at: &At) {
    let nui = NotifUi::read();
    let dnd = nui.dnd;
    let until = notif::dnd_left(&nui);
    drop(nui);
    let count = Notifications::read().list().len();
    let sub_line = if dnd {
        if until.is_empty() { t("не беспокоить").to_string() } else { format!("{}{until}", t("не беспокоить · ещё ")) }
    } else if count == 0 {
        t("пусто").to_string()
    } else {
        format!("{count}{}", t(" в истории"))
    };
    let mut items = vec![header(t("Уведомления"), sub_line)];
    if dnd {
        items.push(item("bell", t("выключить «не беспокоить»"), || notif::set_dnd(None, false)).hint(crate::binds::hint("dnd")));
    } else {
        items.push(sub("bell_off", t("не беспокоить"), vec![
            item("clock", t("на 30 минут"), || notif::set_dnd(Some(Duration::from_secs(30 * 60)), true)),
            item("clock", t("на час"), || notif::set_dnd(Some(Duration::from_secs(3600)), true)),
            item("moon", t("до утра"), || notif::set_dnd(Some(notif::until_morning()), true)),
            item("bell_off", t("пока не выключу"), || notif::set_dnd(None, true)),
        ]));
    }
    items.push(sep());
    items.push(configure(t("центр уведомлений…"), Pop::Notifs, at));
    items.push(window_item(crate::apps::App::Notifs));
    items.push(settings_item(t("настроить уведомления…"), crate::settings::Section::Notifs));
    items.push(sep());
    items.push(item("bin", t("очистить все"), Notifications::clear).enabled(count > 0).danger());
    bar(items, at);
}

// открыть приложение, приславшее уведомление: найти в списке программ по имени и запустить (окно mango поднимет само)
// open the app that sent a notification: find it in the program list by name and launch it (mango raises the window itself)
fn open_app(app: &str) {
    let a = app.to_lowercase();
    if a.is_empty() {
        return;
    }
    let apps = Apps::read();
    let found = apps.list().iter().find(|d| d.name().to_lowercase() == a)
        .or_else(|| apps.list().iter().find(|d| d.name().to_lowercase().contains(&a) || d.exec().to_lowercase().contains(&a)));
    if let Some(d) = found {
        d.launch();
    }
}

pub fn notification(n: &Notification, anchor: Anchor) {
    let id = n.id();
    let app = if n.app_name().is_empty() { t("приложение").to_string() } else { n.app_name().to_string() };
    let mut items = vec![header(app.clone(), notif::plain(n.summary()))];
    for a in n.actions() {
        let key = a.key().to_string();
        items.push(item("play_arrow", a.label().to_string(), move || Notifications::invoke(id, &key)));
    }
    if !n.actions().is_empty() {
        items.push(sep());
    }
    let text = [notif::plain(n.summary()), notif::plain(n.body())].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    let app2 = n.app_name().to_string();
    items.push(item("copy", t("скопировать текст"), move || copy(text.clone())));
    items.push(item("apps", t("открыть приложение"), move || open_app(&app2)).enabled(!n.app_name().is_empty()));
    let n2 = n.clone();
    let n3 = n.clone();
    let n4 = n.clone();
    items.push(sub("clock", t("напомнить через"), vec![
        item("clock", t("10 минут"), move || notif::remind(&n2, Duration::from_secs(600))),
        item("clock", t("час"), move || notif::remind(&n3, Duration::from_secs(3600))),
        item("clock", t("3 часа"), move || notif::remind(&n4, Duration::from_secs(3 * 3600))),
    ]));
    items.push(sep());
    items.push(item("close", t("убрать"), move || Notifications::dismiss(id)));
    let a3 = n.app_name().to_string();
    items.push(item("bell_off", format!("{}{app}", t("не показывать от ")), move || notif::mute(&a3)).danger());
    menu::open(items, anchor);
}

// ─── часы / the clock ───

pub fn clock(at: &At) {
    let now = chrono::Local::now();
    let (h24, secs) = crate::theme::clock_format();
    let long = crate::qs::date_line();
    let items = vec![
        header(now.format(if h24 { "%H:%M" } else { "%I:%M %p" }).to_string(), long.clone()),
        sub("copy", t("скопировать"), vec![
            copy_item(t("дата"), now.format("%Y-%m-%d").to_string()),
            copy_item(t("дата словами"), long),
            copy_item(t("время"), now.format("%H:%M").to_string()),
            copy_item("unix", now.timestamp().to_string()),
        ]),
        item("dashboard", t("дашборд"), crate::dash::toggle).hint(crate::binds::hint("dashboard")),
        sep(),
        item("clock", t("24 часа"), move || crate::theme::set_setting("clock24", serde_json::json!(!h24))).checked(h24),
        item("counter", t("секунды"), move || crate::theme::set_setting("clockSeconds", serde_json::json!(!secs))).checked(secs),
        sep(),
        configure(t("быстрые настройки…"), Pop::Qs, at),
        settings_item(t("настроить часы…"), crate::settings::Section::System),
    ];
    bar(items, at);
}

// «не гасить» и простой / "keep awake" and idle
pub fn caffeine(anchor: Anchor) {
    let idle = crate::idle::Idle::read();
    let on = idle.caffeine.is_some();
    let state = crate::idle::state_text(&idle);
    drop(idle);
    let (dim, _) = crate::theme::idle_minutes();
    let mut items = vec![header(t("Не гасить"), state)];
    if on {
        items.push(item("moon", t("выключить «не гасить»"), || crate::idle::set_caffeine(None, false)).hint(crate::binds::hint("caffeine")));
    } else {
        let min = |m: u64| Some(Duration::from_secs(m * 60));
        items.push(sub("eye", t("не гасить"), vec![
            item("clock", t("на 30 минут"), move || crate::idle::set_caffeine(min(30), true)),
            item("clock", t("на час"), move || crate::idle::set_caffeine(min(60), true)),
            item("clock", t("на 2 часа"), move || crate::idle::set_caffeine(min(120), true)),
            item("eye", t("пока не выключу"), || crate::idle::set_caffeine(None, true)),
        ]));
    }
    // через сколько гасить экран — чипами (общая настройка со старым шеллом) / when the screen goes off, as chips (shared with the old shell)
    let now_txt = if dim == 0 { t("никогда").to_string() } else { format!("{dim}{}", t(" мин")) };
    items.push(header(t("гасить экран через, мин"), format!("{}{now_txt}", t("сейчас: "))));
    items.push(Item::Row([1u32, 5, 10, 15, 30, 0].iter().map(|&m| {
        let txt = if m == 0 { t("никогда").to_string() } else { m.to_string() };
        chip("", txt, m == dim, move || crate::theme::set_setting("idleDim", serde_json::json!(m)))
    }).collect()));
    items.push(sep());
    items.push(item("lock", t("заблокировать сейчас"), crate::lock::lock).hint(crate::binds::hint("lock")));
    items.push(sep());
    items.push(settings_item(t("настроить простой…"), crate::settings::Section::Screen));
    menu::open(items, anchor);
}

// пустое место в меню приложений / the app menu's empty space
pub fn launcher_menu(anchor: Anchor) {
    menu::open(vec![settings_item(t("настроить меню…"), crate::settings::Section::Menu)], anchor);
}

// кнопка меню питания / a power menu button
pub fn power_action(a: crate::powermenu::Act, anchor: Anchor) {
    use crate::powermenu::{self, Act};
    let sub_line = match a {
        Act::Lock => t("экран блокировки, окна остаются"),
        Act::Sleep => t("сначала блокировка, потом сон"),
        Act::Logout => t("закрыть все окна и выйти из mango"),
        Act::Reboot => t("закрыть все окна и перезагрузить"),
        Act::Poweroff => t("закрыть все окна и выключить"),
    };
    let key = a.key().0.to_ascii_uppercase().to_string();
    let mut items = vec![
        header(a.label(), sub_line),
        item(a.glyph(), a.label(), move || powermenu::press(a)).hint(key),
    ];
    match a {
        Act::Sleep => items.push(item("snowflake", t("гибернация"), || {
            powermenu::close();
            bg(|| { sys::sh("systemctl hibernate 2>/dev/null || loginctl hibernate", &[]); });
        })),
        Act::Reboot => items.push(item("microchip", t("в настройки прошивки (UEFI)"), || {
            powermenu::close();
            bg(|| { sys::sh("systemctl reboot --firmware-setup", &[]); });
        })),
        Act::Lock => items.push(item("eye", t("не гасить экран"), crate::idle::toggle_caffeine).checked(crate::idle::caffeine_on())),
        _ => {}
    }
    let confirm = crate::theme::confirm_power();
    items.push(sep());
    items.push(item("info", t("спрашивать подтверждение"), move || crate::theme::set_setting("confirmPower", serde_json::json!(!confirm))).checked(confirm));
    items.push(settings_item(t("настроить меню питания…"), crate::settings::Section::Power));
    menu::open(items, anchor);
}

// ─── музыка / music ───

// «в плейлист ▸»: существующие плейлисты и «Избранное», если его ещё нет / "to playlist ▸": existing playlists and "Favourites" if missing
fn to_list_sub(files: Vec<String>) -> Item {
    let lists: Vec<String> = crate::mpd::Mpd::read().playlists.iter().map(|p| p.name.clone()).collect();
    let mut sub_items: Vec<Item> = lists.iter().map(|n| {
        let (n, f) = (n.clone(), files.clone());
        item("star", n.clone(), move || for x in &f { crate::mpd::add_to_list(&n, x) })
    }).collect();
    let fav = t("Избранное").to_string();
    if !lists.contains(&fav) {
        let f = files.clone();
        sub_items.push(item("plus", format!("{}«{fav}»", t("новый: ")), move || for x in &f { crate::mpd::add_to_list(&fav, x) }));
    }
    sub("star", t("в плейлист"), sub_items)
}

fn track_copy(title: &str, artist: &str, file: &str) -> Item {
    let full = crate::mpd::music_dir().join(file).to_string_lossy().into_owned();
    let both = if artist.is_empty() { title.to_string() } else { format!("{artist} — {title}") };
    sub("copy", t("скопировать"), vec![
        copy_item(t("название"), title.to_string()),
        copy_item(t("исполнитель — название"), both),
        copy_item(t("путь к файлу"), full),
    ])
}

// что играет сейчас (ПКМ по кассете или обложке) / what's playing now (right-click the cassette or the cover)
pub fn now_playing(anchor: Anchor) {
    let m = crate::mpd::Mpd::read();
    let (cur, rep) = (m.cur.clone(), m.repeat);
    drop(m);
    let shuffle = crate::mpd::shuffle_on();
    let fade = crate::mpd::crossfade();
    let mut items = vec![
        header(if cur.title.is_empty() { t("ничего не играет").to_string() } else { cur.title.clone() }, cur.artist.clone()),
        item("shuffle", t("вперемешку"), crate::mpd::toggle_shuffle).checked(shuffle),
        item("queue", t("показывать очередь"), crate::dash::toggle_queue).checked(crate::theme::Theme::read().b("playerQueue", true)),
        sub("repeat", t("повтор"), vec![
            item("close", t("выключен"), || { crate::sys::sh("mpc -q repeat off; mpc -q single off", &[]); }).checked(rep == crate::mpd::Repeat::Off),
            item("repeat", t("весь список"), || { crate::sys::sh("mpc -q repeat on; mpc -q single off", &[]); }).checked(rep == crate::mpd::Repeat::All),
            item("repeat_one", t("один трек"), || { crate::sys::sh("mpc -q repeat on; mpc -q single on", &[]); }).checked(rep == crate::mpd::Repeat::One),
        ]),
        header(t("плавный переход, с"), ""),
        Item::Row([0u32, 2, 3, 5, 8].iter().map(|&s| {
            chip("", if s == 0 { t("нет").to_string() } else { s.to_string() }, s == fade, move || {
                crate::theme::set_setting("crossfade", serde_json::json!(s));
                crate::sys::spawn(&["mpc", "-q", "crossfade", &s.to_string()]);
            })
        }).collect()),
    ];
    if !cur.file.is_empty() {
        let f = cur.file.clone();
        items.push(sep());
        items.push(to_list_sub(vec![cur.file.clone()]));
        items.push(item("folder", t("показать в папке"), move || crate::mpd::reveal(&f)));
        items.push(track_copy(&cur.title, &cur.artist, &cur.file));
    }
    items.push(sep());
    items.push(settings_item(t("настроить музыку…"), crate::settings::Section::Music));
    menu::open(items, anchor);
}

// трек в очереди / a track in the queue
pub fn queue_track(tr: &crate::mpd::Track, i: usize, anchor: Anchor) {
    let (f1, f2) = (tr.file.clone(), tr.file.clone());
    let items = vec![
        header(tr.title.clone(), tr.artist.clone()),
        item("play_arrow", t("играть"), move || crate::mpd::play(i)),
        item("skip_next", t("играть следующим"), move || crate::mpd::play_next(i)),
        sep(),
        to_list_sub(vec![f1]),
        item("folder", t("показать в папке"), move || crate::mpd::reveal(&f2)),
        track_copy(&tr.title, &tr.artist, &tr.file),
        sep(),
        item("bin", t("убрать из очереди"), move || crate::mpd::remove(i)).danger(),
    ];
    menu::open(items, anchor);
}

// файл в библиотеке или в поиске / a file in the library or in search
pub fn library_file(file: &str, title: &str, anchor: Anchor) {
    let (f1, f2, f3, f4, f5, f6) = (file.to_string(), file.to_string(), file.to_string(), file.to_string(), file.to_string(), file.to_string());
    let items = vec![
        header(title.to_string(), file.rsplit_once('/').map(|x| x.0).unwrap_or("").to_string()),
        item("play_arrow", t("играть вместе с папкой"), move || crate::mpd::play_in_folder(&f1)).hint("Enter"),
        item("music", t("играть только его"), move || crate::mpd::play_now(&f2)),
        item("skip_next", t("играть следующим"), move || crate::mpd::add(&f3, true)),
        item("plus", t("в конец очереди"), move || crate::mpd::add(&f4, false)),
        sep(),
        to_list_sub(vec![f5]),
        item("folder", t("показать в папке"), move || crate::mpd::reveal(&f6)),
        track_copy(title, "", file),
    ];
    menu::open(items, anchor);
}

// папка в библиотеке / a folder in the library
pub fn library_dir(dir: &str, anchor: Anchor) {
    let (d1, d2, d3, d4) = (dir.to_string(), dir.to_string(), dir.to_string(), dir.to_string());
    let full = crate::mpd::music_dir().join(dir).to_string_lossy().into_owned();
    let items = vec![
        header(dir.rsplit('/').next().unwrap_or(dir).to_string(), t("папка")),
        item("play_arrow", t("играть папку"), move || crate::mpd::play_dir(&d1)),
        item("skip_next", t("играть следующей"), move || crate::mpd::add_dir(&d2, true)),
        item("plus", t("в конец очереди"), move || crate::mpd::add_dir(&d3, false)),
        sep(),
        item("folder", t("открыть в файлах"), move || crate::fm::open_folder(&full)),
        item("copy", t("скопировать путь"), { let p = crate::mpd::music_dir().join(&d4).to_string_lossy().into_owned(); move || copy(p.clone()) }),
        sep(),
        item("refresh", t("обновить библиотеку"), crate::mpd::update_db),
    ];
    menu::open(items, anchor);
}

// плейлист / a playlist
pub fn playlist(name: &str, anchor: Anchor) {
    let (n1, n2, n3, n4, n5) = (name.to_string(), name.to_string(), name.to_string(), name.to_string(), name.to_string());
    let path = crate::mpd::playlist_dir().join(format!("{name}.m3u")).to_string_lossy().into_owned();
    let items = vec![
        header(name.to_string(), t("плейлист")),
        item("play_arrow", t("играть"), move || crate::mpd::play_list(&n1)),
        item("shuffle", t("играть вперемешку"), move || crate::mpd::shuffle_list(&n2)),
        item("plus", t("в конец очереди"), move || crate::mpd::append_list(&n3)),
        item("list", t("показать треки"), move || crate::mpd::show_list(&n4)),
        sep(),
        item("copy", t("скопировать путь к .m3u"), move || copy(path.clone())),
        sep(),
        item("bin", t("удалить плейлист"), move || crate::mpd::delete_list(&n5)).danger(),
    ];
    menu::open(items, anchor);
}

// трек в открытом плейлисте / a track in the open playlist
pub fn list_track(list: &str, i: usize, file: &str, title: &str, anchor: Anchor) {
    let (f1, f2, f3, l1) = (file.to_string(), file.to_string(), file.to_string(), list.to_string());
    let items = vec![
        header(title.to_string(), list.to_string()),
        item("play_arrow", t("играть только его"), move || crate::mpd::play_now(&f1)),
        item("skip_next", t("играть следующим"), move || crate::mpd::add(&f2, true)),
        item("folder", t("показать в папке"), move || crate::mpd::reveal(&f3)),
        track_copy(title, "", file),
        sep(),
        item("bin", t("убрать из плейлиста"), move || crate::mpd::remove_from_list(&l1, i)).danger(),
    ];
    menu::open(items, anchor);
}

// очередь → плейлист: новый с датой в названии или добавить в существующий
// the queue → a playlist: a new one with the date in its name, or add to an existing one
pub fn save_queue(anchor: Anchor) {
    let name = format!("{} {}", t("Очередь"), chrono::Local::now().format("%d.%m %H:%M"));
    let files: Vec<String> = crate::mpd::Mpd::read().queue.iter().map(|q| q.file.clone()).collect();
    let n1 = name.clone();
    let mut items = vec![
        header(t("Очередь → плейлист"), crate::l10n::count(files.len(), t("трек"), t("трека"), t("треков"))),
        item("plus", format!("{}«{name}»", t("новый: ")), move || crate::mpd::save_queue_as(&n1)),
    ];
    items.push(to_list_sub(files));
    menu::open(items, anchor);
}

// день в календаре / a day in the calendar
pub fn day(d: chrono::NaiveDate, shifted: bool, anchor: Anchor) {
    let iso = d.format("%Y-%m-%d").to_string();
    let mut items = vec![
        header(iso.clone(), ""),
        item("copy", t("скопировать дату"), move || copy(iso.clone())),
    ];
    if shifted {
        items.push(item("calendar", t("к сегодняшнему дню"), || crate::state::Ui::write().cal_shift = 0));
    }
    menu::open(items, anchor);
}

// ─── буфер обмена / the clipboard ───

pub fn clip_entry(e: &crate::clipboard::ClipItem, anchor: Anchor) {
    let line = e.line.clone();
    let mut items = vec![
        header(if e.image { t("картинка").to_string() } else { short(&e.text, 40) }, if e.image { "" } else { t("текст") }),
        item("copy", t("скопировать"), { let it = e.clone(); move || crate::clipboard::pick_item(&it) }).hint("Enter"),
    ];
    let url = e.text.trim();
    if !e.image && (url.starts_with("http://") || url.starts_with("https://")) && !url.contains(char::is_whitespace) {
        let u = url.to_string();
        items.push(item("open_in_browser", t("открыть ссылку"), move || sys::spawn(&["xdg-open", &u])));
    }
    if e.image {
        let (l1, l2) = (line.clone(), line.clone());
        items.push(item("image", t("сохранить в «Изображения»"), move || crate::clipboard::save_image(&l1, false)));
        items.push(item("image", t("сделать обоями"), move || crate::clipboard::save_image(&l2, true)));
    }
    if !e.image {
        let text = e.text.clone();
        let pinned = crate::clipboard::is_pinned(&text);
        items.push(item("pushpin", if pinned { t("открепить") } else { t("закрепить") }, move || crate::clipboard::toggle_pin(&text)).hint("Ctrl+P"));
    }
    items.push(sep());
    if line.is_empty() {
        let text = e.text.clone();
        items.push(item("bin", t("убрать из закреплённого"), move || crate::clipboard::toggle_pin(&text)).danger());
    } else {
        items.push(item("bin", t("удалить"), move || crate::clipboard::remove_line(&line)).danger());
    }
    menu::open(items, anchor);
}

// ─── приложение в меню / an app in the menu ───

pub fn app(a: &amane::DesktopApp, anchor: Anchor) {
    let name = a.name().to_string();
    let exec = a.exec().to_string();
    let id = a.id().to_string();
    let n2 = name.clone();
    let fav = crate::launcher::is_fav(&id);
    let pinned = Mango::read().pinned.iter().any(|p| *p == id);
    let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
    let desktop = a.path().to_string_lossy().into_owned();
    let bin = crate::recent::exec_words(&exec).into_iter().next().unwrap_or_default();
    let mut items = vec![
        header(name.clone(), a.generic().or(a.description()).unwrap_or("").to_string()),
        item("play_arrow", t("открыть"), move || crate::launcher::launch_named(&n2)).hint("Enter"),
        sep(),
        item("pushpin", if fav { t("убрать из избранного") } else { t("добавить в избранное") }, move || crate::launcher::toggle_fav(&i1)).hint(t("СКМ")),
        item("pin", if pinned { t("открепить от панели") } else { t("закрепить на панели") }, move || mango::toggle_pin(&i2)),
        item("eye_off", if crate::launcher::is_hidden(&id) { t("вернуть в меню") } else { t("скрыть из меню") }, {
            let i4 = id.clone();
            move || crate::launcher::toggle_hidden(&i4)
        }),
        sep(),
        item("folder_open", t("расположение файлов"), {
            let (b, d) = (bin.clone(), desktop.clone());
            move || {
                crate::launcher::close();
                let (b, d) = (b.clone(), d.clone());
                bg(move || {
                    // где лежит программа, иначе — её .desktop / where the program lives, else its .desktop
                    let real = sys::sh(r#"b=$(command -v "$1" 2>/dev/null) && readlink -f "$b""#, &[&b]).out.trim().to_string();
                    let dir = if !real.is_empty() { real } else { d };
                    let dir = std::path::Path::new(&dir).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    // как в старом шелле — в Немо, а если его нет — в чём откроется / as in the old shell: in Nemo, or whatever opens it
                    crate::fm::open_folder(&dir);
                });
            }
        }),
        sub("copy", t("скопировать"), vec![
            copy_item(t("команда"), exec.clone()),
            copy_item(t("id приложения"), i3),
            copy_item(t("путь к .desktop"), desktop.clone()),
        ]),
    ];
    // действия из .desktop и недавние файлы — сразу под «открыть» / the .desktop actions and recent files right under "open"
    let mut at = 2;
    for extra in action_items(a, true).into_iter().chain(recent_item(a, true)) {
        items.insert(at, extra);
        at += 1;
    }
    // удаление — только через подменю-подтверждение: случайный клик ничего не удалит
    // uninstalling only through a confirming submenu: a stray click removes nothing
    let (idu, nmu) = (id.clone(), name.clone());
    items.push(sep());
    // «очистить данные…»: сначала показываем, какие папки нашлись, и только вторым кликом — в корзину
    // "clear data…": first show which folders were found, and only with a second click move them to the trash
    {
        let (idc, nmc, binc, anc) = (id.clone(), name.clone(), bin.clone(), anchor.clone());
        items.push(item("refresh", t("очистить данные…"), move || {
            let (idc, nmc, binc, anc) = (idc.clone(), nmc.clone(), binc.clone(), anc.clone());
            bg(move || clear_data_menu(&idc, &binc, &nmc, anc));
        }).danger());
    }
    items.push(sub("bin", t("удалить программу"), vec![
        header(t("Точно удалить?"), t("пакет найдётся сам: flatpak или pacman")),
        item("bin", format!("{}{name}", t("да, удалить ")), move || {
            crate::launcher::close();
            uninstall(&idu, &nmu);
        }).danger(),
    ]).danger());
    menu::open(items, anchor);
}

// удалить программу: flatpak или пакет pacman, которому принадлежит .desktop (через pkexec)
// uninstall a program: flatpak or the pacman package owning the .desktop (via pkexec)
fn uninstall(id: &str, name: &str) {
    let (id, name) = (id.to_string(), name.to_string());
    use crate::l10n::v;
    let msgs = [t("удалено").to_string(), v("не удалось удалить", "не удалось удалить. оно сопротивляется.").to_string(),
        v("не нашла, каким пакетом установлено", "не нашла, каким пакетом это поставлено. удали руками.").to_string(),
        v("удаление отменено", "удаление отменено. передумал{а}?").to_string()];
    bg(move || {
        sys::sh(r#"id="$1"; name="$2"
for d in "$HOME/.local/share/flatpak/exports/share/applications" /var/lib/flatpak/exports/share/applications; do
  [ -f "$d/$id.desktop" ] && { flatpak uninstall -y --noninteractive "$id" && notify-send -a prismshell "$name" "$3" || notify-send -a prismshell "$name" "$4"; exit; }; done
f=""; for d in "$HOME/.local/share/applications" /usr/share/applications; do [ -f "$d/$id.desktop" ] && f="$d/$id.desktop" && break; done
p=$(pacman -Qqo "$f" 2>/dev/null); [ -n "$p" ] || { notify-send -a prismshell "$name" "$5"; exit; }
pkexec pacman -Rns --noconfirm "$p" && notify-send -a prismshell "$name" "$3 ($p)" || notify-send -a prismshell "$name" "$6""#,
            &[&id, &name, &msgs[0], &msgs[1], &msgs[2], &msgs[3]]);
    });
}

// действия из .desktop («новое приватное окно» и т. п.) / the .desktop actions ("new private window" and so on)
fn action_items(a: &amane::DesktopApp, from_launcher: bool) -> Vec<Item> {
    a.actions().iter().map(|act| {
        let act = act.clone();
        item("play_arrow", act.name().to_string(), move || {
            if from_launcher {
                crate::launcher::close();
            }
            act.launch();
        })
    }).collect()
}

// «недавние файлы ▸»: что открывали этой программой (recently-used.xbel), клик — открыть ею же
// "recent files ▸": what was opened with this program (recently-used.xbel); a click opens it with the same program
fn recent_item(a: &amane::DesktopApp, from_launcher: bool) -> Option<Item> {
    let files = crate::recent::of(a, 8);
    if files.is_empty() {
        return None;
    }
    let exec = a.exec().to_string();
    let rows = files.into_iter().map(|r| {
        let exec = exec.clone();
        let folder = std::path::Path::new(&r.path).parent().and_then(|p| p.file_name()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        item("file", short(&r.name, 40), move || {
            if from_launcher {
                crate::launcher::close();
            }
            let args = crate::recent::command(&r, &exec);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            sys::spawn(&refs);
        }).hint(short(&folder, 18))
    }).collect();
    Some(sub("history", t("недавние файлы"), rows))
}

// ─── окна и приложения на панели / windows and apps on the bar ───

use crate::mango::{self, Client, Mango};

// действия над одним окном (меню окна из docs/dev/TODO-system.md, 1.1) / actions on one window (the window menu from docs/dev/TODO-system.md, 1.1)
fn window_actions(c: &Client) -> Vec<Item> {
    let id = c.id;
    let mut pages: Vec<menu::Chip> = Vec::new();
    for n in 1..=9 {
        pages.push(chip("", n.to_string(), c.tags.contains(&n), move || mango::dispatch(&format!("tagsilent,{n}"), Some(id))));
    }
    // самое частое — сразу, остальное — в «окно ▸», чтобы меню не вырастало выше экрана
    // the most common things right away, the rest in "window ▸", so the menu doesn't grow taller than the screen
    vec![
        item(if c.minimized { "open_in_browser" } else { "minimize" }, if c.minimized { t("развернуть") } else { t("свернуть") },
             { let m = c.minimized; move || if m { mango::focus(id) } else { mango::minimize(id) } }),
        item("fullscreen", t("на весь экран"), move || mango::dispatch("togglefullscreen", Some(id))).checked(c.fullscreen),
        sub("window", t("окно"), more_window_actions(c, pages)),
        sep(),
        item("close", t("закрыть окно"), move || mango::close(id)).danger(),
    ]
}

fn more_window_actions(c: &Client, pages: Vec<menu::Chip>) -> Vec<Item> {
    let id = c.id;
    let (title, appid, pid) = (c.title.clone(), c.appid.clone(), c.pid);
    let geom = format!("{},{} {}x{}", c.x, c.y, c.w, c.h);
    vec![
        item("open_in_full", t("развернуть на экран"), move || mango::dispatch("togglemaximizescreen", Some(id))).checked(c.maximized),
        item("l_float", t("плавающее"), move || mango::dispatch("togglefloating", Some(id))).checked(c.floating),
        item("pushpin", t("на всех страницах"), move || mango::dispatch("toggleglobal", Some(id))).checked(c.global),
        item("arrow_up", t("поверх всех"), move || mango::dispatch("toggleoverlay", Some(id))).checked(c.overlay),
        sep(),
        header(t("на страницу"), ""),
        Item::Row(pages),
        sep(),
        copy_item(t("заголовок"), title),
        copy_item("app_id", appid),
        copy_item("PID", pid.to_string()),
        sep(),
        item("image", t("снимок окна"), {
            let g = geom.clone();
            // меню успевает закрыться и не попадает в снимок / the menu has time to close and stays out of the shot
            move || sys::spawn(&["sh", "-c", "sleep 0.3; exec sh \"$0\" geom \"$1\"", &sys::script("screenshot.sh"), &g])
        }),
        item("videocam", t("записать окно"), move || crate::record(&format!("geom:{geom}"), None)),
        sub("star", t("запомнить для программы"), remember_items(c)),
    ]
}

// правила для всех окон программы (windowrule в конфиге mango): плавающее или в сетке, страница, без прозрачности; то, что
// можно, применяется и к этому окну сразу
// rules for all of a program's windows (windowrule in the mango config): floating or tiled, a page, no transparency; what can
// be is applied to this window right away
fn remember_items(c: &Client) -> Vec<Item> {
    let appid = c.appid.clone();
    if appid.is_empty() {
        return vec![header(t("у окна нет app_id"), t("запомнить не за что зацепиться"))];
    }
    let rules = crate::mangocfg::app_rules(&appid);
    let get = |k: &str| rules.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
    let (fl, tag, opaque) = (get("isfloating"), get("tags"), get("focused_opacity").is_some());
    let (id, floating) = (c.id, c.floating);
    let float_item = |label: &'static str, want: &'static str, now_ok: bool| {
        let (a, on) = (appid.clone(), fl.as_deref() == Some(want));
        item("l_float", t(label), move || {
            crate::mangocfg::set_app_rule(&a, "isfloating", if on { None } else { Some(format!("isfloating:{want}")) });
            if !on && !now_ok {
                mango::dispatch("togglefloating", Some(id));
            }
        }).checked(on)
    };
    let mut pages: Vec<menu::Chip> = Vec::new();
    for n in 1..=9 {
        let (a, on) = (appid.clone(), tag.as_deref() == Some(n.to_string().as_str()));
        pages.push(chip("", n.to_string(), on, move || {
            crate::mangocfg::set_app_rule(&a, "tags", if on { None } else { Some(format!("tags:{n}")) });
            if !on {
                mango::dispatch(&format!("tagsilent,{n}"), Some(id));
            }
        }));
    }
    let a3 = appid.clone();
    let mut items = vec![
        header(t("для всех окон программы"), t("правило окна в конфиге mango")),
        float_item("всегда плавающее", "1", floating),
        float_item("всегда в сетке", "0", !floating),
        item("eye", t("без прозрачности"), move || crate::mangocfg::set_app_rule(&a3, "focused_opacity",
            if opaque { None } else { Some(String::from("focused_opacity:1.0,unfocused_opacity:1.0")) })).checked(opaque),
        sep(),
        header(t("всегда на странице"), ""),
        Item::Row(pages),
    ];
    if !rules.is_empty() {
        let a4 = appid.clone();
        items.push(sep());
        items.push(item("refresh", t("забыть всё для программы"), move || crate::mangocfg::forget_app(&a4)));
    }
    items
}

// меню окна в фокусе по сочетанию — у самого окна / the focused window's menu by a shortcut, at the window itself
pub fn window_menu() {
    let m = Mango::read();
    let Some(c) = m.clients.iter().find(|c| c.focused).cloned() else {
        drop(m);
        crate::toast::show("window", t("нет окна в фокусе"), std::time::Duration::from_millis(1500));
        return;
    };
    let (ox, oy) = m.origins.get(&c.monitor).copied().unwrap_or((0, 0));
    drop(m);
    let (sw, sh) = crate::ui::screen();
    let left = ((c.x - ox) as f32 + c.w as f32 / 2.0 - 140.0).max(8.0);
    let bottom = sh - ((c.y - oy) as f32 + (c.h as f32 * 0.25).min(200.0));
    let mut items = vec![header(mango::app_name(&c.appid), short(&c.title, 44))];
    items.extend(window_actions(&c));
    menu::open(items, Anchor::BottomLeft { left, bottom, screen_w: sw });
}

// значок приложения на панели задач / an app icon on the taskbar
pub fn task_app(appid: &str, wins: &[Client], pinned: bool, from_right: f32) {
    let name = mango::app_name(appid);
    let sub_line = match wins.len() {
        0 => t("не запущено").to_string(),
        1 => short(&wins[0].title, 40),
        n => crate::l10n::count(n, "окно", "окна", "окон"),
    };
    let mut items = vec![header(name, sub_line)];
    if wins.len() > 1 {
        for c in wins {
            let mut acts = vec![item("open_in_browser", t("показать"), { let id = c.id; move || mango::focus(id) })];
            acts.extend(window_actions(c));
            items.push(sub(if c.focused { "check" } else { "" }, short(&c.title, 36), acts));
        }
        items.push(sep());
    }
    let a2 = appid.to_string();
    items.push(item("plus", t("новое окно"), move || launch_app(&a2)).hint(t("СКМ")));
    if let Some(app) = mango::app_for(appid) {
        items.extend(action_items(&app, false));
        items.extend(recent_item(&app, false));
    }
    if wins.len() == 1 {
        items.push(sep());
        items.extend(window_actions(&wins[0]).into_iter().filter(|i| !matches!(i, Item::Action { danger: true, .. } | Item::Sep)));
    }
    // звук приложения прямо тут / the app's sound right here
    if let Some(st) = mango::stream_for(appid) {
        let idx = st.index;
        items.push(sep());
        items.push(slider("music", st.volume, move |v| sound::set_stream_volume(idx, v)));
        items.push(item("vol_off", t("без звука"), move || sound::toggle_stream_mute(idx)).checked(st.muted));
    }
    items.push(sep());
    let a3 = appid.to_string();
    items.push(item("pin", if pinned { t("открепить от панели") } else { t("закрепить на панели") }, move || mango::toggle_pin(&a3)));
    if !wins.is_empty() {
        items.push(sep());
        let ids: Vec<i64> = wins.iter().map(|c| c.id).collect();
        items.push(item("close", if wins.len() > 1 { t("закрыть все окна") } else { t("закрыть окно") },
                        move || for i in &ids { mango::close(*i) }).danger());
        let pid = wins[0].pid;
        if pid > 0 {
            items.push(item("bin", t("завершить приложение"), move || mango::kill(pid)).danger());
        }
    }
    menu::open(items, Anchor::Bar { right: from_right });
}

pub fn launch_app(appid: &str) {
    if let Some(a) = mango::app_for(appid) {
        a.launch();
    }
}

// точка страницы / a page dot
pub fn page(monitor: &str, index: i64, from_right: f32) {
    let m = Mango::read();
    let here: Vec<Client> = m.clients.iter().filter(|c| c.monitor == monitor && c.tags.contains(&index)).cloned().collect();
    let focused = m.clients.iter().find(|c| c.focused).cloned();
    drop(m);
    let mut items = vec![
        header(format!("{} {index}", t("Страница")), if here.is_empty() { t("пусто").to_string() } else { crate::l10n::count(here.len(), "окно", "окна", "окон") }),
        item("open_in_browser", t("перейти"), move || mango::dispatch(&format!("view,{index}"), None)),
    ];
    if let Some(f) = focused {
        if !f.tags.contains(&index) {
            let id = f.id;
            items.push(item("arrow_right", format!("{}: {}", t("перенести сюда"), short(&f.title, 24)), move || mango::dispatch(&format!("tagsilent,{index}"), Some(id))));
        }
    }
    if !here.is_empty() {
        let wins: Vec<Item> = here.iter().map(|c| {
            let id = c.id;
            item("window", short(&c.title, 40), move || mango::focus(id))
        }).collect();
        items.push(sub("apps", t("окна на странице"), wins));
        items.push(sep());
        let ids: Vec<i64> = here.iter().map(|c| c.id).collect();
        items.push(item("close", t("закрыть все окна на странице"), move || for i in &ids { mango::close(*i) }).danger());
    }
    menu::open(items, Anchor::Bar { right: from_right });
}

// раскладка / the keyboard layout
fn layout_code_short(code: &str) -> String {
    match code {
        "us" | "gb" => String::from("EN"),
        c => c.to_uppercase(),
    }
}

pub fn layout(from_right: f32) {
    let cur = mango::short_layout(&Mango::read().layout);
    let codes = mango::layouts();
    let cur_i = codes.iter().position(|c| layout_code_short(c) == cur);
    let n = codes.len();
    let mut items = vec![header(t("Раскладка"), Mango::read().layout.clone())];
    for (i, c) in codes.iter().enumerate() {
        // переключить можно только «на следующую» — шагаем столько раз, сколько нужно
        // mango only switches "to the next one", so step as many times as needed
        let steps = cur_i.map(|ci| (i + n - ci) % n).unwrap_or(1);
        items.push(item("keyboard", layout_code_short(c), move || for _ in 0..steps { mango::next_layout() }).checked(Some(i) == cur_i));
    }
    items.push(sep());
    items.push(item("keyboard", t("следующая"), mango::next_layout));
    menu::open(items, Anchor::Bar { right: from_right });
}

// меню панели (ПКМ по пустому месту) — тот же набор, что в старом Bar.qml; то, что ещё не переехало, видно, но серое
// the bar menu (right-click on empty space): the same set as the old Bar.qml; what hasn't moved over yet is shown greyed out
pub fn bar_menu(from_right: f32) {
    menu::open(desk_items(), Anchor::Bar { right: from_right });
}

// prismshell: тот же набор — по ПКМ на пустом месте стола, у курсора (неко, 19.11) / the same set on a right-click on the empty
// desktop, at the cursor (neko, 19 Nov)
pub fn desktop_menu(anchor: Anchor) {
    menu::open(desk_items(), anchor);
}

fn desk_items() -> Vec<Item> {
    vec![
        item("apps", t("приложения"), crate::launcher::toggle),
        item("memory", t("Монитор системы"), crate::sysmon::toggle),
        item("videocam", t("записать экран"), || { let exe = crate::guard::exe(); crate::sys::spawn(&[&exe.to_string_lossy(), "ipc", "record", "full"]); }),
        item("videocam", t("записать область"), || { let exe = crate::guard::exe(); crate::sys::spawn(&[&exe.to_string_lossy(), "ipc", "record", "area"]); }),
        item("wallpaper", t("сменить обои"), crate::picker::toggle),
        item("dashboard", t("виджеты (правка)"), crate::desk::toggle_edit).hint("Ctrl+Super+F"),
        item("settings", t("настройки"), || crate::settings::open(None)),
        sep(),
        item("lock", t("Заблокировать"), crate::lock::lock),
        item("refresh", t("перезапустить шелл"), || {
            // тот же перезапуск, что у Super+Ctrl+R: через сторожа, полным путём (у mango ~/.local/bin нет в PATH)
            // the same restart as Super+Ctrl+R: through the guard, by the full path (mango has no ~/.local/bin in PATH)
            crate::guard::restart();
        }),
    ]
}

fn clear_data_menu(id: &str, bin: &str, name: &str, anchor: Anchor) {
    let sc = sys::script("app-data.sh");
    let out = sys::run(&["sh", &sc, "list", id, bin, name]).out;
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs: Vec<String> = out.lines().filter(|l| !l.is_empty()).map(String::from).collect();
    let items = if dirs.is_empty() {
        vec![item("close", crate::l10n::v("данных приложения не нашлось", "данных приложения не нашлось. оно за собой не мусорит."), || {}).enabled(false)]
    } else {
        let mut v: Vec<Item> = dirs.iter().map(|d| item("folder_open", d.replacen(&home, "~", 1), || {}).enabled(false)).collect();
        let (id, bin, name, n) = (id.to_string(), bin.to_string(), name.to_string(), dirs.len());
        v.push(sep());
        v.push(item("bin", format!("{}{n}", t("в корзину: ")), move || {
            sys::spawn(&["sh", &sys::script("app-data.sh"), "trash", &id, &bin, &name, t("перенесено в корзину, папок:")]);
        }).danger());
        v.push(item("close", t("отмена"), || {}));
        v
    };
    menu::open(items, anchor);
}
