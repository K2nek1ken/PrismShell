use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::services::worker;
use crate::{Argument, Bus, Service};

const BACKLIGHTS: &str = "/sys/class/backlight";

const LOGIND: &str = "org.freedesktop.login1";
const SESSION_PATH: &str = "/org/freedesktop/login1/session/auto";
const SESSION: &str = "org.freedesktop.login1.Session";

#[derive(Default)]
pub struct Brightness {
    // none on a desktop monitor without a backlight
    path: Option<PathBuf>,

    // 0 to 100
    percent: u8,
}

/*
 * polled, because the kernel doesn't announce a change to the
 * backlight file; half a second keeps brightness keys feeling live
 */
impl Service for Brightness {
    fn new() -> Self {
        let mut brightness = Self {
            path: find(),
            ..Self::default()
        };

        brightness.update();

        brightness
    }

    fn interval() -> Duration {
        Duration::from_millis(500)
    }

    fn update(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };

        let current = read(path, "brightness");
        let highest = read(path, "max_brightness");

        if highest == 0 {
            return false;
        }

        let before = self.percent;

        self.percent = (current * 100 / highest) as u8;

        self.percent != before
    }
}

impl Brightness {
    pub fn present(&self) -> bool {
        self.path.is_some()
    }

    pub fn percent(&self) -> u8 {
        self.percent
    }

    /*
     * the backlight file belongs to root, so logind writes it for us;
     * it allows that for whoever sits at the machine, with no password
     */
    pub fn set(percent: u8) {
        // prismshell: the slider shows the value at once, the backlight follows on its own lane
        {
            let mut b = Brightness::write();
            if b.path.is_some() && b.percent != percent {
                b.percent = percent;
            }
        }
        worker::latest("brightness", move || write_level(percent));
    }
}

/*
 * prismshell (patch 78): the brightness didn't move at all on neko's laptop (15 Dec: "stuck at 30 %"). Two things could stop
 * it silently: logind's "auto" session isn't the shell's when the shell runs outside the session's scope, and the first
 * backlight listed may be one the firmware ignores (acpi_video0 beside intel_backlight). Now every way is tried and checked:
 * logind for the session named in XDG_SESSION_ID, logind "auto", brightnessctl, writing the file; on every backlight there is,
 * the one in use first. The one that worked stays in use
 */
fn write_level(percent: u8) {
    let current = Brightness::read().path.clone();
    let mut candidates: Vec<PathBuf> = current.iter().cloned().collect();
    for e in fs::read_dir(BACKLIGHTS).into_iter().flatten().flatten() {
        let p = e.path();
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }

    // never 0, a black screen is hard to undo without seeing it
    let percent = u64::from(percent.clamp(1, 100));

    for path in candidates {
        let Some(name) = path.file_name().and_then(|name| name.to_str()).map(str::to_string) else {
            continue;
        };
        let highest = read(&path, "max_brightness");
        if highest == 0 {
            continue;
        }
        let level = (highest * percent / 100).max(1);
        if try_ways(&path, &name, level) {
            if current.as_ref() != Some(&path) {
                Brightness::write().path = Some(path);
            }
            break;
        }
    }

    Brightness::write().update();
}

fn landed(path: &Path, level: u64) -> bool {
    // the kernel takes the value at once, a moment's grace for slow firmware
    for _ in 0..4 {
        if read(path, "brightness").abs_diff(level) <= 1 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

fn try_ways(path: &Path, name: &str, level: u64) -> bool {
    let call = |session: &str| {
        let arguments = [Argument::from("backlight"), Argument::from(name), Argument::from(level as u32)];
        Bus::system().call(LOGIND, session, SESSION, "SetBrightness", &arguments);
    };
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        if !id.is_empty() {
            let reply = Bus::system().call(LOGIND, "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "GetSession", &[Argument::from(id.as_str())]);
            let obj = match &reply {
                crate::Value::List(v) => v.first().map(|x| x.text().to_string()).unwrap_or_default(),
                other => other.text().to_string(),
            };
            if obj.starts_with('/') {
                call(&obj);
                if landed(path, level) {
                    return true;
                }
            }
        }
    }
    call(SESSION_PATH);
    if landed(path, level) {
        return true;
    }
    let ok = std::process::Command::new("brightnessctl").args(["-q", "-d", name, "set", &level.to_string()])
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
    if ok && landed(path, level) {
        return true;
    }
    fs::write(path.join("brightness"), level.to_string()).is_ok() && landed(path, level)
}

// the first backlight the kernel lists, a laptop usually has exactly one
fn find() -> Option<PathBuf> {
    let mut entries = fs::read_dir(BACKLIGHTS).ok()?.flatten();

    let first = entries.next()?;

    Some(first.path())
}

fn read(folder: &Path, name: &str) -> u64 {
    let text = fs::read_to_string(folder.join(name)).unwrap_or_default();

    text.trim().parse().unwrap_or(0)
}
