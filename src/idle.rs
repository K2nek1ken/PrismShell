// менеджер простоя (как IdleManager.qml в старом шелле): через N минут без ввода гасим экраны (mango sleep_monitor),
// через M минут — блокировка. Минуты — из настроек старого шелла (idleDim, idleLock; 0 — никогда).
// Работает по протоколу ext-idle-notify: композитор сам считает простой и уважает чужие «не гасить» (видео, игры).
// «Не гасить» (плитка в быстрых настройках) — наша собственная пауза для этих таймеров: насовсем или на время.
// На батарее, которая садится, «не гасить» выключается само — и говорит об этом уведомлением.
// the idle manager (like IdleManager.qml in the old shell): after N minutes without input the screens go off (mango
// sleep_monitor), after M minutes the session locks. The minutes come from the old shell's settings (idleDim, idleLock; 0 = never).
// It uses the ext-idle-notify protocol: the compositor counts idle time itself and respects others' inhibitors (video, games).
// "Keep awake" (a quick settings tile) is our own pause for these timers: for good or for a while.
// On a battery that's running low, "keep awake" turns itself off, and says so with a notification.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use amane::{Battery, Service};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1, ext_idle_notifier_v1};

use crate::l10n::t;
use crate::sys;

// «не гасить»: None — выключено, Some(None) — пока не выключу, Some(Some(t)) — до t
// "keep awake": None is off, Some(None) until I turn it off, Some(Some(t)) until t
#[derive(Default)]
pub struct Idle {
    pub caffeine: Option<Option<Instant>>,
    // экраны погашены простоем / the screens are off from idling
    pub dimmed: bool,
}

/*
 * PrismShell (patch 66): «не гасить» переживает перезапуск шелла. Раньше оно жило только в памяти: любой перезапуск (упал после сна,
 * потеряв видеокарту; «перезапустить шелл»; обновление) выключал его, а экран потом гас посреди игры. Теперь состояние лежит в
 * $XDG_RUNTIME_DIR/prismshell-caffeine (папка чистится с концом сеанса): «forever» или «until <секунды Unix>»
 * PrismShell (patch 66): "keep awake" survives a restart of the shell. It lived in memory only, so any restart (a crash after sleep,
 * with the gpu lost; "restart the shell"; an update) turned it off, and the screen then went dark in the middle of a game. Now the
 * state is kept in $XDG_RUNTIME_DIR/prismshell-caffeine (cleaned at the session's end): "forever" or "until <Unix seconds>"
 */
fn caffeine_file() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("prismshell-caffeine"))
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// как это пишется в файл / how it is written to the file
fn caffeine_text(c: Option<Option<Instant>>, now_unix: u64) -> Option<String> {
    match c {
        None => None,
        Some(None) => Some(String::from("forever")),
        Some(Some(until)) => Some(format!("until {}", now_unix + until.saturating_duration_since(Instant::now()).as_secs())),
    }
}

// и обратно; None — файла нет, он битый или срок вышел / and back; None if there is no file, it is broken or the time is up
fn caffeine_parse(text: &str, now_unix: u64) -> Option<Option<Instant>> {
    let text = text.trim();
    if text == "forever" {
        return Some(None);
    }
    let until: u64 = text.strip_prefix("until ")?.trim().parse().ok()?;
    (until > now_unix).then(|| Some(Instant::now() + Duration::from_secs(until - now_unix)))
}

fn save_caffeine(c: Option<Option<Instant>>) {
    let Some(path) = caffeine_file() else {
        return;
    };
    match caffeine_text(c, unix_now()) {
        Some(text) => {
            let _ = std::fs::write(path, text);
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn load_caffeine() -> Option<Option<Instant>> {
    let text = std::fs::read_to_string(caffeine_file()?).ok()?;
    let restored = caffeine_parse(&text, unix_now());
    if restored.is_some() {
        eprintln!("prismshell: «не гасить» вернулось после перезапуска / \"keep awake\" restored after a restart");
    }
    restored
}

// выключить «не гасить» и записать почему: раньше оно гасло молча, и непонятно было, кто виноват
// turn "keep awake" off and log why: it used to go off silently, with no way to tell what did it
fn clear_caffeine(why: &str) {
    Idle::write().caffeine = None;
    save_caffeine(None);
    eprintln!("prismshell: «не гасить» выключено: {why} / \"keep awake\" turned off: {why}");
}

impl Service for Idle {
    fn new() -> Self {
        Idle { caffeine: load_caffeine(), ..Idle::default() }
    }
    // меняется только из потока простоя и по кнопкам / changes only from the idle thread and buttons
    fn listen() {}
}

// сколько батарея должна «сидеть», чтобы «не гасить» выключилось / how long the battery has to be low before "keep awake" turns off
const LOW_FOR: Duration = Duration::from_secs(20);

// сколько после последнего нажатия на геймпаде всё ещё считается игрой: до блокировки (она всегда позже гашения), чтобы экран
// не погас и не заблокировался раньше времени / how long after the last gamepad press still counts as playing: up to the lock (always
// later than the dimming), so the screen is never dimmed or locked early
fn pad_grace(dim: u32, lock: u32) -> Duration {
    Duration::from_secs(60 * u64::from(lock.max(dim).max(1)))
}

pub fn caffeine_on() -> bool {
    Idle::read().caffeine.is_some()
}

// сколько осталось «не гасить», текстом; пусто — насовсем / how long "keep awake" has left, as text; empty means for good
pub fn caffeine_left(i: &Idle) -> String {
    match i.caffeine {
        Some(Some(until)) => {
            let m = until.saturating_duration_since(Instant::now()).as_secs().div_ceil(60);
            match (m / 60, m % 60) {
                (0, mm) => format!("{mm}{}", t(" мин")),
                (h, 0) => format!("{h}{}", t(" ч")),
                (h, mm) => format!("{h}{}{mm}{}", t(" ч "), t(" мин")),
            }
        }
        _ => String::new(),
    }
}

pub fn set_caffeine(for_: Option<Duration>, on: bool) {
    let mut i = Idle::write();
    i.caffeine = if on { Some(for_.map(|d| Instant::now() + d)) } else { None };
    save_caffeine(i.caffeine);
}

pub fn toggle_caffeine() {
    let on = caffeine_on();
    set_caffeine(None, !on);
}

// подпись для плитки: что будет с экраном / the tile's subtitle: what will happen to the screen
pub fn state_text(i: &Idle) -> String {
    let (dim, lock) = crate::theme::idle_minutes();
    if i.caffeine.is_some() {
        let left = caffeine_left(i);
        return if left.is_empty() { t("пока не выключу").to_string() } else { format!("{}{left}", t("ещё ")) };
    }
    match (dim, lock) {
        (0, 0) => t("гашение выключено").to_string(),
        (0, l) => format!("{}{l}{}", t("блокировка через "), t(" мин")),
        (d, _) => format!("{}{d}{}", t("гаснет через "), t(" мин")),
    }
}

// ─── имена мониторов (для mango и снимков блокировки) / monitor names (for mango and lock snapshots) ───

static OUTPUTS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

pub fn outputs() -> Vec<String> {
    OUTPUTS.lock().map(|o| o.iter().map(|(_, n)| n.clone()).filter(|n| !n.is_empty()).collect()).unwrap_or_default()
}

fn screens(cmd: &str) {
    for name in outputs() {
        crate::mangoipc::spawn(&["dispatch", &format!("{cmd},{name}")]);
    }
}

// ─── wayland ───

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Dim,
    Lock,
}

struct State {
    seat: Option<wl_seat::WlSeat>,
    outputs: Vec<(u32, wl_output::WlOutput)>,
    idle_dim: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(st: &mut Self, reg: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &GlobalListContents, _: &Connection, qh: &QueueHandle<Self>) {
        match ev {
            // монитор подключили / a monitor was plugged in
            wl_registry::Event::Global { name, interface, version } if interface == wl_output::WlOutput::interface().name => {
                let o: wl_output::WlOutput = reg.bind(name, version.min(4), qh, name);
                st.outputs.push((name, o));
            }
            wl_registry::Event::GlobalRemove { name } => {
                st.outputs.retain(|(n, _)| *n != name);
                if let Ok(mut o) = OUTPUTS.lock() {
                    o.retain(|(n, _)| *n != name);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for State {
    fn event(_: &mut Self, _: &wl_output::WlOutput, ev: wl_output::Event, id: &u32, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = ev {
            if let Ok(mut o) = OUTPUTS.lock() {
                o.retain(|(n, _)| n != id);
                o.push((*id, name));
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, ()> for State {
    fn event(_: &mut Self, _: &ext_idle_notifier_v1::ExtIdleNotifierV1, _: ext_idle_notifier_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, Kind> for State {
    fn event(st: &mut Self, _: &ext_idle_notification_v1::ExtIdleNotificationV1, ev: ext_idle_notification_v1::Event, kind: &Kind, _: &Connection, _: &QueueHandle<Self>) {
        match (kind, ev) {
            (Kind::Dim, ext_idle_notification_v1::Event::Idled) => {
                st.idle_dim = true;
                Idle::write().dimmed = true;
                // сначала волна, экраны гаснут в её конце; тронул мышь раньше — волна развернётся и экраны не погаснут
                // the wave first, the screens go off at its end; touch the mouse sooner and the wave turns back, the screens stay on
                if crate::wave::enabled() {
                    let turn = crate::wave::out_hold();
                    std::thread::spawn(move || {
                        if crate::wave::wait_out(turn) {
                            screens("sleep_monitor");
                        }
                    });
                } else {
                    screens("sleep_monitor");
                }
            }
            (Kind::Dim, ext_idle_notification_v1::Event::Resumed) => {
                if st.idle_dim {
                    st.idle_dim = false;
                    Idle::write().dimmed = false;
                    screens("wakeup_monitor");
                    crate::wave::back();
                }
            }
            (Kind::Lock, ext_idle_notification_v1::Event::Idled) => crate::lock::lock(),
            _ => {}
        }
    }
}

pub fn start() {
    std::thread::spawn(|| {
        if let Err(e) = run() {
            eprintln!("prismshell: простой не работает / idle doesn't work: {e}");
        }
    });
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let mut st = State { seat: None, outputs: Vec::new(), idle_dim: false };
    st.seat = Some(globals.bind::<wl_seat::WlSeat, _, _>(&qh, 1..=1, ())?);
    // мониторы, что уже есть / the monitors already there
    let present: Vec<(u32, u32)> = globals.contents().with_list(|l| {
        l.iter().filter(|g| g.interface == wl_output::WlOutput::interface().name).map(|g| (g.name, g.version)).collect()
    });
    for (name, version) in present {
        let o: wl_output::WlOutput = globals.registry().bind(name, version.min(4), &qh, name);
        st.outputs.push((name, o));
    }
    let notifier = globals.bind::<ext_idle_notifier_v1::ExtIdleNotifierV1, _, _>(&qh, 1..=1, ());
    let notifier = match notifier {
        Ok(n) => Some(n),
        Err(e) => {
            eprintln!("prismshell: композитор не умеет ext-idle-notify ({e}) — экран сам не погаснет / the compositor lacks ext-idle-notify");
            None
        }
    };
    queue.roundtrip(&mut st)?;

    let mut active: Vec<ext_idle_notification_v1::ExtIdleNotificationV1> = Vec::new();
    let mut applied: Option<(u32, u32, bool)> = None;
    let mut low_warned = false;
    // с каких пор батарея «садится» (для задержки) / since when the battery has been "running low" (for the delay)
    let mut low_since: Option<Instant> = None;
    loop {
        // «не гасить» на время — истекло? батарея садится? / timed "keep awake" ran out? the battery running low?
        {
            let caf = Idle::read().caffeine;
            if let Some(Some(until)) = caf {
                if Instant::now() >= until {
                    clear_caffeine("время вышло / the time is up");
                }
            }
            let (present, pct, charging) = {
                let b = Battery::read();
                (b.present(), b.percent(), b.charging())
            };
            let (low, _) = crate::theme::battery_thresholds();
            /*
             * PrismShell (patch 66): батарея «садится» только когда это держится несколько секунд подряд, а 0% — не показание, а
             * «не знаю»: после сна и при подключении зарядки датчик на миг отдаёт нули и «не заряжается», и «не гасить» выключалось
             * само, с уведомлением про батарею
             * PrismShell (patch 66): the battery is "running low" only when that holds for several seconds in a row, and 0% is not a
             * reading but "unknown": after sleep and when the charger is plugged in the sensor gives zeros and "not charging" for a
             * moment, and "keep awake" turned itself off, with a notification about the battery
             */
            let low_now = present && !charging && pct > 0 && pct <= low;
            if low_now {
                low_since.get_or_insert_with(Instant::now);
            } else {
                low_since = None;
            }
            let low_long = low_since.is_some_and(|since| since.elapsed() >= LOW_FOR);
            if low_long && !low_warned && Idle::read().caffeine.is_some() && crate::theme::setting_bool("caffeineLowOff", true) {
                clear_caffeine(&format!("батарея садится: {pct}% / the battery is running low: {pct}%"));
                sys::spawn(&["notify-send", "-a", "PrismShell", t("«Не гасить» выключено"),
                             &crate::l10n::vs(format!("{pct}% — {}", t("батарея садится, экран снова будет гаснуть")),
                                 format!("{}{pct}%{}", t("заряд "), t(". экран снова будет гаснуть, иначе не дотянем.")))]);
            }
            if low_long {
                low_warned = true;
            } else if !low_now {
                low_warned = false;
            }
        }

        // пересобрать таймеры, если поменялись минуты или «не гасить» / rebuild the timers if the minutes or "keep awake" changed
        let (dim, lock) = crate::theme::idle_minutes();
        // PrismShell (patch 66): пока играют на геймпаде, экран не гаснет, как при «не гасить»; геймпад композитор не видит
        // PrismShell (patch 66): while a gamepad is being played, the screen stays on, as with "keep awake"; the compositor can't see a gamepad
        let pad = crate::theme::setting_bool("gamepadKeepsAwake", true) && crate::gamepad::active_within(pad_grace(dim, lock));
        let caf = Idle::read().caffeine.is_some() || pad;
        let want = (dim, lock, caf);
        if applied != Some(want) {
            for n in active.drain(..) {
                n.destroy();
            }
            if st.idle_dim {
                st.idle_dim = false;
                Idle::write().dimmed = false;
                screens("wakeup_monitor");
            }
            if let (Some(notifier), Some(seat)) = (&notifier, &st.seat) {
                if !caf {
                    if dim > 0 {
                        active.push(notifier.get_idle_notification(dim * 60_000, seat, &qh, Kind::Dim));
                    }
                    if lock > 0 {
                        active.push(notifier.get_idle_notification(lock * 60_000, seat, &qh, Kind::Lock));
                    }
                }
            }
            applied = Some(want);
        }

        queue.dispatch_pending(&mut st)?;
        conn.flush()?;
        // ждём событий не дольше секунды, чтобы заметить новые настройки / wait for events at most a second, to notice new settings
        if let Some(guard) = queue.prepare_read() {
            let fd = {
                use std::os::fd::AsRawFd;
                guard.connection_fd().as_raw_fd()
            };
            let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let ready = unsafe { libc::poll(&mut pfd, 1, 1000) };
            if ready > 0 {
                guard.read()?;
            }
        }
        queue.dispatch_pending(&mut st)?;
    }
}

#[cfg(test)]
mod caffeine_tests {
    use super::*;

    // the file's text and back: for good, until a time, and a time that has passed
    #[test]
    fn caffeine_survives_a_round_trip() {
        assert_eq!(caffeine_text(None, 1000), None);
        assert_eq!(caffeine_text(Some(None), 1000).as_deref(), Some("forever"));
        assert_eq!(caffeine_parse("forever\n", 1000), Some(None));

        let until = Instant::now() + Duration::from_secs(3600);
        let text = caffeine_text(Some(Some(until)), 1000).unwrap();
        assert!(text == "until 4600" || text == "until 4599", "{text}");

        let restored = caffeine_parse(&text, 1500).unwrap().unwrap();
        let left = restored.saturating_duration_since(Instant::now()).as_secs();
        assert!((3098..=3101).contains(&left), "{left}");

        // the time has passed while the shell was down: nothing to restore; and a broken file restores nothing
        assert_eq!(caffeine_parse("until 900", 1000), None);
        assert_eq!(caffeine_parse("until soon", 1000), None);
        assert_eq!(caffeine_parse("", 1000), None);
    }

    // the grace after a gamepad press is the lock time, never less than the dimming time or a minute
    #[test]
    fn the_gamepad_grace_covers_the_lock() {
        assert_eq!(pad_grace(5, 15), Duration::from_secs(900));
        assert_eq!(pad_grace(10, 0), Duration::from_secs(600));
        assert_eq!(pad_grace(0, 0), Duration::from_secs(60));
    }
}
