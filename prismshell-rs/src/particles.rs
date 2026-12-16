// частицы на рабочем столе — как Particles.qml старого шелла: лепестки сакуры, звёздочки, снег, пузырьки. Рисуются в окне
// обоев, поверх картинки. Вид частиц — в particles.txt (общий со старым шеллом), остальное — в настройках «Вид → Рабочий
// стол»: количество, размер и разброс, прозрачность, скорость, вращение, покачивание, цвет. Пока на странице есть окна или
// игра на весь экран, частицы замирают и видеокарту не тратят.
// Лепестки и снежинки поворачиваются ступенями по 15°: каждый поворот — свой svg-значок, и все частицы рисуются одним
// проходом как буквы (патч Аманэ 11), без перерисовки контуров каждый кадр
// desktop particles, like the old shell's Particles.qml: sakura petals, stars, snow, bubbles. Drawn in the wallpaper window,
// over the picture. The particle type is in particles.txt (shared with the old shell), the rest in the "Look → Desktop"
// settings: count, size and variety, opacity, speed, spin, sway, colour. While the page has windows or a game is full screen,
// the particles freeze and don't spend the GPU.
// Petals and snowflakes turn in 15° steps: each step is its own svg icon, and all particles draw in one pass like letters
// (Amane patch 11), with no outlines redrawn every frame

use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use amane::{Color, Full, IconData, Layer, LayerWindow, Monitor, Rectangle, Service, Stack, SvgIcon, Widget, Zone};

use crate::theme::Theme;

// тот же цвет с другой прозрачностью / the same colour with another opacity
trait WithAlpha {
    fn with_alpha(self, a: f32) -> Color;
}

impl WithAlpha for Color {
    fn with_alpha(self, a: f32) -> Color {
        Color::rgba(self.red(), self.green(), self.blue(), (a.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

const STEPS: usize = 24;

const PETAL: &str = "M12 4 L9.5 0.5 C4 2 0.5 8 2.5 15 C4.5 21 9 24 12 24 C15 24 19.5 21 21.5 15 C23.5 8 20 2 14.5 0.5 Z";
const SNOW: &str = "M12 12 L12.00 1.00 M12.00 5.62 L9.59 2.94 M12.00 5.62 L14.41 2.94 M12 12 L2.47 6.50 M6.47 8.81 L2.95 9.56 M6.47 8.81 L5.36 5.39 M12 12 L2.47 17.50 M6.47 15.19 L5.36 18.61 M6.47 15.19 L2.95 14.44 M12 12 L12.00 23.00 M12.00 18.38 L14.41 21.06 M12.00 18.38 L9.59 21.06 M12 12 L21.53 17.50 M17.53 15.19 L21.05 14.44 M17.53 15.19 L18.64 18.61 M12 12 L21.53 6.50 M17.53 8.81 L18.64 5.39 M17.53 8.81 L21.05 9.56";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Petals,
    Stars,
    Snow,
    Bubbles,
}

// у каждого вида своё «как задумано»: время пролёта (мс), снос вбок (px), оборот (мс), вверх ли, множитель размера
// each type has its own "as designed": fall time (ms), sideways drift (px), one turn (ms), upwards or not, a size factor
struct Base {
    fall: (f32, f32),
    drift: (f32, f32),
    turn: (f32, f32),
    up: bool,
    size_k: f32,
}

fn base(k: Kind) -> Base {
    match k {
        Kind::Petals => Base { fall: (16000.0, 38000.0), drift: (30.0, 140.0), turn: (9000.0, 23000.0), up: false, size_k: 1.0 },
        Kind::Stars => Base { fall: (20000.0, 42000.0), drift: (20.0, 90.0), turn: (12000.0, 30000.0), up: false, size_k: 1.0 },
        Kind::Snow => Base { fall: (10000.0, 22000.0), drift: (15.0, 60.0), turn: (20000.0, 40000.0), up: false, size_k: 0.85 },
        Kind::Bubbles => Base { fall: (18000.0, 40000.0), drift: (20.0, 80.0), turn: (0.0, 0.0), up: true, size_k: 1.1 },
    }
}

thread_local! {
    // повёрнутые значки по видам / turned icons by type
    static TURNED: RefCell<Vec<(bool, Vec<Option<Arc<IconData>>>)>> = const { RefCell::new(Vec::new()) };
    // вид из файла, перечитывается раз в секунду / the type from the file, reread once a second
    static KIND: RefCell<(Option<Instant>, String)> = const { RefCell::new((None, String::new())) };
    // своё время частиц: стоит, пока они на паузе / the particles' own clock: it stops while they're paused
    static CLOCK: RefCell<(Option<Instant>, f32)> = const { RefCell::new((None, 0.0)) };
}

fn turned(snow: bool, step: usize) -> Option<Arc<IconData>> {
    TURNED.with(|t| {
        let mut t = t.borrow_mut();
        if !t.iter().any(|(s, _)| *s == snow) {
            let icons = (0..STEPS).map(|i| {
                let a = i as f32 * 360.0 / STEPS as f32;
                let body = if snow {
                    format!(r#"<path d="{SNOW}" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round"/>"#)
                } else {
                    format!(r#"<path d="{PETAL}"/>"#)
                };
                let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g transform="rotate({a} 12 12)">{body}</g></svg>"#);
                amane::parse_icon(svg.as_bytes())
            }).collect();
            t.push((snow, icons));
        }
        t.iter().find(|(s, _)| *s == snow).and_then(|(_, v)| v.get(step % STEPS).cloned().flatten())
    })
}

// образец частицы для витрины: тот же значок, что на столе / a particle sample for the showcase: the same icon as on the desktop
pub fn sample(name: &str, size: f32, color: Color, step: usize) -> Option<Box<dyn Widget>> {
    Some(match parse(name)? {
        Kind::Petals => Box::new(SvgIcon::new(turned(false, step), size).color(color)),
        Kind::Snow => Box::new(SvgIcon::new(turned(true, step), size).color(color)),
        Kind::Stars => Box::new(crate::ui::icon("sparkle", size, color)),
        Kind::Bubbles => Box::new(Rectangle::new().width(size).height(size).radius(size / 2.0).fill(color.with_alpha(0.18))
            .border((size / 14.0).max(1.0), color)),
    })
}

fn kind_file() -> String {
    crate::theme::config_dir().join("particles.txt").to_string_lossy().into_owned()
}

// snow | off. Лепестки, звёзды и пузыри убраны (неко, 15.12: «адекватные только снежинки, остальные — мусор для наполнения»):
// кто их выбирал, получает снег / snow | off. Petals, stars and bubbles are gone (neko, 15 Dec: "only the snowflakes are decent,
// the rest is filler"): whoever had them gets snow
pub fn kind_name() -> String {
    KIND.with(|k| {
        let mut k = k.borrow_mut();
        if k.0.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            let v = std::fs::read_to_string(kind_file()).map(|s| s.trim().to_string()).unwrap_or_default();
            k.1 = if v == "off" { v } else { String::from("snow") };
            k.0 = Some(Instant::now());
        }
        k.1.clone()
    })
}

pub fn set_kind(name: &str) {
    let _ = std::fs::write(kind_file(), name);
    KIND.with(|k| *k.borrow_mut() = (Some(Instant::now()), name.to_string()));
    crate::theme::touch();
}

fn parse(name: &str) -> Option<Kind> {
    match name {
        "petals" => Some(Kind::Petals),
        "stars" => Some(Kind::Stars),
        "snow" => Some(Kind::Snow),
        "bubbles" => Some(Kind::Bubbles),
        _ => None,
    }
}

// случайное у каждой частицы своё и постоянное (по её номеру) / each particle's randomness is its own and constant (by its number)
fn rnd(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

// на этом экране частицы не видны: игра на весь экран или на странице есть окна (если так настроено)
// the particles can't be seen on this screen: a full-screen game, or the page has windows (if set so)
fn hidden(th: &Theme, monitor: &str) -> bool {
    let m = crate::mango::Mango::read();
    let Some(active) = m.tags.get(monitor).and_then(|tags| tags.iter().find(|t| t.active)) else { return false };
    // полноэкранное окно — на видимой странице этого экрана / a full-screen window on this screen's visible page
    if m.clients.iter().any(|c| c.monitor == monitor && c.fullscreen && !c.minimized && c.tags.contains(&active.index)) {
        return true;
    }
    th.b("partPauseWindows", true) && m.clients.iter().any(|c| c.monitor == monitor && !c.minimized && c.tags.contains(&active.index) && crate::mango::counts_as_window(c))
}

// время частиц в секундах; на паузе не идёт / the particles' time in seconds; it doesn't run while paused
fn clock(paused: bool) -> f32 {
    CLOCK.with(|c| {
        let mut c = c.borrow_mut();
        let now = Instant::now();
        if let Some(last) = c.0 {
            if !paused {
                c.1 += now.duration_since(last).as_secs_f32().min(0.25);
            }
        }
        c.0 = Some(now);
        c.1
    })
}

// слой частиц для окна обоев этого экрана (или ничего) / the particle layer for this screen's wallpaper window (or nothing)
// prismshell: частицы — своё прозрачное окно над обоями, а не слой в окне обоев: раньше каждый кадр частиц перерисовывал и
// картинку, и виджеты заднего плана, и шёл с частотой экрана (request_frame без предела). Теперь окно двигается своей
// «тикалкой» (partFps, по умолчанию 24 кадра — частицы ползут на 1–3 px за кадр, глазу хватает), а на паузе прячется
// совсем: у композитора нет поверхности, которую надо смешивать (неко, 19.11: 90% видеокарты и горячий ноут)
// prismshell: the particles are their own transparent window over the wallpaper, not a layer in the wallpaper window: each particle
// frame used to redraw the picture and the background widgets too, at the screen's rate (request_frame with no limit). Now the
// window moves on its own ticker (partFps, 24 frames by default: particles crawl 1–3 px a frame, enough for the eye), and while
// paused it hides entirely: the compositor has no surface to blend (neko, 19 Nov: 90% GPU and a hot laptop)
static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(24);

pub struct Tick {
    turn: u64,
}

impl Service for Tick {
    fn new() -> Self {
        Tick { turn: 0 }
    }

    fn interval() -> Duration {
        // на паузе поток просыпается редко / while paused the thread wakes rarely
        if !ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
            return Duration::from_millis(300);
        }
        Duration::from_millis(1000 / u64::from(FPS.load(std::sync::atomic::Ordering::Relaxed).clamp(5, 60)))
    }

    fn update(&mut self) -> bool {
        if ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
            self.turn = self.turn.wrapping_add(1);
            return true;
        }
        false
    }
}

// prismshell: частицы, нарисованные самим mango (патч 0.19, prism/particles.c): у шелла нет полноэкранной поверхности вовсе,
// композитор двигает десятки маленьких узлов сцены и перерисовывает только их клетки. Шелл лишь передаёт настройки — только
// изменившиеся (setoption на частицы mango применяет коротким путём)
// prismshell: particles drawn by mango itself (the 0.19 patch, prism/particles.c): the shell has no full-screen surface at all,
// the compositor moves a few dozen small scene nodes and redraws only their cells. The shell just hands over the settings, only
// the changed ones (mango applies a particle setoption on a short path)
fn in_mango() -> bool {
    crate::mangodialect::installed().particles
}

static PUSHED: std::sync::Mutex<Vec<(&'static str, String)>> = std::sync::Mutex::new(Vec::new());

fn hex(c: Color) -> String {
    format!("{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

// цвета для mango: у каждой частицы свой номер решает, какой из трёх (40% / 35% / 25%, как tint() ниже)
// the colours for mango: each particle's own number picks one of three (40% / 35% / 25%, as tint() below)
fn mango_colors(th: &Theme, kind: Option<Kind>) -> String {
    let mode = { let m = th.s("partColor"); if m.is_empty() { String::from("auto") } else { m } };
    let m = if mode == "auto" { if kind == Some(Kind::Snow) { "text" } else { "accent" } } else { mode.as_str() };
    let (a, a2, t) = (th.accent.c(), crate::theme::accent2(th), th.text.c());
    let three = match m {
        "mix" => [a, a2, t],
        "text" => [t, t, t],
        "accent2" => [a2, a2, a2],
        _ => [a, a, a],
    };
    three.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(",")
}

fn sync_mango(th: &Theme) {
    let name = kind_name();
    let kind = parse(&name);
    let n = |k: &str, d: f64| format!("{}", th.n(k, d).round() as i64);
    let want: Vec<(&'static str, String)> = vec![
        ("prism_particles", if kind.is_some() { name } else { String::from("off") }),
        ("prism_particles_count", n("partCount", 100.0)),
        ("prism_particles_size", n("partSize", 13.0)),
        ("prism_particles_size_var", n("partSizeVar", 45.0)),
        ("prism_particles_opacity", n("partOpacity", 22.0)),
        ("prism_particles_speed", n("partSpeed", 100.0)),
        ("prism_particles_spin", n("partSpin", 100.0)),
        ("prism_particles_sway", n("partSway", 100.0)),
        ("prism_particles_fps", n("partFps", 24.0)),
        ("prism_particles_pause_windows", String::from(if th.b("partPauseWindows", true) { "1" } else { "0" })),
        ("prism_particles_over_windows", String::from(if th.b("partOverWindows", false) { "1" } else { "0" })),
        ("prism_particles_colors", mango_colors(th, kind)),
    ];
    let Ok(mut pushed) = PUSHED.lock() else { return };
    for (k, v) in &want {
        if !pushed.iter().any(|(pk, pv)| pk == k && pv == v) {
            crate::mangocfg::keep(k, v);
        }
    }
    *pushed = want;
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let th = Theme::read();
    if in_mango() {
        sync_mango(&th);
        ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        return LayerWindow::new().width(1.0).height(1.0).layer(Layer::Background).click_through()
            .namespace("prismshell-particles").visible(false).child(Rectangle::new().width(1.0).height(1.0));
    }
    // та же «новая поверхность», что у обоев: окно частиц пересоздаётся следом и остаётся над ними
    // the same "fresh surface" as the wallpaper's: the particle window is remade right after and stays above it
    let (_, token) = crate::videowall::for_window(&monitor.name);
    let layer = layer(&th, monitor);
    let shown = layer.is_some();
    let win = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Background)
        .space(Zone::Ignore)
        .click_through()
        .namespace("prismshell-particles")
        .visible(shown);
    let win = match layer {
        Some(l) => win.child(Stack::new(vec![l])),
        None => win.child(Rectangle::new().width(1.0).height(1.0)),
    };
    if token > 0 { win.raise(token) } else { win }
}

fn layer(th: &Theme, monitor: &Monitor) -> Option<Box<dyn Widget>> {
    let kind = parse(&kind_name())?;
    let paused = hidden(th, &monitor.name);
    let time = clock(paused);
    FPS.store(th.n("partFps", 24.0).clamp(5.0, 60.0) as u32, std::sync::atomic::Ordering::Relaxed);
    if paused {
        // замершие частицы не видны вовсе: под окнами их и так не видно, а в игре — тем более / frozen particles aren't shown
        // at all: under windows they can't be seen anyway, in a game even less so
        ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        return None;
    }
    ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    let _tick = Tick::read();
    let (w, h) = (monitor.width as f32, monitor.height as f32);
    let b = base(kind);
    let density = (th.n("partCount", 100.0) / 100.0) as f32;
    let base_size = th.n("partSize", 13.0) as f32;
    let size_var = (th.n("partSizeVar", 45.0) / 100.0) as f32;
    let alpha = (th.n("partOpacity", 22.0) / 100.0) as f32;
    let speed = ((th.n("partSpeed", 100.0) / 100.0) as f32).max(0.1);
    let spin = (th.n("partSpin", 100.0) / 100.0) as f32;
    let sway = (th.n("partSway", 100.0) / 100.0) as f32;
    let mode = { let m = th.s("partColor"); if m.is_empty() { String::from("auto") } else { m } };
    let count = (density * (w * h / 34000.0).clamp(18.0, 90.0)).round().clamp(4.0, 400.0) as usize;
    let a2 = crate::theme::accent2(th);
    let tint = |r: f32, a: f32| -> Color {
        let m = if mode == "auto" { if kind == Kind::Snow { "text" } else { "accent" } } else { mode.as_str() };
        let base = match m {
            "mix" if r < 0.4 => th.accent.c(),
            "mix" if r < 0.75 => a2,
            "mix" | "text" => th.text.c(),
            "accent2" => a2,
            _ => th.accent.c(),
        };
        base.with_alpha(a)
    };

    let mut parts: Vec<Box<dyn Widget>> = Vec::with_capacity(count);
    for i in 0..count {
        let (r_size, r_alpha, r_color, frac, rx) = (rnd(i, 1), rnd(i, 2), rnd(i, 3), rnd(i, 4), rnd(i, 5));
        let drift = (b.drift.0 + rnd(i, 6) * (b.drift.1 - b.drift.0)) * sway * if rnd(i, 7) < 0.5 { -1.0 } else { 1.0 };
        let fall = (b.fall.0 + rnd(i, 8) * (b.fall.1 - b.fall.0)) / speed / 1000.0;
        let turn = if b.turn.1 > 0.0 && spin > 0.0 { (b.turn.0 + rnd(i, 9) * (b.turn.1 - b.turn.0)) / spin / 1000.0 } else { 0.0 };
        let sz = (base_size * b.size_k * (1.0 + (r_size * 2.0 - 1.0) * size_var)).max(2.0).round();
        // падение по кругу, первый проход — со случайной высоты / falling in a loop, the first pass from a random height
        let p = (time / fall + frac).fract();
        let y = if b.up { h + 40.0 - p * (h + 80.0) } else { -30.0 + p * (h + 60.0) };
        // покачивание туда-обратно за время пролёта / swaying there and back over one fall
        let x = rx * w + drift * (1.0 - (std::f32::consts::TAU * time / fall).cos()) / 2.0;
        let mut a = (alpha * (0.5 + r_alpha)).min(1.0);
        if kind == Kind::Stars {
            // мерцание / twinkling
            let period = 2.8 + rnd(i, 10) * 3.2;
            a *= 0.35 + 0.65 * (0.5 + 0.5 * (std::f32::consts::TAU * (time / period + rnd(i, 11))).cos());
        }
        let col = tint(r_color, a);
        let dir = if rnd(i, 12) < 0.5 { 1.0 } else { -1.0 };
        let angle = if turn > 0.0 { (time / turn * 360.0 * dir).rem_euclid(360.0) } else { 0.0 };
        let step = ((angle / 360.0 * STEPS as f32).round() as usize) % STEPS;
        let body: Box<dyn Widget> = match kind {
            Kind::Petals => Box::new(SvgIcon::new(turned(false, step), sz).color(col)),
            Kind::Snow => Box::new(SvgIcon::new(turned(true, step), sz).color(col)),
            Kind::Stars => Box::new(crate::ui::icon("sparkle", sz, col)),
            Kind::Bubbles => Box::new(Rectangle::new().width(sz).height(sz).radius(sz / 2.0).fill(col.with_alpha(a * 0.18))
                .border((sz / 14.0).max(1.0), col)
                .child(Rectangle::new().width(sz).height(sz).padding(amane::Padding { top: sz * 0.2, right: 0.0, bottom: 0.0, left: sz * 0.22 })
                    .child(Rectangle::new().width(sz * 0.22).height(sz * 0.22).radius(sz * 0.11).fill(col.with_alpha(a * 0.8))))),
        };
        parts.push(Box::new(Rectangle::new().width(sz).height(sz).translate(x.round(), y.round()).child(Stack::new(vec![body]))));
    }
    Some(Box::new(Stack::new(parts).width(w).height(h)))
}
