use std::collections::HashMap;
use std::env;
use std::io::Write;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Instant;

// AMANE_FRAMES=1 prints a line for every drawn frame, to find where frame time goes
// prismshell (patch 69): an empty AMANE_FRAMES= is off too (it used to log every frame)
static ENV: LazyLock<bool> = LazyLock::new(|| env::var_os("AMANE_FRAMES").is_some_and(|v| !v.is_empty() && v != "0"));

// prismshell (patch 53): a summary mode switched on at runtime (no restart): once a second, one line per window with its frame
// count, how many were skipped as the same picture, the average and worst steps and the vello work, plus how often each service
// woke the windows. 0 off, 1 summary
static MODE: AtomicU8 = AtomicU8::new(0);

#[derive(Default)]
struct Acc {
    size: (u32, u32),
    frames: u32,
    same: u32,
    view: f32,
    draw: f32,
    gpu: f32,
    worst: f32,
    vello: u32,
    vello_px: u64,
    kept: u32,
    // prismshell (patch 71): pixels actually redrawn, and the window's pixels over the frames that were drawn
    redrawn: u64,
    whole: u64,
}

struct Summary {
    out: std::fs::File,
    since: Instant,
    wins: HashMap<String, Acc>,
    changes: HashMap<String, u32>,
}

static SUMMARY: Mutex<Option<Summary>> = Mutex::new(None);

// prismshell (patch 53): start writing the once-a-second summary into a file (appended), or stop with None
pub fn summary_to(path: Option<&std::path::Path>) {
    let mut s = SUMMARY.lock().unwrap_or_else(PoisonError::into_inner);
    *s = path.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(|out| Summary {
        out,
        since: Instant::now(),
        wins: HashMap::new(),
        changes: HashMap::new(),
    });
    MODE.store(u8::from(s.is_some()), Ordering::Relaxed);
}

fn summary_on() -> bool {
    MODE.load(Ordering::Relaxed) == 1
}

thread_local! {
    // prismshell (patch 51): this frame's vello renders: how many drawn anew, their pixels, how many laid from last frame
    static VELLO: std::cell::Cell<(u32, u64, u32)> = const { std::cell::Cell::new((0, 0, 0)) };
}

thread_local! {
    // prismshell (patch 71): pixels this frame redrew (the boxes, or the whole window)
    static DAMAGE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

// prismshell (patch 71)
pub fn note_damage(pixels: u64) {
    if enabled() {
        DAMAGE.with(|d| d.set(Some(pixels)));
    }
}

// prismshell (patch 51): a vello scene this frame, drawn anew (with its pixels) or laid again from last frame
pub fn note_vello(pixels: u64, kept: bool) {
    if enabled() {
        VELLO.with(|v| {
            let (n, px, k) = v.get();
            v.set(if kept { (n, px, k + 1) } else { (n + 1, px + pixels, k) });
        });
    }
}

pub fn enabled() -> bool {
    *ENV || summary_on()
}

// prismshell (patch 53): a service woke the windows: printed per frame with AMANE_FRAMES, counted in the summary
pub fn note_change(name: &str) {
    if *ENV {
        eprintln!("change {name}");
    }
    if summary_on() {
        let mut s = SUMMARY.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(s) = s.as_mut() {
            *s.changes.entry(name.rsplit("::").next().unwrap_or(name).to_string()).or_default() += 1;
        }
    }
}

// when a frame's steps finished, from the redraw starting to the gpu taking the frame
pub struct Timing {
    pub started: Instant,
    pub viewed: Instant,
    pub drawn: Instant,
    pub presented: Instant,
}

/*
 * gap is the time since this window's last frame, so a drop shows as a
 * gap near 33 ms or more; view, draw and gpu are this frame's own steps
 */
pub fn log(name: &str, width: u32, height: u32, last: Option<Instant>, timing: &Timing, presented: bool) {
    if !enabled() {
        return;
    }

    let milliseconds = |from: Instant, to: Instant| to.duration_since(from).as_secs_f32() * 1000.0;
    let (view, draw, gpu) = (
        milliseconds(timing.started, timing.viewed),
        milliseconds(timing.viewed, timing.drawn),
        milliseconds(timing.drawn, timing.presented),
    );
    let (vn, vpx, vk) = VELLO.with(|v| v.replace((0, 0, 0)));
    let redrawn = DAMAGE.with(|d| d.take());

    if *ENV {
        let gap = match last {
            Some(last) => milliseconds(last, timing.started),
            None => 0.0,
        };
        eprintln!(
            "frame {name} {width}x{height} gap {gap:.1} view {view:.1} draw {draw:.1} gpu {gpu:.1}{}{}{}",
            // prismshell (patch 51): the same picture as on screen, not drawn
            if presented { "" } else { " same" },
            // prismshell (patch 51): vello scenes drawn anew (their kilopixels) and laid again
            if vn + vk == 0 { String::new() } else { format!(" vello {vn}/{}k kept {vk}", vpx / 1000) },
            // prismshell (patch 71): how much of the window this frame redrew
            match redrawn.filter(|_| presented) {
                Some(px) => format!(" redrawn {}%", px * 100 / (u64::from(width) * u64::from(height)).max(1)),
                None => String::new(),
            },
        );
    }

    if summary_on() {
        let mut s = SUMMARY.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(s) = s.as_mut() else { return };
        let a = s.wins.entry(name.to_string()).or_default();
        a.size = (width, height);
        a.frames += 1;
        a.same += u32::from(!presented);
        a.view += view;
        a.draw += draw;
        a.gpu += gpu;
        a.worst = a.worst.max(view + draw + gpu);
        a.vello += vn;
        a.vello_px += vpx;
        a.kept += vk;
        if presented && let Some(px) = redrawn {
            a.redrawn += px;
            a.whole += u64::from(width) * u64::from(height);
        }
        if s.since.elapsed().as_secs_f32() >= 1.0 {
            flush(s);
        }
    }
}

// one line per window and one for the services, then start the next second
fn flush(s: &mut Summary) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut names: Vec<&String> = s.wins.keys().collect();
    names.sort();
    for n in names {
        let a = &s.wins[n];
        let k = a.frames.max(1) as f32;
        let _ = writeln!(
            s.out,
            "{stamp} win {n} {}x{} fps {} same {} view {:.2} draw {:.2} gpu {:.2} worst {:.1} vello {} {}k kept {} redrawn {}%",
            a.size.0, a.size.1, a.frames, a.same, a.view / k, a.draw / k, a.gpu / k, a.worst, a.vello, a.vello_px / 1000, a.kept,
            if a.whole == 0 { 0 } else { a.redrawn * 100 / a.whole }
        );
    }
    if !s.changes.is_empty() {
        let mut c: Vec<(&String, &u32)> = s.changes.iter().collect();
        c.sort_by(|a, b| b.1.cmp(a.1));
        let line: Vec<String> = c.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let _ = writeln!(s.out, "{stamp} changes {}", line.join(" "));
    }
    s.wins.clear();
    s.changes.clear();
    s.since = Instant::now();
}
