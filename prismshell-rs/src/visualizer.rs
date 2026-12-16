// визуализатор звука на рабочем столе — как Visualizer.qml старого шелла: над обоями, под окнами, снизу и/или сверху
// экрана. Частоты считает cava (то, что сейчас играет, из PipeWire, иначе из PulseAudio). Каждая полоса — своё маленькое
// окно ровно под волну, а не прозрачное окно на весь экран. Пока играет игра на весь экран или звука нет — не рисуется.
// Настройки — «Вид → Рабочий стол»
// a sound visualiser on the desktop, like the old shell's Visualizer.qml: above the wallpaper, under windows, at the bottom and/or
// top of the screen. cava computes the frequencies (whatever plays now, from PipeWire, else PulseAudio). Each strip is its own
// small window just the size of the wave, not a transparent full-screen window. Not drawn while a full-screen game runs or
// there's no sound. Settings: "Look → Desktop"

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use amane::{
    Canvas, Color, Gradient, Horizontal, Layer, LayerWindow, Margin, Monitor, Parent, Path, Rectangle, Row, Service, Shape,
    Vertical, Widget, Zone,
};

use crate::theme::Theme;

const BARS: usize = 48;

#[derive(Default)]
pub struct Viz {
    levels: Vec<f32>,
    silent: bool,
}

impl Service for Viz {
    fn new() -> Self {
        Viz { levels: Vec::new(), silent: true }
    }

    // поток держит cava, пока визуализатор включён: включили — запускает, выключили — гасит
    // a thread keeps cava running while the visualiser is on: turned on, it starts it; turned off, it stops it
    fn listen() {
        crate::sys::bg(|| {
            let mut child: Option<Child> = None;
            let mut method = "pipewire";
            loop {
                // cava нужна и полоскам под прогрессом в плеере (playerBars), пока музыка играет / cava is also needed by the bars
                // under the player's progress (playerBars) while music plays
                let on = {
                    let th = Theme::read();
                    th.b("visualizer", false) || (th.b("playerBars", false) && crate::mpd::Mpd::read().playing)
                };
                match (&mut child, on) {
                    (None, true) => child = spawn(method),
                    (Some(c), false) => {
                        let _ = c.kill();
                        let _ = c.wait();
                        child = None;
                        let mut v = Viz::write();
                        v.levels.clear();
                        v.silent = true;
                    }
                    (Some(c), true) => {
                        // cava вышла: в этой сборке нет PipeWire — пробуем PulseAudio / cava exited: no PipeWire in this build, try PulseAudio
                        if let Ok(Some(status)) = c.try_wait() {
                            if !status.success() && method == "pipewire" {
                                method = "pulse";
                            }
                            child = None;
                        }
                    }
                    (None, false) => {}
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }
}

fn spawn(method: &str) -> Option<Child> {
    let cfg = format!("{}/prismshell-cava.conf", std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp")));
    let conf = format!(
        "[general]\nframerate = 30\nbars = {BARS}\nautosens = 1\n[input]\nmethod = {method}\nsource = auto\n\
         [output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 1000\nbar_delimiter = 59\nframe_delimiter = 10\n\
         [smoothing]\nnoise_reduction = 77\n"
    );
    std::fs::write(&cfg, conf).ok()?;
    let mut child = Command::new("cava").arg("-p").arg(&cfg).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let out = child.stdout.take()?;
    crate::sys::bg(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let v: Vec<f32> = line.split(';').filter(|x| !x.is_empty()).map(|x| (x.parse::<f32>().unwrap_or(0.0) / 1000.0).min(1.0)).collect();
            if v.len() < 2 {
                continue;
            }
            let silent = v.iter().all(|x| *x < 0.01);
            let mut s = Viz::write();
            if silent && s.silent {
                s.quiet();
                continue;
            }
            s.levels = v;
            s.silent = silent;
        }
    });
    Some(child)
}

// уровни, сжатые до n полос (среднее по соседним), или None, если звука нет / the levels squeezed into n bars (the average of
// neighbours), or None when there's no sound
pub fn levels(n: usize) -> Option<Vec<f32>> {
    let v = Viz::read();
    if v.silent || v.levels.len() < 2 || n == 0 {
        return None;
    }
    // низкие частицы громче — берём левые две трети, там вся музыка / the low end is louder: take the left two thirds, the music
    // is all there
    let src = &v.levels[..(v.levels.len() * 2 / 3).max(2)];
    Some((0..n).map(|i| {
        let a = i * src.len() / n;
        let b = ((i + 1) * src.len() / n).max(a + 1).min(src.len());
        src[a..b].iter().sum::<f32>() / (b - a) as f32
    }).collect())
}

pub fn view_bottom(monitor: &Monitor) -> LayerWindow {
    strip(monitor, false)
}

pub fn view_top(monitor: &Monitor) -> LayerWindow {
    strip(monitor, true)
}

// игра или видео на весь экран на видимой странице / a full-screen game or video on the visible page
fn fullscreen(monitor: &str) -> bool {
    let m = crate::mango::Mango::read();
    let Some(active) = m.tags.get(monitor).and_then(|tags| tags.iter().find(|t| t.active)) else { return false };
    m.clients.iter().any(|c| c.monitor == monitor && c.fullscreen && !c.minimized && c.tags.contains(&active.index))
}

// полоса целиком под окнами (с тайлингом — почти всегда): рисовать её незачем — её не видно
// the strip is wholly under windows (with tiling, almost always): no point drawing what can't be seen
fn covered(monitor: &Monitor, x: f32, y: f32, w: f32, h: f32) -> bool {
    let m = crate::mango::Mango::read();
    let rects = crate::mango::window_rects(&m, &monitor.name);
    if rects.is_empty() {
        return false;
    }
    // сетка точек по полосе: каждая должна быть под каким-то окном / a grid of points over the strip: each must be under a window
    (0..=24).all(|i| (0..=2).all(|j| {
        let (px, py) = (x + w * i as f32 / 24.0, y + h * j as f32 / 2.0);
        rects.iter().any(|(rx, ry, rw, rh)| px >= *rx && px <= rx + rw && py >= *ry && py <= ry + rh)
    }))
}

fn strip(monitor: &Monitor, at_top: bool) -> LayerWindow {
    let ns = if at_top { "prismshell-viz-top" } else { "prismshell-viz-bottom" };
    let th = Theme::read();
    let place = { let p = th.s("vizPlace"); if p.is_empty() { String::from("bottom") } else { p } };
    let wanted = th.b("visualizer", false) && if at_top { place != "bottom" } else { place != "top" };
    // окно — до середины экрана, а волна обычного роста — vizHeight: пики уходят выше и тают в прозрачности, а не упираются
    // в край окна (неко, 16.12: «упирается в потолок и режется»)
    // the window reaches the middle of the screen and an ordinary wave is vizHeight tall: peaks go higher and melt into
    // transparency instead of hitting the window's edge (neko, 16 Dec: "it hits the ceiling and gets cut")
    let reach = th.n("vizHeight", 140.0) as f32;
    let h = ((monitor.height as f32 - th.bar_h - th.frame_t) / 2.0).round().max(reach * 1.6);
    let peak = reach * 1.6;
    let w = monitor.width as f32 - 2.0 * th.frame_t;
    let window = LayerWindow::new()
        .width(w)
        .height(h)
        .anchor_horizontal(Horizontal::Left)
        .anchor_vertical(if at_top { Vertical::Top } else { Vertical::Bottom })
        .margin(Margin {
            top: if at_top { th.frame_t as i32 } else { 0 },
            right: 0,
            bottom: if at_top { 0 } else { th.bar_h as i32 },
            left: th.frame_t as i32,
        })
        .layer(Layer::Bottom)
        .space(Zone::Ignore)
        .click_through()
        .namespace(ns);
    // prismshell: уровни читаются только нужной полосой: раньше и спрятанная полоса подписывалась на них и перерисовывалась
    // 30 раз в секунду впустую / the levels are read only by a wanted strip: the hidden strip used to subscribe too and redraw 30
    // times a second for nothing
    // молчит при окнах — если так настроено (с полупрозрачными окнами его видно, неко сидит так); сам по себе — только когда
    // окна непрозрачные и целиком закрывают полосу: тогда его не видно никому
    // quiet with windows if set so (with translucent windows it shows through, neko's setup); on its own only when the windows are
    // opaque and wholly cover the strip: then nobody can see it
    let y = if at_top { th.frame_t } else { monitor.height as f32 - th.bar_h - h };
    let opaque = th.n("winOpacity", 90.0) >= 100.0 && th.n("winOpacityInactive", 90.0) >= 100.0;
    // «молчит при окнах» — только при обычных (неплавающих) окнах: в плавающем режиме окна стол не закрывают (неко, 16.12)
    // "quiet with windows" only with ordinary (non-floating) windows: in the floating mode windows don't cover the desktop
    // (neko, 16 Dec)
    let hidden_by_windows = if th.b("vizPauseWindows", false) {
        let m = crate::mango::Mango::read();
        m.clients.iter().any(|c| c.monitor == monitor.name && c.visible && !c.minimized && !c.floating && c.w > 0
            && !c.appid.starts_with("prismshell-"))
    } else {
        opaque && covered(monitor, th.frame_t, y, w, h)
    };
    if !wanted || fullscreen(&monitor.name) {
        return crate::popup::park(window);
    }
    // окна появились — полоса затихает, а не пропадает разом / windows came: the strip dies down instead of vanishing at once
    let quiet = crate::motion::morph_soft(if at_top { "viz-quiet-top" } else { "viz-quiet-bottom" }, hidden_by_windows).clamp(0.0, 1.0);
    if (quiet - if hidden_by_windows { 1.0 } else { 0.0 }).abs() > 0.002 {
        amane::request_frame();
    }
    if quiet > 0.995 {
        return crate::popup::park(window);
    }
    let v = Viz::read();
    if v.silent || v.levels.len() < 2 {
        // не сжимаем до 1×1, а оставляем пустым на месте: окно со сменой места и размера не все композиторы переносят
        // not shrunk to 1×1 but left empty in place: not every compositor copes with a window changing place and size
        return crate::popup::park(window);
    }
    let opacity = (th.n("vizOpacity", 60.0) / 100.0) as f32 * (1.0 - quiet);
    let a2 = crate::theme::accent2(&th);
    // от акцента у края к прозрачному второму акценту / from the accent at the edge to a transparent second accent
    // prismshell: прозрачность — прямо в цветах градиента, а не группой .opacity(): группа — лишний слой на каждый кадр (30 в
    // секунду), его рисуют в отдельную текстуру и потом смешивают / the opacity goes right into the gradient's colours, not a
    // .opacity() group: a group is an extra layer every frame (30 a second), drawn into its own texture and blended after
    let edge = th.accent.a(0.9 * opacity);
    let fade = Color::rgba(a2.red(), a2.green(), a2.blue(), 0);
    // у самой рамки или панели — их цвет, акцент — чуть выше: иначе на стыке с панелью резкий перепад (неко, 16.12: «брал свой
    // низ от рамки/панели»)
    // right by the frame or bar their colour, the accent a little higher: otherwise there's a sharp step where it meets the bar
    // (neko, 16 Dec: "take its bottom from the frame/bar")
    // один плавный спад, как у стекла: от цвета рамки у края через акцент в прозрачность, без ступенек (неко, 16.12:
    // «слишком частые переходы ломают его») / one smooth fall-off like the glass: from the frame colour at the edge through the
    // accent into transparency, with no steps (neko, 16 Dec: "too many transitions break it")
    let _ = (edge, fade, a2);
    // цвета рамки, с размытием (mango, правило стекла) и прозрачностью: у края сплошной, как рамка, дальше один мягкий спад в
    // прозрачность, без акцента и без светлой полосы посередине (неко, 16.12, рисунок)
    // the frame's colour, with blur (mango, the glass rule) and see-through: solid like the frame at the edge, then one soft
    // fall-off into transparency, no accent and no light band in the middle (neko, 16 Dec, drawing)
    let f = th.frame;
    let sm = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let stops: Vec<(f32, Color)> = (0..=10).map(|i| {
        let k = i as f32 / 10.0;
        let body = 1.0 + (opacity.max(0.05) / (1.0 - quiet).max(0.05) - 1.0) * sm(0.0, 0.4, k);
        let alpha = (1.0 - quiet) * body * (1.0 - sm(0.3, 1.0, k));
        (k * peak / h, crate::theme::Rgba(f.0, f.1, f.2, 255).a(alpha))
    }).chain(std::iter::once((1.0, crate::theme::Rgba(f.0, f.1, f.2, 255).a(0.0)))).collect();
    let grad = Gradient::linear(if at_top { 180.0 } else { 0.0 }, stops);
    let levels = v.levels.clone();
    drop(v);
    let body: Box<dyn Widget> = if th.s("vizStyle") == "bars" {
        let n = levels.len();
        let bw = w / n as f32;
        let bars: Vec<Box<dyn Widget>> = levels.iter().map(|l| -> Box<dyn Widget> {
            let bh = (l * peak).min(h).max(2.0);
            Box::new(Rectangle::new().width(bw).height(h).padding(amane::Padding { top: 0.0, right: bw * 0.18, bottom: 0.0, left: bw * 0.18 })
                .align_child(amane::Align::Start, if at_top { amane::Align::Start } else { amane::Align::End })
                .child(Rectangle::new().width(bw * 0.64).height(bh).fill(grad.clone())))
        }).collect();
        Box::new(Row::new(bars).width(w).height(h))
    } else {
        // волна: гладкая кривая через вершины полос, зеркально от центра / the wave: a smooth curve through the bar tops, mirrored from the centre
        let mut pts: Vec<f32> = levels.iter().rev().cloned().collect();
        pts.extend(levels.iter().cloned());
        let step = w / (pts.len() - 1) as f32;
        let base = if at_top { 0.0 } else { h };
        let dir = if at_top { 1.0 } else { -1.0 };
        let (mut px, mut py) = (0.0, base + dir * pts[0] * peak);
        let mut path = Path::new().move_to(0.0, base).line_to(px, py);
        for (i, v) in pts.iter().enumerate().skip(1) {
            let (x, y) = (i as f32 * step, base + dir * v * peak);
            path = path.quad_to(px, py, (px + x) / 2.0, (py + y) / 2.0);
            px = x;
            py = y;
        }
        let path = path.line_to(w, py).line_to(w, base).close();
        Box::new(Canvas::new().width(w).height(h).shapes(vec![Box::new(path.fill_gradient(grad))]))
    };
    window.child(Rectangle::new().width(Parent).height(Parent).child(Row::new(vec![body])))
}
