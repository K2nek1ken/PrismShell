use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/*
 * prismshell (patch 54): a cap on how often a window draws, for every window at once: 0 is the screen's own rate. Animations
 * still run on time (they read the clock, not a frame count), they just take fewer steps, so a laptop on battery can trade
 * smoothness for watts. Set at runtime, no restart
 */
static MAX_FPS: AtomicU32 = AtomicU32::new(0);

pub fn set_max_fps(fps: u32) {
    MAX_FPS.store(fps, Ordering::Relaxed);
}

pub fn max_fps() -> u32 {
    MAX_FPS.load(Ordering::Relaxed)
}

// the shortest time between two frames of one window, a little under the cap so a frame due right on time isn't put off
pub(crate) fn min_gap() -> Option<Duration> {
    match MAX_FPS.load(Ordering::Relaxed) {
        0 => None,
        fps => Some(Duration::from_secs_f32(0.92 / fps as f32)),
    }
}
