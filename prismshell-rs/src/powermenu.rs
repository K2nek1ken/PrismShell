// меню питания по центру экрана (Super+Space, кнопка питания в быстрых настройках, `prismshell ipc power`).
// Как в старом PowerMenu.qml, плюс буква-хоткей у каждой кнопки
// (L / S / E / R / P, и в русской раскладке тоже), затемнённый фон (клик по нему — закрыть) и шаг подтверждения
// для того, что закрывает сеанс: там сказано, что именно случится («закроются окна: 5», «музыка встанет на паузу»).
// Порядок кнопок — из настроек старого шелла (powerOrder), подтверждение отключается настройкой confirmPower.
// the power menu in the middle of the screen (Super+Space, the power button in quick settings, `prismshell ipc power`).
// Like the old PowerMenu.qml, plus a hotkey letter on every button
// (L / S / E / R / P, in the Russian layout too), a dimmed backdrop (click it to close) and a confirmation step
// for whatever ends the session: it says what exactly will happen ("5 windows will close", "the music will pause").
// The button order comes from the old shell's settings (powerOrder); confirmPower turns the confirmation off.

use std::time::{Duration, Instant};

use amane::{
    Animation, Center, Color, Column, Full, Key, Keyboard, Layer, LayerWindow, Padding, Parent, Pointer, Rectangle,
    Row, Service, Shadow, Widget, Zone, children,
};

use crate::l10n::t;
use crate::state::Hover;
use crate::sys;
use crate::theme::Theme;
use crate::ui::{gap, icon, label, text_width};

const BTN_W: f32 = 104.0;
const BTN_H: f32 = 124.0;
const SPACING: f32 = 10.0;
const PAD: f32 = 24.0;
const CARD_H: f32 = 236.0;

// без подсказок карточка ниже: нет строки внизу и букв на кнопках / without hints the card is shorter: no bottom line and no letters
fn card_h() -> f32 {
    if crate::theme::hints() { CARD_H } else { CARD_H - 52.0 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Lock,
    Sleep,
    Logout,
    Reboot,
    Poweroff,
}

impl Act {
    fn parse(s: &str) -> Option<Act> {
        Some(match s {
            "lock" => Act::Lock,
            "sleep" | "suspend" => Act::Sleep,
            "logout" => Act::Logout,
            "reboot" => Act::Reboot,
            "poweroff" | "shutdown" => Act::Poweroff,
            _ => return None,
        })
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Act::Lock => "lock",
            Act::Sleep => "moon",
            Act::Logout => "logout",
            Act::Reboot => "restart",
            Act::Poweroff => "power",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Act::Lock => t("блокировка"),
            Act::Sleep => t("сон"),
            Act::Logout => t("выход"),
            Act::Reboot => t("ребут"),
            Act::Poweroff => t("выкл"),
        }
    }
    // вопрос на шаге подтверждения / the question on the confirmation step
    fn question(self) -> &'static str {
        match self {
            Act::Logout => t("Выйти из сеанса?"),
            Act::Reboot => t("Перезагрузить?"),
            Act::Poweroff => t("Выключить?"),
            _ => "",
        }
    }
    // глагол на кнопке подтверждения / the verb on the confirm button
    fn verb(self) -> &'static str {
        match self {
            Act::Logout => t("выйти"),
            Act::Reboot => t("перезагрузить"),
            Act::Poweroff => t("выключить"),
            _ => self.label(),
        }
    }
    // буква на кнопке и её пара в русской раскладке / the letter on the button and its twin in the Russian layout
    pub fn key(self) -> (char, char) {
        match self {
            Act::Lock => ('l', 'д'),
            Act::Sleep => ('s', 'ы'),
            Act::Logout => ('e', 'у'),
            Act::Reboot => ('r', 'к'),
            Act::Poweroff => ('p', 'з'),
        }
    }
    // закрывает сеанс — значит, нужно подтверждение / ends the session, so it needs a confirmation
    fn ends_session(self) -> bool {
        matches!(self, Act::Logout | Act::Reboot | Act::Poweroff)
    }
}

pub struct PowerMenu {
    open: bool,
    sel: usize,
    pending: Option<Act>,
    // на шаге подтверждения выбрано «да» / "yes" is selected on the confirmation step
    yes: bool,
    // что случится — считаем один раз, когда открылось подтверждение / what will happen, counted once when the confirmation opens
    lines: Vec<String>,
    k: Animation,
}

impl Service for PowerMenu {
    fn new() -> Self {
        PowerMenu { open: false, sel: 0, pending: None, yes: true, lines: Vec::new(), k: crate::state::fade() }
    }
    fn listen() {}
}

fn order() -> Vec<Act> {
    let list: Vec<Act> = crate::theme::power_order().iter().filter_map(|s| Act::parse(s)).collect();
    if list.is_empty() { vec![Act::Lock, Act::Sleep, Act::Logout, Act::Reboot, Act::Poweroff] } else { list }
}

pub fn toggle() {
    let open = PowerMenu::read().open;
    if open { close() } else { open_with(None) }
}

// открыть; с действием — сразу на его подтверждении (кнопки быстрых настроек) / open; with an action, straight at its confirmation
pub fn open_with(act: Option<Act>) {
    crate::state::Ui::write().close_all();
    let list = order();
    let mut pm = PowerMenu::write();
    pm.open = true;
    crate::motion::go(&mut pm.k, 1.0);
    pm.pending = None;
    pm.yes = true;
    // по умолчанию — первая кнопка слева, как было раньше (неко: «выбран по умолчанию пункт справа — выключить. это неудобно»)
    // by default the first button on the left, as before (neko: "the right one, power off, is chosen by default; it's awkward")
    pm.sel = 0;
    *OPENED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
    if let Some(a) = act {
        if let Some(i) = list.iter().position(|x| *x == a) {
            pm.sel = i;
        }
        if a.ends_session() && crate::theme::confirm_power() {
            pm.pending = Some(a);
            drop(pm);
            fill_lines(a);
        }
    }
}

fn fill_lines(act: Act) {
    sys::bg(move || {
        let lines = consequences(act);
        PowerMenu::write().lines = lines;
    });
}

pub fn close() {
    {
        let mut pm = PowerMenu::write();
        pm.open = false;
        // шаг подтверждения не сбрасываем: пока меню гаснет, на нём остаётся тот же вопрос, а не прыгает назад выбор
        // кнопок (раньше после «выйти» на миг снова показывалось всё меню). Следующее открытие начинает с чистого листа
        // the confirmation step isn't reset: while the menu fades, the same question stays on it instead of the button
        // choice jumping back (after "log out" the whole menu used to flash again). The next opening starts clean
        crate::motion::go(&mut pm.k, 0.0);
    }
    if crate::state::Ui::read().menu.is_some() {
        crate::menu::close();
    }
}

// нажали кнопку (мышью или клавишей) / a button was pressed (by mouse or key)
pub fn press(act: Act) {
    if act.ends_session() && crate::theme::confirm_power() {
        {
            let mut pm = PowerMenu::write();
            pm.pending = Some(act);
            pm.yes = true;
            pm.lines.clear();
        }
        fill_lines(act);
        return;
    }
    run(act);
}

pub fn run(act: Act) {
    close();
    match act {
        Act::Lock => crate::lock::lock(),
        Act::Sleep => sleep_now(),
        // выход: mango закрывается сам (`mmsg dispatch quit`, как в старом шелле; у нынешнего mmsg ключа -d нет). Если
        // через 4 с сеанс всё ещё жив (mango завис на выходе) — сеанс закрывает logind: выход обязан выходить
        // log out: mango closes itself (`mmsg dispatch quit`, as in the old shell; today's mmsg has no -d switch). If the
        // session is still alive 4 s later (mango hung on the way out), logind closes the session: logging out must log out
        // prismshell (19.11, «выход из сессии не работает»): по шагам, и каждый шаг пишется в ~/.local/state/prismshell/leave.log,
        // чтобы было видно, где застряло: mmsg quit → 3 с → mango всё ещё жив — SIGTERM → 2 с — SIGKILL → сеанс через logind
        // step by step, each step written to ~/.local/state/prismshell/leave.log so it's clear where it got stuck: mmsg quit → 3 s →
        // mango still alive: SIGTERM → 2 s: SIGKILL → the session through logind
        Act::Logout => leave(true, LOGOUT),
        Act::Reboot => leave(false, r#"st="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell"; mkdir -p "$st"; echo "$(date '+%F %T') ребут / reboot" >> "$st/leave.log"; systemctl reboot >> "$st/leave.log" 2>&1 || loginctl reboot >> "$st/leave.log" 2>&1"#),
        Act::Poweroff => leave(false, r#"st="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell"; mkdir -p "$st"; echo "$(date '+%F %T') выкл / poweroff" >> "$st/leave.log"; systemctl poweroff >> "$st/leave.log" 2>&1 || loginctl poweroff >> "$st/leave.log" 2>&1"#),
    }
}

const LOGOUT: &str = r#"st="${XDG_STATE_HOME:-$HOME/.local/state}/prismshell"; mkdir -p "$st"; log="$st/leave.log";
say() { echo "$(date '+%F %T') $*" >> "$log"; }
say "выход / logout: mmsg dispatch quit"
mmsg dispatch quit >> "$log" 2>&1; say "mmsg: код / code $?"
for i in 1 2 3 4 5 6; do pgrep -x mango >/dev/null || { say "mango закрылся / mango closed"; exit 0; }; sleep 0.5; done
say "mango ещё жив — SIGTERM / mango still alive: SIGTERM"; pkill -TERM -x mango
for i in 1 2 3 4; do pgrep -x mango >/dev/null || { say "mango закрылся / mango closed"; exit 0; }; sleep 0.5; done
say "mango ещё жив — SIGKILL / mango still alive: SIGKILL"; pkill -KILL -x mango; sleep 1
pgrep -x mango >/dev/null || { say "mango закрылся / mango closed"; exit 0; }
sid="${XDG_SESSION_ID:-$(loginctl show-user "$(id -un)" -p Display --value 2>/dev/null)}"
say "logind: terminate-session $sid"; [ -n "$sid" ] && loginctl terminate-session "$sid" >> "$log" 2>&1; say "logind: код / code $?""#;

// сон: сначала блокировка, и только когда она на экране — засыпаем / sleep: lock first, and only once it's on screen, sleep
pub fn sleep_now() {
    crate::lock::lock_for_sleep();
    sys::bg(|| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) && !(crate::lock::locked() && crate::lock::shown() && start.elapsed() > Duration::from_millis(700)) {
            std::thread::sleep(Duration::from_millis(50));
        }
        sys::sh("systemctl suspend 2>/dev/null || loginctl suspend", &[]);
    });
}

// уйти: играющий MPD — на паузу и пометка «продолжить после входа» (как в старом шелле), потом сама команда
// leave: a playing MPD goes on pause with a "resume after login" mark (as in the old shell), then the command itself
fn leave(logout: bool, cmd: &'static str) {
    let resume = crate::theme::mpd_resume(logout);
    // какие программы открыты — запустить их снова после входа (session.rs) / which programs are open: launch them again after
    // login (session.rs)
    crate::session::save();
    // экран плавно уходит в темноту, музыка затихает, а не обрывается (неко, 16.12) / the screen fades into the dark and the
    // music dies down instead of being cut off (neko, 16 Dec)
    crate::lock::fade_out();
    let t0 = Instant::now();
    sys::bg(move || {
        let playing = sys::run(&["mpc", "status"]).out.contains("[playing]");
        if playing {
            // громкость MPD — шагами вниз, после паузы прежняя (продолжит с неё) / MPD's volume steps down, after the pause the old
            // one comes back (it resumes at it)
            let vol: Option<u32> = sys::run(&["mpc", "volume"]).out.split(|c: char| !c.is_ascii_digit()).find(|x| !x.is_empty())
                .and_then(|x| x.parse().ok());
            if let Some(v) = vol.filter(|v| *v > 0) {
                for i in 1..=8u32 {
                    sys::run(&["mpc", "-q", "volume", &(v * (8 - i) / 8).to_string()]);
                    std::thread::sleep(Duration::from_millis(45));
                }
                sys::run(&["mpc", "-q", "pause"]);
                sys::run(&["mpc", "-q", "volume", &v.to_string()]);
            }
            sys::run(&["mpc", "-q", "pause"]);
            if resume {
                let state = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()));
                let dir = format!("{state}/prismshell");
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(format!("{dir}/mpd-resume"), "");
            }
        }
        // отдельным сеансом, как в старом шелле (execDetached): mango при выходе закрывает шелл, и команда, которая была
        // нашим ребёнком, не должна умирать вместе с ним / as a separate session, like the old shell (execDetached): on the way
        // out mango closes the shell, and a command that was our child must not die with it
        // темнота успела лечь / the dark has had time to settle
        if let Some(rest) = Duration::from_millis(520).checked_sub(t0.elapsed()) {
            std::thread::sleep(rest);
        }
        sys::spawn(&["setsid", "-f", "sh", "-c", cmd]);
    });
}

// что случится — для шага подтверждения / what will happen, for the confirmation step
fn consequences(act: Act) -> Vec<String> {
    let mut out = Vec::new();
    let n = crate::mango::Mango::read().clients.len();
    if n > 0 {
        let rich = if crate::l10n::english() {
            if n == 1 { String::from("one window will close. it won't say goodbye.") } else { format!("{n} windows will close. they won't say goodbye.") }
        } else if n == 1 {
            String::from("закроется одно окно. оно не попрощается.")
        } else {
            format!("закроется окон: {n}. они не попрощаются.")
        };
        out.push(crate::l10n::vs(format!("{}{n}", t("закроются окна: ")), rich));
    } else {
        out.push(crate::l10n::v("открытых окон нет", "открытых окон нет. терять нечего.").to_string());
    }
    if sys::run(&["mpc", "status"]).out.contains("[playing]") {
        out.push(if crate::theme::mpd_resume(act == Act::Logout) {
            crate::l10n::v("музыка встанет на паузу и продолжится после входа", "музыка встанет на паузу. продолжит, когда вернёшься.").to_string()
        } else {
            crate::l10n::v("музыка встанет на паузу", "музыка встанет на паузу. сама она не продолжит.").to_string()
        });
    }
    out
}

// когда открыли: пробел из самого Super+Space (автоповтор, пока держишь) не должен сразу нажать кнопку
// when it was opened: the Space of Super+Space itself (auto-repeat while held) must not press a button right away
static OPENED: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn on_key(k: Key) {
    if k == Key::Space && OPENED.lock().ok().and_then(|o| *o).is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(450)) {
        return;
    }
    let list = order();
    let (pending, sel, yes) = {
        let pm = PowerMenu::read();
        (pm.pending, pm.sel, pm.yes)
    };
    if let Some(act) = pending {
        match k {
            Key::Escape => PowerMenu::write().pending = None,
            Key::Left | Key::Right | Key::Tab => PowerMenu::write().yes = !yes,
            // пробел — как Enter (неко: «пробел для выбора не работает») / Space works like Enter (neko: "Space doesn't select")
            Key::Enter | Key::Space => {
                if yes { run(act) } else { PowerMenu::write().pending = None }
            }
            Key::Character(c) if matches!(c.to_lowercase().next(), Some('y' | 'н' | 'д')) => run(act),
            Key::Character(c) if matches!(c.to_lowercase().next(), Some('n' | 'т')) => PowerMenu::write().pending = None,
            _ => {}
        }
        return;
    }
    match k {
        Key::Escape => if !crate::menu::esc_first() { close() },
        Key::Left => PowerMenu::write().sel = (sel + list.len() - 1) % list.len(),
        Key::Right | Key::Tab => PowerMenu::write().sel = (sel + 1) % list.len(),
        Key::Enter | Key::Space => {
            if let Some(a) = list.get(sel) {
                press(*a)
            }
        }
        Key::Character(c) => {
            let c = c.to_lowercase().next().unwrap_or(c);
            // a / d — тоже влево / вправо, как в старом шелле / a / d also move left / right, as in the old shell
            if c == 'a' || c == 'ф' {
                PowerMenu::write().sel = (sel + list.len() - 1) % list.len();
            } else if c == 'd' || c == 'в' {
                PowerMenu::write().sel = (sel + 1) % list.len();
            } else if let Some(a) = list.iter().find(|a| {
                let (l, r) = a.key();
                c == l || c == r
            }) {
                press(*a);
            }
        }
        _ => {}
    }
}

// где курсор в карточке — для меню по ПКМ / where the cursor is in the card, for right-click menus
thread_local! {
    static POINTER: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
}

fn card_w(n: usize) -> f32 {
    n as f32 * BTN_W + (n.saturating_sub(1)) as f32 * SPACING + PAD * 2.0
}

fn pointer_anchor(n: usize) -> crate::menu::Anchor {
    let (px, py) = POINTER.with(|c| c.get());
    let (sw, sh) = crate::ui::screen();
    let (x0, y0) = ((sw - card_w(n)) / 2.0, (sh - card_h()) / 2.0);
    crate::menu::Anchor::BottomLeft { left: x0 + px, bottom: sh - (y0 + py), screen_w: sw }
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let pm = PowerMenu::read();
    let k = pm.k.value();
    if !pm.open && k < 0.01 {
        return crate::popup::idle("prismshell-power");
    }
    let (sel, pending, yes, open, conseq) = (pm.sel, pm.pending, pm.yes, pm.open, pm.lines.clone());
    drop(pm);
    let hov = Hover::read();
    let list = order();
    let n = list.len();
    let w = card_w(n);
    let inner = w - PAD * 2.0;
    let hints = crate::theme::hints();

    let uptime = crate::sysinfo::SysInfo::read().uptime_text();
    let head = Row::new(children![
        label(format!("{}{}", t("до встречи, "), crate::theme::user_name()), 14.0, th.text.c()).weight(amane::Weight::Bold),
        gap(Parent, 1.0),
        label(format!("{}{uptime}", t("в сети ")), 12.0, th.text_dim.c()),
    ]).width(Parent).height(24.0).align(Center);

    let body: Box<dyn Widget> = match pending {
        None => {
            let btns: Vec<Box<dyn Widget>> = list.iter().enumerate().map(|(i, a)| -> Box<dyn Widget> {
                let a = *a;
                let id = crate::ui::id(format!("pm-{i}"));
                let hot = i == sel;
                let danger = a == Act::Poweroff;
                let bg = if hot { if danger { th.danger.c() } else { th.accent.c() } } else if hov.is(id) { th.surface_hi.c() } else { th.surface.c() };
                let fg = if hot { th.on_accent.c() } else { th.text.c() };
                let letter = a.key().0.to_ascii_uppercase().to_string();
                let chip = Rectangle::new().width(22.0).height(18.0).radius(6.0)
                    .fill(if hot { th.on_accent.a(0.15) } else { th.tonal() })
                    .align_child(Center, Center)
                    .child(label(letter, 10.0, if hot { th.on_accent.c() } else { th.text_dim.c() }));
                let hint_row: Box<dyn Widget> = if hints { Box::new(Rectangle::new().width(BTN_W).height(18.0).align_child(Center, Center).child(chip)) }
                    else { Box::new(gap(1.0, 1.0)) };
                Box::new(Rectangle::new().width(BTN_W).height(if hints { BTN_H } else { BTN_H - 24.0 }).radius(if hot { 28.0 } else { BTN_W / 2.0 })
                    .fill(bg).border(1.0, if hot { Color::TRANSPARENT } else { th.line.c() })
                    .cursor(Pointer).align_child(Center, Center)
                    .on_hover(move |inside| {
                        Hover::set(id, inside);
                        if inside {
                            PowerMenu::write().sel = i;
                        }
                    })
                    .on_click(move |b| match b {
                        amane::Button::Right => crate::objects::power_action(a, pointer_anchor(n)),
                        _ => press(a),
                    })
                    .child(Column::new(children![
                        Rectangle::new().width(BTN_W).height(30.0).align_child(Center, Center)
                            .child(icon(a.glyph(), 24.0, if hot { th.on_accent.c() } else { th.accent.c() })),
                        Rectangle::new().width(BTN_W).height(18.0).align_child(Center, Center).child(label(a.label(), 13.0, fg)),
                        Row::new(vec![hint_row]),
                    ]).gap(6.0)))
            }).collect();
            // кнопки приходят по очереди слева направо / the buttons arrive one after another, left to right
            Box::new(Rectangle::new().width(inner).height(if hints { BTN_H } else { BTN_H - 24.0 }).child(Row::new(crate::motion::stagger(btns, k, 16.0)).gap(SPACING)))
        }
        Some(act) => {
            // шаг подтверждения: что случится и две кнопки / the confirmation step: what will happen and two buttons
            let lines: Vec<Box<dyn Widget>> = conseq.into_iter()
                .map(|l| Box::new(label(l, 12.0, th.text_dim.c())) as Box<dyn Widget>).collect();
            let btn = |id: &'static str, text: String, hint: &str, on: bool, danger: bool, f: Box<dyn Fn()>| -> Box<dyn Widget> {
                let txt = format!("{text}  {hint}");
                let bw = text_width(&txt, 13.0) + 44.0;
                let bg = if on { if danger { th.danger.c() } else { th.accent.c() } } else if hov.is(id) { th.surface_hi.c() } else { th.surface.c() };
                Box::new(Rectangle::new().width(bw).height(40.0).radius(Full).fill(bg).border(1.0, if on { Color::TRANSPARENT } else { th.line.c() })
                    .cursor(Pointer).align_child(Center, Center)
                    .on_hover(move |inside| Hover::set(id, inside))
                    .on_click(move |_| f())
                    .child(Row::new(children![
                        label(text.clone(), 13.0, if on { th.on_accent.c() } else { th.text.c() }),
                        label(hint.to_string(), 11.0, if on { th.on_accent.a(0.7) } else { th.text_dim.c() }),
                    ]).gap(8.0).align(Center)))
            };
            let danger = act == Act::Poweroff || act == Act::Reboot;
            Box::new(Rectangle::new().width(inner).height(if hints { BTN_H } else { BTN_H - 24.0 }).align_child(amane::Start, Center).child(Row::new(children![
                Rectangle::new().width(72.0).height(72.0).radius(24.0).fill(if danger { th.danger.a(0.18) } else { th.tonal() })
                    .align_child(Center, Center).child(icon(act.glyph(), 28.0, if danger { th.danger.c() } else { th.accent.c() })),
                gap(18.0, 1.0),
                Column::new(vec![
                    Box::new(label(act.question(), 18.0, th.text.c()).weight(amane::Weight::Bold)) as Box<dyn Widget>,
                    Box::new(Column::new(lines).gap(2.0)),
                    Box::new(gap(1.0, 6.0)),
                    Box::new(Row::new(vec![
                        btn("pm-no", t("отмена").to_string(), if hints { "Esc · N" } else { "" }, !yes, false, Box::new(|| PowerMenu::write().pending = None)),
                        btn("pm-yes", act.verb().to_string(), if hints { "Enter · Y" } else { "" }, yes, danger, Box::new(move || run(act))),
                    ]).gap(10.0)),
                ]).gap(4.0),
            ]).align(Center)))
        }
    };
    drop(hov);

    let foot = if !hints {
        String::new()
    } else if pending.is_some() {
        t("Esc — назад к выбору · ←/→ — отмена или да").to_string()
    } else {
        t("←/→ или A/D — выбрать · Enter, пробел или буква — нажать · ПКМ — ещё · Esc — закрыть").to_string()
    };
    let card = Rectangle::new().width(w).height(card_h()).radius(32.0).fill(th.frame.c()).border(1.0, th.line.c())
        .shadow(Shadow::drop("#000000").opacity(0.4).blur(28.0).offset(0.0, 10.0))
        .padding(Padding { top: 18.0, right: PAD, bottom: 14.0, left: PAD })
        .on_move(|p| POINTER.with(|c| c.set((p.x, p.y))))
        // клик по карточке не закрывает меню питания, только меню по ПКМ / a click on the card doesn't close the power menu, only a right-click menu
        .on_click(|_| if crate::state::Ui::read().menu.is_some() { crate::menu::close() })
        .child(Column::new(children![
            head,
            gap(1.0, 14.0),
            Row::new(vec![body]),
            gap(1.0, 12.0),
            Rectangle::new().width(inner).height(if hints { 16.0 } else { 0.0 }).align_child(Center, Center).child(label(foot, 10.0, th.text_dim.c())),
        ]));

    LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if open { Keyboard::Exclusive } else { Keyboard::None })
        .namespace("prismshell-power")
        .on_key(on_key)
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
        // затемнение: клик мимо карточки — закрыть / the dim backdrop: a click outside the card closes it
        .child(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (90.0 * k) as u8))
            .align_child(Center, Center)
            // открыто меню по ПКМ — сначала закрыть его / a right-click menu is open: close it first
            .on_click(|_| {
                if crate::state::Ui::read().menu.is_some() {
                    crate::menu::close();
                } else if PowerMenu::read().open {
                    close();
                }
            })
            .child(crate::motion::pop(card, k)))
}
