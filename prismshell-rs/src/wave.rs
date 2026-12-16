// гашение экрана — шторка (неко, 14.12: волна в угол убрана ради одного стиля): чёрное с мягким краем опускается сверху при
// блокировке, перед сном и от простоя, обратно картинка выходит из чёрного снизу вверх. Пока гаснет, окно пропускает клики насквозь: тронул
// мышь во время гашения от простоя — экран возвращается. «off» — гасить сразу. Имя файла и сервиса осталось от волны
// screen-off as a curtain (neko, 14 Dec: the corner wave is gone for the sake of one style): black with a soft edge comes down
// from the top on locking, before sleep and when idle; back, the picture comes out of the black from the bottom up. While it goes dark the window lets clicks
// through: touch the mouse during an idle screen-off and it comes back. "off" turns off at once. The file and service names
// are left from the wave

use std::time::{Duration, Instant};

use amane::{Color, Full, Gradient, Keyboard, Layer, LayerWindow, Monitor, Rectangle, Service, Zone};

use crate::theme::Theme;

// гашение и обратное включение / the screen-off and the way back on
pub const OUT: Duration = Duration::from_millis(700);
const BACK: Duration = Duration::from_millis(600);
// сколько темнота держится сама, если её никто не убрал (страховка: экран не останется чёрным навсегда); монотонное время
// во сне стоит, так что сон в это не входит. Гашение от простоя держится, пока не тронешь мышь
// how long the darkness holds by itself if nobody removed it (a safety: the screen never stays black for good); monotonic time
// stands still during sleep, so sleep doesn't count. The idle screen-off holds until the mouse is touched
const HOLD: Duration = Duration::from_secs(6);

#[derive(Default)]
pub struct Wave {
    // попросили погаснуть / asked to go out
    out: bool,
    back_at: Option<Instant>,
    // насколько было темно, когда волна развернулась / how dark it was when the wave turned back
    back_from: f32,
    // держать темноту без срока (простой) / hold the darkness with no limit (idling)
    hold: bool,
    // растёт при каждой смене — отложенное действие проверяет, что волну не отменили
    // grows with every change, so a delayed action can check the wave wasn't cancelled
    turn: u64,
}

impl Service for Wave {
    fn new() -> Self {
        Wave::default()
    }
    // меняется только вызовами ниже / changes only through the calls below
    fn listen() {}
}

// когда волна впервые показалась на экране во весь размер: часы гашения идут от этого кадра, а не от просьбы — окну волны
// нужно время, чтобы появиться, и иначе первая половина анимации проходила бы невидимой
// when the wave first showed on screen at full size: the screen-off clock runs from that frame, not from the request — the
// wave's window needs time to appear, and otherwise the first half of the animation would pass unseen
static FIRST: std::sync::Mutex<(u64, Option<Instant>)> = std::sync::Mutex::new((0, None));

fn first_frame(turn: u64, drawn_now: bool) -> Option<Instant> {
    let mut f = FIRST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if f.0 != turn {
        *f = (turn, None);
    }
    if drawn_now && f.1.is_none() {
        f.1 = Some(Instant::now());
    }
    f.1
}

// "off" — гасить сразу, иначе плавно (старые значения-углы тоже значат «плавно») / "off" turns off at once, anything else
// fades (the old corner values mean "fade" too)
fn target() -> String {
    crate::theme::setting_str("screenOffTo", "fade")
}

pub fn enabled() -> bool {
    target() != "off"
}

fn ease_in_out(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    if p < 0.5 { 4.0 * p * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(3) / 2.0 }
}

fn ease_out(p: f32) -> f32 {
    1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3)
}

// темнота сейчас, 0…1, и идёт ли анимация; drawn_now — зовут из кадра во весь экран
// the darkness right now, 0…1, and whether it's animating; drawn_now: called from a full-screen frame
fn state(w: &Wave, drawn_now: bool) -> (f32, bool) {
    if w.out {
        let Some(start) = first_frame(w.turn, drawn_now) else {
            // ещё не показалась — окно должно появиться, но пока прозрачное / not shown yet: the window must appear, still clear
            return (0.0, true);
        };
        let t = start.elapsed();
        if !w.hold && t > OUT + HOLD {
            return (0.0, false);
        }
        return (ease_in_out(t.as_secs_f32() / OUT.as_secs_f32()), t < OUT);
    }
    if let Some(at) = w.back_at {
        let t = back_clock(w.turn, at, drawn_now);
        return (w.back_from * (1.0 - ease_out(t.as_secs_f32() / BACK.as_secs_f32())), t < BACK);
    }
    (0.0, false)
}

// prismshell: часы возврата света идут кадрами, а не стенными часами: за один показанный кадр — не больше 34 мс. При
// разблокировке все окна перерисовываются разом, первые кадры бывают по 100–200 мс, и по стенным часам волна успевала пройти,
// пока экран стоял, — неко видела только самый конец (19.11). Теперь медленный кадр просто растягивает анимацию
// the light's return clock runs by frames, not the wall clock: no more than 34 ms per shown frame. On unlock every window repaints
// at once, the first frames can take 100–200 ms, and by the wall clock the wave was done while the screen stood still; neko
// saw only the very end (19 Nov). Now a slow frame just stretches the animation
static BACK_CLOCK: std::sync::Mutex<(u64, Option<Instant>, f32)> = std::sync::Mutex::new((0, None, 0.0));

fn back_clock(turn: u64, at: Instant, drawn_now: bool) -> Duration {
    let mut c = BACK_CLOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if c.0 != turn {
        *c = (turn, None, 0.0);
    }
    // спрашивают не из кадра (проверки «темно ли») — по стенным часам, но не дальше кадровых / asked outside a frame (the "is
    // it dark" checks): by the wall clock, but not past the frame clock
    if !drawn_now {
        return Duration::from_secs_f32(if c.1.is_some() { c.2 } else { 0.0 }).min(at.elapsed());
    }
    let now = Instant::now();
    if let Some(last) = c.1 {
        c.2 += now.duration_since(last).as_secs_f32().min(0.034);
    }
    c.1 = Some(now);
    Duration::from_secs_f32(c.2)
}

// начать гашение; вернёт номер, по которому потом проверить, что его не отменили
// start the screen-off; returns the number to check later that it wasn't cancelled
pub fn out() -> u64 {
    start(false)
}

// то же, но темнота держится, пока её не развернут (гашение от простоя) / the same, but the darkness holds until turned back
// (the idle screen-off)
pub fn out_hold() -> u64 {
    start(true)
}

fn start(hold: bool) -> u64 {
    let mut w = Wave::write();
    // уже темно — не начинаем заново, только держим / already dark: don't start over, just hold
    let dark = state(&w, false).0 >= 0.999;
    w.back_at = None;
    w.hold = hold;
    if !dark {
        w.out = true;
        w.turn += 1;
    }
    w.turn
}

// уже темно / already dark
pub fn is_dark() -> bool {
    state(&Wave::read(), false).0 >= 0.999
}

// развернуть: свет расходится из угла с той темноты, что была / turn back: light spreads from the corner, from however dark it was
pub fn back() {
    let mut w = Wave::write();
    let from = state(&w, false).0;
    w.out = false;
    w.turn += 1;
    if from > 0.001 {
        w.back_from = from;
        w.back_at = Some(Instant::now());
    } else {
        w.back_at = None;
    }
}

// проснулись: свет расходится из угла с полной темноты / woke up: light spreads from the corner, from full darkness
pub fn wake() {
    if !enabled() {
        clear();
        return;
    }
    let mut w = Wave::write();
    w.out = false;
    w.back_from = 1.0;
    w.back_at = Some(Instant::now());
    w.turn += 1;
}

// убрать без анимации (её уже закрыло другое окно — например, блокировка) / remove without animation (another window already
// covers it, like the lock)
pub fn clear() {
    let mut w = Wave::write();
    w.out = false;
    w.back_at = None;
    w.turn += 1;
}

pub fn still_out(turn: u64) -> bool {
    let w = Wave::read();
    w.turn == turn && w.out
}

// дождаться конца гашения (из фонового потока); ложь — волну отменили. Окно волны не показалось за полторы секунды — не
// ждём дальше / wait for the screen-off to end (from a background thread); false: the wave was cancelled. If the wave's window
// hasn't shown in a second and a half, stop waiting
pub fn wait_out(turn: u64) -> bool {
    let asked = Instant::now();
    loop {
        if !still_out(turn) {
            return false;
        }
        let done = first_frame(turn, false).is_some_and(|s| s.elapsed() >= OUT + Duration::from_millis(30));
        if done || asked.elapsed() > OUT + Duration::from_millis(1500) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

// погасить волной и подождать её конца (из фонового потока); без волны — сразу. Ложь — волну отменили
// turn off with the wave and wait for it to end (from a background thread); without the wave, at once. False: it was cancelled
pub fn out_and_wait() -> bool {
    if !enabled() {
        return true;
    }
    let turn = out();
    wait_out(turn)
}

// посмотреть: погаснуть и через полсекунды вернуться (кнопка в настройках, `prismshell ipc wave`)
// try it: go out and come back half a second later (the button in the settings, `prismshell ipc wave`)
pub fn try_it() {
    std::thread::spawn(|| {
        if !enabled() {
            return;
        }
        out_and_wait();
        std::thread::sleep(Duration::from_millis(500));
        wake();
    });
}

// слой волны на весь экран w×h, если сейчас темнеет или светлеет; сам просит следующий кадр
// the wave layer over a w×h screen, if it's getting darker or lighter right now; asks for the next frame itself
pub fn overlay(th: &Theme, w: f32, h: f32, drawn_now: bool) -> Option<Rectangle> {
    let (dark, anim, out) = {
        let wave = Wave::read();
        let (dark, anim) = state(&wave, drawn_now);
        (dark, anim, wave.out)
    };
    if anim {
        amane::request_frame();
    }
    if dark <= 0.001 {
        // гашение попросили, но оно ещё не на экране — прозрачный слой, чтобы окно успело появиться
        // the screen-off was asked for but isn't on screen yet: a clear layer, so the window gets to appear
        return out.then(|| Rectangle::new().width(w).height(h));
    }
    // шторка (неко, 14.12, рисунок с градиентом): чёрное с мягким краем в полэкрана опускается сверху вниз; обратно тот же край
    // поднимается — картинка выходит из чёрного снизу вверх. Шторка выше экрана на свой край: при dark = 0 она целиком над
    // экраном, при dark = 1 чёрная часть закрывает экран, а край уходит под него
    // a curtain (neko, 14 Dec, a drawing with a gradient): black with a soft half-screen edge comes down from the top; back, the
    // same edge rises: the picture comes out of the black from the bottom up. The curtain is taller than the screen by its edge:
    // at dark = 0 it's wholly above the screen, at dark = 1 its black part covers the screen and the edge hangs below
    let _ = th;
    let body = curtain(w, h, dark);
    Some(body)
}

// шторка: dark = 0 — её нет, 1 — весь экран чёрный; край мягкий, в полэкрана. Ею же блокировка поднимается из темноты
// the curtain: dark = 0 is none, 1 is the whole screen black; the edge is soft, half a screen. The lock rises out of the dark
// through it too
pub fn curtain(w: f32, h: f32, dark: f32) -> Rectangle {
    let black = Color::rgba(0, 0, 0, 255);
    if dark >= 0.999 {
        return Rectangle::new().width(w).height(h).fill(black);
    }
    let feather = (h * 0.5).round();
    let tall = h + feather;
    let clear = Color::rgba(0, 0, 0, 0);
    let sheet = Rectangle::new().width(w).height(tall).translate(0.0, (-tall + dark.max(0.0) * tall).round())
        .fill(Gradient::linear(180.0, [(0.0, black), (h / tall, black), (h / tall + 0.35 * feather / tall, Color::rgba(0, 0, 0, 150)), (1.0, clear)]));
    Rectangle::new().width(w).height(h).clip().child(sheet)
}

// зрачок (рисунок неко, 15.12): из темноты раскрывается круг от центра; по краю — мягкая полоса цвета рамки, за ней чёрное.
// dark = 1 — всё чёрное, 0 — круга уже не видно / the iris (neko's drawing, 15 Dec): a circle opens out of the dark from the
// centre; along its edge a soft band of the frame colour, black beyond it. dark = 1 is all black, 0 means the circle is gone
pub fn iris(w: f32, h: f32, dark: f32, ring: Color) -> Rectangle {
    let black = Color::rgba(0, 0, 0, 255);
    if dark >= 0.999 {
        return Rectangle::new().width(w).height(h).fill(black);
    }
    let clear = Color::rgba(0, 0, 0, 0);
    let half = (w * w + h * h).sqrt() / 2.0;
    let feather = (h * 0.16).max(60.0);
    // радиус края: от нуля до «за угол экрана плюс ширина края» / the edge's radius: from zero to past the screen's corner
    // plus the edge's width
    let r = (1.0 - dark) * (half + feather * 1.6);
    // круговой градиент в квадрате 2R×2R с центром в середине экрана: его радиус до угла — √2·R / a round gradient in a
    // 2R×2R square centred on the screen: its radius to the corner is √2·R
    let big = 2.0 * (half + feather * 2.0);
    let rad = big / std::f32::consts::SQRT_2;
    let at = |x: f32| (x / rad).clamp(0.0, 1.0);
    let edge = Rectangle::new().width(big).height(big).translate(w / 2.0 - big / 2.0, h / 2.0 - big / 2.0)
        .fill(Gradient::radial([
            (0.0, clear), (at(r - feather), clear), (at(r - feather * 0.55), ring), (at(r - feather * 0.2), ring), (at(r), black), (1.0, black),
        ]));
    Rectangle::new().width(w).height(h).clip().child(edge)
}

// окно волны поверх всего (кроме блокировки — у неё своя копия волны) / the wave window above everything (except the lock,
// which draws its own copy of the wave)
pub fn view(m: &Monitor) -> LayerWindow {
    let th = Theme::read();
    // кадр рисуется во весь экран, а не в крошечном окне, из которого волна вырастает / the frame is drawn full screen, not in
    // the tiny window the wave grows out of
    let (ww, wh) = amane::window_size();
    let full = ww >= m.width as f32 - 1.0 && wh >= m.height as f32 - 1.0;
    match overlay(&th, m.width as f32, m.height as f32, full) {
        None => crate::popup::idle("prismshell-wave"),
        Some(body) => LayerWindow::new()
            .width(Full)
            .height(Full)
            .layer(Layer::Overlay)
            .space(Zone::Ignore)
            .keyboard(Keyboard::None)
            .click_through()
            .namespace("prismshell-wave")
            .child(body),
    }
}
