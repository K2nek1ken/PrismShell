// свой polkit-агент (как PolkitDialog.qml старого шелла): когда программа просит прав (pkexec, удаление пакета,
// крышка ноутбука, часовой пояс…), появляется окно пароля и сразу забирает клавиатуру. Без агента такие запросы
// молча отказывают. Пароль проверяет сам polkit через свой помощник (сокет /run/polkit/agent-helper.socket или
// setuid-программа polkit-agent-helper-1) — шелл пароль не хранит и не проверяет сам
// our own polkit agent (like the old shell's PolkitDialog.qml): when a program asks for privileges (pkexec, uninstalling a
// package, the laptop lid, the timezone…), a password window appears and takes the keyboard right away. Without an agent such
// requests silently fail. The password is checked by polkit itself through its helper (the /run/polkit/agent-helper.socket
// socket or the setuid polkit-agent-helper-1 program): the shell neither stores nor checks the password itself

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;
use std::time::Duration;

use amane::{
    Center, Color, Column, Full, Key, Keyboard, Layer, LayerWindow, Padding, Parent, Pointer, Rectangle, Row, Service,
    TextInput, Zone, children, Canvas, Stack,
};
use zbus::zvariant::{OwnedValue, Value};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const PW: &str = "polkit-pw";
const PATH: &str = "/org/prismshell/PolicyKit1/AuthenticationAgent";

#[derive(Clone, PartialEq)]
enum Phase {
    Ask,
    Checking,
}

#[derive(Clone)]
struct Request {
    cookie: String,
    message: String,
    action: String,
    user: String,
    phase: Phase,
    error: String,
    // чем закончилось: Some(true) — пароль принят, Some(false) — отмена / how it ended: Some(true) accepted, Some(false) cancelled
    done: Option<bool>,
}

static REQ: Mutex<Option<Request>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Option<Request>) -> R) -> R {
    let mut g = REQ.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut g)
}

// окну — перерисоваться / the window: redraw
fn poke() {
    Hover::set("polkit-poke", true);
    Hover::set("polkit-poke", false);
}

// ─── D-Bus: интерфейс агента / D-Bus: the agent interface ───

struct Agent;

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(&self, action_id: String, message: String, _icon_name: String, _details: HashMap<String, String>,
                                  cookie: String, identities: Vec<(String, HashMap<String, OwnedValue>)>) -> zbus::fdo::Result<()> {
        crate::sounds::play("auth");
        // кто подтверждает: сам пользователь, если он в списке, иначе первый (обычно root) / who confirms: the user themself if listed, else the first (usually root)
        let me = unsafe { libc::getuid() };
        let uids: Vec<u32> = identities.iter().filter(|(k, _)| k == "unix-user")
            .filter_map(|(_, d)| d.get("uid").and_then(|v| u32::try_from(v).ok())).collect();
        let uid = if uids.contains(&me) { me } else { uids.first().copied().unwrap_or(0) };
        let user = user_name(uid);
        let busy = with(|r| {
            if r.as_ref().map(|x| x.done.is_none()).unwrap_or(false) {
                return true;
            }
            *r = Some(Request { cookie: cookie.clone(), message, action: action_id, user, phase: Phase::Ask, error: String::new(), done: None });
            false
        });
        if busy {
            return Err(zbus::fdo::Error::Failed(String::from("another authentication is in progress")));
        }
        TextInput::set_text(PW, "");
        poke();
        // ждём ответа окна / wait for the window's answer
        loop {
            async_io::Timer::after(Duration::from_millis(80)).await;
            let state = with(|r| r.as_ref().filter(|x| x.cookie == cookie).map(|x| x.done));
            match state {
                Some(Some(true)) => {
                    with(|r| *r = None);
                    poke();
                    return Ok(());
                }
                Some(Some(false)) | None => {
                    with(|r| if r.as_ref().map(|x| x.cookie == cookie).unwrap_or(false) { *r = None });
                    poke();
                    return Err(zbus::fdo::Error::Failed(String::from("cancelled")));
                }
                Some(None) => {}
            }
        }
    }

    async fn cancel_authentication(&self, cookie: String) {
        with(|r| if let Some(x) = r.as_mut().filter(|x| x.cookie == cookie) { x.done = Some(false) });
        poke();
    }
}

fn user_name(uid: u32) -> String {
    unsafe {
        let p = libc::getpwuid(uid);
        if p.is_null() || (*p).pw_name.is_null() {
            return String::from("root");
        }
        std::ffi::CStr::from_ptr((*p).pw_name).to_string_lossy().into_owned()
    }
}

// регистрация агента для своего процесса (polkit сам найдёт сеанс) / register the agent for our process (polkit finds the session itself)
fn run() -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::system()?;
    conn.object_server().at(PATH, Agent)?;
    let pid = std::process::id();
    // время старта процесса — поле 22 в /proc/self/stat / the process start time: field 22 in /proc/self/stat
    let start: u64 = std::fs::read_to_string("/proc/self/stat").ok()
        .and_then(|s| s.rfind(')').and_then(|i| s.get(i + 2..)?.split_whitespace().nth(19)?.parse().ok())).unwrap_or(0);
    let mut details: HashMap<&str, Value> = HashMap::new();
    let subject: (&str, HashMap<&str, Value>) = match std::env::var("XDG_SESSION_ID").ok().filter(|s| !s.is_empty()) {
        Some(sid) => {
            details.insert("session-id", Value::from(sid));
            ("unix-session", details)
        }
        None => {
            details.insert("pid", Value::from(pid));
            details.insert("start-time", Value::from(start));
            ("unix-process", details)
        }
    };
    let lang = std::env::var("LANG").unwrap_or_else(|_| String::from("C"));
    conn.call_method(Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority",
                     Some("org.freedesktop.PolicyKit1.Authority"), "RegisterAuthenticationAgent",
                     &(subject, lang.as_str(), PATH))?;
    // соединение держим живым — по нему приходят запросы / keep the connection alive: requests arrive over it
    loop {
        std::thread::sleep(Duration::from_secs(3600));
        let _ = &conn;
    }
}

pub fn start() {
    std::thread::spawn(|| {
        // polkitd может подняться позже шелла — пробуем несколько раз / polkitd may come up after the shell, so retry a few times
        for _ in 0..10 {
            match run() {
                Ok(()) => return,
                Err(e) => {
                    eprintln!("prismshell: polkit: {e}");
                    std::thread::sleep(Duration::from_secs(5));
                }
            }
        }
    });
}

// ─── проверка пароля помощником polkit / checking the password with polkit's helper ───

fn helper_path() -> Option<&'static str> {
    ["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1", "/usr/libexec/polkit-1/polkit-agent-helper-1"]
        .into_iter().find(|p| std::path::Path::new(p).exists())
}

// разговор с помощником: он задаёт вопросы PAM, мы отвечаем паролем; в конце SUCCESS или FAILURE
// the conversation with the helper: it asks PAM questions, we answer with the password; SUCCESS or FAILURE at the end
fn converse(mut out: impl Write, input: impl std::io::Read, password: &str) -> (bool, String) {
    let mut info = String::new();
    for line in BufReader::new(input).lines() {
        let Ok(line) = line else { break };
        let l = line.trim_end();
        if l.starts_with("PAM_PROMPT_ECHO_OFF") || l.starts_with("PAM_PROMPT_ECHO_ON") {
            if writeln!(out, "{password}").and_then(|_| out.flush()).is_err() {
                break;
            }
        } else if let Some(m) = l.strip_prefix("PAM_ERROR_MSG ").or_else(|| l.strip_prefix("PAM_TEXT_INFO ")) {
            info = m.to_string();
        } else if l == "SUCCESS" {
            return (true, info);
        } else if l == "FAILURE" {
            return (false, info);
        }
    }
    (false, info)
}

fn check(user: &str, cookie: &str, password: &str) -> (bool, String) {
    // сначала сокет (новые polkit), потом setuid-помощник / the socket first (new polkit), then the setuid helper
    if std::path::Path::new("/run/polkit/agent-helper.socket").exists() {
        if let Ok(mut s) = std::os::unix::net::UnixStream::connect("/run/polkit/agent-helper.socket") {
            if writeln!(s, "{user}\n{cookie}").is_ok() {
                if let Ok(r) = s.try_clone() {
                    return converse(s, r, password);
                }
            }
        }
    }
    let Some(helper) = helper_path() else { return (false, t("не нашла polkit-agent-helper-1").to_string()) };
    let Ok(mut child) = std::process::Command::new(helper).arg(user)
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn()
    else { return (false, String::new()) };
    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let _ = writeln!(stdin, "{cookie}");
    let res = converse(stdin, stdout, password);
    let _ = child.wait();
    res
}

fn submit() {
    let pw = TextInput::text(PW);
    let Some((user, cookie)) = with(|r| {
        let x = r.as_mut()?;
        if x.phase == Phase::Checking {
            return None;
        }
        x.phase = Phase::Checking;
        x.error.clear();
        Some((x.user.clone(), x.cookie.clone()))
    }) else { return };
    TextInput::set_text(PW, "");
    poke();
    std::thread::spawn(move || {
        let (ok, msg) = check(&user, &cookie, &pw);
        with(|r| if let Some(x) = r.as_mut().filter(|x| x.cookie == cookie) {
            if ok {
                x.done = Some(true);
            } else {
                // неверно — можно ещё раз / wrong: you can try again
                x.phase = Phase::Ask;
                x.error = if msg.is_empty() { t("не подошёл — попробуй ещё раз").to_string() } else { msg };
            }
        });
        poke();
    });
}

fn cancel() {
    with(|r| if let Some(x) = r.as_mut() { x.done = Some(false) });
    poke();
}

// показать окно без настоящего запроса — проверить вид и разговор с помощником (пароль не подойдёт: печенья нет)
// show the window without a real request: to check the look and the helper conversation (the password won't fit: no cookie)
pub fn test() {
    with(|r| *r = Some(Request {
        cookie: String::from("prismshell-test"),
        message: t("Это проверка окна пароля: так оно выглядит, когда программе нужны права").to_string(),
        action: String::from("org.prismshell.test"),
        user: user_name(unsafe { libc::getuid() }),
        phase: Phase::Ask,
        error: String::new(),
        done: None,
    }));
    TextInput::set_text(PW, "");
    poke();
}

// ─── окно / the window ───

pub fn view() -> LayerWindow {
    let ns = "prismshell-polkit";
    let req = with(|r| r.clone().filter(|x| x.done.is_none()));
    let Some(req) = req else {
        crate::popup::lowered(ns);
        return crate::popup::idle(ns);
    };
    let th = Theme::read();
    let hov = Hover::read();
    let checking = req.phase == Phase::Checking;
    let w = 420.0;
    // по языку менеджеров (13.11): без обводки; в шапке крутящаяся акцентная печенька с ключом; символы пароля — фигуры M3E,
    // как на блокировке и в Wi-Fi (pwshapes); ошибка — тоном поля, а не красной рамкой; «отмена» серая, «подтвердить» акцентом.
    // Окно — полноэкранный слой с затемнением, карточка посередине: центрирование не зависит от композитора
    // in the managers' language (13 Nov): no outline; a turning accent cookie with a key in the heading; the password's
    // characters are M3E shapes, as on the lock screen and in Wi-Fi (pwshapes); an error tints the field instead of a red
    // frame; "cancel" is grey, "confirm" the accent. The window is a full-screen dimmed layer with the card in the middle, so the
    // centring doesn't depend on the compositor
    let btn = |id: &'static str, text: &str, strong: bool, f: fn()| {
        let bw = (crate::ui::text_width(text, 12.5) + 44.0).max(120.0);
        Rectangle::new().width(bw).height(40.0).radius(amane::Own(20.0))
            .fill(match (strong, hov.is(id)) {
                (true, false) => th.accent.c(),
                (true, true) => crate::theme::tone_of(th.accent, 0.85, 0.5),
                (false, false) => th.surface_hi.c(),
                (false, true) => th.text.a(0.16),
            })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| f())
            .child(label(text.to_string(), 12.5, if strong { th.on_accent.c() } else { th.text.c() }).weight(amane::Weight::Bold))
    };
    let msg_h = amane::Text::new(req.message.clone()).font(crate::theme::font()).size(crate::ui::fs(12.0)).weight(crate::theme::base_weight()).wrap().height_in(w - 48.0);
    // действие и ошибка тоже переносятся, окно растёт под них / the action and the error wrap too, the window grows to fit
    let act_h = crate::ui::para_h(&req.action, 9.0, w - 48.0, 2);
    let err_h = crate::ui::para_h(&req.error, 10.0, w - 48.0, 3).max(16.0);
    let cd = 52.0;
    let cookie = Rectangle::new().width(cd).height(cd).child(Stack::new(children![
        Canvas::new().width(cd).height(cd).shapes(vec![Box::new(amane::Shape::fill(
            crate::shapes::path(crate::forms::of(crate::forms::Role::DialogBadge), cd / 2.0, cd / 2.0, cd / 2.0, crate::kit::spin(&th)), th.accent.c()))]),
        Rectangle::new().width(cd).height(cd).align_child(Center, Center).child(icon("key", 20.0, th.on_accent.c())),
    ]));
    let bad = !req.error.is_empty();
    let field_fill = if bad { crate::theme::tone_of(th.danger, 0.24, 0.6) } else { th.surface.c() };
    let fw = w - 48.0 - 36.0;
    let hint = label(if checking { t("проверяю…") } else { t("пароль") }.to_string(), crate::ui::fs(12.5), th.text_dim.c());
    let field = Rectangle::new().width(Parent).height(44.0).radius(amane::Own(22.0)).fill(field_fill)
        .padding(Padding { top: 0.0, right: 18.0, bottom: 0.0, left: 18.0 }).align_child(amane::Start, Center)
        .child(crate::pwshapes::field(PW, TextInput::new(PW).focused().size(crate::ui::fs(13.0)).color(th.text.c()).on_submit(|_| submit()),
            fw, 44.0, if bad { th.danger.c() } else { th.accent.c() }, Box::new(hint)));
    // высота — сумма: поля 48, шапка 52, промежутки 14+4+14+6+8, поле 44, кнопки 40 / the height is the sum: padding 48, the
    // heading 52, the gaps 14+4+14+6+8, the field 44, the buttons 40
    let card = Rectangle::new().width(w).height(230.0 + msg_h + act_h + err_h).radius(amane::Own(28.0)).fill(th.frame.c())
        .padding(24.0)
        .child(Column::new(children![
            Row::new(children![
                cookie,
                gap(14.0, 1.0),
                Column::new(children![
                    label(t("нужен пароль"), 18.0, th.text.c()).weight(amane::Weight::Bold),
                    label(format!("{}{}", t("от имени "), req.user), 11.0, th.text_dim.c()),
                ]).gap(2.0),
            ]).align(Center),
            gap(1.0, 14.0),
            crate::kit::wrap_label(&req.message, 12.0, th.text.c(), w - 48.0),
            gap(1.0, 4.0),
            crate::ui::para(req.action.clone(), 9.0, th.text_dim.c(), w - 48.0, 2),
            gap(1.0, 14.0),
            field,
            gap(1.0, 6.0),
            Rectangle::new().width(Parent).height(err_h).child(crate::ui::para(req.error.clone(), 10.0, th.danger.c(), w - 48.0, 3)),
            gap(1.0, 8.0),
            Row::new(children![gap(Parent, 1.0), btn("polkit-cancel", t("отмена"), false, cancel), gap(8.0, 1.0),
                               btn("polkit-ok", t("подтвердить"), true, submit)]).width(Parent),
        ]).width(Parent));
    drop(hov);
    crate::popup::raise(ns, LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(Keyboard::Exclusive)
        .namespace(ns)
        .on_key(|k| if k == Key::Escape { cancel() })
        .child(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 128)).align_child(Center, Center).child(card)))
}
