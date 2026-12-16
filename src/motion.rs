// движение шелла — один язык на все окна (план неко: «базовые fade-in/fade-out — скучно и бедно»):
// - всё появляется оттуда, откуда вызвано: меню раскрывается из точки клика, окошки панели выдавливаются из рамки, тосты
//   падают с верхнего края; закрывается обратно туда же и быстрее, чем открывалось;
// - открытие — настоящая пружина (патч Аманэ 24): с лёгким перелётом, а если передумать на полпути — продолжает с той
//   скоростью, что была, без рывка;
// - содержимое приходит по очереди (пункты меню, кнопки, карточки) с шагом в пару десятков миллисекунд;
// - нажатие — кнопка приседает и пружинит обратно;
// - «Вид → движение»: скорость анимаций и «меньше движения» (тогда только короткие проявления, без полётов и пружин).
// Кривые Material 3 Expressive (как в старом шелле, Tokens.qml) остались для мест, где пружина не к месту.
// the shell's motion, one language for every window (neko's call: "basic fade-in/fade-out is dull and poor"):
// - everything appears from where it was called: a menu unfolds from the click, bar popups extrude out of the frame, toasts
//   drop from the top edge; closing goes back there and faster than opening;
// - opening is a real spring (Amane patch 24): a slight overshoot, and changing your mind halfway carries on with the speed
//   it had, no jerk;
// - contents arrive one after another (menu items, buttons, cards) a couple dozen milliseconds apart;
// - a press squashes a button and it springs back;
// - "Look → motion": animation speed and "reduce motion" (then only short fades, no flights or springs).
// The Material 3 Expressive curves (as in the old shell, Tokens.qml) stay for places where a spring doesn't fit.

use std::time::Duration;

use amane::{Animation, Easing, Rectangle, Size, Widget};

// ─── настройки / settings ───

// скорость анимаций (0.25…3, 1 — как задумано) / animation speed (0.25…3, 1 as designed)
pub fn speed() -> f32 {
    (crate::theme::setting_num("motionSpeed", 100.0) as f32 / 100.0).clamp(0.25, 3.0)
}

// меньше движения: без полётов, пружин и раскрытий — только короткие проявления / reduce motion: no flights, springs or
// unfolding, only short fades
pub fn reduced() -> bool {
    crate::theme::setting_bool("reduceMotion", false)
}

// вращение — цветок дня, индикатор загрузки; выключено — они стоят / turning: the day's flower, the loading indicator; off, they stand
pub fn spins() -> bool {
    !reduced() && crate::theme::setting_bool("spinAnimations", true)
}

fn ms(v: u64) -> Duration {
    Duration::from_millis((v as f32 / speed()) as u64)
}

fn anim(v: u64, e: Easing, from: f32) -> Animation {
    Animation::new(from).duration(ms(v)).easing(e)
}

// ─── кривые Material 3 Expressive / Material 3 Expressive curves ───

// прокрутка списков: плавный доезд без перелёта (неко, 14.12: «листается слишком резко, нет ощущения прокрутки»)
// list scrolling: a smooth glide without overshoot (neko, 14 Dec: "it flips too abruptly, no feel of scrolling")
pub fn glide(v: f32) -> Animation {
    if reduced() { return anim(90, Easing::Out, v); }
    anim(260, Easing::Bezier(0.2, 0.0, 0.0, 1.0), v)
}

pub fn spatial(v: f32) -> Animation {
    if reduced() { return anim(160, Easing::Out, v); }
    anim(500, Easing::Bezier(0.38, 1.21, 0.22, 1.0), v)
}
pub fn fast_spatial(v: f32) -> Animation {
    if reduced() { return anim(140, Easing::Out, v); }
    anim(350, Easing::Bezier(0.42, 1.67, 0.21, 0.9), v)
}
pub fn slow_spatial(v: f32) -> Animation {
    if reduced() { return anim(180, Easing::Out, v); }
    anim(650, Easing::Bezier(0.39, 1.29, 0.35, 0.98), v)
}
#[allow(dead_code)]
pub fn effects(v: f32) -> Animation {
    anim(200, Easing::Bezier(0.34, 0.8, 0.34, 1.0), v)
}
#[allow(dead_code)]
pub fn emphasized(v: f32) -> Animation {
    if reduced() { return anim(140, Easing::Out, v); }
    anim(400, Easing::Emphasized, v)
}

// ─── открыть и закрыть / open and close ───

// открытие: пружина с лёгким перелётом / opening: a spring with a slight overshoot
pub fn enter(from: f32) -> Animation {
    if reduced() { return anim(160, Easing::Out, from); }
    anim(520, Easing::Spring(0.28), from)
}

// закрытие: быстрее открытия и с разгоном — уходит, а не тает / closing: faster than opening and accelerating — it leaves
// instead of melting
pub fn exit(from: f32) -> Animation {
    if reduced() { return anim(120, Easing::Out, from); }
    anim(210, Easing::Bezier(0.3, 0.0, 0.8, 0.15), from)
}

// к цели: вверх — открытие, вниз — закрытие; передумал на полпути — с того места, где было, без скачка
// to the target: up is opening, down is closing; changing your mind halfway starts from where it was, no jump
pub fn go(a: &mut Animation, target: f32) {
    if (a.target() - target).abs() < 0.0005 {
        return;
    }
    let now = a.value();
    *a = if target >= now { enter(now) } else { exit(now) };
    a.to(target);
}

// за меняющейся целью (высота ящика уведомлений, ширина OSD): растёт — пружиной, и следующий рост подхватывает скорость;
// уменьшается — быстро, с разгоном / following a changing target (the notification drawer's height, the OSD's width): growing
// is a spring, and the next growth picks up its speed; shrinking is quick and accelerating
pub fn follow(a: &mut Animation, target: f32) {
    if (a.target() - target).abs() < 0.01 {
        return;
    }
    let now = a.value();
    let was_up = a.target() >= now;
    let up = target >= now;
    if was_up && up {
        a.to(target);
        return;
    }
    *a = if up { enter(now) } else { exit(now) };
    a.to(target);
}

// пружиной к цели в обе стороны (перелистывание вкладок) / by spring to the target both ways (flipping tabs)
pub fn spring_to(a: &mut Animation, target: f32) {
    if (a.target() - target).abs() < 0.0005 {
        return;
    }
    let now = a.value();
    *a = if reduced() { anim(160, Easing::Out, now) } else { anim(560, Easing::Spring(0.22), now) };
    a.to(target);
}

// ─── как выглядит степень открытия k (0…1, у пружины бывает чуть больше 1) / how an openness k looks ───

// прозрачность: проявляется быстрее, чем доезжает / opacity: shows up faster than it arrives
pub fn alpha(k: f32) -> f32 {
    (k * 1.7).clamp(0.0, 1.0)
}

// раскрыться из точки (доли размера: 0,0 — левый верхний угол): чуть меньше и сплюснуто к точке, потом во весь рост;
// больше единицы не растёт — окно меню ровно по размеру меню
// unfold from a point (fractions of the size: 0,0 is the top left corner): a bit smaller and squashed towards the point,
// then full size; it never grows past one, the menu's window is exactly the menu's size
pub fn unfold(r: Rectangle, k: f32, ox: f32, oy: f32) -> Rectangle {
    if reduced() {
        return r.opacity(k.clamp(0.0, 1.0));
    }
    // prismshell (patch 63): простое движение — почти без сплющивания / simple motion: hardly any squashing
    let (s, sy) = ((0.86 + 0.14 * k).min(1.0), (0.55 + 0.45 * k).min(1.0));
    r.origin(ox, oy).scale(s).stretch(1.0, sy).opacity(alpha(k))
}

// всплыть: из чуть меньшего и снизу; перелёт пружины — чуть больше и выше / pop up: from a little smaller and lower; the
// spring's overshoot is a little bigger and higher
pub fn pop(r: Rectangle, k: f32) -> Rectangle {
    if reduced() {
        return r.opacity(k.clamp(0.0, 1.0));
    }
    r.scale(0.9 + 0.1 * k).translate(0.0, 18.0 * (1.0 - k)).opacity(alpha(k))
}

// выехать из-за края (dx, dy — откуда и на сколько пикселей) / slide in from past an edge (dx, dy: from where and how far)
pub fn slide(r: Rectangle, k: f32, dx: f32, dy: f32) -> Rectangle {
    if reduced() {
        return r.opacity(k.clamp(0.0, 1.0));
    }
    r.translate(dx * (1.0 - k), dy * (1.0 - k)).opacity(alpha(k))
}

// ─── по очереди / one after another ───

// степень появления i-го из n при общей k: каждый следующий чуть позже / how far the i-th of n has appeared at an overall
// k: each next one a bit later
pub fn nth(k: f32, i: usize, n: usize) -> f32 {
    if reduced() || n <= 1 {
        return k.clamp(0.0, 1.0);
    }
    let step = (0.35 / n as f32).min(0.07);
    let start = i as f32 * step;
    ((k - start) / (1.0 - step * (n - 1) as f32).max(0.3)).clamp(0.0, 1.0)
}

// элементы списка приходят по очереди: каждый поднимается на `rise` пикселей и проявляется (только виджеты известного
// размера, остальные — как есть) / list items arrive one after another: each rises by `rise` pixels and fades in (only
// widgets of a known size, the rest as they are)
pub fn stagger(items: Vec<Box<dyn Widget>>, k: f32, rise: f32) -> Vec<Box<dyn Widget>> {
    if k >= 0.999 {
        return items;
    }
    let n = items.len();
    items.into_iter().enumerate().map(|(i, w)| -> Box<dyn Widget> {
        let e = nth(k, i, n);
        let ease = 1.0 - (1.0 - e).powi(3);
        let Size::Fixed(fh) = w.height() else { return w };
        let fw = w.width();
        let dy = if reduced() { 0.0 } else { rise * (1.0 - ease) };
        Box::new(Rectangle::new().width(fw).height(fh).translate(0.0, dy).opacity(ease).child(w))
    }).collect()
}

// ─── нажатие / a press ───

thread_local! {
    // какие кнопки сейчас нажаты и как они пружинят обратно / which buttons are pressed now and how they spring back
    static PRESS: std::cell::RefCell<std::collections::HashMap<&'static str, Animation>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    // переключатели: насколько включён (0…1, пружина чуть перелетает) / the toggles: how far on (0…1, the spring overshoots a bit)
    static MORPH: std::cell::RefCell<std::collections::HashMap<&'static str, Animation>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

// перетекание формы у переключателя Material 3 Expressive: включили — круг пружиной становится скруглённым квадратом,
// выключили — обратно; первый показ — сразу в нужном виде / the shape morph of a Material 3 Expressive toggle: switched on, a
// circle springs into a rounded square; off, back again; the first showing is already in place
pub fn morph(id: &'static str, on: bool) -> f32 {
    let target = if on { 1.0 } else { 0.0 };
    MORPH.with(|m| {
        let mut m = m.borrow_mut();
        let a = m.entry(id).or_insert_with(|| Animation::new(target));
        if (a.target() - target).abs() > 0.0005 {
            let now = a.value();
            *a = fast_spatial(now);
            a.to(target);
        }
        a.value()
    })
}

// то же, но мягче и дольше (500 мс, лёгкий перелёт) — для разворачивающихся панелей: быстрая пружина выглядела резко (неко)
// the same, but softer and longer (500 ms, a slight overshoot), for unfolding panels: the fast spring looked abrupt (neko)
pub fn morph_soft(id: &'static str, on: bool) -> f32 {
    let target = if on { 1.0 } else { 0.0 };
    MORPH.with(|m| {
        let mut m = m.borrow_mut();
        let a = m.entry(id).or_insert_with(|| Animation::new(target));
        if (a.target() - target).abs() > 0.0005 {
            let now = a.value();
            *a = spatial(now);
            a.to(target);
        }
        a.value()
    })
}

// масштаб кнопки: нажата — присела, отпустили — пружинит обратно / a button's scale: pressed, it squats; let go, it springs back
pub fn press_scale(id: &'static str) -> f32 {
    if reduced() {
        return 1.0;
    }
    PRESS.with(|p| p.borrow().get(id).map(|a| a.value()).unwrap_or(1.0))
}

pub fn press(id: &'static str, down: bool) {
    PRESS.with(|p| {
        let mut p = p.borrow_mut();
        // отпущенные и вернувшиеся больше не храним / released and returned ones aren't kept
        p.retain(|_, a| a.target() < 1.0 || a.value() < 0.999);
        let a = p.entry(id).or_insert_with(|| Animation::new(1.0));
        let now = a.value();
        *a = if down { anim(90, Easing::Out, now) } else { anim(440, Easing::Spring(0.5), now) };
        a.to(if down { 0.9 } else { 1.0 });
    });
    amane::request_frame();
}

// кнопка, которая приседает от нажатия: on_drag ловит нажатие, on_release — отпускание (патч Аманэ 14)
// a button that squats when pressed: on_drag catches the press, on_release the letting go (Amane patch 14)
pub fn pressable(r: Rectangle, id: &'static str) -> Rectangle {
    // включена «отзывчивость» Аманэ (патч 45) — приседание и подрастание делает она сама, у любой кнопки; иначе было бы вдвойне
    // Amane's button feel on (patch 45): it squats and grows any button itself; otherwise it would be doubled
    if amane::feel_on() {
        return r;
    }
    let s = press_scale(id);
    r.scale(s).on_drag(move |_| {
        if press_scale(id) >= 0.999 {
            press(id, true);
        }
    }).on_release(move || press(id, false))
}
