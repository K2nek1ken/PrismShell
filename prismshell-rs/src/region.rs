// выбор области экрана — свой, без slurp (неко, 19.11: «скриншот области — просто молчание»: slurp не стоял, а скрипт
// молча выходил). Окно на слое Overlay на каждом экране: тянешь — рамка, вокруг неё затемнение и размер; отпустил — снимок
// или запись именно этой области; Esc или ПКМ — отмена. Координаты в общем поле экранов (grim -g, wf-recorder -g) — от
// положения экрана из wlr-randr
// picking a screen area, our own, without slurp (neko, 19 Nov: "an area screenshot is just silence": slurp wasn't installed,
// and the script quietly left). A window on the Overlay layer on every screen: drag for a frame with dimming and its size
// around it; let go for a shot or a recording of exactly that area; Esc or right-click cancels. The coordinates are in the
// shared field of screens (grim -g, wf-recorder -g), from the screen's position in wlr-randr

use amane::{Button, Color, Full, Key, Keyboard, Layer, LayerWindow, Monitor, Parent, Rectangle, Service, Stack, Widget, Zone};

use crate::l10n::t;
use crate::theme::Theme;

#[derive(Clone, PartialEq)]
pub enum Purpose {
    Shot,
    // запись со звуком этого вида / a recording with this kind of sound
    Record(Option<String>),
}

pub struct Region {
    pub purpose: Option<Purpose>,
    // экран и углы рамки / the screen and the frame's corners
    pub drag: Option<(String, f32, f32, f32, f32)>,
}

impl Service for Region {
    fn new() -> Self {
        Region { purpose: None, drag: None }
    }

    fn interval() -> std::time::Duration {
        std::time::Duration::from_secs(3600)
    }
}

pub fn pick(purpose: Purpose) {
    let mut r = Region::write();
    r.purpose = Some(purpose);
    r.drag = None;
}

fn cancel() {
    let mut r = Region::write();
    r.purpose = None;
    r.drag = None;
}

// отпустили: рамка в общем поле экранов → снимок или запись / let go: the frame in the shared field → a shot or a recording
fn finish(monitor: &str) {
    let (purpose, drag) = {
        let mut r = Region::write();
        (r.purpose.take(), r.drag.take())
    };
    let (Some(purpose), Some((m, fx, fy, tx, ty))) = (purpose, drag) else { return };
    if m != monitor {
        return;
    }
    let (x, y, w, h) = (fx.min(tx), fy.min(ty), (tx - fx).abs(), (ty - fy).abs());
    // слишком маленькая рамка — это клик, а не выбор / a too-small frame is a click, not a pick
    if w < 4.0 || h < 4.0 {
        return;
    }
    let (ox, oy) = crate::display::outputs().iter().find(|o| o.name == monitor).map(|o| (o.x, o.y)).unwrap_or((0, 0));
    let geom = format!("{},{} {}x{}", ox + x.round() as i32, oy + y.round() as i32, w.round() as i32, h.round() as i32);
    // окно выбора сначала уходит с экрана, иначе попадёт в снимок / the picking window leaves the screen first, or it lands in the shot
    match purpose {
        Purpose::Shot => {
            crate::sys::spawn(&["sh", "-c", "sleep 0.25; exec sh \"$0\" geom \"$1\"", &crate::sys::script("screenshot.sh"), &geom]);
        }
        Purpose::Record(audio) => {
            let g = format!("geom:{geom}");
            crate::sys::bg(move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                crate::record(&g, audio);
            });
        }
    }
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let th = Theme::read();
    let r = Region::read();
    let open = r.purpose.is_some();
    let win = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("prismshell-region")
        .keyboard(if open { Keyboard::Exclusive } else { Keyboard::None })
        .visible(open)
        .on_key(|k| if k == Key::Escape { cancel() });
    if !open {
        return win.child(Rectangle::new().width(1.0).height(1.0));
    }
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    let dim = Color::rgba(0, 0, 0, 110);
    let sel = r.drag.as_ref().filter(|d| d.0 == monitor.name).map(|(_, fx, fy, tx, ty)| (fx.min(*tx), fy.min(*ty), (tx - fx).abs(), (ty - fy).abs()));
    let recording = matches!(r.purpose, Some(Purpose::Record(_)));
    drop(r);
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    match sel {
        // затемнение вокруг рамки четырьмя полосами: внутри — экран как есть / the dimming around the frame in four bands:
        // inside, the screen as it is
        Some((x, y, w, h)) => {
            let band = |bx: f32, by: f32, bw: f32, bh: f32| -> Box<dyn Widget> {
                Box::new(Rectangle::new().width(bw.max(0.0)).height(bh.max(0.0)).translate(bx, by).fill(dim))
            };
            layers.push(band(0.0, 0.0, sw, y));
            layers.push(band(0.0, y + h, sw, sh - y - h));
            layers.push(band(0.0, y, x, h));
            layers.push(band(x + w, y, sw - x - w, h));
            layers.push(Box::new(Rectangle::new().width(w.max(1.0)).height(h.max(1.0)).translate(x, y).border(2.0, th.accent.c())));
            let txt = format!("{} × {}", w.round() as i32, h.round() as i32);
            let lw = crate::ui::text_width(&txt, 11.0) + 16.0;
            let ly = if y > 30.0 { y - 28.0 } else { (y + h + 6.0).min(sh - 24.0) };
            layers.push(Box::new(Rectangle::new().width(lw).height(22.0).radius(11.0).translate(x.min(sw - lw), ly)
                .fill(th.frame.c()).align_child(amane::Center, amane::Center)
                .child(crate::ui::label(txt, 11.0, th.text.c()))));
        }
        None => {
            layers.push(Box::new(Rectangle::new().width(sw).height(sh).fill(dim)));
            let txt = if recording { t("тяни рамку — запишу эту область; Esc — отмена") } else { t("тяни рамку — сниму эту область; Esc — отмена") };
            let lw = crate::ui::text_width(txt, 12.0) + 28.0;
            layers.push(Box::new(Rectangle::new().width(lw).height(34.0).radius(17.0).translate(((sw - lw) / 2.0).round(), th.frame_t + 18.0)
                .fill(th.frame.c()).border(1.0, th.line.c()).align_child(amane::Center, amane::Center)
                .child(crate::ui::label(txt, 12.0, th.text.c()))));
        }
    }
    let (m1, m2) = (monitor.name.clone(), monitor.name.clone());
    let catcher = Rectangle::new().width(Parent).height(Parent).cursor(amane::Cursor::Crosshair)
        .on_click(|b| if b == Button::Right { cancel() })
        .on_drag(move |p| {
            let mut r = Region::write();
            let (x, y) = (p.x.clamp(0.0, sw), p.y.clamp(0.0, sh));
            match &mut r.drag {
                Some((m, _, _, tx, ty)) if *m == m1 => {
                    *tx = x;
                    *ty = y;
                }
                _ => r.drag = Some((m1.clone(), x, y, x, y)),
            }
        })
        .on_release(move || finish(&m2));
    let mut all: Vec<Box<dyn Widget>> = vec![Box::new(catcher)];
    all.extend(layers);
    win.child(Stack::new(all).width(sw).height(sh))
}
