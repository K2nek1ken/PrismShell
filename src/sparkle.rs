// блеск по клику на значок в меню приложений — по раскадровке неко: значок исчезает целиком (а квадрат подсветки вокруг него
// приседает), из его середины точка растёт в круг, круг вспухает четырьмя лепестками, лепестки заостряются в четырёхлучевую
// звезду, и звезда, не останавливая кручения, сворачивается обратно в точку и исчезает — это не запись задом наперёд, а одно
// движение вперёд. Цвет — светлый тон акцента системы
// a sparkle on clicking an icon in the app menu, after neko's storyboard: the icon vanishes entirely (and the highlight square
// around it squats), from its middle a dot grows into a circle, the circle swells into four petals, the petals sharpen into a
// four-pointed star, and the star, never stopping its spin, folds back into a dot and vanishes: not a rewind but one forward
// motion. The colour is a light tone of the system accent

use std::cell::RefCell;
use std::time::Instant;

use amane::{Canvas, Path, Rectangle, Shape, Widget};

use crate::theme::Theme;

// длительность при обычной скорости анимаций / the length at the normal animation speed
// неко: «слишком большая — это просто анимация»: меньше и короче / neko: "too big, it's just an animation": smaller and shorter
const MS: f32 = 520.0;

#[derive(Clone)]
struct Spark {
    key: String,
    cx: f32,
    cy: f32,
    r: f32,
    at: Instant,
}

thread_local! {
    static SPARK: RefCell<Option<Spark>> = const { RefCell::new(None) };
}

fn length_ms() -> f32 {
    MS / crate::motion::speed()
}

// блеск для значка key с серединой (cx, cy) и наибольшим радиусом r, в координатах слоя, который его рисует
// a sparkle for the icon key with its middle at (cx, cy) and the biggest radius r, in the coordinates of the layer drawing it
pub fn start(key: &str, cx: f32, cy: f32, r: f32) {
    // prismshell (patch 63): no sparkle with "Less motion" or when the sparkle is switched off (the minimalism preset does)
    if crate::motion::reduced() || !crate::theme::setting_bool("launchSparkle", true) {
        return;
    }
    SPARK.with(|s| *s.borrow_mut() = Some(Spark { key: key.to_string(), cx, cy, r, at: Instant::now() }));
    amane::request_frame();
}

// сколько ещё играет, мс (0 — не играет) / how long it still plays, ms (0 when it isn't)
pub fn left_ms() -> u64 {
    SPARK.with(|s| s.borrow().as_ref().map(|sp| (length_ms() - sp.at.elapsed().as_secs_f32() * 1000.0).max(0.0) as u64).unwrap_or(0))
}

// где блеск сейчас: 0…1 туда и обратно, None — не играет / where the sparkle is now: 0…1 and back, None when it isn't playing
fn phase() -> Option<(Spark, f32)> {
    SPARK.with(|s| {
        let mut s = s.borrow_mut();
        let sp = s.clone()?;
        let u = sp.at.elapsed().as_secs_f32() * 1000.0 / length_ms();
        if u >= 1.0 {
            *s = None;
            return None;
        }
        Some((sp, u))
    })
}

// кусок дороги: 0 до a, 1 после b / a stretch of the road: 0 before a, 1 after b
fn part(u: f32, a: f32, b: f32) -> f32 {
    ((u - a) / (b - a)).clamp(0.0, 1.0)
}

// значок key сейчас: уходит в ноль, пока блеск растёт, и возвращается под конец / the icon key now: shrinks to nothing while the
// sparkle grows and comes back at the end
pub fn icon_scale(key: &str) -> f32 {
    match phase() {
        Some((sp, u)) if sp.key == key => {
            let out = amane::Easing::Bezier(0.4, 0.0, 1.0, 1.0).apply(part(u, 0.0, 0.2));
            let back = amane::Easing::Bezier(0.0, 0.0, 0.2, 1.0).apply(part(u, 0.86, 1.0));
            (1.0 - out).max(back)
        }
        _ => 1.0,
    }
}

// квадрат подсветки вокруг значка key: приседает вместе с блеском / the highlight square around the icon key: squats along with
// the sparkle
pub fn card_scale(key: &str) -> f32 {
    match phase() {
        Some((sp, u)) if sp.key == key => {
            let down = amane::Easing::Out.apply(part(u, 0.0, 0.18));
            let up = amane::Easing::InOut.apply(part(u, 0.84, 1.0));
            1.0 - 0.1 * down * (1.0 - up)
        }
        _ => 1.0,
    }
}

/*
 * контур на ступени v (0 — точка, 1 — вспышка): точки (cos t, sin t), поднятые в степень p (1 — круг, 3 — звезда с вогнутыми
 * сторонами) и подвздутые четырьмя лепестками a·cos 4t; повёрнуто на rot градусов
 * the outline at stage v (0 a dot, 1 the flash): points (cos t, sin t) raised to the power p (1 a circle, 3 a star with concave
 * sides) and swollen by four petals a·cos 4t; turned by rot degrees
 */
fn outline(cx: f32, cy: f32, size: f32, p: f32, a: f32, rot: f32) -> Path {
    let n = 96;
    let (sr, cr) = rot.to_radians().sin_cos();
    let mut path = Path::new();
    for i in 0..n {
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = t.sin_cos();
        let k = 1.0 + a * (4.0 * t).cos();
        let (x, y) = (c.signum() * c.abs().powf(p) * k * size, s.signum() * s.abs().powf(p) * k * size);
        let (x, y) = (x * cr - y * sr, x * sr + y * cr);
        path = if i == 0 { path.move_to(cx + x, cy + y) } else { path.line_to(cx + x, cy + y) };
    }
    path.close()
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k.clamp(0.0, 1.0)
}

// слой w × h с блеском, если он играет / a w × h layer with the sparkle, if it's playing
pub fn layer(th: &Theme, w: f32, h: f32) -> Option<Box<dyn Widget>> {
    let (sp, u) = phase()?;
    amane::request_frame();
    // блеск выходит, когда значок уже исчез / the sparkle comes out once the icon has gone
    let t = part(u, 0.16, 1.0);
    if t <= 0.0 {
        return None;
    }
    // крутится всё время в одну сторону / spins the whole time one way
    let rot = 300.0 * t;
    let (size, p, a) = if t < 0.45 {
        // растёт: точка → круг → лепестки → звезда / grows: a dot → a circle → petals → a star
        let g = t / 0.45;
        let petals = part(g, 0.25, 0.55);
        let star = part(g, 0.5, 1.0);
        (sp.r * amane::Easing::Bezier(0.2, 0.0, 0.0, 1.0).apply(g), mix(1.0, 3.0, amane::Easing::InOut.apply(star)), 0.2 * petals * (1.0 - star).sqrt())
    } else {
        // крутится дальше и сворачивается в точку, оставаясь звездой (лишь чуть мягче), — не квадратом
        // keeps spinning and folds into a dot, staying a star (only a little softer), not a square
        let k = part(t, 0.45, 1.0);
        (sp.r * (1.0 - amane::Easing::Bezier(0.4, 0.0, 1.0, 1.0).apply(k)), mix(3.0, 2.4, k), 0.0)
    };
    if size < 0.3 {
        return None;
    }
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(outline(sp.cx, sp.cy, size, p, a, rot).fill(th.tone(0.86, 1.2)))];
    Some(Box::new(Rectangle::new().width(w).height(h).child(Canvas::new().width(w).height(h).shapes(shapes))))
}
