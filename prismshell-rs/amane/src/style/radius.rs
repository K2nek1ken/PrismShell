use std::sync::atomic::{AtomicU32, Ordering};

use crate::{Full, Own, Round};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Radius {
    Full,
    Fixed(f32),
    // prismshell (patch 17): never scaled / never scaled
    Round,
    // prismshell (patch 17): an object's own radius, untouched by the equal radius
    Own(f32),
}

// prismshell (patch 17): an equal radius. Set, every rounded corner (any non-zero radius, pills included) takes this one
// radius, so the whole interface follows one setting; the shell ties it to the windows' rounding. Square corners stay
// square and Round stays a circle. Corners that no longer fit are shrunk the CSS way when drawn (see draw.rs)
static EQUAL: AtomicU32 = AtomicU32::new(u32::MAX); // NaN: off

pub fn set_radius_equal(radius: Option<f32>) {
    EQUAL.store(radius.map(|r| r.max(0.0).to_bits()).unwrap_or(u32::MAX), Ordering::Relaxed);
}

pub fn radius_equal() -> Option<f32> {
    if let Some(r) = FAMILY.with(|f| f.get()) {
        return Some(r);
    }
    let r = f32::from_bits(EQUAL.load(Ordering::Relaxed));
    if r.is_nan() { None } else { Some(r) }
}

// prismshell (patch 42): a window's own family radius. Set from the window's view, it takes the equal radius's place for this
// window only, until its next frame (every redraw starts without it), so one part of the system can speak its own dialect
thread_local! {
    static FAMILY: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

pub fn set_radius_family(radius: Option<f32>) {
    FAMILY.with(|f| f.set(radius.map(|r| r.max(0.0))));
}

// the family radius of the window being drawn, if its view set one
pub fn radius_family() -> Option<f32> {
    FAMILY.with(|f| f.get())
}

impl Radius {
    pub(crate) fn resolve(self, width: f32, height: f32) -> f32 {
        let half = f32::min(width, height) / 2.0;
        match (self, radius_equal()) {
            (Radius::Round, _) => half,
            (Radius::Own(pixels), _) => pixels,
            (Radius::Full, Some(r)) => r,
            (Radius::Full, None) => half,
            (Radius::Fixed(pixels), Some(r)) if pixels > 0.0 => r,
            (Radius::Fixed(pixels), _) => pixels,
        }
    }
}

impl From<f32> for Radius {
    fn from(pixels: f32) -> Self {
        Self::Fixed(pixels)
    }
}

impl From<Full> for Radius {
    fn from(_: Full) -> Self {
        Self::Full
    }
}

impl From<Own> for Radius {
    fn from(o: Own) -> Self {
        Self::Own(o.0)
    }
}

impl From<Round> for Radius {
    fn from(_: Round) -> Self {
        Self::Round
    }
}
