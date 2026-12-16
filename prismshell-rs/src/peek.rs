// превью окон над панелью задач (неко, 14.11: «превью окон при наведении на панель задач»). Курсор задержался на значке
// программы — над ним из панели вырастает «ящик» с миниатюрами её окон: щелчок по миниатюре — к окну, крестик или СКМ —
// закрыть. Снимки — двумя путями:
// 1) `grim -T <foreign_toplevel_id>` (ext-image-copy-capture; mango его умеет, старый шелл снимал так же): одно окно целиком,
//    даже накрытое другим. Пока ящик открыт, его окна переснимаются раз в 1,2 с — превью почти живое;
// 2) запасной, если grim старше 1.5 (нет -T) или снимок окна не вышел: `grim -g` по месту окна на экране (wlr-screencopy, как у
//    скриншотов). Так снимается только видимое и ничем не накрытое окно, и только пока поверх нет ничего из шелла.
// Видимые окна шелл снимает раз в 8 секунд — для свёрнутых и ушедших на другие страницы остаётся последний снимок; не видели
// ни разу — значок. При заблокированном экране снимков нет. Снимки лежат в XDG_RUNTIME_DIR (в памяти, только для своего
// пользователя), закрылось окно — удаляется и снимок; при старте папка чистится. Ошибки grim -T — в
// ~/.cache/prismshell/preview.log. Выключается в настройках («Превью окон на панели») — тогда шелл ничего не снимает и стирает
// снятое
// window previews above the taskbar (neko, 14 Nov: "window previews on taskbar hover"). When the cursor rests on an app's icon
// a "drawer" with thumbnails of its windows grows out of the bar above it: a click on a thumbnail goes to the window, the
// cross or a middle click closes it. Captures go two ways:
// 1) `grim -T <foreign_toplevel_id>` (ext-image-copy-capture; mango supports it, the old shell captured the same way): one
//    whole window, even one covered by another. While the drawer is open its windows are recaptured every 1.2 s, so the preview
//    is nearly live;
// 2) the fallback, if grim is older than 1.5 (no -T) or the window capture failed: `grim -g` at the window's place on screen
//    (wlr-screencopy, as for screenshots). That captures only a visible, uncovered window, and only while nothing of the shell
//    is on top.
// The shell captures visible windows every 8 seconds, so minimised ones and ones moved to other pages keep their last capture;
// never seen, an icon. No captures while the screen is locked. Captures live in XDG_RUNTIME_DIR (in memory, for this user
// only); a closed window's capture is deleted too, and the folder is cleared on start. grim -T errors go to
// ~/.cache/prismshell/preview.log. Off in the settings ("Window previews on the bar"): then the shell captures nothing and wipes
// what it took

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use amane::{
    Animation, Button, Center, Color, Column, Full, InputArea, Keyboard, Layer, LayerWindow, Margin, Monitor, Padding, Parent,
    Pointer, Rectangle, Row, Service, Stack, Vertical, Widget, Zone, children,
};

use crate::l10n::t;
use crate::mango::Client;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{icon, label};

// миниатюра: ширина и высота картинки, ширина снимка по месту в пикселях (вдвое — на чёткость) / a thumbnail: the picture's
// width and height, the width of a capture by place in pixels (double, for sharpness)
const TW: f32 = 224.0;
const TH: f32 = 132.0;
const SHOT_PX: f32 = 2.0 * TW;
const PAD: f32 = 10.0;
const TITLE_H: f32 = 30.0;
const MAX_TILES: usize = 6;
// задержка до появления и до исчезновения / the delay before appearing and before disappearing
const OPEN_MS: u64 = 450;
const CLOSE_MS: u64 = 260;
const EVERY: Duration = Duration::from_secs(8);
const LIVE: Duration = Duration::from_millis(1200);

fn enabled() -> bool {
    crate::theme::setting_bool("taskPeek", true)
}

fn dir() -> PathBuf {
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
    PathBuf::from(run).join("prismshell").join("peek")
}

// grim умеет снимать окно по id (-T, с версии 1.5) / grim can capture a window by id (-T, since 1.5)
fn grim_t() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        let o = crate::sys::run(&["grim", "-h"]);
        format!("{}{}", o.out, o.err).lines().any(|l| l.trim_start().starts_with("-T"))
    })
}

// ─── снимки / captures ───

#[derive(Clone)]
pub struct Shot {
    pub path: PathBuf,
    // ширина / высота снимка / the capture's width / height
    pub aspect: f32,
}

pub struct Peek {
    shots: HashMap<i64, Shot>,
}

static SEQ: AtomicU64 = AtomicU64::new(0);

impl Service for Peek {
    fn new() -> Self {
        // прошлый запуск мог оставить снимки — не нужны / a previous run may have left captures: not needed
        let _ = std::fs::remove_dir_all(dir());
        Peek { shots: HashMap::new() }
    }

    fn interval() -> Duration {
        EVERY
    }

    // свой цикл: grim идёт без замка, иначе окна ждали бы снимков / its own loop: grim runs without the lock, otherwise windows
    // would wait for captures
    fn listen() {
        loop {
            std::thread::sleep(EVERY);
            if !enabled() {
                if !Peek::read().shots.is_empty() {
                    Peek::write().shots.clear();
                    let _ = std::fs::remove_dir_all(dir());
                }
                continue;
            }
            let all = crate::mango::Mango::read().clients.clone();
            capture(&all, |c| c.visible && !c.minimized);
            forget_gone(&all);
        }
    }
}

impl Peek {
    pub fn shot(&self, id: i64) -> Option<Shot> {
        self.shots.get(&id).cloned()
    }
}

// прямоугольники пересекаются на долю от площади a / how much of a's area the rectangles overlap
fn overlap(a: &Client, b: &Client) -> f32 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if w <= 0 || h <= 0 {
        return 0.0;
    }
    (w * h) as f32 / ((a.w * a.h).max(1)) as f32
}

// окно можно снять по месту на экране: видно, не свёрнуто, не крошечное и ничем не накрыто / the window can be captured by its
// place on screen: visible, not minimised, not tiny and not covered by anything
pub fn capturable(c: &Client, all: &[Client]) -> bool {
    if !c.visible || c.minimized || c.w < 40 || c.h < 40 || c.appid.starts_with("prismshell") {
        return false;
    }
    let on_top = c.fullscreen || (c.floating && c.focused);
    !all.iter().any(|o| {
        o.id != c.id && o.monitor == c.monitor && o.visible && !o.minimized && !on_top
            && (o.fullscreen || overlap(c, o) > 0.15)
    })
}

// что-то из шелла открыто поверх окон — снимок по месту поймал бы его / something of the shell is open over the windows: a
// capture by place would catch it
fn shell_busy() -> bool {
    if PeekUi::read().open.is_some() {
        return true;
    }
    let ui = crate::state::Ui::read();
    ui.launcher || ui.clip || ui.menu.is_some() || ui.quick.is_some() || ui.pop.is_some() || ui.monitor || ui.dash
}

// размер PNG из заголовка (IHDR) / a PNG's size from its header (IHDR)
fn png_size(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[1..4] != b"PNG" || &head[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
    let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
    (w > 0 && h > 0).then_some((w, h))
}

fn new_path(c: &Client) -> Option<PathBuf> {
    let d = dir();
    std::fs::create_dir_all(&d).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    }
    // новое имя на каждый снимок: Аманэ помнит картинки по пути / a new name for every capture: Amane remembers pictures by path
    Some(d.join(format!("{}-{}.png", c.id, SEQ.fetch_add(1, Ordering::Relaxed))))
}

fn done(path: PathBuf, ok: bool) -> Option<Shot> {
    let size = if ok { png_size(&path) } else { None };
    match size {
        Some((w, h)) => Some(Shot { path, aspect: w as f32 / h as f32 }),
        None => {
            let _ = std::fs::remove_file(&path);
            None
        }
    }
}

// одно окно по его id (без -s: так надёжнее, уменьшается при показе) / one window by its id (no -s: more reliable, it's scaled
// down when shown)
fn grab_toplevel(c: &Client) -> Option<Shot> {
    let path = new_path(c)?;
    let ps = path.to_string_lossy().to_string();
    let o = crate::sys::run(&["grim", "-l", "1", "-T", &c.toplevel, &ps]);
    if !o.ok {
        let log = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell");
        let _ = std::fs::create_dir_all(&log);
        let line = format!("{} id={} {}\n", crate::sys::run(&["date", "+%T"]).out.trim(), c.toplevel,
                           o.err.trim().chars().take(200).collect::<String>());
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log.join("preview.log")) {
            let _ = f.write_all(line.as_bytes());
        }
    }
    done(path, o.ok)
}

// по месту на экране / by its place on screen
fn grab_region(c: &Client) -> Option<Shot> {
    let path = new_path(c)?;
    let s = (SHOT_PX / c.w.max(1) as f32).clamp(0.05, 1.0);
    let geo = format!("{},{} {}x{}", c.x, c.y, c.w, c.h);
    let ps = path.to_string_lossy().to_string();
    let ok = crate::sys::run(&["grim", "-s", &format!("{s:.3}"), "-l", "1", "-g", &geo, &ps]).ok;
    done(path, ok)
}

fn grab(c: &Client, all: &[Client], busy: bool) -> Option<Shot> {
    if c.appid.starts_with("prismshell") {
        return None;
    }
    // свёрнутое окно mango может не рисовать — остаётся прежний снимок / mango may not draw a minimised window: the old capture
    // stays
    if grim_t() && !c.toplevel.is_empty() && !c.minimized {
        if let Some(s) = grab_toplevel(c) {
            return Some(s);
        }
    }
    if !busy && capturable(c, all) { grab_region(c) } else { None }
}

// снять подходящие окна (по отбору which) и положить снимки / capture the fitting windows (by the which filter) and store them
fn capture(all: &[Client], which: impl Fn(&Client) -> bool) {
    if crate::lock::locked() {
        return;
    }
    let busy = shell_busy();
    let fresh: Vec<(i64, Shot)> = all.iter().filter(|c| which(c))
        .filter_map(|c| grab(c, all, busy).map(|s| (c.id, s))).collect();
    if fresh.is_empty() {
        return;
    }
    let mut p = Peek::write();
    for (id, s) in fresh {
        if let Some(old) = p.shots.insert(id, s) {
            let _ = std::fs::remove_file(old.path);
        }
    }
}

// пока ящик открыт над программой — переснимать её окна по id (по месту нельзя: ящик в кадре) / while the drawer is open over
// an app, recapture its windows by id (not by place: the drawer would be in the shot)
fn live(appid: String) {
    if !grim_t() {
        return;
    }
    static RUNNING: Mutex<Option<String>> = Mutex::new(None);
    {
        let mut r = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if r.as_deref() == Some(appid.as_str()) {
            return;
        }
        *r = Some(appid.clone());
    }
    crate::sys::bg(move || {
        loop {
            std::thread::sleep(LIVE);
            let still = PeekUi::read().open.as_ref().is_some_and(|t| t.appid == appid);
            let mine = RUNNING.lock().ok().is_some_and(|r| r.as_deref() == Some(appid.as_str()));
            if !still || !mine || crate::lock::locked() {
                break;
            }
            let all = crate::mango::Mango::read().clients.clone();
            let fresh: Vec<(i64, Shot)> = all.iter()
                .filter(|c| c.appid.eq_ignore_ascii_case(&appid) && !c.minimized && !c.toplevel.is_empty())
                .filter_map(|c| grab_toplevel(c).map(|s| (c.id, s))).collect();
            let mut p = Peek::write();
            for (id, s) in fresh {
                if let Some(old) = p.shots.insert(id, s) {
                    let _ = std::fs::remove_file(old.path);
                }
            }
        }
        let mut r = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if r.as_deref() == Some(appid.as_str()) {
            *r = None;
        }
    });
}

// окно закрылось — снимок долой / a window closed: its capture goes
fn forget_gone(all: &[Client]) {
    let gone: Vec<i64> = Peek::read().shots.keys().copied().filter(|id| !all.iter().any(|c| c.id == *id)).collect();
    if gone.is_empty() {
        return;
    }
    let mut p = Peek::write();
    for id in gone {
        if let Some(s) = p.shots.remove(&id) {
            let _ = std::fs::remove_file(s.path);
        }
    }
}

// ─── окошко / the popup ───

#[derive(Clone, PartialEq)]
pub struct Target {
    pub appid: String,
    pub monitor: String,
    // центр значка от левого края экрана / the icon's centre from the screen's left edge
    pub center: f32,
}

pub struct PeekUi {
    open: Option<Target>,
    // последнее открытое — пока ящик закрывается, рисуем его / the last one opened: drawn while the drawer closes
    last: Option<Target>,
    k: Animation,
}

impl Service for PeekUi {
    fn new() -> Self {
        PeekUi { open: None, last: None, k: crate::motion::spatial(0.0) }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }

    fn listen() {}
}

// где курсор: над значком панели (какой и с какой отметкой) и над самим ящиком / where the cursor is: over a bar icon (which,
// with which mark) and over the drawer itself
struct Ptr {
    bar: Option<(Target, u64)>,
    card: bool,
}

static PTR: Mutex<Ptr> = Mutex::new(Ptr { bar: None, card: false });
static GEN: AtomicU64 = AtomicU64::new(0);

fn ptr() -> std::sync::MutexGuard<'static, Ptr> {
    PTR.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn show(tg: Target) {
    live(tg.appid.clone());
    let mut u = PeekUi::write();
    u.last = Some(tg.clone());
    u.open = Some(tg);
    crate::motion::go(&mut u.k, 1.0);
}

pub fn hide() {
    {
        let mut p = ptr();
        p.bar = None;
        p.card = false;
    }
    let mut u = PeekUi::write();
    if u.open.is_some() {
        u.open = None;
        crate::motion::go(&mut u.k, 0.0);
    }
}

// курсор вошёл на значок панели или ушёл с него / the cursor entered a bar icon or left it
pub fn bar_hover(tg: Target, inside: bool) {
    if !enabled() {
        return;
    }
    if !inside {
        {
            let mut p = ptr();
            if p.bar.as_ref().is_some_and(|(b, _)| b.appid == tg.appid) {
                p.bar = None;
            }
        }
        later_close();
        return;
    }
    let g = GEN.fetch_add(1, Ordering::Relaxed) + 1;
    ptr().bar = Some((tg.clone(), g));
    // снять окна этой программы сейчас, пока ящик их не накрыл / capture this app's windows now, before the drawer covers them
    let app = tg.appid.clone();
    crate::sys::bg(move || {
        let all = crate::mango::Mango::read().clients.clone();
        capture(&all, |c| c.appid.eq_ignore_ascii_case(&app));
    });
    // уже открыто над соседним значком — переезжаем сразу / already open over a neighbouring icon: move at once
    if PeekUi::read().open.is_some() {
        show(tg);
        return;
    }
    crate::sys::bg(move || {
        std::thread::sleep(Duration::from_millis(OPEN_MS));
        let still = ptr().bar.as_ref().is_some_and(|(_, at)| *at == g);
        // пока ждали, открылось меню (ПКМ) или что-то ещё — не лезем / while waiting, a menu (right click) or something else
        // opened: stay out
        let busy = { let ui = crate::state::Ui::read(); ui.menu.is_some() || ui.launcher || ui.dash || ui.pop.is_some() };
        if still && !busy && !crate::lock::locked() {
            show(tg);
        }
    });
}

fn card_hover(inside: bool) {
    ptr().card = inside;
    if !inside {
        later_close();
    }
}

fn later_close() {
    crate::sys::bg(|| {
        std::thread::sleep(Duration::from_millis(CLOSE_MS));
        let gone = { let p = ptr(); p.bar.is_none() && !p.card };
        if gone && PeekUi::read().open.is_some() {
            hide();
        }
    });
}

// подпись, обрезанная по ширине (а не по числу букв: «ш» шире «i») / a caption cut to a width (not a letter count: "ш" is
// wider than "i")
fn fit(s: &str, size: f32, w: f32) -> String {
    let s = s.replace('\n', " ");
    if crate::ui::text_width(&s, size) <= w {
        return s;
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cut = format!("{}…", chars[..mid].iter().collect::<String>().trim_end());
        if crate::ui::text_width(&cut, size) <= w { lo = mid } else { hi = mid - 1 }
    }
    format!("{}…", chars[..lo].iter().collect::<String>().trim_end())
}

// миниатюра одного окна / one window's thumbnail
fn tile(th: &Theme, n: usize, c: &Client, shot: Option<Shot>, hovered: bool, cur_tag: Option<i64>) -> Box<dyn Widget> {
    let hid = crate::ui::id(format!("peek-tile-{n}"));
    let xid = crate::ui::id(format!("peek-x-{n}"));
    let hov = Hover::read();
    let x_hot = hov.is(xid);
    drop(hov);
    let id = c.id;
    let pic: Box<dyn Widget> = match shot {
        Some(s) => {
            // вписать с сохранением пропорций / fit, keeping proportions
            let (w, h) = if s.aspect >= TW / TH { (TW, TW / s.aspect) } else { (TH * s.aspect, TH) };
            Box::new(Rectangle::new().width(w.round()).height(h.round()).radius(8.0)
                .fill(crate::ui::small_contain(s.path, w, h)))
        }
        // ни разу не видели — значок программы / never seen: the app's icon
        None => {
            let s = 44.0;
            let r = Rectangle::new().width(s).height(s);
            Box::new(match crate::mango::icon_for(&c.appid) {
                Some(f) => r.fill(amane::Image::contain(f)),
                None => r.child(crate::floppy::floppy(&crate::mango::app_name(&c.appid), s)),
            })
        }
    };
    // отметка: свёрнуто или на другой странице / a badge: minimised or on another page
    let badge = if c.minimized {
        Some(t("свёрнуто").to_string())
    } else {
        match (c.tags.first(), cur_tag) {
            (Some(tag), Some(cur)) if *tag != cur => Some(format!("{} {tag}", t("стр."))),
            _ => None,
        }
    };
    let mut layers: Vec<Box<dyn Widget>> = vec![
        Box::new(Rectangle::new().width(TW).height(TH).radius(10.0).fill(th.surface.c()).align_child(Center, Center).child(pic)),
    ];
    if let Some(b) = badge {
        layers.push(Box::new(Rectangle::new().width(TW).height(TH).padding(6.0).align_child(amane::Start, amane::Start)
            .child(Rectangle::new().width((crate::ui::text_width(&b, 11.0) + 16.0).ceil()).height(18.0).radius(9.0)
                .align_child(Center, Center).fill(th.frame.a(0.85)).child(label(b, 11.0, th.text_dim.c())))));
    }
    // крестик — только под курсором / the cross only under the cursor
    if hovered {
        layers.push(Box::new(Rectangle::new().width(TW).height(TH).padding(6.0).align_child(amane::End, amane::Start)
            .child(Rectangle::new().width(24.0).height(24.0).radius(12.0).cursor(Pointer)
                .fill(if x_hot { th.danger.c() } else { th.frame.a(0.9) })
                .align_child(Center, Center)
                .on_hover(move |inside| Hover::set(xid, inside))
                .on_click(move |_| { crate::mango::close(id); Hover::set(xid, false); })
                .child(icon("close", 14.0, if x_hot { Color::WHITE } else { th.text.c() })))));
    }
    let title = Row::new(children![
        label(fit(&c.title, 12.5, TW - 8.0), 12.5, if c.focused && !c.minimized { th.text.c() } else { th.text_dim.c() }),
    ]).align(Center);
    let fill = if hovered { th.hover() } else if c.focused && !c.minimized { th.tonal_hi() } else { Color::TRANSPARENT };
    Box::new(Rectangle::new().width(TW + 8.0).height(TH + TITLE_H + 8.0).padding(4.0).radius(14.0).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(hid, inside))
        .on_click(move |b| {
            match b {
                Button::Middle => crate::mango::close(id),
                _ => {
                    crate::mango::focus(id);
                    hide();
                }
            }
        })
        .child(Column::new(children![
            Stack::new(layers),
            Rectangle::new().width(TW).height(TITLE_H).padding(Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 4.0 })
                .align_child(amane::Start, Center).child(title),
        ])))
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let ns = "prismshell-peek";
    let u = PeekUi::read();
    let k = u.k.value();
    let tg = match (&u.open, &u.last) {
        (Some(t), _) => t.clone(),
        (None, Some(t)) if k > 0.01 => t.clone(),
        _ => return crate::popup::idle(ns),
    };
    let open = u.open.is_some();
    drop(u);
    if tg.monitor != monitor.name {
        return crate::popup::idle(ns);
    }
    let th = crate::glass::themed(&Theme::read());
    let (sw, _sh) = (monitor.width as f32, monitor.height as f32);
    let (wins, cur_tag): (Vec<Client>, Option<i64>) = {
        let m = crate::mango::Mango::read();
        let w = m.clients.iter()
            .filter(|c| (c.monitor == monitor.name || c.global) && c.appid.eq_ignore_ascii_case(&tg.appid))
            .take(MAX_TILES).cloned().collect();
        let cur = m.tags.get(&monitor.name).and_then(|ts| ts.iter().find(|x| x.active).map(|x| x.index));
        (w, cur)
    };
    let hov = Hover::read();
    let hovered: Vec<bool> = (0..wins.len()).map(|n| hov.is(crate::ui::id(format!("peek-tile-{n}")))).collect();
    drop(hov);
    let peek = Peek::read();
    let shots: Vec<Option<Shot>> = wins.iter().map(|c| peek.shot(c.id)).collect();
    drop(peek);

    // не запущено (закреплённый значок) — просто имя / not running (a pinned icon): just the name
    let content: Box<dyn Widget>;
    let (w, full_h);
    if wins.is_empty() {
        let name = crate::mango::app_name(&tg.appid);
        let tw = crate::ui::text_width(&name, 14.0).max(crate::ui::text_width(t("не запущено"), 12.0));
        w = (tw + 2.0 * PAD + 16.0).max(120.0);
        full_h = 58.0;
        content = Box::new(Rectangle::new().width(w).height(full_h).align_child(Center, Center).child(Column::new(children![
            label(name, 14.0, th.text.c()),
            label(t("не запущено"), 12.0, th.text_dim.c()),
        ]).gap(2.0).align(Center)));
    } else {
        let tiles: Vec<Box<dyn Widget>> = wins.iter().enumerate()
            .map(|(n, c)| tile(&th, n, c, shots[n].clone(), hovered[n], cur_tag)).collect();
        let n = wins.len() as f32;
        w = (n * (TW + 8.0) + (n - 1.0) * 4.0 + 2.0 * PAD).min(sw - 80.0);
        full_h = TH + TITLE_H + 8.0 + 2.0 * PAD;
        content = Box::new(Rectangle::new().width(w).height(full_h).padding(PAD).clip().align_child(amane::Start, amane::Start)
            .child(Row::new(tiles).gap(4.0)));
    }

    let r = th.frame_r;
    let (x0, edge) = crate::popup::bar_place(&th, tg.center, w, sw);
    let hh = (full_h * k).max(0.0);
    let cr = r.min(hh);
    let big = 22.0f32.min(hh / 2.0);
    let body = Rectangle::new().width(w).height(hh).clip()
        .align_child(amane::Start, amane::Start)
        .on_hover(card_hover);
    let inner = Rectangle::new().width(w).height(full_h).opacity(k.clamp(0.0, 1.0)).child(content);
    let body = crate::glass::dress(&th, body, w, hh, (x0, crate::ui::screen().1 - th.bar_h - hh), crate::glass::glow_spot(edge, w), inner);
    let row = crate::popup::bar_drawer(&th, body, w, edge, cr, big);
    let (ix, iw, above) = crate::popup::bar_input(x0, w, edge, cr);
    let win_h = full_h * 1.08 + r;
    if !open {
        crate::popup::lowered(ns);
    }
    let win = LayerWindow::new()
        .width(Full)
        .height(win_h)
        .anchor_vertical(Vertical::Bottom)
        .margin(Margin { top: 0, right: 0, bottom: th.bar_h as i32, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(Keyboard::None)
        .namespace(ns)
        .input_region(if open {
            vec![InputArea { x: ix as i32, y: (win_h - hh - above) as i32, width: iw as i32, height: (hh + above).ceil() as i32 }]
        } else {
            vec![]
        })
        .child(Rectangle::new().width(Parent).height(Parent)
            .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: crate::popup::bar_pad(x0, edge, cr) })
            .align_child(amane::Start, amane::End).child(row));
    if open { crate::popup::raise(ns, win) } else { win }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: i64, x: i64, y: i64, w: i64, h: i64) -> Client {
        Client { id, appid: String::from("app"), monitor: String::from("M"), x, y, w, h, visible: true, ..Default::default() }
    }

    #[test]
    fn tiled_neighbours_are_capturable() {
        let all = vec![win(1, 0, 0, 500, 500), win(2, 510, 0, 500, 500)];
        assert!(capturable(&all[0], &all));
        assert!(capturable(&all[1], &all));
    }

    #[test]
    fn covered_windows_are_skipped() {
        let mut top = win(2, 100, 100, 300, 300);
        top.floating = true;
        top.focused = true;
        let all = vec![win(1, 0, 0, 500, 500), top];
        assert!(!capturable(&all[0], &all));
        assert!(capturable(&all[1], &all));
        let mut full = win(3, 0, 0, 1920, 1080);
        full.fullscreen = true;
        let all = vec![win(1, 0, 0, 500, 500), full];
        assert!(!capturable(&all[0], &all));
        assert!(capturable(&all[1], &all));
    }

    #[test]
    fn hidden_and_minimised_are_skipped() {
        let mut a = win(1, 0, 0, 500, 500);
        a.minimized = true;
        let mut b = win(2, 0, 0, 500, 500);
        b.visible = false;
        let all = vec![a, b];
        assert!(!capturable(&all[0], &all));
        assert!(!capturable(&all[1], &all));
    }
}
