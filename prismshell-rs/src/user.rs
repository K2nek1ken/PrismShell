// пользователь (неко, 15.11: «пункт "пользователь" — выбрать аватарку, форму аватарки и установить пароль»).
// Аватар живёт в ~/.face — его же читают экраны входа (SDDM, greetd-приветствия) и наша блокировка: картинка обрезается по
// центру в квадрат 512×512. Для показа в форме шелл держит готовую копию с прозрачностью за пределами фигуры
// (~/.cache/prismshell/avatar-<форма>-<метка>.png): обрезать картинку произвольной фигурой Аманэ не умеет, а так это обычная
// картинка. Пароль меняется самим passwd через псевдотерминал — как если бы его набрали в консоли: проверку и правила
// качества пароля делает PAM системы, шелл только передаёт введённое (пароли не попадают ни в аргументы, ни в журнал)
// the user (neko, 15 Nov: "a 'user' item: pick an avatar, the avatar's shape and set the password").
// The avatar lives in ~/.face, the same file login screens (SDDM, greetd greeters) and our lock read: the picture is cropped
// to a centred 512×512 square. To show it in a shape the shell keeps a ready copy that is transparent outside the shape
// (~/.cache/prismshell/avatar-<shape>-<stamp>.png): Amane can't clip a picture by an arbitrary shape, so this way it's a plain
// picture. The password is changed by passwd itself through a pseudo-terminal, as if typed in a console: the system's PAM does
// the checking and the password-quality rules, the shell only passes on what was typed (passwords go into neither arguments nor
// the log)

use std::path::PathBuf;
use std::sync::Mutex;

use amane::{Image, Rectangle};

use crate::l10n::t;
use crate::theme::Theme;

const SIDE: u32 = 512;

// формы аватара: (ключ, подпись) / the avatar's shapes: (key, label)
// цветка нет, кошечка есть (неко, 15.12) / no flower, a cat instead (neko, 15 Dec)
pub const SHAPES: [(&str, &str); 8] = [
    ("squircle", "скруглённый квадрат"),
    ("circle", "круг"),
    ("square", "квадрат M3"),
    ("cookie", "печенька"),
    ("clover", "клевер"),
    ("cat", "кошка"),
    ("burst", "взрыв"),
    ("sunny", "солнышко"),
];

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

pub fn face() -> PathBuf {
    PathBuf::from(home()).join(".face")
}

fn cache_dir() -> PathBuf {
    PathBuf::from(home()).join(".cache/prismshell")
}

pub fn login() -> String {
    std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| crate::sys::run(&["id", "-un"]).out.trim().to_string())
}

// полное имя из passwd (поле GECOS до первой запятой); пусто — нет / the full name from passwd (the GECOS field up to the first
// comma); empty when there's none
static NAME_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn real_name() -> String {
    thread_local! {
        static NAME: std::cell::RefCell<(u32, Option<String>)> = const { std::cell::RefCell::new((0, None)) };
    }
    let g = NAME_GEN.load(std::sync::atomic::Ordering::Relaxed);
    NAME.with(|n| {
        let mut n = n.borrow_mut();
        if n.0 != g {
            *n = (g, None);
        }
        n.1.get_or_insert_with(|| {
            let line = crate::sys::run(&["getent", "passwd", &login()]).out;
            line.split(':').nth(4).unwrap_or("").split(',').next().unwrap_or("").trim().to_string()
        }).clone()
    })
}

// сменить имя в системе (поле GECOS в passwd) — через pkexec usermod: спросит пароль окно polkit шелла (неко, 15.12: «стоит дать
// возможность сменить ник в системе»). Логин не трогаем: от него зависят папка дома и права
// change the name in the system (the GECOS field in passwd) through pkexec usermod: the shell's polkit window asks for the
// password (neko, 15 Dec). The login stays: the home folder and permissions hang on it
pub fn set_real_name(name: String) {
    let name: String = name.chars().filter(|c| !matches!(c, ':' | ',' | '\n')).collect::<String>().trim().to_string();
    if name.is_empty() || name == real_name() {
        return;
    }
    crate::sys::bg(move || {
        let o = crate::sys::run(&["pkexec", "usermod", "-c", &name, &login()]);
        if o.ok {
            NAME_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            crate::toast::show("pets", format!("{}{name}", t("теперь ты в системе — ")), std::time::Duration::from_secs(3));
            crate::theme::touch();
        } else {
            crate::toast::show("info", t("имя не сменилось: нужен пароль или нет прав"), std::time::Duration::from_secs(4));
        }
    });
}

// как показывать: полное имя, иначе логин / what to show: the full name, else the login
pub fn display_name() -> String {
    let r = real_name();
    if r.is_empty() { login() } else { r }
}

pub fn shape_key(th: &Theme) -> String {
    let s = th.s("avatarShape");
    if s.is_empty() { String::from("squircle") } else if s == "flower" { String::from("cookie") } else { s }
}

// ─── аватар / the avatar ───

// поставить картинку аватаром: квадрат по центру, 512×512, в ~/.face (PNG) / make a picture the avatar: a centred square,
// 512×512, into ~/.face (PNG)
pub fn set_avatar(src: String) {
    crate::sys::bg(move || {
        let tmp = cache_dir().join("face-new.png");
        let _ = std::fs::create_dir_all(cache_dir());
        let vf = format!("crop='min(iw,ih)':'min(iw,ih)',scale={SIDE}:{SIDE}:flags=lanczos");
        let o = crate::sys::run(&["ffmpeg", "-v", "error", "-y", "-i", &src, "-frames:v", "1", "-vf", &vf, &tmp.to_string_lossy()]);
        if !o.ok || !tmp.exists() {
            eprintln!("prismshell: аватар: {} / avatar", o.err.trim());
            crate::toast::show("image", t("не вышло открыть картинку"), std::time::Duration::from_secs(4));
            return;
        }
        if std::fs::rename(&tmp, face()).is_err() {
            let _ = std::fs::copy(&tmp, face());
            let _ = std::fs::remove_file(&tmp);
        }
        amane::request_frame();
    });
}

pub fn clear_avatar() {
    let _ = std::fs::remove_file(face());
    amane::request_frame();
}

// метка аватара: время изменения ~/.face (меняется — копии в форме устаревают) / the avatar's stamp: ~/.face's change time (when
// it changes, the shaped copies go stale)
fn stamp() -> Option<u64> {
    let m = std::fs::metadata(face()).ok()?.modified().ok()?;
    Some(m.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}

static MAKING: Mutex<Option<String>> = Mutex::new(None);

// готовая копия в форме, если есть; нет — начать делать (в фоне) и вернуть None / the ready shaped copy if there is one; if not,
// start making it (in the background) and return None
pub fn shaped(shape: &str) -> Option<String> {
    let st = stamp()?;
    let path = cache_dir().join(format!("avatar-{shape}-{st}.png"));
    let p = path.to_string_lossy().into_owned();
    if path.exists() {
        return Some(p);
    }
    let mut m = MAKING.lock().ok()?;
    if m.as_deref() != Some(p.as_str()) {
        *m = Some(p.clone());
        let shape = shape.to_string();
        crate::sys::bg(move || {
            let ok = make_shaped(&shape, &path);
            if !ok {
                eprintln!("prismshell: аватар в форме {shape} не получился / the shaped avatar failed");
            }
            // старые копии — прочь / old copies away
            if let Ok(rd) = std::fs::read_dir(cache_dir()) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if n.starts_with("avatar-") && n.ends_with(".png") && e.path() != path {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            amane::request_frame();
        });
    }
    None
}

// контур формы в квадрате side (данные пути svg) / the shape's outline in a side square (svg path data)
fn outline(shape: &str, side: f32) -> String {
    let c = side / 2.0;
    match shape {
        "circle" => format!("M0,{c} a{c},{c} 0 1,0 {side},0 a{c},{c} 0 1,0 -{side},0 Z"),
        // скруглённый квадрат — как раньше на блокировке: радиус 0.42 половины / the rounded square, as on the lock before:
        // a radius of 0.42 of the half
        "squircle" | "" => {
            let r = side * 0.21;
            format!("M{r},0 H{a} A{r},{r} 0 0 1 {side},{r} V{a} A{r},{r} 0 0 1 {a},{side} H{r} A{r},{r} 0 0 1 0,{a} V{r} A{r},{r} 0 0 1 {r},0 Z",
                a = side - r)
        }
        other => match crate::iconshape::by_key(other) {
            Some(m3) => crate::shapes::svg(m3, c, c, c, 0.0),
            None => outline("squircle", side),
        },
    }
}

fn make_shaped(shape: &str, out: &std::path::Path) -> bool {
    // пиксели аватара: ffmpeg отдаёт сырые RGBA 512×512 / the avatar's pixels: ffmpeg hands over raw RGBA 512×512
    let face = face();
    let raw = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"]).arg(&face)
        .args(["-frames:v", "1", "-vf", &format!("scale={SIDE}:{SIDE}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .output();
    let Ok(raw) = raw else { return false };
    let mut px = raw.stdout;
    if px.len() != (SIDE * SIDE * 4) as usize {
        return false;
    }
    // маска — фигура, нарисованная resvg / the mask: the shape drawn by resvg
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIDE}" height="{SIDE}"><path d="{}" fill="white"/></svg>"#,
        outline(shape, SIDE as f32));
    let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) else { return false };
    let Some(mut mask) = resvg::tiny_skia::Pixmap::new(SIDE, SIDE) else { return false };
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut mask.as_mut());
    for (i, m) in mask.data().chunks_exact(4).enumerate() {
        let a = px[i * 4 + 3] as u32 * m[3] as u32 / 255;
        px[i * 4 + 3] = a as u8;
    }
    let tmp = out.with_extension("part");
    if let Some(d) = out.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let Ok(f) = std::fs::File::create(&tmp) else { return false };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), SIDE, SIDE);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let ok = enc.write_header().and_then(|mut w| w.write_image_data(&px)).is_ok();
    ok && std::fs::rename(&tmp, out).is_ok()
}

// аватар размером d: картинка в форме, пока не готова — подложка формы со значком
// the avatar d across: the picture in its shape; until it's ready, the shape's backing with an icon
pub fn widget(th: &Theme, d: f32) -> Rectangle {
    let shape = shape_key(th);
    if let Some(p) = shaped(&shape) {
        if Image::loaded(&p) {
            return Rectangle::new().width(d).height(d).fill(Image::cover(p));
        }
        // догружается — попросить кадр ещё раз / still loading: ask for another frame
        amane::request_frame();
    }
    let glyph = crate::ui::icon("pets", d * 0.42, th.accent.c());
    match crate::iconshape::by_key(&shape) {
        Some(m3) if shape != "squircle" => crate::iconshape::on_plate(m3, d, th.surface_hi.c(), glyph),
        _ => {
            let r = if shape == "circle" { d / 2.0 } else { d * 0.21 };
            Rectangle::new().width(d).height(d).radius(r).fill(th.surface_hi.c()).align_child(amane::Center, amane::Center).child(glyph)
        }
    }
}

// ─── пароль / the password ───

#[derive(Clone, PartialEq)]
pub enum PwState {
    Idle,
    Busy,
    Done,
    Failed(String),
}

static PW: Mutex<PwState> = Mutex::new(PwState::Idle);

pub fn pw_state() -> PwState {
    PW.lock().map(|s| s.clone()).unwrap_or(PwState::Idle)
}

pub fn pw_reset() {
    if let Ok(mut s) = PW.lock() {
        *s = PwState::Idle;
    }
}

pub fn change_password(old: String, new: String) {
    if let Ok(mut s) = PW.lock() {
        if *s == PwState::Busy {
            return;
        }
        *s = PwState::Busy;
    }
    crate::sys::bg(move || {
        let r = run_passwd(&old, &new);
        if let Ok(mut s) = PW.lock() {
            *s = match r {
                Ok(()) => PwState::Done,
                Err(e) => PwState::Failed(e),
            };
        }
        amane::request_frame();
    });
}

// passwd в псевдотерминале: на каждый вопрос «…:» — текущий пароль, если спрашивают его, иначе новый
// passwd in a pseudo-terminal: for each "…:" question, the current password if that's what's asked, else the new one
fn run_passwd(old: &str, new: &str) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::os::fd::FromRawFd;
    let mut master: libc::c_int = -1;
    // SAFETY: forkpty заполняет master и разветвляет процесс; в ребёнке — только exec / forkpty fills master and forks; the
    // child only execs
    let pid = unsafe { libc::forkpty(&mut master, std::ptr::null_mut(), std::ptr::null(), std::ptr::null()) };
    if pid < 0 {
        return Err(t("не вышло открыть терминал для passwd").to_string());
    }
    if pid == 0 {
        // ребёнок: английские подсказки — чтобы узнавать вопросы / the child: English prompts, so the questions can be told apart
        unsafe {
            libc::setenv(c"LC_ALL".as_ptr(), c"C".as_ptr(), 1);
            let prog = c"passwd";
            let argv = [prog.as_ptr(), std::ptr::null()];
            libc::execvp(prog.as_ptr(), argv.as_ptr());
            libc::_exit(127);
        }
    }
    // SAFETY: master — наш дескриптор от forkpty / master is our descriptor from forkpty
    let mut tty = unsafe { std::fs::File::from_raw_fd(master) };
    let mut seen = String::new();
    let mut answered = 0usize;
    let mut buf = [0u8; 512];
    let started = std::time::Instant::now();
    loop {
        let mut pfd = libc::pollfd { fd: master, events: libc::POLLIN, revents: 0 };
        // SAFETY: один pollfd на стеке / one pollfd on the stack
        let n = unsafe { libc::poll(&mut pfd, 1, 500) };
        if n > 0 {
            match tty.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => {
                    seen.push_str(&String::from_utf8_lossy(&buf[..k]));
                    let tail = seen.trim_end();
                    if tail.ends_with(':') {
                        // вопрос — тот, что после последнего ответа / the question is what came after the last answer
                        let q = tail.rsplit('\n').next().unwrap_or("").to_lowercase();
                        answered += 1;
                        if answered > 4 {
                            break;
                        }
                        let answer = if q.contains("current") { old } else { new };
                        let _ = tty.write_all(format!("{answer}\n").as_bytes());
                        seen.push('\n');
                    }
                }
            }
        }
        if started.elapsed() > std::time::Duration::from_secs(20) {
            break;
        }
        let mut status = 0;
        // SAFETY: ждём своего ребёнка без блокировки / waiting for our own child without blocking
        if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } == pid {
            // дочитать последние слова / read the last words
            while let Ok(k) = tty.read(&mut buf) {
                if k == 0 { break; }
                seen.push_str(&String::from_utf8_lossy(&buf[..k]));
            }
            return if libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0 { Ok(()) } else { Err(reason(&scrub(&seen, old, new))) };
        }
    }
    // SAFETY: зависший passwd — снять / a stuck passwd: kill it
    unsafe {
        libc::kill(pid, libc::SIGKILL);
        let mut status = 0;
        libc::waitpid(pid, &mut status, 0);
    }
    Err(reason(&scrub(&seen, old, new)))
}

// терминал может вернуть набранное эхом: пароли вычёркиваются до того, как текст пойдёт в сообщение
// the terminal may echo what was typed back: the passwords are struck out before the text goes into a message
fn scrub(out: &str, old: &str, new: &str) -> String {
    let mut s = out.to_string();
    for p in [old, new] {
        if !p.is_empty() {
            s = s.replace(p, "");
        }
    }
    s
}

// понятная причина из того, что сказал passwd (последняя содержательная строка) / a clear reason from what passwd said (the last
// meaningful line)
fn reason(out: &str) -> String {
    let l = out.to_lowercase();
    if l.contains("authentication token manipulation") || l.contains("authentication failure") {
        return t("текущий пароль не подошёл").to_string();
    }
    if l.contains("bad password") || l.contains("too short") || l.contains("too simple") {
        let line = out.lines().find(|s| s.to_lowercase().contains("bad password")).unwrap_or("").trim();
        return format!("{} {}", t("система не приняла новый пароль:"), line.trim_start_matches("BAD PASSWORD:").trim());
    }
    if l.contains("do not match") {
        return t("пароли не совпали").to_string();
    }
    out.lines().map(str::trim).filter(|s| !s.is_empty() && !s.ends_with(':')).last()
        .map(String::from).unwrap_or_else(|| t("passwd не сменил пароль").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_readable() {
        assert_eq!(reason("Current password: \npasswd: Authentication token manipulation error\n"), t("текущий пароль не подошёл"));
        assert!(reason("BAD PASSWORD: The password is shorter than 8 characters\n").contains("shorter"));
        assert!(!scrub("Current password: \nhunter2\r\npasswd: oops\n", "hunter2", "x").contains("hunter2"));
    }

    #[test]
    fn outlines_parse() {
        for (k, _) in SHAPES {
            let d = outline(k, 512.0);
            assert!(d.starts_with('M'), "{k}: {d}");
        }
    }
}
