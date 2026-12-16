use std::time::{Duration, Instant};

use crate::Color;

pub struct Animation<T: Blend = f32> {
    pub(crate) from: T,
    pub(crate) target: T,

    pub(crate) started: Instant,
    pub(crate) duration: Duration,
    pub(crate) easing: Easing,

    // prismshell (patch 24): how fast it was already moving when this leg started, in "amount" (0…1 of the leg) per second;
    // a spring retargeted halfway carries on with that speed instead of stopping dead
    pub(crate) velocity: f32,
}

// anything an animation can move between, `amount` goes from 0 at `from` to 1 at `to`
pub trait Blend: Copy + PartialEq + Send + Sync + 'static {
    fn blend(from: Self, to: Self, amount: f32) -> Self;

    // prismshell (patch 24): the leg's length as one number, for carrying the speed over to a new leg; none when it has no
    // single length (a colour), and then a retarget starts from rest
    fn span(_from: Self, _to: Self) -> Option<f32> {
        None
    }
}

// how the speed changes between the start and the target
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Easing {
    // the same speed the whole way
    Linear,

    // starts fast and slows down as it arrives
    #[default]
    Out,

    // starts slow, speeds up in the middle and slows down again
    InOut,

    // prismshell: a CSS-style cubic-bezier(x1, y1, x2, y2); y outside 0…1 overshoots (Material 3 "spatial" springs)
    Bezier(f32, f32, f32, f32),

    // prismshell: Material 3 "emphasized", two bezier pieces joined at (1/6, 0.4)
    Emphasized,

    // prismshell (patch 24): a real spring that settles by the end of the duration; the number is the bounce, 0 arrives
    // without overshooting, 0.5 swings past and back a few times. Retargeting it keeps its speed
    Spring(f32),
}

impl<T: Blend> Animation<T> {
    // starts at rest on `value`, nothing moves until `to` is called
    pub fn new(value: T) -> Self {
        Self {
            from: value,
            target: value,

            started: Instant::now(),
            duration: Duration::from_millis(200),
            easing: Easing::default(),
            velocity: 0.0,
        }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;

        self
    }

    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;

        self
    }

    // a change halfway through starts from where it is now, so it never jumps
    pub fn to(&mut self, target: T) {
        if target == self.target {
            return;
        }

        // prismshell (patch 24): the speed right now, carried over to the new leg (springs only use it)
        let speed = self.speed();
        let old_span = T::span(self.from, self.target);

        self.from = self.current();
        self.target = target;
        self.started = Instant::now();

        self.velocity = match (old_span, T::span(self.from, self.target)) {
            (Some(old), Some(new)) if new.abs() > f32::EPSILON => speed * old / new,
            _ => 0.0,
        };
    }

    // prismshell (patch 24): how fast the amount grows right now, per second (a small step forward, any easing)
    fn speed(&self) -> f32 {
        let total = self.duration.as_secs_f32();
        if total <= 0.0 {
            return 0.0;
        }
        let t = self.started.elapsed().as_secs_f32();
        if t >= total {
            return 0.0;
        }
        let step = 0.004;
        (self.amount_at(t + step) - self.amount_at(t)) / step
    }

    // prismshell (patch 24): how far along the leg at t seconds, springs counted with their starting speed
    fn amount_at(&self, t: f32) -> f32 {
        let total = self.duration.as_secs_f32();
        if total <= 0.0 || t >= total {
            return 1.0;
        }
        match self.easing {
            Easing::Spring(bounce) => spring(bounce, total, self.velocity, t),
            easing => easing.apply((t / total).clamp(0.0, 1.0)),
        }
    }

    // prismshell (patch 24): where it's heading / where it's heading
    pub fn target(&self) -> T {
        self.target
    }

    // read in the view, and while it is still moving the window keeps drawing frames
    pub fn value(&self) -> T {
        if self.progress() < 1.0 {
            moving::set();
        }

        self.current()
    }

    fn current(&self) -> T {
        let eased = self.amount_at(self.started.elapsed().as_secs_f32());

        T::blend(self.from, self.target, eased)
    }

    // 0 when it has just started, 1 once it has arrived
    fn progress(&self) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }

        let elapsed = self.started.elapsed().as_secs_f32();
        let total = self.duration.as_secs_f32();

        f32::min(elapsed / total, 1.0)
    }
}

impl Blend for f32 {
    fn blend(from: Self, to: Self, amount: f32) -> Self {
        from + (to - from) * amount
    }

    fn span(from: Self, to: Self) -> Option<f32> {
        Some(to - from)
    }
}

/*
 * prismshell (patch 24): a damped spring from 0 to 1 that has settled (to a thousandth) by `total` seconds, starting with
 * `v0` amount per second; bounce 0 is critically damped, higher swings past the target
 */
fn spring(bounce: f32, total: f32, v0: f32, t: f32) -> f32 {
    let zeta = (1.0 - bounce).clamp(0.05, 1.0);
    // the envelope e^(-ζωt) falls to 1/1000 at the end / the envelope falls to a thousandth at the end
    let omega = 6.9 / (zeta * total);
    // displacement from the target: starts at -1 / displacement from the target, starting at -1
    let y0 = -1.0;
    let y = if zeta >= 0.999 {
        let b = v0 + omega * y0;
        (y0 + b * t) * (-omega * t).exp()
    } else {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let b = (v0 + zeta * omega * y0) / wd;
        (-zeta * omega * t).exp() * (y0 * (wd * t).cos() + b * (wd * t).sin())
    };
    1.0 + y
}

impl Blend for Color {
    fn blend(from: Self, to: Self, amount: f32) -> Self {
        let r = blend_channel(from.r, to.r, amount);
        let g = blend_channel(from.g, to.g, amount);
        let b = blend_channel(from.b, to.b, amount);
        let a = blend_channel(from.a, to.a, amount);

        Color::rgba(r, g, b, a)
    }
}

impl Easing {
    // turns how much time has passed into how far along the way it is, both from 0 to 1
    // prismshell: pub — шелл сам считает «лесенки» появления / so the shell can compute its staggered entrances itself
    pub fn apply(self, progress: f32) -> f32 {
        match self {
            Easing::Linear => progress,
            Easing::Out => Self::out(progress),
            Easing::InOut => Self::in_out(progress),
            Easing::Bezier(x1, y1, x2, y2) => bezier((0.0, 0.0), (x1, y1), (x2, y2), (1.0, 1.0), progress),
            // without its timing a spring is drawn as if it started from rest / without its timing, a spring from rest
            Easing::Spring(bounce) => spring(bounce, 1.0, 0.0, progress),
            Easing::Emphasized => {
                let k = (1.0 / 6.0, 0.4);
                if progress < k.0 {
                    bezier((0.0, 0.0), (0.05, 0.0), (2.0 / 15.0, 0.06), k, progress)
                } else {
                    bezier(k, (5.0 / 24.0, 0.82), (0.25, 1.0), (1.0, 1.0), progress)
                }
            }
        }
    }

    fn out(progress: f32) -> f32 {
        let remaining = 1.0 - progress;

        1.0 - remaining * remaining * remaining
    }

    fn in_out(progress: f32) -> f32 {
        if progress < 0.5 {
            return 4.0 * progress * progress * progress;
        }

        let remaining = 2.0 - 2.0 * progress;

        1.0 - remaining * remaining * remaining / 2.0
    }
}

// prismshell: y on a cubic bezier from p0 to p3 at the point whose x is `x` (x grows monotonically along these curves)
fn bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), x: f32) -> f32 {
    let at = |a: f32, b: f32, c: f32, d: f32, s: f32| {
        let r = 1.0 - s;
        r * r * r * a + 3.0 * r * r * s * b + 3.0 * r * s * s * c + s * s * s * d
    };
    let x = x.clamp(p0.0, p3.0);
    // bisection on s: 24 steps are far below a pixel
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if at(p0.0, p1.0, p2.0, p3.0, mid) < x { lo = mid } else { hi = mid }
    }
    at(p0.1, p1.1, p2.1, p3.1, (lo + hi) / 2.0)
}

/*
 * asks for one more frame after this one; call it from the view while
 * something you move yourself has not arrived, and stop calling it once
 * it has, so the window can rest
 */
pub fn request_frame() {
    moving::set();
}

fn blend_channel(from: u8, to: u8, amount: f32) -> u8 {
    let from = f32::from(from);
    let to = f32::from(to);

    let blended = f32::blend(from, to, amount);

    blended.round() as u8
}

pub mod moving {
    use std::sync::atomic::{AtomicBool, Ordering};

    // set by any animation the view read that has not arrived yet
    static MOVING: AtomicBool = AtomicBool::new(false);

    pub fn set() {
        MOVING.store(true, Ordering::Relaxed);
    }

    // asked once after each view, so the flag only ever describes that view
    pub fn take() -> bool {
        MOVING.swap(false, Ordering::Relaxed)
    }
}
