// обои: окно на слое «под всем» на каждом экране. Картинка — «обрезать края» (cover), под ней — цвет рамки,
// пока картинка грузится. Живые обои (видео) пока показываются своим кадром-постером, который делает старый шелл
// (~/.cache/prismshell/wall-posters/<md5 пути>.jpg); само видео — в следующих шагах переезда
// the wallpaper: a window on the "below everything" layer on every screen. The picture is "cover" (cropped edges), with the frame
// colour underneath while the picture loads. Live wallpapers (video) are shown by their poster frame for now, made by the old shell
// (~/.cache/prismshell/wall-posters/<md5 of the path>.jpg); the video itself comes in later steps of the move

use std::path::Path;

use amane::{Button, Full, Image, InputArea, Layer, LayerWindow, Monitor, Parent, Rectangle, Stack, Zone};
use md5::{Digest, Md5};

use amane::Service;

use crate::theme::Theme;

fn kind(path: &str) -> &'static str {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "mp4" | "webm" | "mkv" | "mov" | "m4v" | "avi" => "video",
        "gif" | "webp" => "anim",
        _ => "image",
    }
}

// что рисовать: саму картинку или кадр-постер видео / what to draw: the picture itself or the video's poster frame
// картинка, которая двигается: у гифки — текущий кадр (gifanim.rs), у остального — как still / a picture that moves: a GIF
// gives its current frame (gifanim.rs), anything else as still
pub fn moving(path: &str) -> String {
    crate::gifanim::frame(path).unwrap_or_else(|| still(path))
}

pub fn still(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    match kind(path) {
        "video" | "anim" => {
            let hash = Md5::digest(path.as_bytes());
            let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            let home = std::env::var("HOME").unwrap_or_default();
            let poster = format!("{home}/.cache/prismshell/wall-posters/{hex}.jpg");
            if Path::new(&poster).exists() { poster } else { String::new() }
        }
        _ => path.to_string(),
    }
}

// ─── пустое место стола / the empty desktop ───
// Окно обоев лежит под всеми окнами, так что клик доходит до него только на пустом месте стола: ПКМ — меню стола у курсора,
// перетаскивание — рамка выделения, как в обычных DE (неко, 19.11: «ПКМ по столу не показывает меню», «выделение не работает»)
// The wallpaper window lies under every window, so a click reaches it only on the empty desktop: right-click is the desktop menu
// at the cursor, a drag is a selection frame, as in ordinary DEs (neko, 19 Nov: "right-click on the desktop shows no menu",
// "the selection doesn't work")
pub struct Sel {
    // экран, откуда тянут, и углы рамки / the screen dragged on and the frame's corners
    pub on: Option<(String, f32, f32, f32, f32)>,
    // когда начали тянуть (проявление) и последняя рамка после отпускания (она гаснет)
    // when the drag began (the fade-in) and the last frame after letting go (it fades out)
    pub began: Option<std::time::Instant>,
    pub left: Option<(String, f32, f32, f32, f32, std::time::Instant)>,
}

impl amane::Service for Sel {
    fn new() -> Self {
        Sel { on: None, began: None, left: None }
    }

    fn interval() -> std::time::Duration {
        std::time::Duration::from_secs(3600)
    }
}

thread_local! {
    static PTR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
}

fn catcher(t: &Theme, monitor: &Monitor) -> Rectangle {
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    let (m1, m2) = (monitor.name.clone(), monitor.name.clone());
    let _ = t;
    Rectangle::new().width(Parent).height(Parent)
        .on_move(|p| PTR.with(|c| c.set((p.x, p.y))))
        .on_click(move |b| {
            if b == Button::Right {
                let (x, y) = PTR.with(|c| c.get());
                crate::objects::desktop_menu(crate::menu::Anchor::BottomLeft { left: x, bottom: sh - y, screen_w: sw });
            }
        })
        .on_drag(move |p| {
            let mut s = Sel::write();
            match &mut s.on {
                Some((m, _, _, x, y)) if *m == m1 => {
                    *x = p.x.clamp(0.0, sw);
                    *y = p.y.clamp(0.0, sh);
                }
                _ => {
                    s.on = Some((m1.clone(), p.x, p.y, p.x, p.y));
                    s.began = Some(std::time::Instant::now());
                    s.left = None;
                }
            }
        })
        .on_release(move || {
            let mut s = Sel::write();
            if s.on.as_ref().is_some_and(|x| x.0 == m2) {
                let (m, a, b, c, d) = s.on.take().unwrap_or_default();
                s.left = Some((m, a, b, c, d, std::time::Instant::now()));
            }
        })
}

// рамка выделения: проявляется за 140 мс из чуть меньшей, мягкое свечение вокруг, после отпускания гаснет за 220 мс
// (неко, 19.11: «на qs выделение было красивее и с анимацией») / the selection frame: fades in over 140 ms from a little smaller,
// a soft glow around it, fades out over 220 ms after letting go (neko, 19 Nov: "on qs the selection was prettier and animated")
pub fn selection(t: &Theme, monitor: &Monitor) -> Option<Rectangle> {
    let s = Sel::read();
    let (fx, fy, tx, ty, k) = match (&s.on, &s.left) {
        (Some((m, a, b, c, d)), _) if *m == monitor.name => {
            let e = s.began.map_or(1.0, |at| (at.elapsed().as_secs_f32() / 0.14).min(1.0));
            (*a, *b, *c, *d, 1.0 - (1.0 - e).powi(3))
        }
        (None, Some((m, a, b, c, d, at))) if *m == monitor.name => {
            let e = (at.elapsed().as_secs_f32() / 0.22).min(1.0);
            if e >= 1.0 {
                return None;
            }
            (*a, *b, *c, *d, 1.0 - e * e)
        }
        _ => return None,
    };
    drop(s);
    let (x, y, w, h) = (fx.min(tx), fy.min(ty), (tx - fx).abs(), (ty - fy).abs());
    if w < 3.0 && h < 3.0 {
        return None;
    }
    if k < 0.999 {
        amane::request_frame();
    }
    let sc = 0.97 + 0.03 * k;
    let r = 8.0f32.min(w.min(h) / 2.0);
    // без ореола вокруг: он ложился отдельной прямоугольной полосой (неко, 16.12: «проблема с гало/обводкой осталась»)
    // no halo around it: it lay as a separate rectangular band (neko, 16 Dec: "the halo/outline problem is still there")
    Some(Rectangle::new().width(w.max(1.0)).height(h.max(1.0)).translate(x.round(), y.round())
        .scale(sc).opacity(k).radius(r)
        .fill(amane::Gradient::linear(135.0, [(0.0, t.accent.a(0.22)), (1.0, t.accent.a(0.10))]))
        .border(1.5, t.accent.a(0.85)))
}

// ─── смена обоев (неко, 16.12, по его рисункам): новые обои растут кругом из левого нижнего угла стола (над панелью у левой
// рамки) поверх старых, пока не закроют весь экран. Круг начинается, только когда новая картинка уже в памяти ───
// ─── changing the wallpaper (neko, 16 Dec, after his drawings): the new wallpaper grows as a circle from the desktop's bottom
// left corner (above the bar by the left frame) over the old one until it covers the whole screen. The circle starts only once
// the new picture is in memory ───
pub const GROW_MS: f32 = 750.0;

thread_local! {
    // экран → (показанные обои, прежние, когда пошёл круг) / a screen → (the shown wallpaper, the previous one, when the circle went)
    static SHOWN: std::cell::RefCell<std::collections::HashMap<String, (String, String, Option<std::time::Instant>)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

// круг из угла (cx, cy) радиуса r: обрезка по кругу, внутри — содержимое на своём месте экрана
// a circle from the corner (cx, cy) of radius r: clipped to the circle, the content inside in its place on screen
pub fn circle(cx: f32, cy: f32, r: f32, sw: f32, sh: f32, inside: impl amane::Widget + 'static) -> Rectangle {
    let d = (2.0 * r).max(1.0);
    Rectangle::new().width(sw).height(sh).align_child(amane::Start, amane::Start)
        .child(Rectangle::new().width(d).height(d).radius(amane::Round).clip().translate(cx - r, cy - r)
            .align_child(amane::Start, amane::Start)
            .child(Rectangle::new().width(sw).height(sh).translate(r - cx, r - cy).child(inside)))
}

// откуда растёт круг и до какого радиуса ему расти, чтобы закрыть экран / where the circle grows from and how far it must grow
// to cover the screen
pub fn corner(t: &Theme, sw: f32, sh: f32) -> (f32, f32, f32) {
    let (cx, cy) = (t.frame_t, sh - t.bar_h);
    let far = ((sw - cx).powi(2) + cy.powi(2)).sqrt().max((cx.powi(2) + (sh - cy).powi(2)).sqrt());
    (cx, cy, far + 2.0)
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let t = Theme::read();
    let pic = still(&t.wallpaper);
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    // прежние обои и сколько прошло круга / the previous wallpaper and how far the circle has gone
    let grow = SHOWN.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(monitor.name.clone()).or_insert_with(|| (pic.clone(), String::new(), None));
        if e.0 != pic {
            // показывали другие: старые уходят под круг / something else was shown: the old one goes under the circle
            *e = (pic.clone(), e.0.clone(), None);
        }
        if e.1.is_empty() || crate::motion::reduced() {
            return None;
        }
        if e.2.is_none() {
            if pic.is_empty() || Image::cover(pic.clone()).ready() {
                e.2 = Some(std::time::Instant::now());
            } else {
                amane::request_frame();
                return Some((e.1.clone(), 0.0));
            }
        }
        let k = e.2.map_or(0.0, |at| at.elapsed().as_secs_f32() * 1000.0 * crate::motion::speed() / GROW_MS);
        if k >= 1.0 {
            e.1.clear();
            e.2 = None;
            return None;
        }
        amane::request_frame();
        Some((e.1.clone(), ease(k)))
    });
    // живые обои: видео играет плеер под этим окном, а постер (и подложка) гаснут, когда кадры пошли (videowall.rs)
    // live wallpaper: a player under this window plays the video, and the poster (and the base) fade once frames run (videowall.rs)
    let (poster, token) = crate::videowall::for_window(&monitor.name);

    let mut layers: Vec<Box<dyn amane::Widget>> = Vec::new();
    if poster > 0.001 {
        let base = Rectangle::new().width(Parent).height(Parent).fill(t.frame.c());
        layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(poster).child(base)));
        let one = |p: &str| -> Rectangle {
            let r = Rectangle::new().width(sw).height(sh);
            if p.is_empty() { r.fill(t.frame.c()) } else { r.fill(Image::cover(p.to_string())) }
        };
        match &grow {
            Some((old, k)) => {
                layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(poster).child(one(old))));
                if *k > 0.0 {
                    let (cx, cy, far) = corner(&t, sw, sh);
                    layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(poster)
                        .child(circle(cx, cy, far * k, sw, sh, one(&pic)))));
                }
            }
            None if !pic.is_empty() => {
                layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).opacity(poster).fill(Image::cover(pic.clone()))));
            }
            None => {}
        }
    }
    // виджеты заднего плана — над картинкой; частицы — своим окном выше (particles::view). Окно обоев больше не пропускает
    // клики насквозь целиком: места виджетов заднего плана нажимаются (неко, 19.11: виджеты на фоне перестали откликаться)
    // background widgets, over the picture; the particles are their own window above (particles::view). The wallpaper window no
    // longer lets every click through: the background widgets' spots take presses (neko, 19 Nov: background widgets stopped
    // responding)
    // пустое место стола принимает клики (ПКМ, рамка), поэтому окно берёт весь экран; в игре на весь экран — ничего
    // the empty desktop takes clicks (right-click, the frame), so the window takes the whole screen; in a full-screen game, nothing
    let game = crate::desk::fullscreen(&monitor.name);
    if !game {
        layers.push(Box::new(catcher(&t, monitor)));
    }
    // виджеты заднего плана — своим окном (desk::back_view) / background widgets are their own window (desk::back_view)
    // рамка выделения — в окне виджетов, над ними (desk::view), а не тут, под ними (неко, 16.12) / the selection frame lives in
    // the widgets' window, above them (desk::view), not here under them (neko, 16 Dec)
    let areas = if game { Vec::new() } else { vec![InputArea { x: 0, y: 0, width: monitor.width as i32, height: monitor.height as i32 }] };
    let content = Stack::new(layers);

    let win = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Background)
        .space(Zone::Ignore)
        .input_region(areas)
        .namespace("prismshell-wallpaper")
        .child(content);
    // новая поверхность — над плеером видео / a fresh surface: above the video player
    if token > 0 { win.raise(token) } else { win }
}
