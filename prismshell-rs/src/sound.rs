// устройства звука и приложения через pactl (работает и с PipeWire через pipewire-pulse) — как Audio.qml в старом шелле:
// выходы, входы, что сейчас играет, громкость каждого. Общая громкость и «без звука» — сервис Audio Аманэ, тут — остальное.
// Обновляется по событиям `pactl subscribe` (и на всякий случай раз в 5 с)
// audio devices and apps via pactl (works with PipeWire too, through pipewire-pulse), like Audio.qml in the old shell:
// outputs, inputs, what's playing, each one's volume. The master volume and mute are Amane's Audio service; the rest is here.
// Refreshed on `pactl subscribe` events (and every 5 s just in case)

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use amane::Service;
use serde_json::Value;

use crate::sys::{self, bg};

#[derive(Clone, Debug, PartialEq)]
pub struct Dev {
    pub name: String,
    pub label: String,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub index: u32,
    pub label: String,
    pub icon: String,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Default)]
pub struct Sound {
    pub sinks: Vec<Dev>,
    pub sources: Vec<Dev>,
    pub streams: Vec<Stream>,
    pub default_sink: String,
    pub default_source: String,
    next: Option<Instant>,
    watching: bool,
}

static DIRTY: AtomicBool = AtomicBool::new(true);

impl Service for Sound {
    fn new() -> Self {
        // выдуманные устройства для показа (sys::demo_devices) / made-up devices for a demo (sys::demo_devices)
        if sys::demo_devices() {
            let d = |name: &str, label: &str, volume: u8, muted: bool| Dev { name: name.into(), label: label.into(), volume, muted };
            let s = |index: u32, label: &str, icon: &str, volume: u8| Stream { index, label: label.into(), icon: icon.into(), volume, muted: false };
            return Sound {
                sinks: vec![d("demo.speakers", "Динамики", 64, false), d("demo.headset", "Наушники", 40, false)],
                sources: vec![d("demo.mic", "Микрофон", 80, false)],
                streams: vec![s(1, "Firefox", "firefox", 100), s(2, "mpv", "mpv", 70)],
                default_sink: "demo.speakers".into(),
                default_source: "demo.mic".into(),
                next: Some(sys::far_future()),
                watching: true,
            };
        }
        Sound::default()
    }

    fn interval() -> Duration {
        Duration::from_millis(300)
    }

    fn update(&mut self) -> bool {
        if !self.watching {
            self.watching = true;
            bg(watch);
        }
        let now = Instant::now();
        let due = self.next.map(|n| now >= n).unwrap_or(true);
        if DIRTY.swap(false, Ordering::Relaxed) || due {
            // изменения приносит «pactl subscribe»; опрос — лишь подстраховка, раз в полминуты (было 5 с: пять pactl каждые
            // 5 секунд всё время) / changes come from "pactl subscribe"; polling is only a safety net, every half a minute
            // (it was 5 s: five pactl calls every 5 seconds all the time)
            self.next = Some(now + Duration::from_secs(30));
            static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            sys::bg_once(&BUSY, load);
        }
        false
    }
}

// каждое событие звука — пометка «перечитать»; pactl упал — перезапустим через 3 с
// every audio event marks "reread"; if pactl dies, restart it after 3 s
fn watch() {
    loop {
        if let Ok(mut child) = Command::new("pactl").arg("subscribe").stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            if let Some(out) = child.stdout.take() {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if line.contains("sink") || line.contains("source") || line.contains("server") {
                        DIRTY.store(true, Ordering::Relaxed);
                    }
                }
            }
            let _ = child.wait();
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

fn percent(v: &Value) -> u8 {
    // громкость — по первому каналу / volume from the first channel
    v["volume"].as_object()
        .and_then(|m| m.values().next())
        .and_then(|c| c["value_percent"].as_str())
        .and_then(|s| s.trim_end_matches('%').parse::<u32>().ok())
        .unwrap_or(0)
        .min(150) as u8
}

fn list(kind: &str) -> Vec<Value> {
    let o = sys::run(&["pactl", "-f", "json", "list", kind]);
    serde_json::from_str::<Value>(&o.out).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn dev(v: &Value) -> Dev {
    let name = v["name"].as_str().unwrap_or("").to_string();
    let label = v["description"].as_str().filter(|s| !s.is_empty()).unwrap_or(&name).to_string();
    Dev { name, label, volume: percent(v), muted: v["mute"].as_bool().unwrap_or(false) }
}

pub fn reload() {
    load();
}

fn load() {
    if sys::demo_devices() {
        return;
    }
    // выход эквалайзера — не отдельное устройство: его прячем, а «основным» показываем то, куда он играет
    // the equaliser's output isn't a device of its own: it's hidden, and what it plays into shows as the default
    let sinks: Vec<Dev> = list("sinks").iter().map(dev).filter(|d| d.name != crate::eq::SINK).collect();
    // «монитор» выхода — не микрофон, его не показываем / an output's "monitor" isn't a microphone, so it's not shown
    let sources: Vec<Dev> = list("sources").iter()
        .filter(|v| v["monitor_of_sink"].is_null() || v["monitor_of_sink"].as_str() == Some("n/a"))
        .filter(|v| !v["name"].as_str().unwrap_or("").ends_with(".monitor"))
        .map(dev)
        .collect();
    let streams: Vec<Stream> = list("sink-inputs").iter().map(|v| {
        let p = &v["properties"];
        let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
        let label = [s("application.name"), s("media.name"), s("application.process.binary")]
            .into_iter().find(|x| !x.is_empty()).unwrap_or_else(|| String::from("?"));
        let icon = [s("application.icon_name"), s("application.process.binary")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
        Stream {
            index: v["index"].as_u64().unwrap_or(0) as u32,
            label,
            icon,
            volume: percent(v),
            muted: v["mute"].as_bool().unwrap_or(false),
        }
    }).collect();
    // что сейчас держит ползунок, перечитывание не перебивает / what a slider holds right now, a reread doesn't override
    let (mut sinks, mut sources, mut streams) = (sinks, sources, streams);
    for d in &mut sinks {
        if let Some(v) = held(&format!("sink:{}", d.name)) { d.volume = v; }
    }
    for d in &mut sources {
        if let Some(v) = held(&format!("src:{}", d.name)) { d.volume = v; }
    }
    for st in &mut streams {
        if let Some(v) = held(&format!("in:{}", st.index)) { st.volume = v; }
    }
    let mut default_sink = sys::run(&["pactl", "get-default-sink"]).out.trim().to_string();
    if default_sink == crate::eq::SINK {
        default_sink = crate::eq::target();
    }
    let default_source = sys::run(&["pactl", "get-default-source"]).out.trim().to_string();
    let mut s = Sound::write();
    if s.sinks == sinks && s.sources == sources && s.streams == streams && s.default_sink == default_sink && s.default_source == default_source {
        s.quiet();
        return;
    }
    s.sinks = sinks;
    s.sources = sources;
    s.streams = streams;
    s.default_sink = default_sink;
    s.default_source = default_source;
}

// ── ползунки: ведут значение сами, в pactl шлют только последнее (неко, 15.12: «при кручении ползунков приложений весь
// менеджер перерисовывается») — раньше каждый пиксель перетаскивания запускал pactl и полное перечитывание (ещё пять pactl),
// десятки процессов за секунду, а ползунок отскакивал к старому значению, пока перечитывание не догонит
// ── sliders: they keep their value themselves and send pactl only the latest (neko, 15 Dec: "turning the app sliders redraws
// the whole manager"): every pixel of a drag used to start pactl and a full reread (five more pactl calls), dozens of processes a
// second, and the slider jumped back to the old value until the reread caught up

// что держит ползунок: ключ → (значение, когда тронут); перечитывание его не перебивает, пока свежо
// what a slider holds: key → (value, when touched); a reread doesn't override it while it's fresh
static HELD: std::sync::Mutex<Vec<(String, u8, Instant)>> = std::sync::Mutex::new(Vec::new());
// последняя команда по ключу, ещё не отправленная / the latest command per key, not yet sent
static QUEUE: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());
static SENDING: AtomicBool = AtomicBool::new(false);
const HOLD: Duration = Duration::from_millis(900);

fn held(key: &str) -> Option<u8> {
    let now = Instant::now();
    let mut h = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    h.retain(|(_, _, t)| now.duration_since(*t) < HOLD);
    h.iter().find(|(k, _, _)| k == key).map(|(_, v, _)| *v)
}

// значение ползунка: сразу в состояние (один пересчёт), команду — в очередь последних; одна нить шлёт их по одной
// a slider's value: into the state at once (one redraw), the command into the queue of latest ones; one thread sends them one by one
fn knob(key: String, v: u8, args: Vec<String>, apply: impl FnOnce(&mut Sound)) {
    {
        let mut h = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        h.retain(|(k, _, _)| *k != key);
        h.push((key.clone(), v, Instant::now()));
    }
    apply(&mut Sound::write());
    if sys::demo_devices() {
        return;
    }
    {
        let mut q = QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        q.retain(|(k, _)| *k != key);
        q.push((key, args));
    }
    if SENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    bg(|| loop {
        let next = QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop();
        let Some((_, args)) = next else {
            // флаг снят, но команда могла прийти между pop и снятием — тогда берём её сами
            // the flag is down, but a command may have come between the pop and lowering it: then take it ourselves
            SENDING.store(false, Ordering::Release);
            let more = !QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty();
            if more && !SENDING.swap(true, Ordering::AcqRel) {
                continue;
            }
            break;
        };
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        sys::run(&refs);
    });
    // свежее состояние подтянет «pactl subscribe» (одно перечитывание после серии) / pactl subscribe brings the fresh state
    // (one reread after the series)
}

fn run_then_reload(args: Vec<String>) {
    bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        sys::run(&refs);
        load();
    });
}

pub fn use_sink(name: &str) {
    // эквалайзер включён — он переезжает на новое устройство, а основным остаётся сам / with the equaliser on, it moves onto
    // the new device and stays the default itself
    if crate::eq::on() && name != crate::eq::SINK {
        crate::eq::retarget(name);
        return;
    }
    run_then_reload(vec!["pactl".into(), "set-default-sink".into(), name.into()]);
}

pub fn use_source(name: &str) {
    run_then_reload(vec!["pactl".into(), "set-default-source".into(), name.into()]);
}

pub fn toggle_source_mute(name: &str) {
    run_then_reload(vec!["pactl".into(), "set-source-mute".into(), name.into(), "toggle".into()]);
}


pub fn set_source_volume(name: &str, v: u8) {
    let n = name.to_string();
    knob(format!("src:{name}"), v, vec!["pactl".into(), "set-source-volume".into(), name.into(), format!("{v}%")], move |s| {
        if let Some(d) = s.sources.iter_mut().find(|d| d.name == n) {
            d.volume = v;
        }
    });
}

pub fn set_stream_volume(index: u32, v: u8) {
    knob(format!("in:{index}"), v, vec!["pactl".into(), "set-sink-input-volume".into(), index.to_string(), format!("{v}%")], move |s| {
        if let Some(st) = s.streams.iter_mut().find(|st| st.index == index) {
            st.volume = v;
        }
    });
}

pub fn toggle_stream_mute(index: u32) {
    run_then_reload(vec!["pactl".into(), "set-sink-input-mute".into(), index.to_string(), "toggle".into()]);
}

pub fn sink_label(s: &Sound) -> String {
    s.sinks.iter().find(|d| d.name == s.default_sink).map(|d| d.label.clone()).unwrap_or_default()
}

// приложение — на другой выход / an app onto another output
pub fn move_stream(index: u32, sink: &str) {
    run_then_reload(vec!["pactl".into(), "move-sink-input".into(), index.to_string(), sink.into()]);
}

pub fn set_sink_volume(name: &str, v: u8) {
    // с балансом из «Музыки» → «Звук»: иначе любой ползунок громкости сбрасывал бы его в середину / with the balance from
    // "Music" → "Sound": otherwise any volume slider would reset it to the middle
    let n = name.to_string();
    knob(format!("sink:{name}"), v, crate::audiofx::volume_args(name, v), move |s| {
        if let Some(d) = s.sinks.iter_mut().find(|d| d.name == n) {
            d.volume = v;
        }
    });
}
