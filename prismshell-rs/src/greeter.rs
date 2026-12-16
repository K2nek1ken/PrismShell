// свой экран входа (неко, 15.11: «последний хвост quickshell» — nyagreet). `prismshell greeter` запускает greetd внутри
// маленького mango (prism.sh --greeter). Вид — как у нашей блокировки: размытые обои, плитка с замком крутится и раскрывается
// в группу, в ней часы, дата, аватар, имя, поле пароля с фигурками (pwshapes.rs), раскладка и сеанс; верный пароль —
// экран уходит в темноту, из которой сеанс и встаёт (lock::login_reveal).
// Приветствие работает от пользователя greeter, до домашних папок ему не достать. Поэтому шелл в сеансе сам выкладывает свою
// тему, обои (кадр) и аватар в /var/lib/prismshell/greeter/<логин>/ (папку заводит prism.sh --greeter), а приветствие
// раскладывает их в свой временный HOME — и Theme, аватар, шрифты работают тем же кодом, что в шелле.
// Пароль проверяет greetd (его протокол: длина u32 + JSON по $GREETD_SOCK).
// our own login screen (neko, 15 Nov: "the last bit of quickshell", nyagreet). `prismshell greeter` is started by greetd inside
// a small mango (prism.sh --greeter). It looks like our lock: the blurred wallpaper, the lock tile spins and unfolds into the
// group with the clock, the date, the avatar, the name, the password field with shapes (pwshapes.rs), the layout and the
// session; a right password takes the screen to the dark the session then rises out of (lock::login_reveal).
// The greeter runs as the greeter user and can't reach home folders, so the shell in the session puts its theme, wallpaper
// (a still) and avatar into /var/lib/prismshell/greeter/<login>/ itself (prism.sh --greeter makes the folder), and the greeter
// lays them out in its own temporary HOME: Theme, the avatar and the fonts then work with the shell's own code.
// greetd checks the password (its protocol: a u32 length + JSON over $GREETD_SOCK).

use std::cell::Cell;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use amane::{
    App, Center, Color, Column, Full, Image, Key, Keyboard, LayerWindow, Monitor, Parent, Pointer, Rectangle, Row, Service,
    Shadow, Stack, TextInput, Widget, children,
};
use serde_json::{Value, json};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const PW: &str = "greeter-pw";
// общая папка: шелл пишет, приветствие читает / the shared folder: the shell writes, the greeter reads
pub const SHARED: &str = "/var/lib/prismshell/greeter";
// запуск сеанса с журналом (ставит prism.sh --greeter) / starting a session with a log (prism.sh --greeter installs it)
const SESSION_SH: &str = "/usr/local/lib/prismshell/session.sh";
// что из папки настроек нужно приветствию / what the greeter needs from the settings folder
const FILES: [&str; 3] = ["settings.json", "palette.json", "accent.txt"];

// ─── шелл в сеансе: выложить тему для приветствия / the shell in the session: put the theme out for the greeter ───

fn my_shared() -> Option<PathBuf> {
    let d = Path::new(SHARED).join(crate::user::login());
    // папку заводит prism.sh --greeter; нет её — приветствие не наше, писать некуда / prism.sh --greeter makes the folder;
    // without it the greeter isn't ours and there's nowhere to write
    d.is_dir().then_some(d)
}

fn mtime(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

// копия через временный файл: приветствие не прочтёт половину / a copy through a temporary file: the greeter never reads half
fn put(from: &Path, to: &Path) {
    let tmp = to.with_extension("new");
    if fs::copy(from, &tmp).is_ok() {
        let _ = fs::rename(&tmp, to);
    }
}

fn export_once() {
    let Some(dst) = my_shared() else { return };
    let cfg = crate::theme::config_dir();
    for f in FILES {
        let (a, b) = (cfg.join(f), dst.join(f));
        if a.exists() && mtime(&a) != mtime(&b) && mtime(&a) > mtime(&b) {
            put(&a, &b);
        }
    }
    let face = crate::user::face();
    let to = dst.join("face");
    if face.exists() && mtime(&face) > mtime(&to) {
        put(&face, &to);
    }
    // курсор шелла (Prism, в цветах палитры) — mango экрана входа берёт его отсюда (XCURSOR_PATH в конфиге greetd)
    // the shell's cursor (Prism, in the palette's colours): the login screen's mango takes it from here (XCURSOR_PATH)
    let theme = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/icons").join(crate::cursor::THEME);
    let mark = theme.join("index.theme");
    let to_theme = dst.join("icons").join(crate::cursor::THEME);
    if mark.exists() && mtime(&mark) > mtime(&to_theme.join("index.theme")) {
        // папки icons ещё нет — cp -T её не создаёт, и курсор на экран входа не доезжал (неко, 15.12: «курсор в дм обычный»)
        // no icons folder yet: cp -T doesn't make it, and the cursor never reached the login screen (neko, 15 Dec)
        let _ = fs::create_dir_all(dst.join("icons"));
        let _ = std::process::Command::new("cp").arg("-rT").arg(&theme).arg(&to_theme).status();
        let _ = std::process::Command::new("touch").arg(to_theme.join("index.theme")).status();
    }
    // обои: кадр (у видео — постер), имя файла несёт расширение / the wallpaper: a still (a poster for videos), the name keeps
    // the extension
    let still = crate::wallpaper::still(&Theme::read().wallpaper);
    let mark = dst.join("wallpaper.from");
    if !still.is_empty() && fs::read_to_string(&mark).ok().as_deref() != Some(still.as_str()) {
        let ext = Path::new(&still).extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_lowercase();
        for e in fs::read_dir(&dst).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("wallpaper.") && e.file_name() != "wallpaper.from" {
                let _ = fs::remove_file(e.path());
            }
        }
        put(Path::new(&still), &dst.join(format!("wallpaper.{ext}")));
        let _ = fs::write(&mark, &still);
    }
}

// раз в 20 с — только сравнение времени файлов / every 20 s: only comparing file times
// (папки нет — экран входа не наш; смотрим раз в минуту: её могут завести, пока шелл работает) / (no folder: the login
// screen isn't ours; look once a minute: it may be made while the shell runs)
pub fn export_loop() {
    crate::sys::bg(|| loop {
        let ours = my_shared().is_some();
        if ours {
            export_once();
        }
        std::thread::sleep(Duration::from_secs(if ours { 20 } else { 60 }));
    });
}

// ─── приветствие: пользователи и сеансы / the greeter: users and sessions ───

#[derive(Clone)]
struct User {
    login: String,
    name: String,
}

#[derive(Clone)]
struct Session {
    id: String,
    name: String,
    exec: String,
    desktop: String,
}

fn users() -> Vec<User> {
    let mut v: Vec<User> = fs::read_to_string("/etc/passwd").unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        if f.len() < 7 {
            return None;
        }
        let uid: u32 = f[2].parse().ok()?;
        let shell = f[6];
        if !(1000..60000).contains(&uid) || shell.ends_with("nologin") || shell.ends_with("false") {
            return None;
        }
        let gecos = f[4].split(',').next().unwrap_or("").trim();
        Some(User { login: f[0].to_string(), name: if gecos.is_empty() { f[0].to_string() } else { gecos.to_string() } })
    }).collect();
    // с выложенной темой — вперёд: это те, кто живёт в нашем шелле / those with a theme put out go first: they live in our shell
    v.sort_by_key(|u| !Path::new(SHARED).join(&u.login).join("palette.json").exists());
    v
}

fn desktop_field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut main = false;
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            main = l == "[Desktop Entry]";
            continue;
        }
        if main {
            if let Some(v) = l.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                return Some(v.trim());
            }
        }
    }
    None
}

fn sessions() -> Vec<Session> {
    let mut v: Vec<Session> = Vec::new();
    for dir in ["/usr/local/share/wayland-sessions", "/usr/share/wayland-sessions"] {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else { continue };
            if desktop_field(&text, "Hidden") == Some("true") || desktop_field(&text, "NoDisplay") == Some("true") {
                continue;
            }
            let Some(exec) = desktop_field(&text, "Exec") else { continue };
            let id = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if v.iter().any(|s| s.id == id) {
                continue;
            }
            // коды полей (%f, %U…) сеансам не нужны / field codes (%f, %U…) mean nothing for sessions
            let exec = exec.split_whitespace().filter(|w| !(w.len() == 2 && w.starts_with('%'))).collect::<Vec<_>>().join(" ");
            let name = desktop_field(&text, "Name").unwrap_or(&id).to_string();
            let desktop = desktop_field(&text, "DesktopNames").and_then(|d| d.split(';').next()).filter(|d| !d.is_empty())
                .unwrap_or(&id).to_string();
            v.push(Session { id, name, exec, desktop });
        }
    }
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

// ─── состояние / the state ───

#[derive(Default)]
struct State {
    users: Vec<User>,
    user: usize,
    sessions: Vec<Session>,
    session: usize,
    checking: bool,
    failed: bool,
    fails: u32,
    // сообщение greetd/PAM («пароль устарел», «учётка заперта»…) / a message from greetd/PAM ("password expired", "locked"…)
    message: String,
    // промах не из-за пароля — его стоит назвать словами / a failure not about the password: worth naming in words
    broken: bool,
    // пароль верный, экран уходит в темноту / the password is right, the screen goes dark
    leaving: Option<Instant>,
    // сеанс уже просили запустить / the session start was already asked for
    starting: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/*
 * будильник главного цикла: amane::request_frame из другого потока цикл не будит — он только помечает «ещё кадр» для того,
 * кто рисует. Поэтому после верного пароля экран застывал на «проверяю…», пока курсор не шевельнётся (неко, 14.12), а
 * вход тогда шёл уже без затемнения. Запись в сервис будит цикл из любого потока
 * the main loop's alarm: amane::request_frame from another thread doesn't wake the loop, it only marks "one more frame" for
 * whoever draws. So after a right password the screen froze on "checking…" until the pointer moved (neko, 14 Dec). Writing
 * a service wakes the loop from any thread
 */
pub struct Tick {
    n: u64,
}

impl Service for Tick {
    fn new() -> Self {
        Tick { n: 0 }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

fn wake() {
    Tick::write().n += 1;
}
// соединение с greetd после удачной проверки — им же запускаем сеанс / the greetd connection after a good check: the session
// starts through it
static AUTHED: Mutex<Option<UnixStream>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(g.get_or_insert_with(State::default))
}

// куда запомнить последнего пользователя и сеанс: настоящий дом greeter (его HOME мы подменяем) / where to remember the last
// user and session: greeter's real home (we swap its HOME)
fn memory() -> PathBuf {
    let home = std::env::var("PRISM_GREETER_REAL_HOME").or_else(|_| std::env::var("HOME")).unwrap_or_else(|_| String::from("/tmp"));
    PathBuf::from(home).join(".cache/prismshell-greeter/last")
}

fn remember(login: &str, session: &str) {
    let p = memory();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    // время запуска: если сеанс тут же закрылся, следующее приветствие скажет об этом (иначе это выглядит как «экран входа
    // перезапустился после пароля»)
    // the start time: if the session closes right away, the next greeter says so (otherwise it looks like "the login screen
    // restarted after the password")
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let _ = fs::write(p, format!("{login}\n{session}\n{now}\n"));
}

// разложить тему выбранного пользователя во временный HOME — Theme сам перечитает файлы / lay the chosen user's theme out
// in the temporary HOME: Theme re-reads the files itself
fn lay_out(login: &str) {
    let src = Path::new(SHARED).join(login);
    let cfg = crate::theme::config_dir();
    let _ = fs::create_dir_all(&cfg);
    for f in FILES {
        let (a, b) = (src.join(f), cfg.join(f));
        if a.exists() {
            put(&a, &b);
        } else {
            let _ = fs::remove_file(&b);
        }
    }
    let wall = fs::read_dir(&src).into_iter().flatten().flatten().map(|e| e.path())
        .find(|p| p.file_stem().and_then(|s| s.to_str()) == Some("wallpaper") && p.extension().and_then(|e| e.to_str()) != Some("from"));
    let _ = fs::write(cfg.join("wallpaper.txt"), wall.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    let face = crate::user::face();
    if src.join("face").exists() {
        put(&src.join("face"), &face);
    } else {
        let _ = fs::remove_file(&face);
    }
    wake();
}

fn pick_user(step: i32) {
    let login = with(|s| {
        if s.users.is_empty() {
            return None;
        }
        let n = s.users.len() as i32;
        s.user = ((s.user as i32 + step).rem_euclid(n)) as usize;
        s.failed = false;
        s.message.clear();
        Some(s.users[s.user].login.clone())
    });
    if let Some(l) = login {
        lay_out(&l);
        TextInput::set_text(PW, "");
        crate::pwshapes::clear(PW);
    }
}

fn pick_session() {
    with(|s| {
        if !s.sessions.is_empty() {
            s.session = (s.session + 1) % s.sessions.len();
        }
    });
    wake();
}

// ─── greetd ───

fn send(sock: &mut UnixStream, msg: &Value) -> std::io::Result<Value> {
    let body = serde_json::to_vec(msg)?;
    sock.write_all(&(body.len() as u32).to_ne_bytes())?;
    sock.write_all(&body)?;
    let mut len = [0u8; 4];
    sock.read_exact(&mut len)?;
    let mut buf = vec![0u8; u32::from_ne_bytes(len) as usize];
    sock.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map_err(std::io::Error::other)
}

enum Auth {
    Ok(UnixStream),
    Wrong(String),
    Broken(String),
}

fn authenticate(login: &str, pw: &str) -> Auth {
    let Ok(path) = std::env::var("GREETD_SOCK") else { return Auth::Broken(t("нет GREETD_SOCK — приветствие запущено не greetd").to_string()) };
    let mut sock = match UnixStream::connect(&path) {
        Ok(s) => s,
        Err(e) => return Auth::Broken(format!("greetd: {e}")),
    };
    let _ = sock.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reply = match send(&mut sock, &json!({"type": "create_session", "username": login})) {
        Ok(r) => r,
        Err(e) => return Auth::Broken(format!("greetd: {e}")),
    };
    let mut said = String::new();
    let mut answered = false;
    loop {
        match reply["type"].as_str() {
            Some("success") => return Auth::Ok(sock),
            Some("auth_message") => {
                let kind = reply["auth_message_type"].as_str().unwrap_or("");
                let text = reply["auth_message"].as_str().unwrap_or("").trim().to_string();
                let next = match kind {
                    // пароль спрашивают второй раз (например, «смени пароль») — тут его не сменить / asked for a second
                    // time (say, "change your password"): it can't be changed here
                    "secret" | "visible" if answered => {
                        let _ = send(&mut sock, &json!({"type": "cancel_session"}));
                        return Auth::Broken(if text.is_empty() { t("PAM просит больше, чем пароль").to_string() } else { text });
                    }
                    "secret" | "visible" => {
                        answered = true;
                        json!({"type": "post_auth_message_response", "response": pw})
                    }
                    _ => {
                        if !text.is_empty() {
                            said = text;
                        }
                        json!({"type": "post_auth_message_response"})
                    }
                };
                reply = match send(&mut sock, &next) {
                    Ok(r) => r,
                    Err(e) => return Auth::Broken(format!("greetd: {e}")),
                };
            }
            Some("error") => {
                let _ = send(&mut sock, &json!({"type": "cancel_session"}));
                let desc = reply["description"].as_str().unwrap_or("").to_string();
                return if reply["error_type"].as_str() == Some("auth_error") {
                    Auth::Wrong(said)
                } else {
                    Auth::Broken(if desc.is_empty() { said } else { desc })
                };
            }
            _ => {
                let _ = send(&mut sock, &json!({"type": "cancel_session"}));
                return Auth::Broken(format!("greetd: {reply}"));
            }
        }
    }
}

fn submit(pw: String) {
    let login = with(|s| {
        if s.checking || s.leaving.is_some() || s.users.is_empty() {
            return None;
        }
        s.checking = true;
        s.message.clear();
        Some(s.users[s.user].login.clone())
    });
    let Some(login) = login else { return };
    crate::sys::bg(move || {
        let r = authenticate(&login, &pw);
        with(|s| {
            s.checking = false;
            match r {
                Auth::Ok(sock) => {
                    *AUTHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sock);
                    s.failed = false;
                    s.leaving = Some(Instant::now());
                }
                Auth::Wrong(msg) => {
                    s.failed = true;
                    s.broken = false;
                    s.fails += 1;
                    s.message = msg;
                }
                Auth::Broken(msg) => {
                    s.failed = true;
                    s.broken = true;
                    s.fails += 1;
                    s.message = msg;
                }
            }
        });
        wake();
    });
}

// темнота легла — запустить сеанс и уйти: greetd поднимет его, как только приветствие закроется / the dark is down: start the
// session and leave; greetd brings it up once the greeter closes
fn start_session() {
    let Some((login, sess)) = with(|s| {
        if s.starting {
            return None;
        }
        s.starting = true;
        Some((s.users.get(s.user)?.login.clone(), s.sessions.get(s.session).cloned()))
    }) else { return };
    crate::sys::bg(move || {
        let Some(mut sock) = AUTHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() else { return };
        // обёртка сеанса из prism.sh --greeter: журнал сеанса и dbus, если его нет (как у nyagreet, у которого вход работал);
        // без неё — как раньше / the session wrapper from prism.sh --greeter: a session log and dbus when missing (as nyagreet,
        // whose logins worked); without it, as before
        let wrapper = Path::new(SESSION_SH).exists();
        let (cmd, env, id) = match &sess {
            Some(s) if wrapper => (
                std::iter::once(SESSION_SH.to_string()).chain(s.exec.split_whitespace().map(String::from)).collect(),
                vec![String::from("XDG_SESSION_TYPE=wayland"), format!("XDG_SESSION_DESKTOP={}", s.id), format!("XDG_CURRENT_DESKTOP={}", s.desktop)],
                s.id.clone(),
            ),
            Some(s) => (
                vec![String::from("/bin/sh"), String::from("-c"), format!("exec {}", s.exec)],
                vec![String::from("XDG_SESSION_TYPE=wayland"), format!("XDG_SESSION_DESKTOP={}", s.id), format!("XDG_CURRENT_DESKTOP={}", s.desktop)],
                s.id.clone(),
            ),
            None => (vec![String::from("mango")], vec![String::from("XDG_SESSION_TYPE=wayland")], String::from("mango")),
        };
        match send(&mut sock, &json!({"type": "start_session", "cmd": cmd, "env": env})) {
            Ok(r) if r["type"].as_str() == Some("success") => {
                remember(&login, &id);
                // greetd поднимет сеанс, когда закроется весь «сеанс приветствия» — маленький mango; гасим его сами
                // (обёртка greeter-run подстрахует) / greetd brings the session up once the whole greeter session, the small
                // mango, closes: we stop it ourselves (the greeter-run wrapper backs this up)
                crate::mangoipc::dispatch("quit");
                amane::exit_now(0);
            }
            r => {
                let _ = send(&mut sock, &json!({"type": "cancel_session"}));
                let msg = match r {
                    Ok(v) => v["description"].as_str().unwrap_or("").to_string(),
                    Err(e) => e.to_string(),
                };
                with(|s| {
                    s.starting = false;
                    s.leaving = None;
                    s.failed = true;
                    s.broken = true;
                    s.message = format!("{}{msg}", t("сеанс не запустился: "));
                });
                wake();
            }
        }
    });
}

// ─── вид / the view ───

thread_local! {
    static OPENED: Cell<Option<Instant>> = const { Cell::new(None) };
    // первый кадр приветствия: ждём готовности обоев отсюда / the greeter's first frame: waiting for the wallpaper from here
    static FIRST: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHAKE: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST_FAILS: Cell<(bool, u32)> = const { Cell::new((false, 0)) };
    static SHOW_PW: Cell<bool> = const { Cell::new(false) };
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

fn centered(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(child)
}

fn on_key(k: Key) {
    if matches!(k, Key::Escape) {
        TextInput::set_text(PW, "");
        amane::request_frame();
    }
}

// круглая кнопка со значком / a round button with an icon
fn round(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, d: f32, on: fn()) -> Rectangle {
    Rectangle::new().width(d).height(d).radius(Full).cursor(Pointer)
        .fill(if hov.is(id) { th.surface_hi.c() } else { Color::TRANSPARENT })
        .align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| on())
        .child(icon(glyph, d * 0.42, th.text_dim.c()))
}

fn chip(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, text: String, on: fn()) -> Rectangle {
    Rectangle::new().width(crate::ui::text_width(&text, 12.0) + 48.0).height(28.0).radius(Full).cursor(Pointer)
        .fill(if hov.is(id) { th.surface_hi.c() } else { th.surface.c() })
        .align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| on())
        .child(Row::new(children![icon(glyph, 12.0, th.accent.c()), label(text, 12.0, th.text.c())]).gap(8.0).align(Center))
}

pub fn view(m: &Monitor) -> LayerWindow {
    // читаем будильник, чтобы его запись перерисовывала окно / read the alarm so writing it redraws the window
    let _ = Tick::read().n;
    let th = Theme::read();
    let hov = Hover::read();
    let (sw, sh) = (m.width as f32, m.height as f32);
    // часы появления пускаем, только когда всё готово: обои и их размытая копия уже в памяти. Раньше они шли с первого кадра,
    // а обои и размытие грузятся дольше анимации: сначала серый экран, потом сразу обои с окном, потом размытие — анимации не
    // видно (неко, 16.12). Пока не готово — чёрный экран; ждём не дольше 4 с
    // the appear clock starts only once everything is ready: the wallpaper and its blurred copy are in memory. It used to run
    // from the first frame, and the wallpaper and blur take longer to load than the animation: a grey screen, then at once the
    // wallpaper with the window, then the blur, and no animation to see (neko, 16 Dec). Until ready: a black screen; waiting 4 s
    // at most
    let pic0 = th.wallpaper.clone();
    let ready = pic0.is_empty() || !Path::new(&pic0).exists()
        || (Image::cover(pic0.clone()).ready() && Image::cover(pic0.clone()).thumbnail(960, 540).blurred(20).ready());
    let first = FIRST.with(|f| { if f.get().is_none() { f.set(Some(Instant::now())); } f.get().unwrap_or_else(Instant::now) });
    if !ready && first.elapsed() < Duration::from_secs(4) && OPENED.with(|o| o.get().is_none()) {
        amane::request_frame();
        return LayerWindow::new()
            .width(Full)
            .height(Full)
            .layer(amane::Layer::Overlay)
            .keyboard(Keyboard::Exclusive)
            .namespace("prismshell-greeter")
            .on_key(on_key)
            .child(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 255)));
    }
    let opened = OPENED.with(|o| *o.get().get_or_insert_with(|| {
        let now = Instant::now();
        o.set(Some(now));
        now
    }));
    let ms = opened.elapsed().as_millis() as f32;
    let sp = crate::motion::speed();
    let appear = ease((ms * sp - 120.0) / 420.0);
    if ms * sp < 800.0 {
        amane::request_frame();
    }

    let (user, n_users, session, checking, failed, fails, message, leaving, broken) = with(|s| (
        s.users.get(s.user).cloned(),
        s.users.len(),
        s.sessions.get(s.session).map(|x| x.name.clone()),
        s.checking,
        s.failed,
        s.fails,
        s.message.clone(),
        s.leaving,
        s.broken,
    ));
    // промах: дрожь и пустое поле / a miss: a shake and an empty field
    let seen = LAST_FAILS.with(|l| l.replace((failed, fails)));
    if failed && (seen != (failed, fails)) {
        SHAKE.with(|s| s.set(Some(Instant::now())));
        TextInput::set_text(PW, "");
    }
    // промах (неко, 11.12): поле ненадолго краснеет и дрожит, без надписи — она выбивалась из стиля
    // a miss (neko, 11 Dec): the field blushes for a moment and shakes, no caption: it broke the style
    let blush = SHAKE.with(|s| match s.get() {
        Some(at) if at.elapsed() < Duration::from_millis(900) => {
            amane::request_frame();
            let ms = at.elapsed().as_millis() as f32;
            if ms < 120.0 { ms / 120.0 } else { 1.0 - ease((ms - 300.0) / 600.0) }
        }
        _ => 0.0,
    });
    let shake_x = SHAKE.with(|s| match s.get() {
        Some(at) if at.elapsed() < Duration::from_millis(260) => {
            amane::request_frame();
            let p = at.elapsed().as_millis() as f32 / 260.0;
            (p * std::f32::consts::PI * 4.0).sin() * 14.0 * (1.0 - p)
        }
        _ => 0.0,
    });
    // выход: группа растворяется, экран уходит в темноту, потом сеанс / the way out: the group dissolves, the screen goes
    // dark, then the session
    let out_ms = leaving.map(|l| l.elapsed().as_millis() as f32 * sp);
    let leave = out_ms.map(|l| ease(l / 260.0)).unwrap_or(0.0);
    // темнота — сразу, без обоев напоследок (неко, 16.12) / the dark at once, with no last look at the wallpaper (neko, 16 Dec)
    let to_dark = out_ms.map(|l| ease(l / 260.0)).unwrap_or(0.0);
    if let Some(l) = out_ms {
        if l > 480.0 {
            start_session();
        } else {
            amane::request_frame();
        }
    }

    // ─── фон / the background ───
    let pic = th.wallpaper.clone();
    let mut bg: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 255)))];
    if !pic.is_empty() && Path::new(&pic).exists() {
        bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Image::cover(pic.clone()))));
        if appear > 0.001 {
            bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(appear)
                .fill(Image::cover(pic).thumbnail(960, 540).blurred(20))));
        }
    } else {
        bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c())));
    }
    bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (60.0 * appear) as u8))));
    // вход в приветствие — из темноты (им же кончился выход из сеанса) / the greeter opens out of the dark (a logout ends in it)
    // зрачком из центра, как блокировка / as an iris from the centre, like the lock
    if ms * sp < 920.0 {
        amane::request_frame();
        bg.push(Box::new(crate::wave::iris(sw, sh, 1.0 - ease(ms * sp / 900.0), th.frame.c())));
    }

    // ─── группа / the group ───
    // одна карточка, как у блокировки, только шире — кнопки внизу умещаются (неко, 15.12: «слишком узкое всё»)
    // one card like the lock's, only wider, so the buttons at the bottom fit (neko, 15 Dec: "it's all too narrow")
    let k = (sh / 1080.0).clamp(0.8, 1.4);
    let big_w = (640.0 * k).min(sw - 48.0).round();
    let pad = (28.0 * k).round();
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    let big_h;
    {
        let cw = big_w - 2.0 * pad;
        let now = chrono::Local::now();
        let (h24, _) = crate::theme::clock_format();
        let hh = if h24 { now.format("%H").to_string() } else { now.format("%I").to_string() };
        let clock_size = 54.0 * k;
        let clock = Row::new(children![
            crate::ui::clock_tab(hh, clock_size, th.text.c()),
            crate::ui::clock_tab(":", clock_size, th.text_dim.c()),
            crate::ui::clock_tab(now.format("%M").to_string(), clock_size, th.text.c()),
        ]).align(Center);

        let face_d = (110.0 * k).round();
        let face = crate::user::widget(&th, face_d);
        // стрелки — только если есть из кого выбирать / arrows only when there's someone to choose from
        let who: Box<dyn Widget> = if n_users > 1 {
            Box::new(Row::new(children![
                round(&th, &hov, "greet-prev", "chevron_left", 36.0, || pick_user(-1)),
                gap(18.0, 1.0),
                face,
                gap(18.0, 1.0),
                round(&th, &hov, "greet-next", "chevron_right", 36.0, || pick_user(1)),
            ]).align(Center))
        } else {
            Box::new(face)
        };
        let name = user.as_ref().map(|u| u.name.clone()).unwrap_or_else(|| t("нет пользователей").to_string());

        // поле пароля — как на блокировке / the password field, as on the lock
        let text = TextInput::text(PW);
        let typed = !text.is_empty();
        let show = SHOW_PW.with(|s| s.get());
        let pill_w = cw;
        let middle_w = pill_w - 108.0;
        let hint = if checking { t("проверяю…") } else { t("введи пароль") };
        let input = TextInput::new(PW).focused().password().size(crate::ui::fs(16.0)).color(th.text.c())
            // Tab — следующий сеанс (неко) / Tab: the next session (neko)
            .on_key(|k| {
                if matches!(k, Key::Tab) {
                    pick_session();
                    return true;
                }
                false
            })
            .on_submit(|pw| {
                TextInput::set_text(PW, "");
                submit(pw);
            });
        // само поле прозрачное: ловит ввод, а видно фигурки или подсказку / the field itself is transparent: it takes the
        // input, the shapes or the hint show
        let shown: Box<dyn Widget> = if show && typed {
            Box::new(centered(middle_w, 56.0, label(text.clone(), 18.0, th.text.c())))
        } else if typed {
            Box::new(centered(middle_w, 56.0, crate::pwshapes::row(PW, th.accent.c(), text.chars().count(), middle_w, 22.0)))
        } else {
            crate::pwshapes::clear(PW);
            Box::new(centered(middle_w, 56.0, label(hint, 14.0, if checking { crate::theme::accent2(&th) } else { th.text_dim.c() })))
        };
        let mid = Stack::new(vec![
            shown,
            Box::new(Rectangle::new().width(middle_w).height(56.0).opacity(0.0).align_child(amane::Start, Center).child(input)),
        ]);
        let mixc = |a: crate::theme::Rgba, b: crate::theme::Rgba, k: f32| {
            let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
            Color::rgba(l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), l(a.3, b.3))
        };
        let pill = Rectangle::new().width(pill_w).height(56.0).radius(28.0).fill(mixc(th.surface, th.danger, 0.35 * blush))
            .translate(shake_x, 0.0)
            .child(Row::new(children![
                gap(6.0, 1.0),
                Rectangle::new().width(44.0).height(56.0).align_child(Center, Center).child(
                    Rectangle::new().width(38.0).height(38.0).radius(Full).cursor(Pointer)
                        .fill(if hov.is("greet-eye") { th.surface_hi.c() } else { Color::TRANSPARENT })
                        .align_child(Center, Center)
                        .on_hover(|inside| Hover::set("greet-eye", inside))
                        .on_click(|_| SHOW_PW.with(|s| s.set(!s.get())))
                        .child(icon(if show { "eye" } else { "lock" }, 16.0, th.text_dim.c()))),
                gap(4.0, 1.0),
                mid,
                Rectangle::new().width(48.0).height(56.0).align_child(Center, Center).child(
                    Rectangle::new().width(40.0).height(40.0).radius(if typed { 14.0 } else { 20.0 }).cursor(Pointer)
                        .fill(if typed { th.accent.c() } else { th.surface_hi.c() })
                        .align_child(Center, Center)
                        .on_hover(|inside| Hover::set("greet-enter", inside))
                        .on_click(|_| {
                            let pw = TextInput::text(PW);
                            // пустое по случайному щелчку — не попытка / an empty one from a stray click isn't an attempt
                            if pw.is_empty() {
                                return;
                            }
                            TextInput::set_text(PW, "");
                            submit(pw);
                        })
                        .child(icon("chevron_right", 14.0, if typed { th.on_accent.c() } else { th.text_dim.c() }))),
            ]).align(Center));

        // подпись — только когда дело не в пароле (greetd не отвечает, сеанс не запустился, PAM просит своё)
        // a caption only when it isn't about the password (greetd silent, the session failed, PAM wants more)
        let status = if !checking && failed && broken { message.clone() } else { String::new() };

        let lay = crate::mango::short_layout(&crate::mango::Mango::read().layout);
        let mut chips: Vec<Box<dyn Widget>> = Vec::new();
        if !lay.is_empty() {
            chips.push(Box::new(chip(&th, &hov, "greet-layout", "keyboard", lay, crate::mango::next_layout)));
        }
        if let Some(sname) = session {
            chips.push(Box::new(chip(&th, &hov, "greet-session", "dashboard", sname, pick_session)));
        }
        let power = Row::new(children![
            round(&th, &hov, "greet-sleep", "moon", 40.0, || crate::sys::spawn(&["systemctl", "suspend"])),
            round(&th, &hov, "greet-reboot", "restart", 40.0, || crate::sys::spawn(&["systemctl", "reboot"])),
            round(&th, &hov, "greet-off", "power", 40.0, || crate::sys::spawn(&["systemctl", "poweroff"])),
        ]).gap(8.0).align(Center);

        // низ: слева раскладка и сеанс, справа сон, перезагрузка, выключение — одной строкой / the bottom: the layout and session
        // on the left, sleep, reboot and power-off on the right, in one row
        let bottom = Row::new(children![
            Row::new(chips).gap(8.0).align(Center),
            gap(amane::Parent, 1.0),
            power,
        ]).width(cw).height(44.0).align(Center);
        // имя — под часами, или что пошло не так / the name under the clock, or what went wrong
        let (line, bad) = if status.is_empty() { (name, false) } else { (status, true) };
        let col = Column::new(children![
            centered(cw, face_d, who),
            gap(1.0, 10.0 * k),
            centered(cw, clock_size * 1.15, clock),
            centered(cw, 20.0, crate::ui::para_cb(line, 13.0, if bad { th.danger.c() } else { th.text_dim.c() }, cw, 1)),
            gap(1.0, 18.0 * k),
            centered(cw, 56.0, pill),
            gap(1.0, 14.0),
            bottom,
        ]).width(cw);
        big_h = (pad * 2.0 + face_d + 10.0 * k + clock_size * 1.15 + 20.0 + 18.0 * k + 56.0 + 14.0 + 44.0).round();
        layers.push(Box::new(Rectangle::new().width(big_w).height(big_h).padding(pad).child(col)));
    }
    let (bw, bh) = (big_w, big_h);
    let group = Rectangle::new().width(bw).height(bh).radius(36.0 * k).fill(th.frame.c())
        .shadow(Shadow::drop(Color::rgba(0, 0, 0, 150)).blur(15.0))
        .scale(0.96 + 0.04 * appear - 0.04 * leave)
        .opacity(appear * (1.0 - leave))
        .child(Stack::new(layers));
    bg.push(Box::new(centered(sw, sh, group)));
    if to_dark > 0.001 {
        bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (255.0 * to_dark) as u8))));
    }

    LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(amane::Layer::Overlay)
        .keyboard(Keyboard::Exclusive)
        .namespace("prismshell-greeter")
        .on_key(on_key)
        .child(Stack::new(bg))
}

// ─── запуск / the start ───

pub fn run() {
    // свой временный дом: туда раскладывается тема пользователя, туда же ставятся шрифты и кэш аватара / our own temporary
    // home: the user's theme is laid out there, the fonts and the avatar cache go there too
    let real = std::env::var("HOME").unwrap_or_default();
    let base = std::env::var("XDG_RUNTIME_DIR").ok().filter(|d| Path::new(d).is_dir())
        .unwrap_or_else(|| format!("/tmp/prismshell-greeter-{}", unsafe { libc_getuid() }));
    let home = PathBuf::from(base).join("prismshell-greeter");
    let _ = fs::create_dir_all(&home);
    unsafe {
        std::env::set_var("PRISM_GREETER_REAL_HOME", &real);
        std::env::set_var("HOME", &home);
        std::env::remove_var("XDG_CONFIG_HOME");
        std::env::remove_var("XDG_CACHE_HOME");
        std::env::remove_var("XDG_DATA_HOME");
    }

    let users = users();
    let sessions = sessions();
    let last = fs::read_to_string(memory()).unwrap_or_default();
    let mut it = last.lines();
    let (last_user, last_session) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
    let started: u64 = it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(0);
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let died_fast = started > 0 && now >= started && now - started < 25;
    let user = users.iter().position(|u| u.login == last_user).unwrap_or(0);
    let session = sessions.iter().position(|s| s.id == last_session)
        // сам mango — раньше всяких обёрток со словом mango в строке / plain mango before any wrapper with "mango" in it
        .or_else(|| sessions.iter().position(|s| s.exec.split_whitespace().next().and_then(|b| b.rsplit('/').next()) == Some("mango")))
        .or_else(|| sessions.iter().position(|s| s.exec.contains("mango")))
        .unwrap_or(0);
    if let Some(u) = users.get(user) {
        lay_out(&u.login);
    }
    let died_name = sessions.get(session).map(|x| x.name.clone()).unwrap_or_default();
    with(|s| {
        s.users = users;
        s.user = user;
        s.sessions = sessions;
        s.session = session;
        if died_fast {
            s.failed = true;
            s.broken = true;
            s.message = format!("{}{died_name}{}", t("сеанс «"), t("» закрылся сразу после входа — выбери другой (Tab) или загляни в его журнал"));
        }
    });
    crate::fonts::ensure();
    drop(<Theme as Service>::read());
    App::new().font(crate::theme::font()).without_ipc().window_per_monitor(view).run();
}

unsafe extern "C" {
    #[link_name = "getuid"]
    fn libc_getuid() -> u32;
}
