// носитель музыки: с 15.12 — всегда плоская обложка (кассеты и пластинки убраны: один свой стиль). Плеер, борд и виджет «плеер»
// спрашивают здесь, что рисовать и какого размера; здесь же общие часы того, что крутится (Reel, 30 кадров) и медленных фигур
// (Pace, 10 кадров)
// the music carrier: since 15 Dec always the flat cover (cassettes and records are gone: one style of our own). The player, the
// board and the "player" widget ask here what to draw and how big; the shared clocks of what turns (Reel, 30 fps) and of slow
// shapes (Pace, 10 fps) live here too

use amane::{Rectangle, Service};

use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Cover,
}

// название и исполнитель — семя своей обложки, «играет» — блик / the title and artist seed our own cover, "playing" the glint
pub struct Tape<'a> {
    pub art: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    // ступицы крутятся / the hubs turn
    pub playing: bool,
}

pub fn kind(_th: &Theme) -> Kind {
    Kind::Cover
}

pub fn from_style(_style: &str) -> Kind {
    Kind::Cover
}

pub fn volumetric(_kind: Kind) -> bool {
    false
}

pub fn height_for(_kind: Kind, w: f32) -> f32 {
    w
}

pub fn fit_width(_kind: Kind, max_w: f32, max_h: f32) -> f32 {
    max_w.min(max_h).max(0.0)
}

pub fn fit(kind: Kind, max_w: f32, max_h: f32) -> f32 {
    fit_width(kind, max_w, max_h)
}

pub fn draw(th: &Theme, _kind: Kind, w: f32, t: &Tape) -> Rectangle {
    crate::music::flat_cover(th, w, t.art, &crate::music::seed(t.artist, t.title), t.playing)
}

pub fn draw_moving(th: &Theme, kind: Kind, w: f32, t: &Tape) -> Rectangle {
    draw(th, kind, w, t)
}

// часы ступиц: пока где-то что-то крутится (кассета, пластинка, волна, форма дня), окна с ним перерисовываются 30 раз в
// секунду, а не с частотой экрана — у видеокарты остаётся время на остальное, батарея не садится
// the hubs' clock: while something turns somewhere (a cassette, a record, the wave, the day's form), the windows with it
// redraw 30 times a second rather than at the screen's rate, so the GPU has time for the rest and the battery doesn't drain
static SPINNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Reel {
    turn: u64,
}

pub(crate) fn tick() {
    SPINNING.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(Reel::read());
}

impl Service for Reel {
    fn new() -> Self {
        Reel { turn: 0 }
    }

    fn interval() -> std::time::Duration {
        std::time::Duration::from_millis(33)
    }

    fn update(&mut self) -> bool {
        if SPINNING.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.turn = self.turn.wrapping_add(1);
            return true;
        }
        false
    }
}

// медленные часы — для фигур активных элементов (kit::spin, 8° в секунду): за кадр при 30 кадрах их край сдвигался на десятую
// пикселя, а окно целиком перерисовывалось 30 раз в секунду. При 10 кадрах шаг — меньше полупикселя, глазу то же самое, а
// видеокарте втрое легче (неко, 15.11: VPN «будто в 10 фпс» — она не успевала за всем, что крутилось)
// the slow clock, for active elements' shapes (kit::spin, 8° a second): at 30 frames their edge moved a tenth of a pixel per
// frame while the whole window redrew 30 times a second. At 10 frames a step is under half a pixel, the same to the eye and a
// third of the GPU work (neko, 15 Nov: the VPN felt "like 10 fps" — the GPU couldn't keep up with everything turning)
static PACING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Pace {
    turn: u64,
}

pub(crate) fn pace_tick() {
    PACING.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(Pace::read());
}

impl Service for Pace {
    fn new() -> Self {
        Pace { turn: 0 }
    }

    fn interval() -> std::time::Duration {
        std::time::Duration::from_millis(100)
    }

    fn update(&mut self) -> bool {
        if PACING.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.turn = self.turn.wrapping_add(1);
            return true;
        }
        false
    }
}
