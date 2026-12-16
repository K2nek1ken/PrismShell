// экран блокировки (как LockScreen.qml в старом шелле): размытые обои (окна сжимаются в точки), в центре — одна большая скруглённая
// группа. Появляется из маленькой плитки с замком (крутится и раскрывается). Символы пароля — фигурки, как на Pixel:
// сначала случайная фигурка, через миг она сжимается в точку. Пароль проверяет PAM по своему файлу шелла (без
// faillock: три промаха на блокировке не должны запирать учётку для всей системы).
// Перед сном (крышка, кнопка, сон по таймеру) шелл держит у logind «задержку сна»: успевает показать блокировку,
// потом отпускает — и система засыпает. `loginctl lock-session` тоже блокирует.
// the lock screen (like LockScreen.qml in the old shell): the blurred wallpaper (the windows shrink into dots), one big rounded group in the
// centre. It appears from a small tile with a lock (spins and unfolds). Password characters are little shapes, as on Pixel:
// a random shape first, a moment later it shrinks into a dot. PAM checks the password against the shell's own file (no
// faillock: three misses on the lock screen mustn't lock the account for the whole system).
// Before sleep (lid, button, idle sleep) the shell holds a "sleep delay" with logind: there's time to show the lock,
// then it lets go and the system sleeps. `loginctl lock-session` locks too.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use amane::{
    Center, Color, Column, Full, Image, Key, Keyboard, LayerWindow, Lock,
    Monitor, PamConfig, Parent, Pointer, Rectangle, Row, Service, Shadow, Stack,
    TextInput, Widget, children,
};

use crate::l10n::t;
use crate::state::Hover;
use crate::sys;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const PW: &str = "lock-pw";
const PAM_NAME: &str = "prismshell-lock";

// политика PAM экрана блокировки: только пароль и пауза после ошибки (перебор тормозит она, а не faillock)
// the lock screen's PAM policy: only the password and a delay after a failure (that's what slows brute force, not faillock)
const PAM_POLICY: &str = "#%PAM-1.0
# экран блокировки prismshell: только проверка пароля, без pam_faillock (он запирал учётку и для TTY)
# prismshell lock screen: password check only, without pam_faillock (it locked the account on TTY too)
auth    optional    pam_faildelay.so    delay=1500000
auth    required    pam_unix.so nodelay
account required    pam_unix.so
";

// блокировку попросили и её ещё не сняли / a lock was asked for and hasn't been lifted yet
static WANT: AtomicBool = AtomicBool::new(false);
// идёт подготовка (окна, обои) / getting ready (the windows, the wallpaper)
static PREPARING: AtomicBool = AtomicBool::new(false);
// когда попросили — свежая блокировка не считается снятой из-за прошлой / when it was asked: a fresh lock isn't "lifted" by the previous one
static ASKED_AT: Mutex<Option<Instant>> = Mutex::new(None);
// экран блокировки уже нарисовался (для задержки сна) / the lock screen has drawn (for the sleep delay)
static SHOWN: AtomicBool = AtomicBool::new(false);
// блокировке предшествовала волна — проявиться из темноты / the lock came after the wave: rise out of the dark
static WAVED: AtomicBool = AtomicBool::new(false);
// засыпаем: блокировка уже стоит, но экран держим чёрным и не показываем её до пробуждения (неко: «экран затемняется и гаснет.
// всё. в фоне говорим системе, что ноут заблокирован, чтобы она вывела экран блокировки, когда включишь экран»)
// going to sleep: the lock is already up, but the screen is held black and the lock isn't shown until waking (neko: "the screen
// dims and goes off. that's it. in the background we tell the system the laptop is locked so it shows the lock when you turn
// the screen on")
static SLEEPING: AtomicBool = AtomicBool::new(false);
// когда начали засыпать; монотонное время во сне стоит, так что 8 с бодрствования без сигнала «проснулись» — страховка от вечно
// чёрного экрана / when falling asleep began; monotonic time stands still in sleep, so 8 s awake without a "woke" signal is the
// safety against a black screen forever
static SLEEP_AT: Mutex<Option<Instant>> = Mutex::new(None);
// фон блокировки — размытые обои (или чёрный), снимков стола больше нет (неко, 14.11: «раз приходится городить костыли, чтобы
// сделать размытие стола, сделаем просто размытие обоев»). Окна при этом не пропадают рывком: шелл запоминает, где они стояли,
// и рисует их плашками — при блокировке плашки сжимаются в точки, при разблокировке вырастают из точек (рисунок неко).
// Выход: 1) растворяется группа; 2) размытие уходит до чётких обоев; 3) окна вырастают из точек; 4) поверх стола встаёт
// накладка с тем же кадром (окно prismshell-unlock), блокировка снимается под ней, и накладка тает — плашки сменяются живыми окнами
// the lock's background is the blurred wallpaper (or black), there are no desktop snapshots any more (neko, 14 Nov: "since we
// have to build crutches to blur the desktop, let's just blur the wallpaper"). The windows don't vanish with a jerk though: the
// shell remembers where they stood and draws them as plates: on locking the plates shrink into dots, on unlocking they grow out of
// dots (neko's drawing). The way out: 1) the group dissolves; 2) the blur goes down to the sharp wallpaper; 3) the windows grow
// out of dots; 4) a cover with the same frame goes over the desktop (the prismshell-unlock window), the lock is lifted under it and
// the cover melts: the plates give way to the live windows
// выход переделан (неко, 15.11: «после анимации окон происходят два обновления, а после этого резко появляется контент в окнах;
// нижняя панель появляется без анимации»): плашки окон больше не растут — группа растворяется, экран уходит в темноту, под ней
// блокировка снимается, окна и панель спокойно перерисовываются, и стол открывается тем же светом из угла, что и после сна
// (волна; выключена — просто проявляется из темноты)
// the way out is redone (neko, 15 Nov: "after the windows' animation there are two refreshes, then the windows' content pops in;
// the bar appears with no animation"): the window plates don't grow any more. The group dissolves, the screen goes dark, the
// lock is lifted under the dark, the windows and the bar repaint in peace, and the desktop opens with the same light from the
// corner as after sleep (the wave; when it's off, the desktop just rises out of the dark)
const GROUP_OUT: f32 = 260.0;
// темнота — сразу с верным паролем: раньше она шла через 100 мс, и сначала успевал показаться стол, потом он гас, и только
// потом свет (неко, 16.12: «хотелось бы, чтобы изначально был чёрный экран, а не рабочий стол») / the dark starts right with a
// good password: it used to wait 100 ms, so the desktop showed first, then went dark, and only then the light (neko, 16 Dec)
const TO_DARK: (f32, f32) = (0.0, 260.0);
const REVEAL_MS: f32 = 360.0;
// сколько держать темноту после снятия блокировки, пока окна перерисовываются / how long to hold the dark after the lock is
// lifted, while the windows repaint
const DARK_HOLD_MS: f32 = 280.0;
// весь выход на самой блокировке, мс / the whole way out on the lock itself, ms
fn leave_end() -> f32 {
    (TO_DARK.0 + TO_DARK.1) / crate::motion::speed()
}
// волна света уже запущена этим выходом / the light wave was already started by this way out
static WAVE_BACK: AtomicBool = AtomicBool::new(false);
// сколько кадров накладки уже нарисовано во весь экран (по всем мониторам) / how many full-screen cover frames have been drawn
// (over all monitors)
static COVER_DRAWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// когда блокировку отпустили и накладка начала таять / when the lock was let go and the cover began to melt
static REVEAL_AT: Mutex<Option<Instant>> = Mutex::new(None);
// где стояли окна при блокировке: монитор и прямоугольник в его координатах / where the windows stood at locking: the monitor
// and the rectangle in its coordinates
static WINS: Mutex<Vec<(String, f32, f32, f32, f32)>> = Mutex::new(Vec::new());
// о системе: ОС, ядро, хост, пакетов / about the system: OS, kernel, host, packages
static FETCH: Mutex<[String; 4]> = Mutex::new([String::new(), String::new(), String::new(), String::new()]);

thread_local! {
    // когда раскрылся этот экран блокировки / when this lock screen opened
    static OPENED: Cell<Option<Instant>> = const { Cell::new(None) };
    static LAST_FAILED: Cell<bool> = const { Cell::new(false) };
    static SHAKE: Cell<Option<Instant>> = const { Cell::new(None) };
    static FAILS: Cell<u32> = const { Cell::new(0) };
    static SHOW_PW: Cell<bool> = const { Cell::new(false) };
    // PAM не смог даже начать проверку / PAM couldn't even start the check
    static PAM_ERR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn pam_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".local/share/prismshell/pam.d")
}

// кладём свой файл PAM при запуске (если его нет или он устарел) / put our PAM file in place at start (if missing or outdated)
pub fn ensure_pam() {
    let dir = pam_dir();
    let file = dir.join(PAM_NAME);
    if std::fs::read_to_string(&file).ok().as_deref() == Some(PAM_POLICY) {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    if std::fs::write(&file, PAM_POLICY).is_err() {
        eprintln!("prismshell: не записался {} — проверка пароля пойдёт через login / couldn't write it, falling back to login", file.display());
    }
}

// заблокировано сейчас? / locked right now?
pub fn locked() -> bool {
    if !WANT.load(Ordering::Relaxed) {
        return false;
    }
    let fresh = ASKED_AT.lock().ok().and_then(|a| *a).is_some_and(|a| a.elapsed() < Duration::from_secs(2));
    fresh || !Lock::read().unlocked()
}

fn marker() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"))).join("prismshell.locked")
}

// при запуске: шелл упал под блокировкой — заблокировать снова / at start: the shell crashed while locked, so lock again
pub fn relock_if_marked() {
    if marker().exists() {
        sys::bg(|| {
            std::thread::sleep(Duration::from_millis(1200));
            lock();
        });
    }
}

pub fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

// заблокировать: сначала запомнить окна и подготовить обои, потом сама блокировка
// lock: remember the windows and decode the wallpaper first, then the lock itself
pub fn lock() {
    if locked() || PREPARING.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::state::Ui::write().close_all();
    sys::bg(|| {
        remember_windows();
        fetch();
        // обои декодируем заранее, иначе первый кадр блокировки — чёрный / decode the wallpaper ahead, or the lock's first
        // frame is black
        let pic = background();
        let start = Instant::now();
        while !pic.is_empty() && start.elapsed() < Duration::from_millis(1500) && !amane::Image::loaded(&pic) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // экран гаснет волной, и только потом блокировка — она проявится из темноты / the screen goes out as a wave, and only
        // then the lock: it will rise out of the dark
        let waved = crate::wave::enabled();
        if waved && !crate::wave::is_dark() {
            crate::wave::out_and_wait();
        }
        WAVED.store(waved, Ordering::Relaxed);
        SHOWN.store(false, Ordering::Relaxed);
        if let Ok(mut a) = ASKED_AT.lock() {
            *a = Some(Instant::now());
        }
        WANT.store(true, Ordering::Relaxed);
        // держим блокировку после верного пароля, пока не готова накладка (lock::reveal_view) / hold the lock after a good
        // password until the cover is ready (lock::reveal_view)
        COVER_DRAWS.store(0, Ordering::Relaxed);
        if let Ok(mut r) = REVEAL_AT.lock() {
            *r = None;
        }
        Lock::set_exit_ms(0);
        Lock::set_hold(!crate::motion::reduced());
        Lock::start();
        PREPARING.store(false, Ordering::Relaxed);
        // метка «сеанс заблокирован»: если шелл упадёт под блокировкой, композитор оставит экран запертым без окна, и
        // поднятый сторожем шелл по метке сразу блокирует заново — иначе пароль вводить было бы некуда
        // the "session is locked" marker: if the shell crashes while locked, the compositor keeps the screen locked with no
        // window, and the shell the guard brings back locks again by the marker at once; otherwise there'd be nowhere to type
        // the password
        let _ = std::fs::write(marker(), "");
        sys::bg(|| {
            std::thread::sleep(Duration::from_secs(3));
            while !Lock::read().unlocked() {
                std::thread::sleep(Duration::from_millis(400));
            }
            let _ = std::fs::remove_file(marker());
        });
        // блокировка закрыла волну — убираем её, чтобы после разблокировки стол не остался тёмным
        // the lock covered the wave: remove it so the desktop isn't left dark after unlocking
        if waved {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) && !shown() {
                std::thread::sleep(Duration::from_millis(30));
            }
            crate::wave::clear();
        }
    });
}

// заблокировать перед сном: экран только гаснет, блокировка покажется при пробуждении / lock before sleep: the screen just goes
// dark, the lock shows on waking
pub fn lock_for_sleep() {
    SLEEPING.store(true, Ordering::Relaxed);
    if let Ok(mut a) = SLEEP_AT.lock() {
        *a = Some(Instant::now());
    }
    lock();
}

// проснулись: блокировка проявляется из темноты / woke up: the lock rises out of the dark
pub fn woke() {
    if SLEEPING.swap(false, Ordering::Relaxed) {
        Lock::refresh();
    }
}

// фон: обои (кадр, если они живые) или пусто — тогда чёрный / the background: the wallpaper (a frame if it's live) or empty,
// then black
fn background() -> String {
    if !crate::theme::setting_bool("lockShot", true) {
        return String::new();
    }
    crate::wallpaper::still(&Theme::read().wallpaper)
}

// запомнить видимые окна (для плашек) / remember the visible windows (for the plates)
fn remember_windows() {
    // снимки стола от прежних версий больше не нужны — они лежат в оперативной памяти / desktop snapshots from earlier versions
    // aren't needed any more: they sit in RAM
    if let Ok(rd) = std::fs::read_dir(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"))) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("prismshell-lock-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let m = crate::mango::Mango::read();
    let list: Vec<(String, f32, f32, f32, f32)> = m.clients.iter().filter(|c| c.visible && !c.minimized && c.w > 0 && c.h > 0).map(|c| {
        let (ox, oy) = m.origins.get(&c.monitor).copied().unwrap_or((0, 0));
        (c.monitor.clone(), (c.x - ox) as f32, (c.y - oy) as f32, c.w as f32, c.h as f32)
    }).collect();
    drop(m);
    if let Ok(mut w) = WINS.lock() {
        *w = list;
    }
}

// окна плашками; k — 0 (точки) … 1 (во весь рост) / the windows as plates; k is 0 (dots) … 1 (full size)
fn plates(th: &Theme, monitor: &str, k: f32) -> Vec<Box<dyn Widget>> {
    if k <= 0.001 {
        return Vec::new();
    }
    let r_full = crate::theme::setting_num("windowRadius", 20.0) as f32;
    let fill = th.surface.a(0.94);
    WINS.lock().map(|w| w.iter().filter(|(m, ..)| m == monitor).map(|&(_, x, y, ww, wh)| -> Box<dyn Widget> {
        // точка — скруглённый квадратик, растёт в окно, оставаясь по центру (рисунок неко) / the dot is a rounded little square
        // growing into the window, staying centred (neko's drawing)
        let dot = 14.0;
        let (w, h) = (dot + (ww - dot) * k, dot + (wh - dot) * k);
        let r = (dot * 0.36 + (r_full - dot * 0.36) * k).min(w.min(h) / 2.0);
        Box::new(Rectangle::new().width(w).height(h).translate(x + (ww - w) / 2.0, y + (wh - h) / 2.0)
            .radius(amane::Own(r)).fill(fill).opacity((k * 6.0).min(1.0)))
    }).collect()).unwrap_or_default()
}

fn fetch() {
    if FETCH.lock().map(|f| !f[0].is_empty()).unwrap_or(true) {
        return;
    }
    let out = sys::sh(". /etc/os-release 2>/dev/null; echo \"$PRETTY_NAME\"; uname -r; cat /etc/hostname 2>/dev/null || hostname; \
                       pacman -Qq 2>/dev/null | wc -l", &[]).out;
    let l: Vec<String> = out.lines().map(|s| s.trim().to_string()).collect();
    let get = |i: usize| l.get(i).cloned().unwrap_or_default();
    if let Ok(mut f) = FETCH.lock() {
        *f = [if get(0).is_empty() { String::from("Linux") } else { get(0) }, get(1), get(2), get(3)];
    }
}

thread_local! {
    // Enter ещё раз, пока пароль проверяется / Enter again while the password is being checked
    static AGAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn submit(pw: &str) {
    if Lock::read().checking() {
        AGAIN.set(true);
        return;
    }
    if pw.is_empty() {
        return;
    }
    let dir = pam_dir();
    if dir.join(PAM_NAME).exists() {
        // PAM не запустился — говорим почему, а не молчим / PAM didn't start: say why instead of staying silent
        let err = Lock::unlock_with(PamConfig::new(PAM_NAME).config_directory(&dir), pw).err();
        if let Some(e) = &err {
            eprintln!("prismshell: PAM: {e:?}");
        }
        PAM_ERR.with(|p| *p.borrow_mut() = err.map(|e| format!("{e:?}")));
        amane::request_frame();
    } else {
        Lock::unlock(pw);
    }
}

// ─── фигурки пароля (Material 3 Expressive) / password shapes (Material 3 Expressive) ───

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

// символы пароля — общими фигурками M3E (src/pwshapes.rs) / password characters as the shared M3E shapes (src/pwshapes.rs)
fn dots(th: &Theme, len: usize, max_w: f32) -> Row {
    crate::pwshapes::row("lock", th.accent.c(), len, max_w, 22.0)
}

// ─── вид / the view ───

fn centered(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(child)
}

fn on_key(k: Key) {
    // клавиша под чёрным экраном — значит, уже не спим / a key under the black screen means we're awake
    woke();
    if matches!(k, Key::Escape) {
        TextInput::set_text(PW, "");
        amane::request_frame();
    }
}

pub fn view(m: &Monitor) -> LayerWindow {
    let th = Theme::read();
    let (sw, sh) = (m.width as f32, m.height as f32);
    SHOWN.store(true, Ordering::Relaxed);

    // первый кадр этой блокировки — поле пустое, анимация с начала / the first frame of this lock: an empty field, the animation from the start
    let asked = ASKED_AT.lock().ok().and_then(|a| *a);
    let opened = OPENED.with(|o| {
        let cur = o.get();
        match (cur, asked) {
            (Some(c), Some(a)) if c >= a => c,
            _ => {
                let now = Instant::now();
                o.set(Some(now));
                TextInput::set_text(PW, "");
                crate::pwshapes::clear("lock");
                FAILS.with(|f| f.set(0));
                SHOW_PW.with(|s| s.set(false));
                PAM_ERR.with(|p| *p.borrow_mut() = None);
                now
            }
        }
    });
    // засыпаем: чёрный экран, анимация появления начнётся с пробуждения / going to sleep: a black screen, the appearing
    // animation starts at waking
    if SLEEPING.load(Ordering::Relaxed) && SLEEP_AT.lock().ok().and_then(|a| *a).is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
        SLEEPING.store(false, Ordering::Relaxed);
    }
    if SLEEPING.load(Ordering::Relaxed) {
        // ещё ждём сна — проверить снова чуть позже / still waiting for sleep: check again a bit later
        sys::bg(|| {
            std::thread::sleep(Duration::from_millis(1000));
            Lock::refresh();
        });
        OPENED.with(|o| o.set(Some(Instant::now())));
        WAVED.store(true, Ordering::Relaxed);
        return LayerWindow::new().width(Full).height(Full).keyboard(Keyboard::Exclusive).namespace("prismshell-lock").on_key(on_key)
            .child(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 255)));
    }
    let ms = opened.elapsed().as_millis() as f32;
    // верный пароль: группа растворяется, размытие уходит — под ним тот же стол, что откроется (неко: «чтобы экран блокировки
    // растворялся, а одновременно с этим размытие уменьшалось до обычного рабочего стола») / a good password: the group
    // dissolves and the blur goes; under it is the same desktop that will open (neko: "the lock screen should dissolve while the
    // blur shrinks down to the normal desktop")
    let leaving = Lock::read().leaving_ms();
    if leaving.is_some() {
        amane::request_frame();
    }
    let sp = crate::motion::speed();
    let lp = |l: f32, (from, len): (f32, f32)| ease((l - from / sp) / (len / sp).max(1.0));
    let leave = leaving.map(|l| ease(l / (GROUP_OUT / sp).max(1.0))).unwrap_or(0.0);
    let to_dark = leaving.map(|l| lp(l, TO_DARK)).unwrap_or(0.0);
    // страховка: накладка так и не нарисовалась — снять блокировку всё равно / a safety: the cover never got drawn, lift the lock
    // anyway
    if leaving.is_some_and(|l| l > leave_end() + 450.0) {
        Lock::set_hold(false);
    }
    let stay = 1.0 - leave;
    // карточка проявляется, пока темнота раскрывается / the card fades in while the dark opens up
    let appear = ease((ms - 120.0) / 420.0);
    if ms < 800.0 {
        amane::request_frame();
    }

    // проверка пароля: промах — дрожь и пустое поле / the password check: a miss shakes and empties the field
    let (checking, failed) = {
        let l = Lock::read();
        (l.checking(), l.failed())
    };
    let was = LAST_FAILED.with(|f| f.replace(failed));
    if failed && !was {
        SHAKE.with(|s| s.set(Some(Instant::now())));
        FAILS.with(|f| f.set(f.get() + 1));
        TextInput::set_text(PW, "");
    }
    let shake_x = SHAKE.with(|s| match s.get() {
        Some(at) if at.elapsed() < Duration::from_millis(260) => {
            amane::request_frame();
            let p = at.elapsed().as_millis() as f32 / 260.0;
            (p * std::f32::consts::PI * 4.0).sin() * 14.0 * (1.0 - p)
        }
        _ => 0.0,
    });

    // ─── фон: обои (или чёрный); при появлении окна сжимаются в точки и проявляется размытие, при выходе — наоборот ───
    // ─── background: the wallpaper (or black); on appearing the windows shrink into dots and the blur fades in, on leaving the
    //     other way round ───
    let pic = background();
    let blur = appear;
    let mut bg: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 255)))];
    if !pic.is_empty() {
        bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Image::cover(pic.clone()))));
        if blur > 0.001 {
            bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(blur)
                .fill(Image::cover(pic).thumbnail(480, 270).blurred(10))));
        }
    }
    // окна: при появлении — из полного роста в точки, при выходе — из точек обратно / the windows: on appearing from full size into
    // dots, on leaving out of dots back again
    // при блокировке через волну окна уже скрыла темнота — плашки не нужны (неко: «зачем анимация исчезновения окон, если они
    // исчезают под темнотой»); без волны окна сжимаются в точки, чтобы не пропасть рывком
    // when locking through the wave the dark already hid the windows, so no plates (neko: "why animate the windows away if they
    // vanish under the dark"); without the wave they shrink into dots so as not to vanish with a jerk
    if leaving.is_none() && !WAVED.load(Ordering::Relaxed) {
        bg.extend(plates(&th, &m.name, 1.0 - ease(ms / 320.0)));
    }
    bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (60.0 * blur) as u8))));
    // после волны фон поднимается из темноты / after the wave the background rises out of the dark
    // темнота раскрывается, а не исчезает (неко, 15.12: «чёрный фон просто исчезает»); кадры просим сами — без этого темнота
    // пропадала рывком / the dark opens up instead of vanishing (neko, 15 Dec: "the black just vanishes"); we ask for frames
    // ourselves, without that the dark vanished in a jerk
    if WAVED.load(Ordering::Relaxed) && ms < 920.0 {
        amane::request_frame();
        // зрачком из центра (рисунок неко, 15.12) / as an iris from the centre (neko's drawing, 15 Dec)
        bg.push(Box::new(crate::wave::iris(sw, sh, 1.0 - ease(ms / 900.0), th.frame.c())));
    }
    // выход: экран уходит в темноту / the way out: the screen goes dark
    if to_dark > 0.001 {
        bg.push(Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (255.0 * to_dark) as u8))));
    }

    // ─── одна простая карточка посередине (рисунок неко, 15.12: «простой экран блокировки, а не с кучей финтифлюшек»):
    //     аватар, часы, дата и пароль; появляется спокойно — проявляется и чуть подрастает ───
    // ─── one simple card in the middle (neko's drawing, 15 Dec: "a simple lock screen, not a pile of frills"): the avatar,
    //     the clock, the date and the password; it comes in calmly, fading in and growing a little ───
    let k = (sh / 1080.0).clamp(0.8, 1.4);
    let bw = (560.0 * k).min(sw - 48.0).round();
    let bh = (440.0 * k).round();
    let group = Rectangle::new().width(bw).height(bh).radius(36.0 * k).fill(th.frame.c())
        .shadow(Shadow::drop(Color::rgba(0, 0, 0, 150)).blur(15.0))
        .scale(0.96 + 0.04 * appear - 0.04 * leave)
        .opacity(appear * stay)
        .child(content(&th, bw, bh, k, checking, failed, shake_x));
    bg.push(Box::new(centered(sw, sh, group)));
    // сон, когда уже заблокировано: волна рисуется прямо здесь — окно волны лежит под блокировкой
    // sleep while already locked: the wave is drawn right here, the wave window lies under the lock
    if let Some(wave) = crate::wave::overlay(&th, sw, sh, true) {
        bg.push(Box::new(wave));
    }

    LayerWindow::new()
        .width(Full)
        .height(Full)
        .keyboard(Keyboard::Exclusive)
        .namespace("prismshell-lock")
        .on_key(on_key)
        .child(Stack::new(bg))
}

// накладка выхода из блокировки: тот же кадр, что последний на блокировке (обои и окна плашками), поверх живого стола; когда она
// нарисована на всех мониторах — отпускаем блокировку, и накладка тает / the lock's way-out cover: the same frame as the lock's
// last (the wallpaper and the windows as plates), over the live desktop; once it's drawn on every monitor, let the lock go and the
// cover melts
// ─── вход в сеанс / logging into the session ───
// Неко: «мы забыли про анимацию входа в сеанс». Первый запуск шелла в сеансе начинается с той же темноты, которой кончается
// разблокировка, и свет приходит волной (или проявлением). Метка в XDG_RUNTIME_DIR (он живёт ровно один сеанс) — чтобы
// перезапуск шелла сторожем или руками не гасил экран заново. Выключатель loginAnim
// Neko: "we forgot the session login animation". The shell's first start in a session begins with the same dark an unlock ends
// with, and the light comes as a wave (or a fade). A marker in XDG_RUNTIME_DIR (it lives exactly one session) so a restart of
// the shell by the guard or by hand doesn't darken the screen again. The loginAnim switch
pub fn login_reveal() {
    // метка — не просто «файл есть», а «тот же композитор»: в ней время создания сокета Wayland. XDG_RUNTIME_DIR переживает
    // быстрый перевход (systemd держит его, пока жив хоть один сеанс), и после неудачного входа анимации не было (неко, 21.11)
    // the marker isn't just "the file exists" but "the same compositor": it holds the Wayland socket's creation time.
    // XDG_RUNTIME_DIR survives a quick re-login (systemd keeps it while any session lives), and after a failed login there was
    // no animation (neko, 21 Nov)
    let run = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp")));
    let marker = run.join("prismshell-session-started");
    let sock = run.join(std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| String::from("wayland-0")));
    let stamp = std::fs::metadata(&sock).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let me = format!("{stamp}");
    if std::fs::read_to_string(&marker).is_ok_and(|v| v.trim() == me) {
        return;
    }
    let _ = std::fs::write(&marker, &me);
    // первый запуск шелла в этом сеансе / the shell's first start in this session
    crate::session::steam_background();
    if !crate::theme::setting_bool("loginAnim", true) || crate::motion::reduced() || locked() {
        return;
    }
    WAVED.store(crate::wave::enabled(), Ordering::Relaxed);
    WANT.store(true, Ordering::Relaxed);
    WAVE_BACK.store(false, Ordering::Relaxed);
    // темнота держится чуть дольше, чем после разблокировки: на старте окна рисуются впервые
    // the dark holds a little longer than after an unlock: at start the windows draw for the first time
    if let Ok(mut r) = REVEAL_AT.lock() {
        *r = Some(Instant::now() + Duration::from_millis(700));
    }
    amane::request_frame();
}

// уход из сеанса (выход, перезагрузка, выключение): экран плавно темнеет и остаётся тёмным (неко, 16.12: «при выходе из сеанса
// нет анимации затемнения») / leaving the session (log out, reboot, power off): the screen fades to dark and stays dark (neko,
// 16 Dec: "no darkening animation when logging out")
static OUT_AT: Mutex<Option<Instant>> = Mutex::new(None);
const OUT_MS: f32 = 450.0;

pub fn fade_out() {
    if let Ok(mut o) = OUT_AT.lock() {
        *o = Some(Instant::now());
    }
    WANT.store(true, Ordering::Relaxed);
    amane::request_frame();
}

// проявление кончилось: накладка больше не нужна и не просит кадров / the reveal is over: the cover isn't needed and asks no frames
fn finish_reveal() {
    WANT.store(false, Ordering::Relaxed);
    WAVE_BACK.store(false, Ordering::Relaxed);
    if let Ok(mut r) = REVEAL_AT.lock() {
        *r = None;
    }
}

pub fn reveal_view(m: &Monitor) -> LayerWindow {
    if let Some(at) = OUT_AT.lock().ok().and_then(|o| *o) {
        let k = ease(at.elapsed().as_secs_f32() * 1000.0 / OUT_MS);
        if k < 1.0 {
            amane::request_frame();
        }
        return LayerWindow::new()
            .width(Full)
            .height(Full)
            .layer(amane::Layer::Overlay)
            .space(amane::Zone::Ignore)
            .keyboard(Keyboard::None)
            .namespace("prismshell-unlock")
            .child(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (255.0 * k) as u8)));
    }
    let leaving = {
        let l = Lock::read();
        if l.unlocked() { l.leaving_ms() } else { None }
    };
    let reveal = REVEAL_AT.lock().ok().and_then(|r| *r);
    let since = reveal.map(|at| at.elapsed().as_secs_f32() * 1000.0);
    let waved = crate::wave::enabled() && !crate::motion::reduced();
    // темнота держится, пока окна перерисовываются; потом — свет волной или простое проявление
    // the dark holds while the windows repaint; then the light as a wave or a plain fade
    let fade_total = (REVEAL_MS / crate::motion::speed()).max(1.0);
    let a = match (leaving, since) {
        (_, Some(t)) if t < DARK_HOLD_MS => 1.0,
        (_, Some(t)) if !waved => 1.0 - ease((t - DARK_HOLD_MS) / fade_total),
        (_, Some(_)) => 1.0,
        (Some(_), None) => 1.0,
        _ => 0.0,
    };
    if a <= 0.001 || !WANT.load(Ordering::Relaxed) {
        if reveal.is_some() && leaving.is_none() {
            finish_reveal();
        }
        return crate::popup::idle("prismshell-unlock");
    }
    amane::request_frame();
    let th = Theme::read();
    let (ww, wh) = amane::window_size();
    let full = ww >= m.width as f32 - 1.0 && wh >= m.height as f32 - 1.0;
    if full && reveal.is_none() && leaving.is_some_and(|l| l >= leave_end()) {
        // два кадра на монитор — значит, накладка точно на экране; отпускаем блокировку / two frames per monitor means the cover
        // is surely on screen; let the lock go
        let n = crate::idle::outputs().len().max(1);
        if COVER_DRAWS.fetch_add(1, Ordering::Relaxed) + 1 >= 2 * n {
            if let Ok(mut r) = REVEAL_AT.lock() {
                *r = Some(Instant::now());
            }
            WAVE_BACK.store(false, Ordering::Relaxed);
            Lock::set_hold(false);
        }
    }
    // накладка — та же темнота, которой кончилась блокировка; после выдержки — свет волной из угла
    // the cover is the same dark the lock ended with; after the hold, light as a wave from the corner
    let body: Rectangle = match since {
        Some(t) if waved && t >= DARK_HOLD_MS => {
            if !WAVE_BACK.swap(true, Ordering::Relaxed) {
                crate::wave::wake();
            }
            match crate::wave::overlay(&th, ww, wh, full) {
                Some(w) => w,
                // свет разошёлся — накладка больше не нужна. Сбросить и флаги: иначе окно так и просит кадр за кадром
                // (холостые 60 кадров/с до перезапуска шелла после каждой разблокировки)
                // the light has spread: the cover isn't needed any more. Reset the flags too: otherwise the window keeps asking
                // for frame after frame (idle 60 fps until the shell restarts, after every unlock)
                None => {
                    finish_reveal();
                    return crate::popup::idle("prismshell-unlock");
                }
            }
        }
        _ => Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, 255)),
    };
    LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(amane::Layer::Overlay)
        .space(amane::Zone::Ignore)
        .keyboard(Keyboard::None)
        .click_through()
        .namespace("prismshell-unlock")
        .child(Rectangle::new().width(Parent).height(Parent).opacity(a).child(body))
}

fn content(th: &Theme, w: f32, h: f32, k: f32, checking: bool, failed: bool, shake_x: f32) -> Rectangle {
    let hov = Hover::read();
    let pad = (28.0 * k).round();
    let iw = w - 2.0 * pad;

    // аватар — в форме, выбранной в «Пользователе» (user.rs) / the avatar in the shape chosen under "User" (user.rs)
    let face_d = (h * 0.3).round();
    let face = crate::user::widget(th, face_d);

    let now = chrono::Local::now();
    let (h24, _) = crate::theme::clock_format();
    let hh = if h24 { now.format("%H").to_string() } else { now.format("%I").to_string() };
    let clock_size = 54.0 * k;
    let clock = Row::new(children![
        crate::ui::clock_tab(hh, clock_size, th.text.c()),
        crate::ui::clock_tab(":", clock_size, th.text_dim.c()),
        crate::ui::clock_tab(now.format("%M").to_string(), clock_size, th.text.c()),
    ]).align(Center);

    let text = TextInput::text(PW);
    let typed = !text.is_empty();
    let show = SHOW_PW.with(|s| s.get());
    let pill_h = (56.0 * k).round();
    let pill_w = iw;
    let fails = FAILS.with(|f| f.get());
    if !checking {
        AGAIN.set(false);
    }
    let hint = if checking && AGAIN.get() { crate::l10n::v("проверяю…", "ты уже нажал{а}. подожди.") } else if checking { t("проверяю…") } else { t("введи пароль") };
    let input = TextInput::new(PW).focused().password().size(crate::ui::fs(16.0)).color(th.text.c())
        .on_submit(|pw| submit(&pw));
    // раскладка — прямо в поле: пароль часто не подходит именно из-за неё / the layout sits right in the field: that's often
    // exactly why the password doesn't match
    let lay = crate::mango::short_layout(&crate::mango::Mango::read().layout);
    let lay_id = "lock-layout";
    let lay_w = if lay.is_empty() { 0.0 } else { crate::ui::text_width(&lay, 12.0) + 22.0 };
    let middle_w = pill_w - 44.0 - 10.0 - lay_w - 8.0 - pill_h;
    let mut mid: Vec<Box<dyn Widget>> = Vec::new();
    if show {
        mid.push(Box::new(centered(middle_w, pill_h, label(text.clone(), 18.0, th.text.c()))));
    } else if typed {
        // фигурки — по центру поля (неко, 15.12) / the shapes centred in the field (neko, 15 Dec)
        mid.push(Box::new(centered(middle_w, pill_h, dots(th, text.chars().count(), middle_w))));
    } else {
        mid.push(Box::new(centered(middle_w, pill_h, label(hint, 14.0, if checking { crate::theme::accent2(th) } else { th.text_dim.c() }))));
    }
    // само поле прозрачное: оно ловит ввод, а рисуем мы / the field itself is transparent: it takes the input, we do the drawing
    mid.push(Box::new(Rectangle::new().width(middle_w).height(pill_h).opacity(0.0).align_child(amane::Start, Center).child(input)));
    let eye_id = "lock-eye";
    let enter_id = "lock-enter";
    let b = pill_h - 14.0;
    let pill = Rectangle::new().width(pill_w).height(pill_h).radius(pill_h / 2.0).fill(th.surface.c())
        .border(1.5, if failed && !checking { th.danger.c() } else { Color::TRANSPARENT })
        .translate(shake_x, 0.0)
        .child(Row::new(children![
            gap(7.0, 1.0),
            Rectangle::new().width(b).height(b).radius(Full).cursor(Pointer)
                .fill(if hov.is(eye_id) { th.surface_hi.c() } else { Color::TRANSPARENT })
                .align_child(Center, Center)
                .on_hover(move |inside| Hover::set(eye_id, inside))
                .on_click(|_| SHOW_PW.with(|s| s.set(!s.get())))
                .child(icon(if show { "eye" } else { "lock" }, 16.0, th.text_dim.c())),
            gap(10.0, 1.0),
            Stack::new(mid),
            Rectangle::new().width(lay_w).height(if lay_w > 0.0 { 28.0 } else { 0.0 }).radius(Full).cursor(Pointer)
                .fill(if hov.is(lay_id) { th.surface_hi.c() } else { th.tonal() })
                .align_child(Center, Center)
                .on_hover(move |inside| Hover::set(lay_id, inside))
                .on_click(|_| crate::mango::next_layout())
                .child(label(lay, 12.0, th.text.c())),
            gap(8.0, 1.0),
            Rectangle::new().width(b).height(b).radius(if typed { b * 0.32 } else { b / 2.0 }).cursor(Pointer)
                .fill(if typed { th.accent.c() } else { th.surface_hi.c() })
                .align_child(Center, Center)
                .on_hover(move |inside| Hover::set(enter_id, inside))
                .on_click(|_| {
                    let pw = TextInput::text(PW);
                    TextInput::set_text(PW, "");
                    submit(&pw);
                })
                .child(icon("chevron_right", 14.0, if typed { th.on_accent.c() } else { th.text_dim.c() })),
        ]).align(Center));

    // что не так и что делать; пусто — дата / what's wrong and what to do; when all's well, the date
    let pam_err = PAM_ERR.with(|p| p.borrow().clone());
    let (status, bad) = if checking {
        (crate::qs::date_line(), false)
    } else if let Some(e) = pam_err {
        (format!("{}{e}", t("PAM не запустился: ")), true)
    } else if failed && fails >= 3 {
        (crate::l10n::vs(format!("{}{fails}{}", t("неверный пароль · попыток: "), t(" · проверь раскладку")),
            format!("{}{fails}{}", t("неверный пароль. попыток: "), t(". раскладка точно та?"))), true)
    } else if failed {
        (crate::l10n::v("неверный пароль — попробуй ещё раз", "неверный пароль. пальцы промахнулись?").to_string(), true)
    } else {
        (crate::qs::date_line(), false)
    };

    Rectangle::new().width(w).height(h).padding(pad).child(Column::new(children![
        centered(iw, face_d, face),
        gap(1.0, 10.0 * k),
        centered(iw, clock_size * 1.15, clock),
        centered(iw, 20.0, label(status, 13.0, if bad { th.danger.c() } else { th.text_dim.c() })),
        gap(amane::Parent, amane::Parent),
        centered(iw, pill_h, pill),
    ]))
}

// ─── сон и logind / sleep and logind ───

// задержка сна у logind, сигналы PrepareForSleep и Lock нашего сеанса
// a sleep delay with logind, the PrepareForSleep and Lock signals of our session
pub fn watch_logind() {
    // блокировка сеанса (`loginctl lock-session`) — отдельным потоком / session lock (`loginctl lock-session`) on its own thread
    std::thread::spawn(|| {
        loop {
            if let Ok(conn) = zbus::blocking::Connection::system() {
                let _ = session_lock_loop(&conn);
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    std::thread::spawn(|| {
        loop {
            if let Err(e) = logind_loop() {
                eprintln!("prismshell: logind: {e}");
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

fn inhibit(conn: &zbus::blocking::Connection) -> Option<zbus::zvariant::OwnedFd> {
    let reply = conn.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"),
        "Inhibit", &("sleep", "prismshell", t("экран блокировки"), "delay")).ok()?;
    reply.body().deserialize::<zbus::zvariant::OwnedFd>().ok()
}

fn logind_loop() -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::system()?;
    let manager = zbus::blocking::Proxy::new(&conn, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager")?;
    let mut held = inhibit(&conn);
    for msg in manager.receive_signal("PrepareForSleep")? {
        let going: bool = msg.body().deserialize().unwrap_or(false);
        if going && !crate::theme::setting_bool("lockOnSleep", true) {
            // блокировка перед сном выключена — только волна, и отпускаем задержку / locking before sleep is off: just the wave,
            // then let go of the delay
            crate::wave::out_and_wait();
            held = None;
        } else if going && locked() && shown() {
            // уже заблокировано: волна прямо на экране блокировки, потом сон / already locked: the wave right on the lock
            // screen, then sleep
            crate::wave::out_and_wait();
            held = None;
        } else if going {
            // засыпаем: волна гасит экран, блокировка встаёт за ним (не показываясь) и только потом отпускаем задержку
            // going to sleep: the wave darkens the screen, the lock goes up behind it (unseen), only then let go
            lock_for_sleep();
            let start = Instant::now();
            let wave = if crate::wave::enabled() { crate::wave::OUT } else { Duration::ZERO };
            while start.elapsed() < Duration::from_secs(3) + wave && !(locked() && shown() && start.elapsed() > Duration::from_millis(600) + wave) {
                std::thread::sleep(Duration::from_millis(50));
            }
            held = None;
        } else {
            // проснулись: свет расходится из угла; снова держим задержку на следующий сон / woke up: light spreads from the
            // corner; hold the delay again for the next sleep
            crate::wave::wake();
            woke();
            if held.is_none() {
                held = inhibit(&conn);
            }
        }
    }
    drop(held);
    Ok(())
}

fn session_lock_loop(conn: &zbus::blocking::Connection) -> zbus::Result<()> {
    let reply = conn.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"),
        "GetSessionByPID", &(std::process::id()))?;
    let path: zbus::zvariant::OwnedObjectPath = reply.body().deserialize()?;
    let session = zbus::blocking::Proxy::new(conn, "org.freedesktop.login1", path, "org.freedesktop.login1.Session")?;
    for _ in session.receive_signal("Lock")? {
        lock();
    }
    Ok(())
}
