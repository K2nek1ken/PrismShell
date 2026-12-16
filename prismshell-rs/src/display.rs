// экраны (неко, 15.11: сверка с KDE — «разрешение, частота, масштаб, поворот, расположение мониторов»). Что умеет монитор,
// говорит wlr-randr (протокол wlr-output-management, mango его держит); применяется правилом monitorrule в конфиге mango —
// mango перечитывает конфиг и применяет правила сразу, и они же переживают перезапуск. Как в KDE, смена режима сначала
// пробная: 15 секунд на «оставить», иначе прежнее правило возвращается само — если экран погас, ничего делать не нужно
// displays (neko, 15 Nov: compared with KDE, "resolution, refresh rate, scale, rotation, monitor arrangement"). What a monitor
// can do comes from wlr-randr (the wlr-output-management protocol, which mango supports); it's applied as a monitorrule in the
// mango config: mango rereads the config and applies the rules at once, and they survive a restart too. As in KDE, a mode change
// is a trial first: 15 seconds to "keep", otherwise the previous rule comes back by itself, so if the screen went dark there's
// nothing to do

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::sys;

pub const TRIAL: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub w: u32,
    pub h: u32,
    pub hz: f32,
    pub preferred: bool,
    pub current: bool,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub name: String,
    pub label: String,
    pub enabled: bool,
    pub modes: Vec<Mode>,
    pub x: i32,
    pub y: i32,
    pub transform: String,
    pub scale: f32,
    pub vrr: bool,
}

impl Output {
    pub fn current(&self) -> Option<&Mode> {
        self.modes.iter().find(|m| m.current).or_else(|| self.modes.iter().find(|m| m.preferred)).or(self.modes.first())
    }

    // размер на экране в логических точках (с поворотом и масштабом) / the size on screen in logical points (with rotation
    // and scale)
    pub fn logical(&self) -> (i32, i32) {
        let (w, h) = self.current().map(|m| (m.w, m.h)).unwrap_or((1920, 1080));
        let (w, h) = if matches!(self.transform.as_str(), "90" | "270" | "flipped-90" | "flipped-270") { (h, w) } else { (w, h) };
        ((w as f32 / self.scale.max(0.1)).round() as i32, (h as f32 / self.scale.max(0.1)).round() as i32)
    }

    // разрешения без повторов, от большего / resolutions without repeats, largest first
    pub fn sizes(&self) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for m in &self.modes {
            if !v.contains(&(m.w, m.h)) {
                v.push((m.w, m.h));
            }
        }
        v.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.0.cmp(&a.0)));
        v
    }

    // частоты для разрешения, от большей / refresh rates for a resolution, highest first
    pub fn rates(&self, w: u32, h: u32) -> Vec<f32> {
        let mut v: Vec<f32> = self.modes.iter().filter(|m| m.w == w && m.h == h).map(|m| m.hz).collect();
        v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        v
    }
}

// разбор вывода `wlr-randr --json` (0.4+; сейчас читается обычный вывод — он есть у всех версий)
// parsing `wlr-randr --json` output (0.4+; the plain output is read now, every version has it)
#[allow(dead_code)]
pub fn parse(json: &str) -> Vec<Output> {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    list.iter().map(|o| {
        let s = |k: &str| o[k].as_str().unwrap_or("").to_string();
        let modes = o["modes"].as_array().map(|ms| ms.iter().map(|m| Mode {
            w: m["width"].as_u64().unwrap_or(0) as u32,
            h: m["height"].as_u64().unwrap_or(0) as u32,
            hz: m["refresh"].as_f64().unwrap_or(0.0) as f32,
            preferred: m["preferred"].as_bool().unwrap_or(false),
            current: m["current"].as_bool().unwrap_or(false),
        }).filter(|m| m.w > 0 && m.h > 0).collect()).unwrap_or_default();
        let label = [s("make"), s("model")].iter().filter(|x| !x.is_empty() && *x != "Unknown").cloned().collect::<Vec<_>>().join(" ");
        Output {
            name: s("name"),
            label: if label.is_empty() { s("description") } else { label },
            enabled: o["enabled"].as_bool().unwrap_or(true),
            modes,
            x: o["position"]["x"].as_i64().unwrap_or(0) as i32,
            y: o["position"]["y"].as_i64().unwrap_or(0) as i32,
            transform: { let t = s("transform"); if t.is_empty() { String::from("normal") } else { t } },
            scale: o["scale"].as_f64().unwrap_or(1.0) as f32,
            vrr: o["adaptive_sync"].as_bool().unwrap_or(false),
        }
    }).filter(|o| !o.name.is_empty()).collect()
}

// разбор обычного вывода wlr-randr — он одинаков у старых и новых версий (--json появился только в 0.4)
// parsing plain wlr-randr output: it's the same in old and new versions (--json only came in 0.4)
//   eDP-1 "BOE 0x0A1C (eDP-1)"
//     Make: BOE
//     Enabled: yes
//     Modes:
//       1920x1080 px, 60.002998 Hz (preferred, current)
//     Position: 0,0
//     Transform: normal
//     Scale: 1.000000
//     Adaptive Sync: disabled
pub fn parse_text(text: &str) -> Vec<Output> {
    let mut list: Vec<Output> = Vec::new();
    let mut in_modes = false;
    let (mut make, mut model) = (String::new(), String::new());
    let finish = |list: &mut Vec<Output>, make: &str, model: &str| {
        if let Some(o) = list.last_mut() {
            let label = [make, model].iter().filter(|x| !x.is_empty() && **x != "(null)" && **x != "Unknown")
                .map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
            if !label.is_empty() {
                o.label = label;
            }
        }
    };
    for line in text.lines() {
        if !line.starts_with(' ') && !line.trim().is_empty() {
            finish(&mut list, &make, &model);
            make.clear();
            model.clear();
            in_modes = false;
            let name = line.split_whitespace().next().unwrap_or("").to_string();
            let desc = line.split_once('"').map(|(_, r)| r.trim_end_matches('"').to_string()).unwrap_or_default();
            list.push(Output { name, label: desc, enabled: true, modes: Vec::new(), x: 0, y: 0, transform: String::from("normal"), scale: 1.0, vrr: false });
            continue;
        }
        let Some(o) = list.last_mut() else { continue };
        let t = line.trim();
        if in_modes && t.contains(" px") {
            // «1920x1080 px, 60.002998 Hz (preferred, current)» / "1920x1080 px, 60.002998 Hz (preferred, current)"
            let (size, rest) = t.split_once(" px").unwrap_or((t, ""));
            let Some((w, h)) = size.split_once('x').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))) else { continue };
            let hz = rest.trim_start_matches(',').split_whitespace().next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(60.0);
            o.modes.push(Mode { w, h, hz, preferred: rest.contains("preferred"), current: rest.contains("current") });
            continue;
        }
        in_modes = false;
        let Some((k, v)) = t.split_once(':') else { continue };
        let v = v.trim();
        match k {
            "Make" => make = v.to_string(),
            "Model" => model = v.to_string(),
            "Enabled" => o.enabled = v == "yes",
            "Modes" => in_modes = true,
            "Position" => {
                if let Some((x, y)) = v.split_once(',') {
                    o.x = x.trim().parse().unwrap_or(0);
                    o.y = y.trim().parse().unwrap_or(0);
                }
            }
            "Transform" => o.transform = v.to_string(),
            "Scale" => o.scale = v.parse().unwrap_or(1.0),
            "Adaptive Sync" => o.vrr = v == "enabled",
            _ => {}
        }
    }
    finish(&mut list, &make, &model);
    list
}

static CACHE: Mutex<(Option<Instant>, Vec<Output>, bool)> = Mutex::new((None, Vec::new(), false));

// мониторы: из памяти, раз в 3 с переспрашиваем wlr-randr в фоне / the monitors: from memory, asking wlr-randr again in the
// background every 3 s
pub fn outputs() -> Vec<Output> {
    let mut c = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let stale = c.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3));
    if stale && !c.2 {
        c.2 = true;
        sys::bg(refresh);
    }
    c.1.clone()
}

pub fn refresh() {
    let o = sys::run(&["timeout", "3", "wlr-randr"]);
    let list = if o.ok { parse_text(&o.out) } else { Vec::new() };
    let mut c = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    c.0 = Some(Instant::now());
    c.1 = list;
    c.2 = false;
    drop(c);
    amane::request_frame();
}

pub fn has_randr() -> bool {
    sys::run(&["sh", "-c", "command -v wlr-randr"]).ok
}

// ─── правило / the rule ───

#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub w: u32,
    pub h: u32,
    pub hz: f32,
    pub scale: f32,
    pub transform: String,
    pub x: i32,
    pub y: i32,
    pub vrr: bool,
    pub enabled: bool,
}

impl Want {
    pub fn of(o: &Output) -> Want {
        let m = o.current();
        Want {
            w: m.map(|m| m.w).unwrap_or(1920),
            h: m.map(|m| m.h).unwrap_or(1080),
            hz: m.map(|m| m.hz).unwrap_or(60.0),
            scale: o.scale,
            transform: o.transform.clone(),
            x: o.x,
            y: o.y,
            vrr: o.vrr,
            enabled: o.enabled,
        }
    }
}

fn rr(transform: &str) -> u8 {
    match transform {
        "90" => 1,
        "180" => 2,
        "270" => 3,
        "flipped" => 4,
        "flipped-90" => 5,
        "flipped-180" => 6,
        "flipped-270" => 7,
        _ => 0,
    }
}

// строка monitorrule для mango / the monitorrule line for mango
pub fn rule_line(name: &str, w: &Want) -> String {
    if !w.enabled {
        return format!("monitorrule=name:{name},disable:1");
    }
    format!("monitorrule=name:{name},width:{},height:{},refresh:{:.3},scale:{},rr:{},x:{},y:{},vrr:{}",
        w.w, w.h, w.hz, trim_num(w.scale), rr(&w.transform), w.x, w.y, u8::from(w.vrr))
}

fn trim_num(v: f32) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}


// правило этого монитора в тексте конфига / this monitor's rule in the config text
fn rule_of(text: &str, name: &str) -> Option<String> {
    text.lines().find(|l| is_rule_for(l, name)).map(String::from)
}

fn is_rule_for(line: &str, name: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("monitorrule=") && t["monitorrule=".len()..].split(',').any(|kv| kv.trim() == format!("name:{name}"))
}

// поставить правило монитора вместо прежнего (или убрать, если None) / put the monitor's rule in place of the previous one (or
// remove it on None)
pub fn replace_rule(text: &str, name: &str, line: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut placed = false;
    for l in text.lines() {
        if is_rule_for(l, name) {
            if let (Some(new), false) = (line, placed) {
                out.push(new.to_string());
                placed = true;
            }
            continue;
        }
        out.push(l.to_string());
    }
    if let (Some(new), false) = (line, placed) {
        out.push(new.to_string());
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

fn write_rule(name: &str, line: Option<&str>) {
    let Some(text) = crate::mangodialect::read() else { return };
    let new = replace_rule(&text, name, line);
    if new != text && crate::mangodialect::save(&new).is_ok() {
        crate::mangoipc::run(&["dispatch", "reload_config"]);
    }
    sys::bg(|| {
        std::thread::sleep(Duration::from_millis(700));
        refresh();
    });
}

// ─── проба с откатом / the trial with a rollback ───

struct Trial {
    name: String,
    prev: Option<String>,
    until: Instant,
    turn: u64,
}

static PENDING: Mutex<Option<Trial>> = Mutex::new(None);
static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// применить; trial — режим/масштаб/поворот (с откатом), иначе (VRR, расположение) — сразу насовсем
// apply; trial means a mode/scale/rotation change (with a rollback), otherwise (VRR, the arrangement) for good at once
pub fn apply(name: &str, w: &Want, trial: bool) {
    let line = rule_line(name, w);
    let prev = crate::mangodialect::read().and_then(|t| rule_of(&t, name));
    if prev.as_deref() == Some(line.as_str()) {
        return;
    }
    if trial {
        let turn = TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let mut p = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // уже идёт проба этого монитора — откатываться к тому, что было до неё / a trial of this monitor is already running:
        // roll back to what came before it
        let prev = match p.take() {
            Some(old) if old.name == name => old.prev,
            _ => prev,
        };
        *p = Some(Trial { name: name.to_string(), prev, until: Instant::now() + TRIAL, turn });
        drop(p);
        sys::bg(move || {
            // счётчик в настройках тикает / the countdown in the settings ticks
            let start = Instant::now();
            while start.elapsed() < TRIAL {
                std::thread::sleep(Duration::from_millis(500));
                amane::request_frame();
                if PENDING.lock().map(|p| p.as_ref().is_none_or(|t| t.turn != turn)).unwrap_or(true) {
                    return;
                }
            }
            let back = {
                let mut p = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                match p.as_ref() {
                    Some(t) if t.turn == turn => p.take(),
                    _ => None,
                }
            };
            if let Some(t) = back {
                write_rule(&t.name, t.prev.as_deref());
                amane::request_frame();
            }
        });
    }
    let name = name.to_string();
    sys::bg(move || write_rule(&name, Some(&line)));
}

// идёт проба: монитор и сколько секунд осталось / a trial is running: the monitor and the seconds left
pub fn trial() -> Option<(String, u64)> {
    let p = PENDING.lock().ok()?;
    let t = p.as_ref()?;
    let left = t.until.saturating_duration_since(Instant::now());
    // зовут из вида: пока идёт проба, счётчик перерисовывается / called from the view: while the trial runs, the countdown redraws
    amane::request_frame();
    Some((t.name.clone(), left.as_secs() + 1))
}

pub fn keep() {
    if let Ok(mut p) = PENDING.lock() {
        *p = None;
    }
}

pub fn revert() {
    let t = PENDING.lock().ok().and_then(|mut p| p.take());
    if let Some(t) = t {
        sys::bg(move || write_rule(&t.name, t.prev.as_deref()));
    }
}

// поставить монитор name рядом с other: слева/справа/сверху/снизу / put monitor name next to other: left/right/above/below
pub fn place_next(o: &Output, other: &Output, side: &str) -> (i32, i32) {
    let (w, h) = o.logical();
    let (ow, oh) = other.logical();
    match side {
        "left" => (other.x - w, other.y),
        "above" => (other.x, other.y - h),
        "below" => (other.x, other.y + oh),
        _ => (other.x + ow, other.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[{"name":"eDP-1","description":"BOE 0x0A1C","make":"BOE","model":"0x0A1C","serial":"","enabled":true,
        "modes":[{"width":1920,"height":1080,"refresh":60.002,"preferred":true,"current":true},{"width":1920,"height":1080,"refresh":48.0,"preferred":false,"current":false},
        {"width":1280,"height":720,"refresh":60.0,"preferred":false,"current":false}],"position":{"x":0,"y":0},"transform":"normal","scale":1.25,"adaptive_sync":false}]"#;

    #[test]
    fn parses_wlr_randr() {
        let o = &parse(SAMPLE)[0];
        assert_eq!(o.name, "eDP-1");
        assert_eq!(o.label, "BOE 0x0A1C");
        assert_eq!(o.sizes(), vec![(1920, 1080), (1280, 720)]);
        assert_eq!(o.rates(1920, 1080).len(), 2);
        assert_eq!(o.logical(), (1536, 864));
    }

    #[test]
    fn parses_plain_text() {
        let text = "eDP-1 \"BOE 0x0A1C (eDP-1)\"\n  Make: BOE\n  Model: 0x0A1C\n  Serial: (null)\n  Enabled: yes\n  Modes:\n    1920x1080 px, 60.002998 Hz (preferred, current)\n    1920x1080 px, 48.001999 Hz\n    1280x720 px, 60.000000 Hz\n  Position: 0,0\n  Transform: normal\n  Scale: 1.250000\n  Adaptive Sync: disabled\nHDMI-A-1 \"x\"\n  Enabled: no\n  Modes:\n    2560x1440 px, 144.000000 Hz (preferred)\n  Position: 1536,0\n  Transform: 90\n  Scale: 1.000000\n  Adaptive Sync: enabled\n";
        let l = parse_text(text);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].label, "BOE 0x0A1C");
        assert_eq!(l[0].modes.len(), 3);
        assert!(l[0].current().is_some_and(|m| m.current && (m.hz - 60.003).abs() < 0.01));
        assert_eq!(l[0].logical(), (1536, 864));
        assert!(!l[1].enabled && l[1].vrr && l[1].x == 1536 && l[1].transform == "90");
        assert_eq!(l[1].logical(), (1440, 2560));
    }

    #[test]
    fn rules_replace_and_append() {
        let w = Want { w: 1920, h: 1080, hz: 60.0, scale: 1.25, transform: "90".into(), x: 0, y: 0, vrr: false, enabled: true };
        let line = rule_line("eDP-1", &w);
        assert_eq!(line, "monitorrule=name:eDP-1,width:1920,height:1080,refresh:60.000,scale:1.25,rr:1,x:0,y:0,vrr:0");
        let text = "a=1\nmonitorrule=name:eDP-1,scale:1\nmonitorrule=name:HDMI-A-1,scale:1\nb=2\n";
        let out = replace_rule(text, "eDP-1", Some(&line));
        assert_eq!(out, format!("a=1\n{line}\nmonitorrule=name:HDMI-A-1,scale:1\nb=2\n"));
        assert_eq!(replace_rule("a=1\n", "DP-1", Some("monitorrule=name:DP-1,disable:1")), "a=1\nmonitorrule=name:DP-1,disable:1\n");
        assert_eq!(replace_rule(&out, "eDP-1", None), "a=1\nmonitorrule=name:HDMI-A-1,scale:1\nb=2\n");
    }
}
