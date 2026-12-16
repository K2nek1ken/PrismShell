// prismshell (patch 45): «отзывчивость» кнопок — каждая кнопка (прямоугольник с нажатием и курсором-рукой) чуть подрастает под
// указателем и приседает от нажатия, без единой строчки в самих кнопках (неко: «анимации нажатия на кнопки» и «небольшое
// увеличение при наведении»). Указатель помнит, какая кнопка под ним и нажата ли (её место в кадре), прямоугольник при
// рисовании узнаёт себя по этому месту. Насколько: на несколько пикселей, а не в процентах — маленькая кнопка заметно, большая
// карточка едва-едва; область нажатия не меняется, так что край не дрожит. Свой scale/поворот у прямоугольника — он
// анимируется сам, его не трогаем
// prismshell (patch 45): button "feel": every button (a rectangle with a click and a hand cursor) grows a little under the
// pointer and squats when pressed, without a line in the buttons themselves (neko: "press animations on buttons" and "a slight
// scale-up on hover"). The pointer remembers which button is under it and whether it's pressed (its spot in the frame); a
// rectangle recognises itself by that spot while drawing. How much: a few pixels rather than a percentage, so a small button
// shows it and a big card barely; the hit area doesn't change, so the edge doesn't jitter. A rectangle with its own scale or
// turn animates itself and is left alone

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

use crate::graphics::Area;

type Key = (i32, i32, i32, i32);

// общий для всех потоков: настройки читаются не в потоке рисования / shared across threads: settings are read off the drawing thread
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

thread_local! {
    // место кнопки под указателем и нажата ли она / the spot of the button under the pointer and whether it's pressed
    static HOT: Cell<Option<(Key, bool)>> = const { Cell::new(None) };
    // prismshell (patch 50): which window's pointer set HOT; only it may put it out / which window's pointer set HOT; only it
    // may put it out
    static OWNER: Cell<usize> = const { Cell::new(0) };
    // текущий масштаб и когда считан / the current scale and when it was read
    static NOW: RefCell<HashMap<Key, (f32, Instant)>> = RefCell::new(HashMap::new());
}

fn key(a: Area) -> Key {
    ((a.x * 4.0).round() as i32, (a.y * 4.0).round() as i32, (a.width * 4.0).round() as i32, (a.height * 4.0).round() as i32)
}

pub fn set_feel(on: bool) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn feel_on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn set_hot(owner: usize, area: Option<Area>, down: bool) {
    // окно без кнопки под указателем гасит только свою подсветку: перерисовка панели не трогает кнопку в настройках
    // a window with no button under the pointer only puts out its own: the bar redrawing leaves the settings' button alone
    if area.is_none() && OWNER.with(Cell::get) != owner {
        return;
    }
    OWNER.with(|o| o.set(if area.is_some() { owner } else { 0 }));
    let new = area.map(|a| (key(a), down));
    if HOT.with(|h| h.replace(new)) != new {
        crate::request_frame();
    }
}

// масштаб для кнопки в этом месте кадра / the scale for a button at this spot in the frame
pub(crate) fn scale_for(area: Area) -> f32 {
    if !feel_on() {
        return 1.0;
    }
    let k = key(area);
    let side = area.width.max(area.height).max(1.0);
    let target = match HOT.with(Cell::get) {
        Some((h, down)) if h == k => if down { 1.0 - (6.0 / side).min(0.1) } else { 1.0 + (3.0 / side).min(0.05) },
        _ => 1.0,
    };
    NOW.with(|m| {
        let mut m = m.borrow_mut();
        let now = Instant::now();
        let Some(&(v, at)) = m.get(&k) else {
            if target == 1.0 {
                return 1.0;
            }
            m.insert(k, (1.0, now));
            crate::request_frame();
            return 1.0;
        };
        let dt = now.duration_since(at).as_secs_f32() * 1000.0;
        // нажатие — быстро, наведение и отпускание — мягче / the press quick, hover and release softer
        let tau = if target < v { 22.0 } else { 55.0 };
        let v = v + (target - v) * (1.0 - (-dt / tau).exp());
        if (v - target).abs() < 0.0008 {
            if target == 1.0 {
                m.remove(&k);
            } else {
                m.insert(k, (target, now));
            }
            return target;
        }
        m.insert(k, (v, now));
        crate::request_frame();
        v
    })
}
