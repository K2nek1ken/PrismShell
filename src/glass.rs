// стекло (прототип, неко, 15.12): «мне очень нравится размытие». Рамки и панель остаются однотонными, а окошки идут градиентом:
// у рамки или панели, к которой прижаты, — однотонные, дальше — полупрозрачные с размытием. Размытие — свои обои, размытые и
// совмещённые с местом окна на экране: работает без помощи композитора, но окна под стеклом не размываются (их не видно вовсе).
// Настоящее размытие того, что под окном, — у mango (blur для слоёв), это следующий шаг
// glass (a prototype, neko, 15 Dec): "I really like blur". The frame and the bar stay solid, while the popups run in a gradient:
// solid by the frame or bar they hug, translucent with blur further away. The blur is our own wallpaper, blurred and lined up
// with the window's place on screen: it works without the compositor's help, but windows under the glass aren't blurred (they
// don't show at all). Real blur of what's under the window is mango's (layer blur), the next step

use amane::{Color, Gradient, Image, Rectangle};

use crate::theme::Theme;

// «общее размытие» (неко, 15.12): одно на всё, что умеет быть полупрозрачным с размытием — окошки панели, уведомления, виджеты
// "shared blur" (neko, 15 Dec): one for everything that can be translucent with blur: the bar popups, notifications, widgets
pub fn on() -> bool {
    crate::theme::setting_bool("glass", false)
}

// размывает mango (патченный, с правилом слоя из mangocfg); иначе — свои размытые обои
// mango blurs (patched, with the layer rule from mangocfg); otherwise our own blurred wallpaper
pub fn real() -> bool {
    on() && crate::mangocfg::real_glass()
}

// размытые обои под окном: x, y — где на экране левый верхний угол того, что ими заливаем
// the blurred wallpaper under a window: x, y is where on screen the top-left of what we fill sits
pub fn backdrop(th: &Theme, x: f32, y: f32) -> Option<Rectangle> {
    // настоящее размытие у mango — своё не рисуем: под стеклом размоется то, что там на самом деле (окна тоже)
    // mango does real blur: we draw none of our own, and what's really under the glass gets blurred (windows too)
    if real() {
        return Some(Rectangle::new().width(1.0).height(1.0));
    }
    own_backdrop(th, x, y)
}

// свои размытые обои, даже когда размывает mango: виджетам заднего плана — они в слое обоев, а его mango не размывает, он и
// есть то, что размывается (неко, 16.12: «у виджетов нет размытия, только прозрачность»)
// our own blurred wallpaper even when mango blurs: for back-plane widgets, which sit in the wallpaper's layer, and mango doesn't
// blur that one, it's what gets blurred (neko, 16 Dec: "the widgets have no blur, only transparency")
pub fn own_backdrop(th: &Theme, x: f32, y: f32) -> Option<Rectangle> {
    let still = crate::wallpaper::still(&th.wallpaper);
    if still.is_empty() {
        return None;
    }
    let (sw, sh) = crate::ui::screen();
    Some(Rectangle::new().width(sw).height(sh).fill(Image::cover(still).thumbnail(640, 360).blurred(6)).translate(-x, -y))
}

// «светящийся круг» стекла (неко, 15.12): прозрачная область — мягкий круг с центром (cx, cy) в дальнем от рамки месте окошка
// (у окошка над панелью — вверху посередине, у прижатого в угол — в дальнем углу); к рамке и панели — однотонно. Круговой
// градиент рисуется в квадрате 2R×2R, его край — угол квадрата (√2·R), поэтому квадрат с центром в (cx, cy), обрезанный окном
// the glass's "glowing circle" (neko, 15 Dec): the see-through area is a soft circle centred at (cx, cy), the window's spot
// farthest from the frame (top middle for a popup over the bar, the far corner for one docked in a corner); towards the frame
// and bar it's solid. A round gradient is drawn in a 2R×2R square whose edge is the square's corner (√2·R), so: a square
// centred at (cx, cy), clipped by the window; stretched into an ellipse for a long popup

// где свечение. Corner — центр в точке на краю (прижатое в угол: дальний угол), оси — до дальних краёв у рамки. Top/Bottom —
// окошко выезжает посередине из панели (свободен верх) или из верхней рамки (свободен низ, борд): эллипс шире окошка и
// заходит за бока, тем шире, чем шире окошко; центр чуть внутрь от свободного края, у панели/рамки — сплошная полоса
// (неко, 15.12: «чем шире панель, тем шире эллипс прозрачности»)
// where the glow sits. Corner: the centre at a point on the edge (docked in a corner: the far corner), the axes reach the far
// edges by the frame. Top/Bottom: the popup grows out of the bar in the middle (its top is free) or out of the top frame (its
// bottom is free, the board): the ellipse is wider than the popup and runs past its sides, the wider the popup the wider it is;
// the centre a bit inside from the free edge, and by the bar or frame a solid band (neko, 15 Dec)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Corner(f32, f32),
    Top,
    Bottom,
}

pub fn glow_spot(edge: crate::popup::Edge, w: f32) -> Spot {
    match edge {
        crate::popup::Edge::Right => Spot::Corner(0.0, 0.0),
        crate::popup::Edge::Left => Spot::Corner(w, 0.0),
        crate::popup::Edge::None => Spot::Top,
    }
}

// центр и радиусы с ручками настроек / the centre and radii with the settings' knobs
pub fn shape(spot: Spot, w: f32, h: f32) -> (f32, f32, f32, f32) {
    // ручки радиуса и сдвига убраны: формулы — по рисункам неко (16.12) / the radius and shift knobs are gone: the formulas
    // follow neko's drawings (16 Dec)
    shape_k(spot, w, h, 1.0, 1.0, 0.2)
}

// shift — насколько центр отступает от свободного края, в долях высоты / how far the centre sits in from the free edge,
// as a share of the height
fn shape_k(spot: Spot, w: f32, h: f32, kx: f32, ky: f32, shift: f32) -> (f32, f32, f32, f32) {
    const AA: f32 = 4.0;
    match spot {
        // центр в углу окошка, эллипс по сторонам окошка — как на рисунке неко (15.12): по ширине 0,86, по высоте 0,75
        // the centre in the popup's corner, the ellipse after its sides, as in neko's drawing (15 Dec): 0.86 of the width,
        // 0.75 of the height
        Spot::Corner(cx, cy) => {
            let rx = (0.86 * w * kx).clamp(1.0, (cx.max(w - cx) - AA).max(1.0));
            let ry = (0.75 * h * ky).clamp(1.0, (cy.max(h - cy) - AA).max(1.0));
            (cx, cy, rx, ry)
        }
        // приплюснутый эллипс — почти плоский градиент от свободного края; ширина растёт с шириной окошка, но медленнее её
        // (подобрано по двум рисункам неко, 15.12: окошко 241×277 → эллипс 476×280, 517×277 → 676×310)
        // a flattened ellipse, nearly a flat gradient from the free edge; its width grows with the popup's, but slower (fitted
        // to neko's two drawings, 15 Dec: a 241×277 popup → a 476×280 ellipse, 517×277 → 676×310)
        Spot::Top | Spot::Bottom => {
            // у борда центр ближе к свободному краю, чтобы нижним углам доставалось почти столько же прозрачности, сколько
            // середине / the board's centre sits closer to the free edge, so the bottom corners get nearly as much see-through
            // as the middle
            let inset = h * shift * if spot == Spot::Bottom { 0.5 } else { 1.0 };
            let cy = if spot == Spot::Top { inset } else { h - inset };
            let rx = ((0.36 * w + 0.55 * h) * kx).max(1.0);
            // по высоте — до самой панели или рамки: переход тянется через всё окошко, а не ступенькой у края (неко, 16.12)
            // in height all the way to the bar or frame: the fade runs across the whole popup, not as a step by the edge
            let ry = ((h - inset - AA) * ky).max(1.0);
            // борд: нижние углы — внутри эллипса, иначе они чёрные (неко, 16.12) / the board: its bottom corners inside the
            // ellipse, otherwise they're black (neko, 16 Dec)
            let rx = if spot == Spot::Bottom { rx.max(1.25 * w * kx) } else { rx };
            (w / 2.0, cy, rx, ry)
        }
    }
}


// спад от середины к краю: наполовину ровный, наполовину смягчённый у середины и у края — без ступеньки (неко, 16.12:
// «переход довольно резкий»)
// the fall-off from the middle to the rim: half linear, half eased at the middle and the rim, with no step (neko, 16 Dec:
// "the transition is rather sharp")
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    0.5 * t + 0.5 * t * t * (3.0 - 2.0 * t)
}

const STEPS: usize = 12;

// ступени свечения с плотностью d в середине / the glow's stops with density d in the middle
fn stops(d: f32) -> Vec<(f32, f32)> {
    (0..=STEPS).map(|i| {
        let k = i as f32 / STEPS as f32;
        (k, d + (1.0 - d) * ease(k))
    }).collect()
}

// непрозрачность свечения в точке (как в glow): 1 — однотонная рамка / the glow's opacity at a point (as in glow)
#[cfg_attr(not(test), allow(dead_code))]
pub fn glow_alpha(cx: f32, cy: f32, rx: f32, ry: f32, x: f32, y: f32) -> f32 {
    let t = (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt();
    if t >= 1.0 {
        return 1.0;
    }
    BASE + (1.0 - BASE) * ease(t)
}

// не стеклянно-прозрачно, а черновато, как у виджетов (неко, 15.12): даже в середине круга основа плотная, размытие лишь
// проступает; к краю — плавно в однотонную рамку
// not glassy see-through but blackish, like the widgets (neko, 15 Dec): even in the circle's middle the base is dense and the
// blur only shows through; towards the rim it fades smoothly into the solid frame
const BASE: f32 = 0.7;

// свечение с центром (cx, cy): круговой градиент рисуется в квадрате (край — угол квадрата, √2·половины); квадрат строим в
// пространстве, где эллипс — круг (y поделён на ry/rx), и растягиваем обратно по вертикали
// the glow centred at (cx, cy): a round gradient is drawn in a square (its rim is the square's corner, √2·half); the square is
// built in the space where the ellipse is a circle (y divided by ry/rx) and stretched back vertically
// плотность стекла и прибавка яркости к цвету шелла (неко, 16.12: «понизить плотность до 80 %… цвет шелла + n, где n —
// дополнительная яркость»; по его скрину консоли основа ≈ (13, 8, 12) при чёрной теме)
// the glass's density and the brightness added to the shell's colour (neko, 16 Dec: "lower the density to 80 %… the shell's
// colour + n, where n is extra brightness"; by his console screenshot the base is ≈ (13, 8, 12) on a black theme)
const DENSITY: f32 = 0.8;
// темнее, чем было (12): между чистым чёрным и прежним (неко, 16.12) / darker than it was (12): between pure black and
// the old one (neko, 16 Dec)
const LIFT: u8 = 6;

fn lifted(th: &Theme) -> crate::theme::Rgba {
    let f = th.frame;
    crate::theme::Rgba(f.0.saturating_add(LIFT), f.1.saturating_add(LIFT), f.2.saturating_add(LIFT), f.3)
}

fn mixc(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
}

pub fn glow(th: &Theme, w: f32, h: f32, spot: Spot) -> Rectangle {
    let f = th.frame;
    let (cx, cy, rx, ry) = shape(spot, w, h);
    let sy = ry / rx;
    let far = [(0.0f32, 0.0f32), (w, 0.0), (0.0, h), (w, h)].iter()
        .map(|(x, y)| ((x - cx).powi(2) + ((y - cy) / sy).powi(2)).sqrt()).fold(0.0, f32::max);
    let half = far.max(rx) + 2.0;
    let rad = half * std::f32::consts::SQRT_2;
    // в середине — основа стекла (цвет шелла чуть светлее, плотность 80 %), к краю — плавно в цвет рамки, непрозрачно
    // in the middle the glass base (the shell's colour a bit lighter, 80 % dense), towards the rim smoothly into the frame
    // colour, opaque
    let lift = lifted(th);
    let mut g: Vec<(f32, Color)> = stops(DENSITY).iter().map(|(k, a)| {
        let t = ((a - DENSITY) / (1.0 - DENSITY)).clamp(0.0, 1.0);
        let c = crate::theme::Rgba(mixc(lift.0, f.0, t), mixc(lift.1, f.1, t), mixc(lift.2, f.2, t), f.3);
        ((rx * k / rad).clamp(0.0, 1.0), c.a(*a))
    }).collect();
    g.push((1.0, f.c()));
    Rectangle::new().width(w).height(h).clip()
        .child(Rectangle::new().width(2.0 * half).height(2.0 * half).stretch(1.0, sy).translate(cx - half, cy - half).fill(Gradient::radial(g)))
}

// окошко у рамки или панели в стекле: подложка (свои размытые обои или пусто под размытием mango), свечение с центром (cx, cy)
// на свободной стороне и содержимое сверху; без стекла — однотонная заливка. (sx, sy) — где на экране левый верхний угол body
// a popup by the frame or bar in glass: the backing (our blurred wallpaper, or nothing under mango's blur), the glow centred at
// (cx, cy) on the free side and the content on top; without glass a solid fill. (sx, sy) is where body's top-left is on screen
pub fn dress(th: &Theme, body: Rectangle, w: f32, h: f32, at: (f32, f32), spot: Spot, content: impl amane::Widget + 'static) -> Rectangle {
    dress_grow(th, body, w, h, h, at, spot, content)
}

// свечение — готовой картинкой (неко, 16.12: «лагают мини-менеджеры при открытии-закрытии»): градиент Аманэ рисует через
// vello (вычислительные шейдеры, дорого), и так каждый кадр выезда, а картинку — простыми четырёхугольниками. Картинка
// рисуется один раз на полную высоту окошка (в фоне, в $XDG_RUNTIME_DIR) и, пока окошко растёт, прибита к рамке или панели и
// обрезана; пока её нет — прежний градиент
// the glow as a ready picture (neko, 16 Dec: "the mini managers lag as they open and close"): Amane draws a gradient through
// vello (compute shaders, costly), every frame of the slide, while a picture goes as plain quads. The picture is made once for
// the popup's full height (in the background, in $XDG_RUNTIME_DIR) and while the popup grows it's pinned to the frame or bar
// and clipped; until it exists, the gradient as before
fn glow_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("prismshell-glow")
}

static MAKING: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);

fn glow_png(w: u32, h: u32, spot: Spot, lift: crate::theme::Rgba, f: crate::theme::Rgba) -> Option<Vec<u8>> {
    let (cx, cy, rx, ry) = shape(spot, w as f32, h as f32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = (((fx - cx) / rx).powi(2) + ((fy - cy) / ry).powi(2)).sqrt();
            let e = if t >= 1.0 { 1.0 } else { ease(t) };
            let a = DENSITY + (1.0 - DENSITY) * e;
            px.extend_from_slice(&[mixc(lift.0, f.0, e), mixc(lift.1, f.1, e), mixc(lift.2, f.2, e),
                (a * f32::from(f.3)).round() as u8]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(&px).ok()?;
    }
    Some(out)
}

fn glow_pic(th: &Theme, w: f32, h: f32, spot: Spot) -> Option<String> {
    // высота — шагами по 8: окошко, чья высота идёт за содержимым (быстрые настройки), не плодит картинку на каждый кадр
    // the height in steps of 8: a popup whose height follows its content (the quick settings) doesn't breed a picture per frame
    let (wi, hi) = (w.round().max(1.0) as u32, ((h / 8.0).ceil() * 8.0).max(8.0) as u32);
    let (lift, f) = (lifted(th), th.frame);
    let key = format!("{wi}x{hi}-{spot:?}-{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}{:02x}-v1", f.0, f.1, f.2, f.3, lift.0, lift.1, lift.2)
        .replace(['(', ')', ',', ' ', '.'], "_");
    let path = glow_dir().join(format!("{key}.png"));
    let p = path.to_string_lossy().into_owned();
    if path.exists() {
        // ещё не в памяти — Аманэ загрузит, а пока прежний градиент (не мигнёт прозрачным) / not in memory yet: Amane loads it,
        // meanwhile the gradient (no flash of see-through)
        return Image::loaded(&p).then_some(p);
    }
    let mut m = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if m.get_or_insert_with(Default::default).insert(p.clone()) {
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(glow_dir());
            if let Some(png) = glow_png(wi, hi, spot, lift, f) {
                let tmp = path.with_extension("part");
                if std::fs::write(&tmp, png).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                    amane::request_frame();
                    crate::theme::touch();
                }
            }
        });
    }
    None
}

// full_h — высота открытого окошка: картинка свечения под неё, пока окошко растёт — прибита к стороне у рамки или панели
// full_h is the open popup's height: the glow picture is made for it and, while the popup grows, pinned to the side by the frame
// or bar
#[allow(clippy::too_many_arguments)]
pub fn dress_grow(th: &Theme, body: Rectangle, w: f32, h: f32, full_h: f32, at: (f32, f32), spot: Spot, content: impl amane::Widget + 'static) -> Rectangle {
    match on().then(|| backdrop(th, at.0, at.1)).flatten() {
        Some(bg) => {
            // всё ровно w×h: подложка размером с экран иначе растянет стопку и уедет вместе с выравниванием body; содержимое
            // прибито к тому же краю, что и выезд (борд — к низу)
            // everything exactly w×h: the screen-sized backing would otherwise stretch the stack and drift with body's alignment;
            // the content is pinned to the edge it grows from (the board to the bottom)
            // без своих .clip(): обрезает body со своими скруглениями, а вложенная прямоугольная обрезка того же размера при
            // пересечении забирала себе его углы, и окошки становились с углами 90° (неко, 16.12)
            // no .clip() of their own: body clips with its rounded corners, and a nested square clip the same size took over
            // its corners in the intersection, leaving the popups with 90° corners (neko, 16 Dec)
            let fit = Rectangle::new().width(w).height(h);
            let fit = if spot == Spot::Bottom { fit.align_child(amane::Start, amane::End) } else { fit.align_child(amane::Start, amane::Start) };
            body.child(amane::Stack::new(vec![
                Box::new(Rectangle::new().width(w).height(h).align_child(amane::Start, amane::Start).child(bg)) as Box<dyn amane::Widget>,
                // пружина может перелететь полную высоту — тогда картинка чуть растягивается, а не рисуется заново
                // the spring may overshoot the full height: then the picture stretches a little rather than being made anew
                match glow_pic(th, w, full_h, spot) {
                    Some(pic) => {
                        let fh = full_h.max(h);
                        let dy = if spot == Spot::Bottom { 0.0 } else { h - fh };
                        Box::new(Rectangle::new().width(w).height(h).align_child(amane::Start, amane::Start)
                            .child(Rectangle::new().width(w).height(fh).translate(0.0, dy).fill(Image::stretch(pic))))
                    }
                    None => Box::new(glow(th, w, h, spot)),
                },
                Box::new(fit.child(content)),
            ]))
        }
        None => body.fill(th.frame.c()).child(content),
    }
}

// ровная подложка виджета: одна прозрачность везде (на столе к рамке не прижат) / a widget's even backing: one opacity
// everywhere (on the desktop it hugs no frame)
// в цветах темы, плотная: размытие лишь проступает, а не превращает виджет в «жидкое стекло» (неко, 15.12)
// in the theme's colours, dense: the blur only shows through rather than turning the widget into "liquid glass" (neko, 15 Dec)
pub fn even(th: &Theme) -> Color {
    // тот же фон, что у окошек (неко, 16.12: «виджетам тот же цвет фона — на амолед чёрный») / the same backing as the popups
    // (neko, 16 Dec: "the widgets get the same background colour: black on AMOLED")
    lifted(th).a(DENSITY)
}

// тема для окошек со стеклом: карточки и плитки полупрозрачные, как плитки уведомлений — иначе непрозрачный интерфейс
// закрывает собой всё стекло (неко, 16.12: «в уведомлениях это решено, в остальных — нет»)
// the theme for popups in glass: cards and tiles see-through, like the notification tiles; otherwise the opaque interface
// covers all the glass (neko, 16 Dec: "it's solved in the notifications, not in the rest")
pub fn themed(th: &Theme) -> Theme {
    let mut t = th.clone();
    if on() {
        let k = |c: crate::theme::Rgba, a: f32| crate::theme::Rgba(c.0, c.1, c.2, (f32::from(c.3) * a).round() as u8);
        t.surface = k(t.surface, 0.42);
        t.card = k(t.card, 0.42);
        t.surface_hi = k(t.surface_hi, 0.58);
        t.card_hi = k(t.card_hi, 0.58);
    }
    t
}

// плитка на стекле: сквозь неё видно размытие / a tile on glass: the blur shows through it
pub fn tile(th: &Theme) -> Color {
    th.surface.a(0.42)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::Edge;

    // у рамки и панели — однотонно: низ (центр, левый и правый край) и бока у рамки (верх, середина, низ)
    // by the frame and bar it's solid: the bottom (middle, left and right end) and the sides by the frame (top, middle, bottom)
    #[test]
    fn edges_stay_solid() {
        for (w, h) in [(420.0, 640.0), (420.0, 300.0), (360.0, 360.0), (700.0, 200.0), (300.0, 900.0), (900.0, 500.0)] {
            for (edge, sides) in [(Edge::Right, vec![w]), (Edge::Left, vec![0.0]), (Edge::None, vec![])] {
                let (cx, cy, rx, ry) = shape_k(glow_spot(edge, w), w, h, 1.0, 1.0, 0.2);
                let mut pts = vec![(w / 2.0, h), (0.0, h), (w, h)];
                for x in sides {
                    pts.extend([(x, 0.0), (x, h / 2.0), (x, h)]);
                }
                for (x, y) in pts {
                    assert_eq!(glow_alpha(cx, cy, rx, ry, x, y), 1.0, "{edge:?} {w}x{h} at ({x},{y})");
                }
                // посередине свечения — черновато, но не стекло / the glow's middle is blackish, not glass
                assert!((0.6..0.8).contains(&glow_alpha(cx, cy, rx, ry, cx, cy)));
            }
            // посередине панели эллипс шире окошка: бока на высоте центра не однотонные / mid-bar the ellipse is wider than
            // the popup: the sides at the centre's height aren't solid
            let (cx, cy, rx, ry) = shape_k(Spot::Top, w, h, 1.0, 1.0, 0.2);
            assert!(glow_alpha(cx, cy, rx, ry, 0.0, cy) < 1.0 && glow_alpha(cx, cy, rx, ry, w, cy) < 1.0);
            // борд — зеркально: верх у рамки однотонный / the board mirrored: the top by the frame is solid
            let (cx, cy, rx, ry) = shape_k(Spot::Bottom, w, h, 1.0, 1.0, 0.2);
            for x in [0.0, w / 2.0, w] {
                assert_eq!(glow_alpha(cx, cy, rx, ry, x, 0.0), 1.0);
            }
            // нижние углы борда — заметно сквозные / the board's bottom corners are clearly see-through
            assert!(glow_alpha(cx, cy, rx, ry, 0.0, h) < 0.92 && glow_alpha(cx, cy, rx, ry, w, h) < 0.92, "{w}x{h}");
        }
    }
}
