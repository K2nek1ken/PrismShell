// быстрые настройки и менеджеры (окошко из панели, barpop.rs; те же страницы — в отдельных окнах, apps.rs).
// Концепция старого QuickSettings.qml. Всплывашка — только главное (docs/dev/DESIGN.md, раздел 7): заряд и профиль, сеть и выбор
// сети, громкость и устройство; подробности (адреса, скорости, износ, частоты) — в окне той же страницы. Пустые разделы во
// всплывашке не рисуются, одно и то же не повторяется в заголовке и в строке. Высота окошка — по содержимому
// quick settings and the managers (the bar popup, barpop.rs; the same pages in their own windows, apps.rs).
// The old QuickSettings.qml concept. The popup holds only the main things (docs/dev/DESIGN.md, section 7): the charge and profile, the
// network and picking one, the volume and device; the details (addresses, speeds, wear, bands) are in the same page's window.
// Empty sections aren't drawn in the popup, nothing is repeated in the heading and the row. The popup height fits the content

use std::cell::RefCell;

use amane::{
    Audio, Brightness, Button, Center, Column, Padding, Parent, Pointer, Rectangle, Row,
    ScrollArea, Service, TextInput, Widget, children,
};

use crate::bt::{self, Bt};
use crate::kit::{
    DGAP, Line, Page, card, chip, empty_card, icon_btn, kv, page_head, round_btn, section,
    signal_bars, switch_row, text_btn, wrap_label,
};
use crate::l10n::t;
use crate::net::{self, Net};
use crate::notif::NotifUi;
use crate::power::{self, Power};
use crate::sound::{self, Sound};
use crate::state::{Hover, Pop, Ui};
use crate::sys;
use crate::theme::Theme;
use crate::ui::{gap, icon, label, volume_icon};

// закрыли окошко — сбросить открытые формы и сведения / the popup closed: reset open forms and details
pub fn closed() {
    {
        let mut ui = Ui::write();
        ui.wifi_adding = false;
    }
    net::cancel_password();
    net::close_info();
    bt::close_info();
}

// ─── дата по-русски и по-английски (chrono без локалей) / the date in Russian and English (chrono has no locales) ───
pub fn date_line() -> String {
    use chrono::Datelike;
    let now = chrono::Local::now();
    let wd = now.weekday().num_days_from_monday() as usize;
    let m = now.month0() as usize;
    let en = crate::l10n::english();
    let days_ru = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
    let days_en = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let months_ru = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
    let months_en = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    if en {
        format!("{}, {} {}", days_en[wd], months_en[m], now.day())
    } else {
        format!("{}, {} {}", days_ru[wd], now.day(), months_ru[m])
    }
}


pub fn set_volume(v: u8) {
    if Audio::read().muted() {
        Audio::toggle_mute();
    }
    Audio::set_volume(v);
}


// кнопка «открыть окном» для заголовка (во всплывашке) / the "open as a window" button for the heading (in a popup)
fn window_btn(th: &Theme, hov: &Hover) -> Option<Box<dyn Widget>> {
    crate::apps::popup_app().map(|app| Box::new(icon_btn(th, hov, "page-window", "open_in_full", false, move || crate::apps::open(app))) as Box<dyn Widget>)
}

// ═══ главная страница (клик по часам) / the main page (a clock click) ═══

// ─── быстрые настройки по образцу KDE (фото неко, 14.11) ───
// Сверху — заголовок и три кнопки (порядок плиток, настройки, питание). Ползунки M3E: яркость и громкость, у громкости справа —
// кнопка вывода звука. Дальше — две крупные плитки (Wi-Fi и Bluetooth): включено — светлые, круг со значком переключает,
// остальное открывает менеджер. Под ними — ряд круглых переключателей без подписей (по четыре), средние тёмные плитки со
// значком и двумя строками (профиль питания, VPN, звук) и снова круглые кнопки (скриншот, запись). Состав и порядок — «Панель
// и меню → Быстрые настройки»; куда встаёт плитка — решает её смысл. Прежний вид — в истории (до 14.11)
// ─── quick settings after KDE (neko's photo, 14 Nov) ───
// On top, the heading and three buttons (the tile order, the settings, power). M3E sliders: brightness and volume, the volume
// with the sound output button on its right. Then two big tiles (Wi-Fi and Bluetooth): light when on, the icon circle toggles,
// the rest opens the manager. Under them, a row of round toggles without captions (four to a row), medium dark tiles with an
// icon and two lines (the power profile, VPN, sound) and round buttons again (a screenshot, a recording). What's shown and the
// order are in "Bar and menus → Quick settings"; where a tile goes comes from what it is. The old look is in the history
// (before 14 Nov)
// Wi-Fi и Bluetooth — на панели, в быстрых настройках их больше нет (неко, 14.12) / Wi-Fi and Bluetooth live on the bar, not in
// quick settings any more (neko, 14 Dec)
// питание, вывод звука, скриншот и VPN убраны из плиток (неко, 15.12): у них свои места — менеджер питания, звук, сочетания,
// менеджер VPN; быстрые настройки остаются нормального размера / power, sound output, screenshot and VPN left the tiles (neko,
// 15 Dec): they have their own places, and quick settings stay a normal size
pub const QS_TILES: [&str; 7] = ["dnd", "caf", "particles", "accent", "rec", "mic", "clip"];
pub const QS_HIDDEN: [&str; 1] = ["clip"];

pub fn qs_tiles(th: &Theme) -> Vec<String> {
    let read = |k: &str| -> Option<Vec<String>> {
        th.settings.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
    };
    let mut order: Vec<String> = read("qsTiles").filter(|l| !l.is_empty()).unwrap_or_else(|| QS_TILES.iter().map(|s| s.to_string()).collect());
    order.retain(|k| QS_TILES.contains(&k.as_str()));
    for k in QS_TILES {
        if !order.iter().any(|x| x == k) {
            order.push(k.to_string());
        }
    }
    let hidden = read("qsTilesHidden").unwrap_or_else(|| QS_HIDDEN.iter().map(|s| s.to_string()).collect());
    order.into_iter().filter(|k| !hidden.contains(k)).collect()
}

pub fn tile_name(k: &str) -> &'static str {
    match k {
        "dnd" => t("Не беспокоить"),
        "wifi" => "Wi-Fi",
        "bt" => "Bluetooth",
        "vpn" => "VPN",
        "audio" => t("Вывод звука"),
        "caf" => t("Не гасить"),
        "mic" => t("Микрофон"),
        "particles" => t("Частицы"),
        "accent" => t("Цвета"),
        "power" => t("Профиль питания"),
        "shot" => t("Скриншот"),
        "rec" => t("Запись экрана"),
        _ => t("Буфер"),
    }
}

// ползунок M3E — общий для всего шелла (parts::m3e_slider) / the M3E slider, shared by the whole shell (parts::m3e_slider)
#[allow(clippy::too_many_arguments)]
fn m3_slider(th: &Theme, id: &'static str, glyph: &str, value: f32, w: f32, h: f32, muted: bool, set: impl Fn(u8) + Clone + 'static,
             icon_click: Option<Box<dyn Fn()>>) -> Rectangle {
    crate::parts::m3e_slider(th, id, glyph, value, w, h, muted, set, icon_click)
}

// плитка быстрых настроек в стиле настроек (неко, 14.12: «быстрые настройки выделяются из всех стилей, очень маленькие»):
// круг со значком (включено — акцент), название и состояние; под курсором светлеет, включение перетекает цветом. Левый щелчок
// — главное действие, правый — подробности (менеджер), если есть
// a quick settings tile in the settings' style (neko, 14 Dec: "quick settings stand out from every style, they're tiny"): an
// icon circle (on: the accent), the name and the state; it lightens under the cursor, switching on flows in colour. A left
// click is the main action, a right one opens the details (the manager) when there are any
#[allow(clippy::too_many_arguments)]
fn qs_tile(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, title: &str, sub: &str, on: bool, w: f32, h: f32,
           click: impl Fn() + 'static, right: Option<Box<dyn Fn()>>) -> Rectangle {
    let k = crate::motion::morph_soft(crate::ui::id(format!("{id}-on")), on).clamp(0.0, 1.0);
    let lit = crate::motion::morph_soft(crate::ui::id(format!("{id}-lit")), hov.is(id)).clamp(0.0, 1.0);
    let mix = crate::parts::mix_color;
    let rest = mix(th.surface.c(), th.text.c(), 0.07 * lit);
    let bg = mix(rest, th.accent.c(), 0.16 * k);
    let d = (h * 0.6).round();
    let circle = mix(th.tonal(), th.accent.c(), k);
    let ink = mix(th.accent.c(), th.on_accent.c(), k);
    let text_w = w - 14.0 - d - 12.0 - 12.0;
    crate::motion::pressable(Rectangle::new().width(w).height(h).radius((h * 0.34).round()).fill(bg).cursor(Pointer)
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |b| match (b, &right) {
            (Button::Right, Some(f)) => f(),
            _ => click(),
        })
        .child(Row::new(children![
            Rectangle::new().width(d).height(d).radius(amane::Full).fill(circle).align_child(Center, Center).child(icon(glyph, (d * 0.42).round(), ink)),
            gap(12.0, 1.0),
            Column::new(children![
                label(title.to_string(), 14.0, th.text.c()).weight(amane::Weight::Bold).elide(),
                label(sub.to_string(), 12.0, th.text_dim.c()).elide(),
            ]).width(text_w).gap(2.0),
        ]).align(Center)), id)
}

fn on_off(on: bool) -> &'static str {
    if on { t("вкл") } else { t("выкл") }
}

pub fn main_page(th: &Theme, w: f32) -> Page {
    let hov = Hover::read();
    let mut pg = Page::new();
    let inner = w - 2.0 * crate::kit::DPAD;

    // заголовок как у страниц настроек: крупно и спокойно, под ним дата; справа — порядок плиток, настройки, питание
    // the heading like the settings pages': big and calm, the date under it; on the right the tile order, settings, power
    let head_h = 58.0;
    pg.add(Row::new(children![
        Rectangle::new().width(Parent).height(head_h).align_child(amane::Start, Center).child(Column::new(children![
            crate::ui::heading(t("Быстрые настройки"), 24.0, th.text.c()).elide(),
            label(date_line(), 13.0, th.text_dim.c()).elide(),
        ]).gap(2.0)),
        icon_btn(th, &hov, "qs-edit", "edit", false, || crate::settings::open(Some(crate::settings::Section::Bar))),
        gap(8.0, 1.0),
        icon_btn(th, &hov, "qs-settings", "settings", false, || crate::settings::open(None)),
        gap(8.0, 1.0),
        icon_btn(th, &hov, "qs-power", "power", false, crate::powermenu::toggle),
    ]).width(Parent).height(head_h).align(Center), head_h);

    // ползунки крупнее — как ползунки настроек / bigger sliders, like the settings' ones
    let sh = 48.0;
    {
        let b = Brightness::read();
        if b.present() {
            let v = b.percent() as f32 / 100.0;
            drop(b);
            pg.add(m3_slider(th, "qs-sl-sun", "sun", v, inner, sh, false, |v| Brightness::set(v.max(1)), None), sh);
        }
    }
    let (mic_name, mic_muted) = {
        let s = Sound::read();
        s.sources.iter().find(|d| d.name == s.default_source).map(|d| (d.name.clone(), d.muted)).unwrap_or_default()
    };
    {
        let a = Audio::read();
        let (vol, muted) = (a.volume(), a.muted());
        drop(a);
        let ow = sh;
        let out = Rectangle::new().width(ow).height(sh).radius(amane::Full)
            .fill(if hov.is("qs-out") { th.tonal_hi() } else { th.surface.c() }).cursor(Pointer).align_child(Center, Center)
            .on_hover(|inside| Hover::set("qs-out", inside))
            .on_click(|_| crate::barpop::switch(Pop::Audio))
            .child(icon("headphones", 16.0, th.text.c()));
        pg.add(Row::new(children![
            m3_slider(th, "qs-sl-vol", volume_icon(vol, muted), if muted { 0.0 } else { vol as f32 / 100.0 }, inner - ow - 8.0, sh, muted, set_volume,
                      Some(Box::new(|| Audio::toggle_mute()))),
            gap(8.0, 1.0),
            out,
        ]).height(sh).align(Center), sh);
    }

    // плитки — две в ряд, все одного вида; Wi-Fi и Bluetooth здесь больше нет — они на панели (неко, 14.12)
    // tiles two to a row, all of one kind; Wi-Fi and Bluetooth aren't here any more, they're on the bar (neko, 14 Dec)
    let tile_h = 68.0;
    let half = ((inner - 8.0) / 2.0).floor();
    let mut keys: Vec<String> = Vec::new();
    for key in qs_tiles(th) {
        let keep = match key.as_str() {
            "vpn" => th.b("vpnEnabled", true) && !crate::vpn::groups(&crate::vpn::Vpn::read().st).is_empty(),
            "mic" => !mic_name.is_empty(),
            _ => true,
        };
        if keep {
            keys.push(key);
        }
    }
    let make = |key: &str, tw: f32| -> Rectangle {
        match key {
            "dnd" => {
                let dnd = NotifUi::read().dnd;
                qs_tile(th, &hov, "qs-s-dnd", if dnd { "bell_off" } else { "bell" }, t("Не беспокоить"), on_off(dnd), dnd, tw, tile_h,
                        crate::notif::toggle_dnd, Some(Box::new(|| crate::barpop::switch(Pop::Notifs))))
            }
            "caf" => {
                let on = crate::idle::caffeine_on();
                qs_tile(th, &hov, "qs-s-caf", if on { "eye" } else { "moon" }, t("Не гасить"), if on { t("экран не гаснет") } else { t("выкл") }, on, tw, tile_h,
                        crate::idle::toggle_caffeine, Some(Box::new(|| crate::objects::caffeine(crate::barpop::pointer_anchor()))))
            }
            "mic" => {
                let n1 = mic_name.clone();
                qs_tile(th, &hov, "qs-s-mic", if mic_muted { "mic_off" } else { "mic" }, t("Микрофон"), if mic_muted { t("выключен") } else { t("слушает") }, !mic_muted, tw, tile_h,
                        move || sound::toggle_source_mute(&n1), Some(Box::new(|| crate::barpop::switch(Pop::Audio))))
            }
            "particles" => {
                let cur = crate::particles::kind_name();
                let on = cur != "off";
                qs_tile(th, &hov, "qs-s-parts", "sparkle", t("Снег"), if on { t("идёт") } else { t("выкл") }, on, tw, tile_h,
                        move || crate::particles::set_kind(if on { "off" } else { "snow" }), None)
            }
            "accent" => {
                let cur = crate::palette::accent_mode();
                let next = match cur.as_str() { "adaptive" => "mono", _ => "adaptive" };
                let name = match cur.as_str() { "adaptive" => t("от обоев"), _ => t("монохром") };
                qs_tile(th, &hov, "qs-s-accent", "palette", t("Цвета"), name, cur == "adaptive", tw, tile_h, move || crate::palette::set_accent(next), None)
            }
            "power" => {
                let pw = Power::read();
                let (_, profile) = power::profiles_now(&pw);
                drop(pw);
                let (present, pct, _, _) = power::battery_now();
                let name = if profile.is_empty() { t("нет профилей").to_string() } else { power::profile_title(&profile) };
                let sub = if present { format!("{name} · {pct}%") } else { name };
                qs_tile(th, &hov, "qs-m-power", "bolt", t("Питание"), &sub, false, tw, tile_h, || crate::barpop::switch(Pop::Battery), None)
            }
            "vpn" => {
                let (on, sub) = crate::vpnui::short();
                qs_tile(th, &hov, "qs-m-vpn", "vpn", "VPN", &sub, on, tw, tile_h, crate::vpn::toggle, Some(Box::new(|| crate::barpop::switch(Pop::Vpn))))
            }
            "audio" => {
                let sub = {
                    let snd = Sound::read();
                    let l = sound::sink_label(&snd);
                    if l.is_empty() { t("нет").to_string() } else { l }
                };
                qs_tile(th, &hov, "qs-m-audio", "headphones", t("Вывод звука"), &sub, false, tw, tile_h, || crate::barpop::switch(Pop::Audio), None)
            }
            "shot" => qs_tile(th, &hov, "qs-s-shot", "image", t("Скриншот"), t("область"), false, tw, tile_h,
                              || { crate::barpop::close(); sys::spawn(&["sh", "-c", "sleep 0.35; exec sh \"$0\" area", &sys::script("screenshot.sh")]); }, None),
            "rec" => {
                let on = recording();
                qs_tile(th, &hov, "qs-s-rec", "videocam", t("Запись экрана"), if on { t("идёт — нажми, чтобы остановить") } else { t("область") }, on, tw, tile_h,
                        || { crate::barpop::close(); crate::record("area", None); }, None)
            }
            _ => qs_tile(th, &hov, "qs-s-clip", "clipboard", t("Буфер"), t("история"), false, tw, tile_h,
                         || { crate::barpop::close(); crate::clipboard::toggle(); }, None),
        }
    };
    for chunk in keys.chunks(2) {
        let row: Vec<Box<dyn Widget>> = if chunk.len() == 2 {
            vec![Box::new(make(&chunk[0], half)), Box::new(make(&chunk[1], half))]
        } else {
            vec![Box::new(make(&chunk[0], inner))]
        };
        pg.add(Row::new(row).gap(8.0).height(tile_h), tile_h);
    }
    pg
}


// ═══ звук / sound ═══

// идёт ли запись экрана — раз в секунду в фоне, а не процессом на каждом кадре: pgrep на кадр стоил ~13 мс, и окошко
// быстрых настроек выезжало рывками (замер неко, 16.12: view 13–15 мс у barpop)
// whether the screen is being recorded: once a second in the background, not a process every frame: a pgrep per frame cost
// ~13 ms, and the quick settings slid out in jerks (neko's profile, 16 Dec: view 13–15 ms for barpop)
fn recording() -> bool {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    static ON: AtomicBool = AtomicBool::new(false);
    static AT: AtomicU64 = AtomicU64::new(0);
    static BUSY: AtomicBool = AtomicBool::new(false);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    if now.saturating_sub(AT.load(Ordering::Relaxed)) > 1000 && !BUSY.swap(true, Ordering::Relaxed) {
        AT.store(now, Ordering::Relaxed);
        sys::bg(|| {
            let on = sys::run(&["pgrep", "-x", "wf-recorder"]).ok;
            if ON.swap(on, Ordering::Relaxed) != on {
                crate::theme::touch();
            }
            BUSY.store(false, Ordering::Relaxed);
        });
    }
    ON.load(Ordering::Relaxed)
}

pub fn audio_page(th: &Theme, w: f32) -> Page {
    let hov = Hover::read();
    let inner = w - 2.0 * crate::kit::DPAD;
    let (vol, muted) = {
        let a = Audio::read();
        (a.volume(), a.muted())
    };
    let s = Sound::read();
    let mut pg = Page::new();
    let mut btns = Vec::new();
    if let Some(b) = window_btn(th, &hov) {
        btns.push(b);
    }
    // какое устройство выбрано, видно по галочке в списке — в заголовке его не повторяем
    // which device is chosen shows by the check in the list, so the heading doesn't repeat it
    let in_popup = crate::apps::popup_app().is_some();
    pg.add(page_head(th, t("Звук"), "", btns, None), 32.0);

    // вывод: громкость и устройства / output: the volume and devices
    pg.add(section(th, t("вывод"), None), 22.0);
    // громкость — главное действие: большой ползунок (неко, 12.11) / the volume is the main action: a big slider (neko, 12 Nov)
    const BIG: f32 = 44.0;
    let big_row = |s: Rectangle| -> (Box<dyn Widget>, f32) {
        (Box::new(Rectangle::new().width(inner).height(BIG + 16.0).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
            .align_child(amane::Start, Center).child(s)), BIG + 16.0)
    };
    let mut rows: Vec<(Box<dyn Widget>, f32)> = vec![big_row(crate::kit::big_slider(th, volume_icon(vol, muted),
        if muted { 0.0 } else { vol as f32 / 100.0 }, inner - 16.0, BIG, muted, set_volume, Some(Box::new(|| Audio::toggle_mute()))))];
    for d in &s.sinks {
        let name = d.name.clone();
        let (d2, cur) = (d.clone(), d.name == s.default_sink);
        let id = crate::ui::id(format!("sink-{}", d.name));
        let glyph = if d.label.to_lowercase().contains("hdmi") || d.label.to_lowercase().contains("displayport") { "tv" } else { "headphones" };
        rows.push((Box::new(Line::new(glyph, d.label.clone()).active(cur).quiet(!cur)
            .build(th, &hov, id, inner, move |b| match b {
                Button::Right => crate::objects::sink(&d2, cur, crate::barpop::pointer_anchor()),
                _ => sound::use_sink(&name),
            })), crate::kit::ROW));
    }
    let (c, h) = card(th, inner, rows);
    pg.add(c, h);

    // микрофон / the microphone
    if !s.sources.is_empty() {
        pg.add(section(th, t("микрофон"), None), 22.0);
        let mut rows: Vec<(Box<dyn Widget>, f32)> = Vec::new();
        if let Some(src) = s.sources.iter().find(|d| d.name == s.default_source) {
            let (n1, n2) = (src.name.clone(), src.name.clone());
            rows.push(big_row(crate::kit::big_slider(th, if src.muted { "mic_off" } else { "mic" }, src.volume as f32 / 100.0, inner - 16.0, BIG,
                src.muted, move |v| sound::set_source_volume(&n1, v), Some(Box::new(move || sound::toggle_source_mute(&n2))))));
        }
        for d in &s.sources {
            let name = d.name.clone();
            let cur = d.name == s.default_source;
            let id = crate::ui::id(format!("src-{}", d.name));
            rows.push((Box::new(Line::new("mic", d.label.clone()).active(cur).quiet(!cur)
                .build(th, &hov, id, inner, move |_| sound::use_source(&name))), crate::kit::ROW));
        }
        let (c, h) = card(th, inner, rows);
        pg.add(c, h);
    }

    // приложения: громкость каждого; во всплывашке пустой раздел не рисуем вовсе / apps: each one's volume; in the popup an
    // empty section isn't drawn at all
    if in_popup && s.streams.is_empty() {
        return pg;
    }
    pg.add(section(th, &format!("{}{}", t("приложения"), if s.streams.is_empty() { String::new() } else { format!(" · {}", s.streams.len()) }), None), 22.0);
    if s.streams.is_empty() {
        pg.add(empty_card(th, inner, "music", t("сейчас ничего не играет")), 56.0);
    } else {
        let mut rows: Vec<(Box<dyn Widget>, f32)> = Vec::new();
        for st in &s.streams {
            let idx = st.index;
            let pic = crate::tray::find_icon_cached(&st.icon);
            let st2 = st.clone();
            let head = Row::new(children![
                Rectangle::new().width(Parent).height(16.0).align_child(amane::Start, Center)
                    .child(label(st.label.clone(), 11.0, th.text.c()).elide()),
            ]).width(Parent);
            let pic_w: Box<dyn Widget> = match pic {
                Some(f) => Box::new(Rectangle::new().width(28.0).height(28.0).align_child(Center, Center)
                    .child(Rectangle::new().width(20.0).height(20.0).fill(amane::Image::contain(f)))),
                None => Box::new(Rectangle::new().width(28.0).height(28.0).radius(8.0).fill(th.tonal()).align_child(Center, Center)
                    .child(icon("music", 11.0, th.accent.c()))),
            };
            // приложение: значок и имя, под ними ползунок того же вида, только ниже / an app: its icon and name, under them a
            // slider of the same look, only lower
            // той же высоты, что главный ползунок (неко, 15.12: «ползунки приложений значительно меньше основных»)
            // the same height as the main slider (neko, 15 Dec: "the app sliders are much smaller than the main ones")
            const APP: f32 = BIG;
            let row = Rectangle::new().width(inner).height(APP + 44.0).padding(Padding { top: 8.0, right: 8.0, bottom: 8.0, left: 8.0 })
                .child(Column::new(children![
                    Row::new(children![
                        Rectangle::new().width(28.0).height(26.0).align_child(Center, Center).cursor(amane::Pointer)
                            .on_click(move |b| match b {
                                Button::Right => crate::objects::stream(&st2, crate::barpop::pointer_anchor()),
                                _ => sound::toggle_stream_mute(idx),
                            }).child(Row::new(vec![pic_w])),
                        gap(8.0, 1.0),
                        head,
                    ]).width(Parent).height(26.0).align(Center),
                    crate::kit::big_slider(th, if st.muted { "vol_off" } else { "vol_up" }, st.volume as f32 / 100.0, inner - 16.0, APP, st.muted,
                        move |v| sound::set_stream_volume(idx, v), Some(Box::new(move || sound::toggle_stream_mute(idx)))),
                ]).gap(2.0).width(Parent));
            rows.push((Box::new(row), APP + 44.0));
        }
        let (c, h) = card(th, inner, rows);
        pg.add(c, h);
    }
    pg
}

pub fn audio(th: &Theme, w: f32, h: f32) -> Rectangle {
    audio_page(th, w).finish("audio-page", w, h)
}

// ═══ батарея и питание / the battery and power ═══

thread_local! {
    // фигура заряда: (состояние сейчас, прошлое, когда сменилось) и начало вращения / the charge shape: (the state now, the
    // previous one, when it changed) and the start of the turning
    static BADGE: std::cell::Cell<(u8, u8, Option<std::time::Instant>)> = const { std::cell::Cell::new((u8::MAX, u8::MAX, None)) };
}

pub fn battery_page(th: &Theme, w: f32) -> Page {
    let hov = Hover::read();
    let inner = w - 2.0 * crate::kit::DPAD;
    // редизайн 13.11 (неко: «самый непроработанный… мало действий, и они крупные, в отличие от остальных менеджеров») — на тех
    // же приёмах, что остальные мини-менеджеры, ширина та же:
    // 1. карточка с зарядом: фигура заряда со своими переходами, что происходит, сколько осталось и подробности, проценты крупно;
    // 2. профиль — связанная группа из трёх кнопок со значками (без TLP — те же кнопки, неживые, и как поставить);
    // 3. яркость — большой ползунок, как у звука;
    // 4. «гасить экран» и «блокировать» — строки: надпись слева, маленькая группа справа;
    // 5. «не гасить» — плавающая кнопка в углу, как выключатели других менеджеров (ПКМ — меню на время).
    // Кнопок выключения нет: это меню питания (Super+Space, ПКМ по значку батареи). Прежний вид — rollback/power-2026-11-13/
    // the redesign of 13 Nov (neko: "the least worked-out… few actions and they're big, unlike the other managers"), on the same
    // tricks as the other mini-managers, at the same width:
    // 1. the charge card: the charge shape with its transitions, what's happening, how long is left and the details, the
    //    percent big;
    // 2. the profile: a connected group of three buttons with icons (no TLP: the same buttons, lifeless, and how to install it);
    // 3. the brightness: a big slider like the sound's;
    // 4. "dim the screen" and "lock": rows with the label on the left and a small group on the right;
    // 5. "keep awake": the floating button in the corner, like the other managers' switches (a right click: the timed menu).
    // No power-off buttons: that's the power menu. The old look is in rollback/power-2026-11-13/
    let pw = Power::read();
    let (present, pct, charging, full) = power::battery_now();
    let (profiles, profile) = power::profiles_now(&pw);
    let (det, state) = (pw.details.clone(), power::state_text(&pw, present, charging, full));
    drop(pw);
    let mut pg = Page::new();
    let mut btns = Vec::new();
    if let Some(b) = window_btn(th, &hov) {
        btns.push(b);
    }
    pg.add(page_head(th, if present { t("Батарея") } else { t("Питание") }, "", btns, None), 32.0);
    let low = present && pct <= 15 && !charging;

    // 1. карточка заряда / the charge card
    {
        let d = crate::kit::HERO_SHAPE;
        let (state_short, state_rest) = match state.split_once(" · ") {
            Some((a, b)) => (a.to_string(), b.to_string()),
            None => (state.clone(), String::new()),
        };
        let kind: u8 = if !present { 0 } else if low { 1 } else if full { 2 } else if charging { 3 } else { 4 };
        // печенька-12 (от батареи, от сети, заряжена) и мягкий взрыв (заряжается) — спокойствие; мало — своя фигура (неко):
        // скруглённый треугольник M3, знак «внимание», тревожным цветом
        // cookie-12 (on battery, on mains, full) and the soft burst (charging) mean calm; low gets its own shape (neko): the M3
        // rounded triangle, the "attention" sign, in the alarm colour
        let look = |k: u8| match k {
            1 => (crate::shapes::M3::Triangle, th.danger),
            3 => (crate::shapes::M3::SoftBurst, th.on_accent),
            _ => (crate::shapes::M3::Cookie12, th.on_accent),
        };
        // переход между состояниями (неко: «заряжается» → «от сети»): старая фигура стягивается в круг, из круга раскрывается
        // новая, цвет перетекает; 450 мс / a change of state (neko: "charging" → "on mains"): the old shape pulls into a circle,
        // the new one opens out of it, the colour flows; 450 ms
        let (from, u) = BADGE.with(|c| {
            let (mut cur, mut prev, mut at) = c.get();
            if cur != kind {
                (prev, cur, at) = (if cur == u8::MAX { kind } else { cur }, kind, Some(std::time::Instant::now()));
            }
            let u = at.map(|a| (a.elapsed().as_secs_f32() / 0.45).min(1.0)).unwrap_or(1.0);
            if u >= 1.0 {
                at = None;
            } else {
                amane::request_frame();
            }
            c.set((cur, prev, at));
            (prev, if crate::motion::reduced() { 1.0 } else { u })
        });
        // для снимков: PRISM_DEMO_BADGE="4:0.3" — переход из состояния 4 (от батареи) замирает на ходе 0.3
        // for screenshots: PRISM_DEMO_BADGE="4:0.3" freezes the change from state 4 (on battery) at progress 0.3
        let (from, u) = std::env::var("PRISM_DEMO_BADGE").ok()
            .and_then(|s| { let (a, b) = s.split_once(':')?; Some((a.parse::<u8>().ok()?, b.parse::<f32>().ok()?)) })
            .unwrap_or((from, u));
        let (shape, _) = look(if u < 0.5 { from } else { kind });
        let to_circle = if u < 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
        let (fa, fb) = (look(from).1, look(kind).1);
        let e = u * u * (3.0 - 2.0 * u);
        let mixc = |x: u8, y: u8, k: f32| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
        let fill = amane::Color::rgba(mixc(fa.0, fb.0, e), mixc(fa.1, fb.1, e), mixc(fa.2, fb.2, e), 255);
        // значок в фигуре: заряжается — молния, без батареи — вилка, мало — тревога, иначе — батарея
        // the icon in the shape: charging a bolt, no battery a plug, low an alert, otherwise a battery
        let glyph = if !present { "plug" } else if charging { "bolt" } else if low { "battery_alert" } else if full { "battery_full" } else { "battery_3" };
        // тревога при низком заряде: плашка и текст карточки — в тонах тревожного цвета палитры, перетекают вместе с фигурой;
        // треугольник не крутится — тревога не суетится
        // the alarm at a low charge: the card's plate and text take the palette's alarm tones and flow along with the shape;
        // the triangle doesn't turn: an alarm doesn't fuss
        let alarm = match (from == 1, kind == 1) { (false, true) => e, (true, false) => 1.0 - e, (true, true) => 1.0, _ => 0.0 };
        let blend = |a: amane::Color, b: amane::Color| amane::Color::rgba(mixc(a.red(), b.red(), alarm), mixc(a.green(), b.green(), alarm), mixc(a.blue(), b.blue(), alarm), 255);
        let plate = blend(th.accent.c(), crate::theme::tone_of(th.danger, 0.86, 0.7));
        let ink = blend(th.on_accent.c(), crate::theme::tone_of(th.danger, 0.26, 0.8));
        let soft = blend(th.on_accent.a(0.7), crate::theme::tone_of(th.danger, 0.40, 0.6));
        let glyph_c = if low { crate::theme::tone_of(th.danger, 0.95, 0.4) } else { th.accent.c() };
        // в треугольник фигура плавно доворачивается до вертикали за время перехода, а не встаёт рывком в конце (угол вращения
        // кратчайшим путём к 0) / into the triangle the shape turns smoothly upright during the change instead of snapping at the
        // end (the turn angle takes the shortest way to 0)
        let turn = if kind == 1 {
            let s = crate::kit::spin(th);
            let s = if s > 180.0 { s - 360.0 } else { s };
            s * (1.0 - e)
        } else {
            crate::kit::spin(th)
        };
        let cookie = Rectangle::new().width(d).height(d).child(amane::Stack::new(children![
            amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
                crate::iconshape::toward_circle_turned(shape, d / 2.0, d / 2.0, d / 2.0, to_circle * 0.8, turn), fill))]),
            Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, 26.0, glyph_c)),
        ]));
        // при низком заряде — прямо об этом, «от батареи» тогда ясно и так / at a low charge say so plainly; "on battery" is
        // obvious then anyway
        let title = if !present { t("от сети").to_string() } else if low { t("низкий заряд").to_string() } else { state_short };
        let mut quiet: Vec<String> = Vec::new();
        if !state_rest.is_empty() {
            quiet.push(state_rest);
        }
        if det.watts > 0.05 {
            quiet.push(format!("{:.1} {}", det.watts, t("Вт")));
        }
        if let Some(h) = det.health {
            quiet.push(format!("{}{}%", t("здоровье "), (h * 100.0).round() as i32));
        }
        let big = present.then(|| (pct.to_string(), String::from("%")));
        let (c, h) = crate::kit::hero_with(th, &hov, "pw-hero", Box::new(cookie), title, quiet.join(" · "), big, inner, false,
            if alarm > 0.0 { crate::kit::Tone::Own(plate, ink, soft) } else { crate::kit::Tone::Accent }, |_| {});
        pg.add(c, h);
        // циклы и порог — ещё тише, отдельной строкой; здоровье ниже 70 % — тревожным / cycles and the limit, quieter, on a line
        // of their own; health below 70 % in the alarm colour
        let mut more: Vec<String> = Vec::new();
        if let Some(c) = det.cycles {
            more.push(format!("{c}{}", t(" циклов")));
        }
        if let Some(l) = det.limit {
            more.push(format!("{}{l}%", t("порог ")));
        }
        if det.health.is_some_and(|h| h < 0.7) {
            more.push(t("батарея износилась").to_string());
        }
        if !more.is_empty() {
            pg.add(crate::ui::para(more.join(" · "), 10.0, if det.health.is_some_and(|h| h < 0.7) { th.danger.c() } else { th.text_dim.c() }, inner, 1), 14.0);
        }
    }

    // 3. яркость — на ноутбуке / the brightness, on a laptop
    {
        let b = Brightness::read();
        if b.present() {
            let v = b.percent() as f32 / 100.0;
            drop(b);
            pg.add(section(th, t("экран"), None), 22.0);
            pg.add(crate::kit::big_slider(th, "sun", v, inner, 44.0, false, |x| Brightness::set(x.max(1)), None), 44.0);
        } else {
            pg.add(section(th, t("экран"), None), 22.0);
        }
    }

    // 4. «гасить экран» и «блокировать» — строки с маленькой группой справа / "dim the screen" and "lock": rows with a small
    //    group on the right
    let (dim, lock) = crate::theme::idle_minutes();
    let mins = |m: u32| if m == 0 { t("никогда").to_string() } else { format!("{m}{}", t(" мин")) };
    // пресеты; своё значение из настроек встаёт посередине / presets; your own value from the settings takes the middle
    let presets = |cur: u32, base: [u32; 3]| -> [u32; 3] { if base.contains(&cur) { base } else { [base[0], cur, base[2]] } };
    let pv = |k: &str, def: f64| th.n(k, def).clamp(1.0, 240.0) as u32;
    let row = |title: &str, key: &'static str, cur: u32, vals: [u32; 3], prefix: &'static str| {
        let gw = (inner * 0.58).round();
        let items: Vec<crate::kit::Seg> = vals.iter().enumerate().map(|(i, v)| {
            let v2 = *v;
            crate::kit::Seg { id: crate::ui::id(format!("{prefix}-{i}")), glyph: None, text: mins(*v), on: *v == cur,
                act: Box::new(move || crate::theme::set_setting(key, serde_json::json!(v2))) }
        }).collect();
        Row::new(children![
            Rectangle::new().width(inner - gw).height(crate::kit::ROW).align_child(amane::Start, Center)
                .child(label(title.to_string(), 13.0, th.text.c())),
            crate::kit::seg_group(th, &hov, gw, 32.0, items, false),
        ]).width(inner).height(crate::kit::ROW).align(Center)
    };
    pg.add(row(t("Гасить экран"), "idleDim", dim, presets(dim, [pv("idleDimA", 5.0), pv("idleDimB", 15.0), 0]), "pw-dim"), crate::kit::ROW);
    pg.add(row(t("Блокировать"), "idleLock", lock, presets(lock, [pv("idleLockA", 10.0), pv("idleLockB", 30.0), 0]), "pw-lock"), crate::kit::ROW);

    // профиль — в самом низу (неко: «профили энергоэффективности в самый низ, чтобы менеджер не был огромным»): частые
    // вещи — заряд, яркость, гашение — сверху / the profile at the very bottom (neko: "the power profiles to the very bottom, so
    // the manager isn't huge"): the frequent things, charge, brightness, dimming, on top
    {
        pg.add(section(th, t("профиль"), None), 22.0);
        let order = |p: &str| match p { "performance" => 0, "balanced" => 1, "power-saver" => 2, _ => 3 };
        let mut list = profiles.clone();
        list.sort_by_key(|p| order(p));
        let glyph = |p: &str| match p { "performance" => "bolt", "power-saver" => "eco", _ => "sliders" };
        let empty = list.is_empty();
        let items: Vec<crate::kit::Seg> = if empty {
            // без TLP — те же три кнопки, неживые (неко: «те же кнопки, но с надписью „недоступно“, на средней — об
            // отсутствии TLP»), и как поставить — строкой ниже / no TLP: the same three buttons, lifeless (neko: "the same buttons
            // saying 'unavailable', the middle one about TLP missing"), and how to install it on a line below
            vec![("pw-p0", t("недоступно")), ("pw-p1", t("TLP отсутствует")), ("pw-p2", t("недоступно"))].into_iter()
                .map(|(id, text)| crate::kit::Seg { id, glyph: None, text: text.to_string(), on: false, act: Box::new(|| {}) }).collect()
        } else {
            list.iter().enumerate().map(|(i, p)| {
                let name = p.clone();
                // короткие названия — длинные в треть ширины не влезают / short names: the long ones don't fit in a third of the width
                let short = match p.as_str() { "performance" => t("мощность").to_string(), "power-saver" => t("экономия").to_string(), "balanced" => t("баланс").to_string(), _ => power::profile_title(p).to_string() };
                crate::kit::Seg { id: crate::ui::id(format!("prof-{i}")), glyph: Some(glyph(p)), text: short,
                    on: *p == profile, act: Box::new(move || power::set_profile(&name)) }
            }).collect()
        };
        pg.add(crate::kit::seg_group(th, &hov, inner, 40.0, items, empty), 40.0);
        if empty {
            pg.add(crate::ui::para(power::install_hint().replace('\n', " "), 10.0, th.text_dim.c(), inner, 2), 14.0);
        }
    }

    // 5. «не гасить» — плавающая кнопка с глазом / "keep awake": the floating button with an eye
    let caf = crate::idle::caffeine_on();
    crate::kit::module_fab(th, &hov, &mut pg, "pw-caf", crate::kit::Pic::Icon(if caf { "eye" } else { "eye_off" }), caf, |b| match b {
        Button::Right => crate::objects::caffeine(crate::barpop::pointer_anchor()),
        _ => crate::idle::toggle_caffeine(),
    });
    pg
}

pub fn battery(th: &Theme, w: f32, h: f32) -> Rectangle {
    battery_page(th, w).finish("power-page", w, h)
}

// ═══ Wi-Fi ═══

pub(crate) fn band(freq: u32) -> &'static str {
    match freq {
        0 => "",
        f if f >= 5925 => "6 ГГц",
        f if f >= 4900 => "5 ГГц",
        _ => "2.4 ГГц",
    }
}

fn wifi_menu(w: &net::Wifi) {
    crate::objects::wifi_network(w, crate::barpop::pointer_anchor());
}

thread_local! {
    // для какой сети уже вписали DNS в поле / which network's DNS has already been put into the field
    static DNS_FOR: RefCell<String> = const { RefCell::new(String::new()) };
    // для какой сети открыто поле пароля: новая сеть — поле пустое (пароль от прошлой не должен туда попасть)
    // which network the password field is open for: a new network gets an empty field (the previous one's password must not leak in)
    static ASKING_FOR: RefCell<String> = const { RefCell::new(String::new()) };
    // форма «новая сеть» была открыта в прошлый раз / the "new network" form was open last time
    static ADDING_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // поле, которому один раз отдать фокус клавиатуры / the field to hand keyboard focus to once
    static FOCUS_ONCE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

// фокус — один раз, когда поле появилось, а не каждый кадр: иначе нельзя было бы перейти кликом в соседнее поле
// focus once, when the field appears, not every frame: otherwise you couldn't click into the next field
pub(crate) fn focus_once(id: &'static str) {
    FOCUS_ONCE.with(|f| f.set(Some(id)));
}

pub(crate) fn focus_if(input: TextInput, id: &'static str) -> TextInput {
    let now = FOCUS_ONCE.with(|f| if f.get() == Some(id) { f.set(None); true } else { false });
    if now { input.focused() } else { input }
}

// поле пароля шириной w: вместо звёздочек — фигурки M3E, как на блокировке (src/pwshapes.rs); hint — пока пусто
// a password field w wide: M3E shapes instead of asterisks, as on the lock screen (src/pwshapes.rs); hint while it's empty
pub(crate) fn pw_field(th: &Theme, id: &'static str, input: TextInput, w: f32, hint: &str) -> Rectangle {
    let iw = w - 28.0;
    Rectangle::new().width(w).height(36.0).radius(amane::Full).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .child(crate::pwshapes::field(id, input.size(crate::ui::fs(12.0)).color(th.text.c()), iw, 36.0, th.accent.c(),
            Box::new(label(hint.to_string(), crate::ui::fs(12.0), th.text_dim.c()))))
}

pub(crate) fn field(th: &Theme, input: TextInput) -> Rectangle {
    Rectangle::new().width(Parent).height(36.0).radius(amane::Full).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .child(input.size(crate::ui::fs(12.0)).color(th.text.c()))
}

pub fn wifi(th: &Theme, ui: &Ui, w: f32, h: f32) -> Rectangle {
    wifi_page(th, ui, w, h, true)
}

pub fn wifi_page(th: &Theme, ui: &Ui, w: f32, h: f32, inline_info: bool) -> Rectangle {
    wifi_build(th, ui, w, inline_info).finish("wifi-page", w, h)
}

// inline_info: настройки сети — вместо списка (всплывашка); в окне они справа, а список остаётся
// inline_info: network settings replace the list (the popup); in the window they're on the right and the list stays
pub fn wifi_build(th: &Theme, ui: &Ui, w: f32, inline_info: bool) -> Page {
    let hov = Hover::read();
    let (adding, hidden) = (ui.wifi_adding, ui.wifi_hidden);
    let n = Net::read();
    let inner = w - 2.0 * crate::kit::DPAD;
    let mut pg = Page::new();

    // во всплывашке — только сеть и выбор сети: адрес, скорости, частоты и шифрование — в окне и в сведениях о сети.
    // «Обновить» и «другая сеть» во всплывашке — не в заголовке, а там, где они нужны: у списка и последней строкой в нём
    // in the popup only the network and picking one: the address, speeds, bands and encryption are in the window and the
    // network details. In the popup "refresh" and "another network" aren't in the heading but where they're needed: by the
    // list and as its last row
    let in_popup = crate::apps::popup_app().is_some();
    let cur = net::current(&n).cloned();
    let sub = if !n.enabled { t("выключен").to_string() } else if cur.is_some() { String::new() } else { net::not_connected(&n) };
    let mut btns: Vec<Box<dyn Widget>> = Vec::new();
    if !in_popup {
        btns.push(Box::new(icon_btn(th, &hov, "wifi-refresh", "refresh", false, net::refresh)));
        btns.push(Box::new(icon_btn(th, &hov, "wifi-add", "plus", adding, || {
            let mut ui = Ui::write();
            ui.wifi_adding = !ui.wifi_adding;
        })));
    }
    if let Some(b) = window_btn(th, &hov) {
        btns.push(b);
    }
    crate::kit::module_fab(th, &hov, &mut pg, "wifi-power", crate::kit::Pic::Shape(crate::shapes::M3::Fan, -45.0), n.enabled, |_| net::toggle());
    pg.add(page_head(th, "Wi-Fi", &sub, btns, None), 32.0);

    if !n.status.is_empty() {
        let color = if n.status == "…" { th.text_dim.c() } else { th.danger.c() };
        // ошибка может быть длинной — переносим / an error can be long, so it wraps
        pg.add(crate::ui::para(n.status.clone(), 11.0, color, inner, 4), 16.0);
    }
    if n.asking.is_empty() {
        ASKING_FOR.with(|a| a.borrow_mut().clear());
    }

    if inline_info && !n.info_for.is_empty() {
        // ── настройки сети / network settings ──
        let d = wifi_info(th, &hov, &n, inner, true);
        pg.add(ScrollArea::new("wifi-info", Column::new(d).gap(6.0).width(Parent)).width(Parent).height(400.0), 400.0);
        return pg;
    }

    if !n.asking.is_empty() {
        // ── пароль для сети / a network's password ──
        let ssid = n.asking.clone();
        ASKING_FOR.with(|a| {
            let mut a = a.borrow_mut();
            if *a != ssid {
                *a = ssid.clone();
                TextInput::set_text("wifi-pw", "");
                focus_once("wifi-pw");
            }
        });
        let (s1, s2) = (ssid.clone(), ssid.clone());
        pg.add(crate::ui::para(format!("{}{ssid}", t("пароль для ")), 12.0, th.text.c(), inner, 2), 16.0);
        pg.add(pw_field(th, "wifi-pw", focus_if(TextInput::new("wifi-pw"), "wifi-pw")
            .on_submit(move |pw| net::connect(&s1, &pw)), inner, t("пароль")), 36.0);
        pg.add(Row::new(children![
            text_btn(th, &hov, "wifi-pw-ok", "", t("подключиться"), true, move || {
                net::connect(&s2, &TextInput::text("wifi-pw"));
                TextInput::set_text("wifi-pw", "");
            }),
            text_btn(th, &hov, "wifi-pw-cancel", "", t("отмена"), false, net::cancel_password),
        ]).gap(8.0).height(34.0), 34.0);
        return pg;
    }

    ADDING_SHOWN.with(|a| {
        if adding && !a.get() {
            focus_once("wifi-new-ssid");
        }
        a.set(adding);
    });
    if adding {
        // ── новая сеть вручную (в том числе скрытая) / a new network by hand (hidden ones too) ──
        pg.add(section(th, t("новая сеть"), None), 22.0);
        for (id, ph, pw) in [("wifi-new-ssid", t("имя сети (SSID)"), false), ("wifi-new-pw", t("пароль (если есть)"), true)] {
            let input = focus_if(TextInput::new(id), id);
            pg.add(if pw { pw_field(th, id, input, inner, ph) } else { field(th, input.placeholder(ph)) }, 36.0);
        }
        pg.add(switch_row(th, t("скрытая сеть"), hidden, inner, || {
            let mut ui = Ui::write();
            ui.wifi_hidden = !ui.wifi_hidden;
        }), 36.0);
        pg.add(text_btn(th, &hov, "wifi-new-ok", "", t("подключиться"), true, move || {
            let ssid = TextInput::text("wifi-new-ssid");
            if ssid.trim().is_empty() {
                return;
            }
            net::add(ssid.trim(), &TextInput::text("wifi-new-pw"), Ui::read().wifi_hidden);
            Ui::write().wifi_adding = false;
        }), 34.0);
        return pg;
    }

    // ── текущее подключение: сеть, сигнал, адрес, скорость / the current connection: network, signal, address, speed ──
    if let (true, Some(c)) = (in_popup, cur.as_ref()) {
        let c1 = c.clone();
        let s_info = c.ssid.clone();
        // текущая сеть — крупной карточкой, как подключённое устройство в Bluetooth (неко, 12.11) / the current network as a big
        // card, like the connected device in Bluetooth (neko, 12 Nov)
        // справа — текущая скорость (неко: «как на Android… не прожорливая»), как и на панели: счётчики ядра раз в секунду;
        // под именем — адрес и скорость канала с точкой (о чём договорились адаптер и роутер). Сигнал и так видно полосками
        // on the right, the current speed (neko: "like Android… not hungry"), same as on the bar: the kernel's counters once a
        // second; under the name, the address and the link rate with the access point. The bars show the signal anyway
        let ip = n.cur_ip.split('/').next().unwrap_or("").to_string();
        let now = {
            let s = net::Speed::read();
            s.rx + s.tx
        };
        let link = if c.rate > 0 { format!("{} {} {}", t("канал"), c.rate, t("Мбит/с")) } else { String::new() };
        let sub = [ip, link].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let (num, unit) = net::rate_short(now);
        let big = Some((num, unit.to_string()));
        let (cd, chh) = crate::kit::hero(th, &hov, "wifi-cur", "wifi", c.ssid.clone(), sub, big, inner, move |b| match b {
            Button::Right => wifi_menu(&c1),
            _ => net::open_info(&s_info),
        });
        pg.add(cd, chh);
    } else if let Some(c) = &cur {
        let (rx, tx) = {
            let s = net::Speed::read();
            (s.rx, s.tx)
        };
        let c1 = c.clone();
        let s_info = c.ssid.clone();
        let sub = [t("подключено"), band(c.freq), c.security.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        let line = Line::new("wifi", c.ssid.clone()).sub(sub).active(true)
            .right(Row::new(children![label(format!("{}%", c.signal), 10.0, th.text_dim.c()), gap(6.0, 1.0), signal_bars(th, c.signal, true)]).align(Center))
            .build(th, &hov, "wifi-cur", inner, move |b| match b {
                Button::Right => wifi_menu(&c1),
                _ => net::open_info(&s_info),
            });
        let ip = n.cur_ip.split('/').next().unwrap_or("").to_string();
        let sw = inner - 24.0;
        let st = crate::kit::stats_weighted(th, sw, vec![
            ("public", if ip.is_empty() { "—".to_string() } else { ip }, t("адрес"), false),
            ("arrow_down", net::rate(rx), t("загрузка"), false),
            ("arrow_up", net::rate(tx), t("отдача"), false),
        ], &[2.0, 1.0, 1.0]);
        let (cd, chh) = card(th, inner, vec![
            (Box::new(line), crate::kit::ROW),
            (Box::new(Rectangle::new().width(inner).height(62.0).padding(Padding { top: 6.0, right: 12.0, bottom: 6.0, left: 12.0 }).child(st)), 62.0),
        ]);
        pg.add(cd, chh);
        let s_det = c.ssid.clone();
        let s_qr = c.ssid.clone();
        pg.add(Row::new(children![
            chip(th, &hov, "wifi-c-det", "sliders", t("настройки сети"), false, move || net::open_info(&s_det)),
            chip(th, &hov, "wifi-c-qr", "eye", t("пароль и QR"), false, move || {
                net::open_info(&s_qr);
                net::reveal(&s_qr);
            }),
        ]).gap(6.0).height(26.0), 26.0);
    }

    // ── провод: кабель, USB-модем, мобильная сеть / wired: cable, USB modem, mobile ──
    if !n.wired.is_empty() {
        let rows: Vec<(Box<dyn Widget>, f32)> = n.wired.iter().map(|wd| {
            let glyph = match wd.kind.as_str() { "usb" => "usb", "gsm" => "cell", _ => "ethernet" };
            let up = wd.state == "connected";
            let sub = match wd.state.as_str() {
                "connected" => t("подключено"),
                "unavailable" => crate::l10n::v("кабель не подключён", "кабель не подключён. он вообще воткнут?"),
                "disconnected" => t("отключено"),
                s if s.starts_with("connecting") => t("подключаюсь…"),
                _ => t("недоступно"),
            };
            let title = if wd.con.is_empty() { wd.dev.clone() } else { wd.con.clone() };
            let wd2 = wd.clone();
            let id = crate::ui::id(format!("wired-{}", wd.dev));
            (Box::new(Line::new(glyph, title).sub(format!("{sub} · {}", wd.dev)).active(up).quiet(wd.state == "unavailable").alpha(if wd.state == "unavailable" { 0.45 } else { 1.0 })
                .build(th, &hov, id, inner, move |_| net::toggle_wired(&wd2))) as Box<dyn Widget>, crate::kit::ROW)
        }).collect();
        pg.add(section(th, t("провод"), None), 22.0);
        let (c, h) = card(th, inner, rows);
        pg.add(c, h);
    }

    // ── сети рядом / networks nearby ──
    let others: Vec<net::Wifi> = n.nets.iter().filter(|w| !w.active).cloned().collect();
    let pending = n.pending.clone();
    if n.enabled {
        let refresh: Option<Box<dyn Widget>> = if in_popup { Some(Box::new(chip(th, &hov, "wifi-refresh", "refresh", t("обновить"), false, net::refresh))) } else { None };
        pg.add(section(th, t("сети рядом"), refresh), if in_popup { 26.0 } else { 22.0 });
        if others.is_empty() {
            pg.add(empty_card(th, inner, "wifi", crate::l10n::v("сетей не видно — обнови список", "сетей не видно. ты в лесу? обнови список.")), 56.0);
        } else {
            let mut rows: Vec<(Box<dyn Widget>, f32)> = others.iter().map(|wf| {
                // во всплывашке подпись — только если есть что сказать: «сохранена» или «подключаюсь…»; замок справа и так
                // показывает, что сеть с паролем
                // in the popup the caption shows only when there's something to say: "saved" or "connecting…"; the lock on
                // the right already shows the network has a password
                let state = if pending == wf.ssid { t("подключаюсь…") } else if wf.saved { t("сохранена") } else if in_popup { "" } else if wf.secure { t("защищена") } else { t("открытая") };
                let sub = if in_popup { state.to_string() } else {
                    [state, band(wf.freq), wf.security.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
                };
                let w1 = wf.clone();
                let id = crate::ui::id(format!("wifi-{}", wf.ssid));
                let mut right: Vec<Box<dyn Widget>> = Vec::new();
                if wf.secure {
                    right.push(Box::new(icon("lock", 9.0, th.text_dim.c())));
                    right.push(Box::new(gap(6.0, 1.0)));
                }
                right.push(Box::new(signal_bars(th, wf.signal, false)));
                // сохранённые и та, к которой подключаемся, — важные (печенька), остальные — точкой
                // saved ones and the one being joined are important (a cookie), the rest get a dot
                (Box::new(Line::new("wifi", wf.ssid.clone()).sub(sub).quiet(!wf.saved && pending != wf.ssid).alpha(0.45 + 0.55 * wf.signal as f32 / 100.0)
                    .right(Row::new(right).align(Center))
                    .build(th, &hov, id, inner, move |b| match b {
                        Button::Right => wifi_menu(&w1),
                        _ => net::choose(&w1),
                    })) as Box<dyn Widget>, crate::kit::ROW)
            }).collect();
            if in_popup {
                rows.push((Box::new(Line::new("plus", t("другая сеть…")).alpha(0.8)
                    .build(th, &hov, "wifi-add", inner, |_| Ui::write().wifi_adding = true)), crate::kit::ROW));
            }
            let (c, h) = card(th, inner, rows);
            pg.add(c, h);
        }
    } else if !in_popup {
        pg.add(empty_card(th, inner, "wifi", t("Wi-Fi выключен")), 56.0);
    }
    pg
}

// настройки одной сети: переключатели, свои DNS (поле растёт), адреса, пароль и QR, «забыть»; back — стрелка «назад» (во всплывашке)
// one network's settings: switches, custom DNS (the field grows), addresses, password and QR, "forget"; back: a "back" arrow (in the popup)
pub fn wifi_info(th: &Theme, hov: &Hover, n: &Net, inner: f32, back: bool) -> Vec<Box<dyn Widget>> {
    let ssid = n.info_for.clone();
    let info = n.info.clone();
    DNS_FOR.with(|d| {
        let mut d = d.borrow_mut();
        if *d != ssid && info != net::Info::default() {
            *d = ssid.clone();
            TextInput::set_text("wifi-dns", &info.dns);
        }
    });
    let (s1, s2, s3, s4, s5) = (ssid.clone(), ssid.clone(), ssid.clone(), ssid.clone(), ssid.clone());
    let mut d: Vec<Box<dyn Widget>> = vec![
        Box::new(Row::new(if back { children![
            round_btn(th, hov, "wifi-back", "chevron_left", false, net::close_info),
            gap(10.0, 1.0),
            label(ssid.clone(), 14.0, th.text.c()).weight(amane::Weight::Bold).elide(),
        ] } else { children![label(ssid.clone(), 14.0, th.text.c()).weight(amane::Weight::Bold).elide()] }).width(Parent).height(34.0).align(Center)),
        Box::new(switch_row(th, t("подключаться первой (по умолчанию)"), info.auto, inner, move || net::set_default(&s1, !info.auto))),
        Box::new(switch_row(th, t("лимитная (экономить трафик)"), info.metered, inner, move || net::set_metered(&s2, !info.metered))),
        Box::new(switch_row(th, t("случайный MAC-адрес"), info.random_mac, inner, move || net::set_random_mac(&s3, !info.random_mac))),
    ];
    // DNS: поле растёт вместе с текстом / DNS: the field grows with its text
    let (input, iw) = crate::ui::grow_input("wifi-dns", 12.0, 140.0, inner - 28.0);
    d.push(Box::new(wrap_label(t("свои DNS через пробел (пусто — от роутера), Enter — применить"), 10.0, th.text_dim.c(), inner)));
    d.push(Box::new(Rectangle::new().width(iw + 28.0).height(34.0).radius(amane::Full).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .child(input.placeholder("1.1.1.1 8.8.8.8").color(th.text.c()).on_submit(move |txt| net::set_dns(&s4, &txt)))));
    if info.active {
        d.push(Box::new(kv(th, "IP", &info.ip)));
        d.push(Box::new(kv(th, t("шлюз"), &info.gateway)));
        d.push(Box::new(kv(th, "DNS", &info.cur_dns)));
        if !info.ip6.is_empty() {
            d.push(Box::new(kv(th, "IPv6", &info.ip6)));
        }
    }
    if !info.mac.is_empty() {
        d.push(Box::new(kv(th, "MAC", &info.mac)));
    }
    // пароль и QR для телефона — по кнопке, не сразу / the password and a QR for a phone: on a button, not right away
    match &n.secret {
        None => {
            let s6 = ssid.clone();
            d.push(Box::new(text_btn(th, hov, "wifi-reveal", "eye", t("показать пароль и QR"), false, move || net::reveal(&s6))));
        }
        Some((pw, qr)) => {
            let pw2 = pw.clone();
            d.push(Box::new(kv(th, t("пароль"), if pw.is_empty() { t("не сохранён") } else { pw.as_str() })));
            if !pw.is_empty() {
                d.push(Box::new(text_btn(th, hov, "wifi-copy-pw", "copy", t("скопировать пароль"), false, move || crate::objects::copy(pw2.clone()))));
            }
            if !qr.is_empty() {
                d.push(Box::new(Rectangle::new().width(Parent).height(170.0).align_child(Center, Center)
                    .child(Rectangle::new().width(160.0).height(160.0).radius(12.0).fill(amane::Image::contain(qr.clone())))));
            } else if !pw.is_empty() {
                d.push(Box::new(label(crate::l10n::v("для QR нужен qrencode", "QR не будет без qrencode. поставь его."), 10.0, th.text_dim.c())));
            }
        }
    }
    if !info.security.is_empty() {
        d.push(Box::new(kv(th, t("защита"), &info.security)));
    }
    d.push(Box::new(gap(1.0, 6.0)));
    d.push(Box::new(text_btn(th, hov, "wifi-forget", "bin", t("забыть сеть"), false, move || {
        net::forget(&s5);
        net::close_info();
    })));
    d
}

// ═══ Bluetooth ═══

fn bt_menu(d: &bt::Device) {
    crate::objects::bt_device(d, crate::barpop::pointer_anchor());
}

pub fn bluetooth(th: &Theme, w: f32, h: f32) -> Rectangle {
    bluetooth_page(th, w, h, true)
}

pub fn bluetooth_page(th: &Theme, w: f32, h: f32, inline_info: bool) -> Rectangle {
    bt_build(th, w, inline_info).finish("bt-page", w, h)
}

pub fn bt_build(th: &Theme, w: f32, inline_info: bool) -> Page {
    let hov = Hover::read();
    let b = Bt::read();
    let inner = w - 2.0 * crate::kit::DPAD;
    let mut pg = Page::new();
    let conn = bt::connected(&b).len();
    let sub = if !b.present { t("нет адаптера").to_string() } else if !b.powered { t("выключен").to_string() }
              else if conn > 0 { format!("{}{conn}", t("подключено: ")) } else { t("включён").to_string() };
    // поиск — один, у раздела «новые устройства», а не ещё и в заголовке; подписи строк — только когда что-то происходит
    // (раздел «подключено» и так говорит, что подключено)
    // one search, by the "new devices" section, not in the heading too; row captions only when something's happening (the
    // "connected" section already says they're connected)
    let in_popup = crate::apps::popup_app().is_some();
    let mut btns: Vec<Box<dyn Widget>> = Vec::new();
    if let Some(x) = window_btn(th, &hov) {
        btns.push(x);
    }
    if b.present {
        crate::kit::module_fab(th, &hov, &mut pg, "bt-power", crate::kit::Pic::Shape(crate::shapes::M3::Diamond, 0.0), b.powered, |_| bt::toggle());
    }
    pg.add(page_head(th, "Bluetooth", &sub, btns, None), 32.0);

    if !b.present {
        // адаптера нет: служба не поднялась при старте — предложить перезапустить
        // no adapter: the service didn't come up at start, so offer a restart
        pg.add(wrap_label(crate::l10n::v("адаптер bluetooth не найден — похоже, служба не поднялась при старте", "адаптер bluetooth не найден. служба, похоже, проспала старт."), 12.0, th.text_dim.c(), inner), 34.0);
        pg.add(text_btn(th, &hov, "bt-restart", "refresh", t("перезапустить bluetooth"), true, bt::restart_service), 34.0);
        return pg;
    }
    if inline_info && !b.info_for.is_empty() {
        let d = bt_info(th, &hov, &b, inner, true);
        pg.add(ScrollArea::new("bt-info", Column::new(d).gap(6.0).width(Parent)).width(Parent).height(260.0), 260.0);
        return pg;
    }
    if !b.powered {
        if !in_popup {
            pg.add(empty_card(th, inner, "bluetooth", t("Bluetooth выключен")), 56.0);
        }
        return pg;
    }

    let dev_line = |d: &bt::Device, prefix: &str| -> (Box<dyn Widget>, f32) {
        let state = if b.busy == d.mac { t("…").to_string() } else { String::new() };
        let d1 = d.clone();
        let d2 = d.clone();
        let id = crate::ui::id(format!("{prefix}{}", d.mac));
        let right: Box<dyn Widget> = match d.battery {
            Some(p) => Box::new(Row::new(children![
                icon(if p <= 20 { "battery_alert" } else if p <= 50 { "battery_3" } else { "battery_full" }, 10.0, if p <= 20 { th.danger.c() } else { th.text_dim.c() }),
                gap(4.0, 1.0),
                label(format!("{p}%"), 11.0, th.text.c()),
            ]).align(Center)),
            None if d.connected => Box::new(icon("check", 11.0, th.accent.c())),
            None => Box::new(gap(1.0, 1.0)),
        };
        let mut line = Line::new(bt::kind_glyph(&d.kind), bt::display_name(d)).sub(state).active(d.connected);
        line.right = Some(right);
        (Box::new(line.build(th, &hov, id, inner, move |btn| match btn {
            Button::Right => bt_menu(&d1),
            _ => bt::choose(&d2),
        })), crate::kit::ROW)
    };
    let connected: Vec<&bt::Device> = b.devices.iter().filter(|d| d.connected).collect();
    let paired: Vec<&bt::Device> = b.devices.iter().filter(|d| !d.connected).collect();
    // главное подключённое — крупной карточкой (bt::main_device), остальные подключённые — группой «подключено» под ней
    // (неко, 13.11) / the main connected one as a big card (bt::main_device), the other connected ones as a "connected" group
    // under it (neko, 13 Nov)
    let main = bt::main_device(&b).cloned();
    if let Some(d) = &main {
        let (d1, d2) = (d.clone(), d.clone());
        let id = crate::ui::id(format!("bt-hero-{}", d.mac));
        // под именем — MAC (неко: «очень нужно»), пока идёт действие — что происходит / under the name the MAC (neko: "really
        // needed"), while an action runs, what's happening
        let sub = if b.busy == d.mac { t("отключаю…").to_string() } else { d.mac.clone() };
        let big = d.battery.map(|p| (format!("{p}"), String::from("%")));
        let (c, h) = crate::kit::hero(th, &hov, id, bt::kind_glyph(&d.kind), bt::display_name(d), sub, big, inner, move |btn| match btn {
            Button::Right => bt_menu(&d1),
            _ => bt::choose(&d2),
        });
        pg.add(c, h);
    }
    let rest: Vec<&bt::Device> = connected.iter().copied().filter(|d| main.as_ref().is_none_or(|m| m.mac != d.mac)).collect();
    if !rest.is_empty() {
        pg.add(section(th, t("подключено"), None), 22.0);
        let (c, h) = card(th, inner, rest.iter().map(|d| dev_line(d, "bt-c-")).collect());
        pg.add(c, h);
    }
    if paired.is_empty() {
        if !in_popup {
            pg.add(section(th, t("сопряжённые"), None), 22.0);
            pg.add(empty_card(th, inner, "bluetooth", t("других сопряжённых нет")), 56.0);
        }
    } else {
        pg.add(section(th, t("сопряжённые"), None), 22.0);
        let (c, h) = card(th, inner, paired.iter().map(|d| dev_line(d, "bt-p-")).collect());
        pg.add(c, h);
    }
    // поиск новых / scanning for new ones
    pg.add(section(th, if b.scanning { t("ищу устройства…") } else { t("новые устройства") },
                   Some(Box::new(chip(th, &hov, "bt-scan2", if b.scanning { "close" } else { "search" },
                                      if b.scanning { t("стоп") } else { t("искать") }, b.scanning, bt::scan)))), 22.0 + 4.0);
    if b.found.is_empty() {
        if b.scanning || !in_popup {
            pg.add(empty_card(th, inner, "search", if b.scanning { t("ищу… поднеси устройство поближе") } else { t("нажми «искать», чтобы найти новые") }), 56.0);
        }
    } else {
        // по номеру строки: телефоны вокруг каждые четверть часа меняют адрес, а имена-строки живут вечно
        // by the row number: phones around change their address every quarter hour, and id strings live forever
        let rows: Vec<(Box<dyn Widget>, f32)> = b.found.iter().enumerate().map(|(row, d)| {
            let mac = d.mac.clone();
            let id = crate::ui::id(format!("bt-new-{row}"));
            let sub = if b.busy == d.mac { t("подключаюсь…").to_string() } else if in_popup { String::new() } else { d.mac.clone() };
            // найденные, но не сопряжённые — неважные: точка / found but not paired: unimportant, a dot
            (Box::new(Line::new("plus", bt::display_name(d)).sub(sub).quiet(b.busy != d.mac).build(th, &hov, id, inner, move |_| bt::pair(&mac))) as Box<dyn Widget>, crate::kit::ROW)
        }).collect();
        let (c, h) = card(th, inner, rows);
        pg.add(c, h);
    }
    let _ = DGAP;
    pg
}

// сведения об устройстве: доверие, адрес, заряд, «забыть» / device details: trust, address, charge, "forget"
pub fn bt_info(th: &Theme, hov: &Hover, b: &Bt, inner: f32, back: bool) -> Vec<Box<dyn Widget>> {
    let mac = b.info_for.clone();
    let mut info = b.info.clone();
    if info.name.trim().is_empty() {
        info.name = t("устройство без имени").to_string();
    }
    let m1 = mac.clone();
    let m2 = mac.clone();
    let mut d: Vec<Box<dyn Widget>> = vec![
        Box::new(Row::new(if back { children![
            round_btn(th, hov, "bt-back", "chevron_left", false, bt::close_info),
            gap(10.0, 1.0),
            label(info.name.clone(), 14.0, th.text.c()).weight(amane::Weight::Bold).elide(),
        ] } else { children![label(info.name.clone(), 14.0, th.text.c()).weight(amane::Weight::Bold).elide()] }).width(Parent).height(34.0).align(Center)),
        Box::new(switch_row(th, t("подключаться автоматически (доверять)"), info.trusted, inner, move || bt::trust(&m1, !info.trusted))),
        Box::new(kv(th, t("адрес"), &mac)),
        Box::new(kv(th, t("подключено"), if info.connected { t("да") } else { t("нет") })),
        Box::new(kv(th, t("сопряжено"), if info.paired { t("да") } else { t("нет") })),
    ];
    if let Some(p) = info.battery {
        d.push(Box::new(kv(th, t("заряд"), &format!("{p}%"))));
    }
    d.push(Box::new(gap(1.0, 6.0)));
    d.push(Box::new(text_btn(th, hov, "bt-forget", "bin", t("забыть устройство"), false, move || {
        bt::forget(&m2);
        bt::close_info();
    })));
    d
}
