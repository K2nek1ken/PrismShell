// Эквалайзер на PipeWire без EasyEffects: свой маленький экземпляр PipeWire с модулем filter-chain (десять встроенных биквадов:
// полка снизу, восемь пиков, полка сверху) — это виртуальный выход «prismshell: эквалайзер». Включили — он становится выходом по
// умолчанию, а сам играет в настоящее устройство (target.object). Полосы двигаются на лету: pw-cli set-param … Props. Усиления,
// пресет и вкл/выкл — в настройках, после входа эквалайзер поднимается сам.
// An equaliser on PipeWire without EasyEffects: our own little PipeWire instance with the filter-chain module (ten built-in
// biquads: a low shelf, eight peaks, a high shelf) makes a virtual output "prismshell: equaliser". Switched on, it becomes the
// default output and plays into the real device itself (target.object). The bands move live: pw-cli set-param … Props. The
// gains, the preset and on/off live in the settings, and after login the equaliser comes up by itself.

use std::sync::atomic::Ordering;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use amane::{Center, Column, Pointer, Rectangle, Row, Widget, children};
use serde_json::json;

use crate::l10n::t;
use crate::sys::{self, bg};
use crate::theme::Theme;
use crate::ui::label;

pub const SINK: &str = "prismshell_eq_input";
pub const FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const MAX_DB: f32 = 12.0;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

pub const PRESETS: [(&str, &str, [f32; 10]); 6] = [
    ("flat", "ровно", [0.0; 10]),
    ("bass", "бас", [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("vocal", "голос", [-2.0, -1.5, -1.0, 0.5, 2.0, 3.0, 2.5, 1.0, 0.0, -1.0]),
    ("treble", "высокие", [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.5]),
    ("v", "ярко", [5.0, 4.0, 2.0, 0.0, -1.5, -1.5, 0.0, 2.0, 4.0, 5.0]),
    ("soft", "мягко", [1.0, 1.0, 0.5, 0.0, 0.0, -0.5, -1.5, -2.5, -3.5, -4.0]),
];

pub fn on() -> bool {
    crate::theme::setting_bool("eqOn", false)
}

pub fn gains() -> [f32; 10] {
    let mut g = [0.0; 10];
    if let Some(a) = crate::theme::setting_value("eqGains").and_then(|v| v.as_array().cloned()) {
        for (i, v) in a.iter().take(10).enumerate() {
            g[i] = (v.as_f64().unwrap_or(0.0) as f32).clamp(-MAX_DB, MAX_DB);
        }
    }
    g
}

pub fn preset() -> String {
    let g = gains();
    PRESETS.iter().find(|(_, _, p)| p.iter().zip(g.iter()).all(|(a, b)| (a - b).abs() < 0.01)).map(|(k, _, _)| k.to_string())
        .unwrap_or_else(|| String::from("custom"))
}

// настоящее устройство, в которое играет эквалайзер / the real device the equaliser plays into
pub fn target() -> String {
    crate::theme::setting_str("eqTarget", "")
}

pub fn freq_text(f: f32) -> String {
    if f >= 1000.0 { format!("{}{}", (f / 1000.0).round(), t("к")) } else { format!("{}", f.round()) }
}

fn conf_path() -> String {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
    format!("{dir}/prismshell-eq.conf")
}

fn conf(g: &[f32; 10], target: &str) -> String {
    let mut nodes = String::new();
    let mut links = String::new();
    for (i, f) in FREQS.iter().enumerate() {
        let label = match i { 0 => "bq_lowshelf", 9 => "bq_highshelf", _ => "bq_peaking" };
        let q = if i == 0 || i == 9 { 0.7 } else { 1.0 };
        nodes.push_str(&format!("          {{ type = builtin name = eq_band_{} label = {label} control = {{ \"Freq\" = {f:.1} \"Q\" = {q:.1} \"Gain\" = {:.1} }} }}\n", i + 1, g[i]));
        if i > 0 {
            links.push_str(&format!("          {{ output = \"eq_band_{i}:Out\" input = \"eq_band_{}:In\" }}\n", i + 1));
        }
    }
    let target = target.replace('"', "");
    format!(r#"# создано prismshell, правится из «Музыка → Звук» / made by prismshell, edited from "Music → Sound"
context.properties = {{ log.level = 0 }}
context.spa-libs = {{
    audio.convert.* = audioconvert/libspa-audioconvert
    support.*       = support/libspa-support
}}
context.modules = [
    {{ name = libpipewire-module-rt args = {{ }} flags = [ ifexists nofail ] }}
    {{ name = libpipewire-module-protocol-native }}
    {{ name = libpipewire-module-client-node }}
    {{ name = libpipewire-module-adapter }}
    {{ name = libpipewire-module-filter-chain
      args = {{
        node.description = "prismshell: эквалайзер"
        media.name       = "prismshell: эквалайзер"
        filter.graph = {{
          nodes = [
{nodes}          ]
          links = [
{links}          ]
        }}
        audio.channels = 2
        audio.position = [ FL FR ]
        capture.props = {{ node.name = "{SINK}" media.class = Audio/Sink }}
        playback.props = {{ node.name = "prismshell_eq_output" node.passive = true target.object = "{target}" }}
      }}
    }}
]
"#)
}

fn start_child(g: &[f32; 10], target: &str) {
    stop_child();
    if std::fs::write(conf_path(), conf(g, target)).is_err() {
        return;
    }
    if let Ok(c) = Command::new("pipewire").args(["-c", &conf_path()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        *CHILD.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
    }
}

fn stop_child() {
    if let Some(mut c) = CHILD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

// вкл/выкл / on/off
pub fn set_on(want: bool) {
    crate::theme::set_setting("eqOn", json!(want));
    if crate::audiofx::demo() || sys::demo_devices() {
        return;
    }
    bg(move || {
        if want {
            let cur = sys::run(&["pactl", "get-default-sink"]).out.trim().to_string();
            let tgt = if cur.is_empty() || cur == SINK { target() } else { cur };
            crate::theme::set_setting("eqTarget", json!(tgt));
            start_child(&gains(), &tgt);
            // дождаться, пока появится выход, и сделать его основным / wait for the output to appear and make it the default
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if sys::run(&["pactl", "list", "short", "sinks"]).out.contains(SINK) {
                    sys::run(&["pactl", "set-default-sink", SINK]);
                    break;
                }
            }
        } else {
            let tgt = target();
            if !tgt.is_empty() {
                sys::run(&["pactl", "set-default-sink", &tgt]);
            }
            stop_child();
        }
        crate::sound::reload();
    });
}

// после входа: был включён — поднять / after login: it was on, bring it up
pub fn restore() {
    if on() {
        set_on(true);
    }
}

// при выходе из шелла — вернуть звук на настоящее устройство / on the shell's exit: put the sound back on the real device
pub fn shutdown() {
    if CHILD.lock().map(|c| c.is_some()).unwrap_or(false) {
        let tgt = target();
        if !tgt.is_empty() {
            sys::run(&["pactl", "set-default-sink", &tgt]);
        }
        stop_child();
    }
}

// звук на другое устройство, пока эквалайзер включён: эквалайзер переезжает на него / the sound onto another device while the
// equaliser is on: the equaliser moves onto it
pub fn retarget(sink: &str) {
    crate::theme::set_setting("eqTarget", json!(sink));
    let s = sink.to_string();
    bg(move || {
        start_child(&gains(), &s);
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if sys::run(&["pactl", "list", "short", "sinks"]).out.contains(SINK) {
                sys::run(&["pactl", "set-default-sink", SINK]);
                break;
            }
        }
        crate::sound::reload();
    });
}

// номер узла эквалайзера у PipeWire (для set-param) / the equaliser node's PipeWire id (for set-param)
fn node_id() -> Option<String> {
    let o = sys::run(&["pw-cli", "ls", "Node"]).out;
    let mut id = None;
    for l in o.lines() {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix("id ") {
            id = rest.split(',').next().map(|x| x.trim().to_string());
        } else if l.contains("node.name") && l.contains(SINK) {
            return id;
        }
    }
    None
}

// новые усиления: в настройки и сразу в звук / new gains: into the settings and straight into the sound
pub fn set_gains(g: [f32; 10]) {
    crate::theme::set_setting("eqGains", json!(g.iter().map(|x| (x * 2.0).round() / 2.0).collect::<Vec<_>>()));
    if !on() || crate::audiofx::demo() || sys::demo_devices() {
        return;
    }
    // при перетаскивании полосы — только последние усиления и одна отправка за раз (раньше на каждый пиксель свой поток с
    // pw-cli и поиском узла) / while a band is dragged: only the latest gains and one send at a time (it used to be a thread
    // with pw-cli and a node lookup per pixel)
    *NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(g);
    if SENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    bg(|| loop {
        let next = NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let Some(g) = next else {
            SENDING.store(false, Ordering::Release);
            if NEXT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some() && !SENDING.swap(true, Ordering::AcqRel) {
                continue;
            }
            break;
        };
        let Some(id) = node_id() else { continue };
        let params: Vec<String> = g.iter().enumerate().map(|(i, v)| format!("\"eq_band_{}:Gain\" {v:.1}", i + 1)).collect();
        let props = format!("{{ params = [ {} ] }}", params.join(" "));
        let ok = sys::run(&["pw-cli", "set-param", &id, "Props", &props]).ok;
        // не вышло на лету — перезапуск с новыми усилениями (короткий щелчок лучше, чем молчаливое «ничего не поменялось»)
        // it didn't work live: a restart with the new gains (a short click beats a silent "nothing changed")
        if !ok {
            retarget(&target());
        }
    });
}

static NEXT: std::sync::Mutex<Option<[f32; 10]>> = std::sync::Mutex::new(None);
static SENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_gain(i: usize, v: f32) {
    let mut g = gains();
    if i < 10 {
        g[i] = v.clamp(-MAX_DB, MAX_DB);
    }
    set_gains(g);
}

pub fn set_preset(key: &str) {
    if let Some((_, _, g)) = PRESETS.iter().find(|(k, _, _)| *k == key) {
        set_gains(*g);
    }
}

// десять полос (неко, 13.11: «просто вертикальные полоски с точкой и отметкой середины»): тонкая линия, черта нуля посередине и
// точка-ручка; сверху — дБ, снизу — частота; interactive — точку можно тянуть
// ten bands (neko, 13 Nov: "just vertical strips with a dot and a mark for the middle"): a thin line, the zero tick in the
// middle and a dot handle; the dB on top, the frequency below; interactive: the dot can be dragged
pub fn bands(th: &Theme, w: f32, h: f32, interactive: bool) -> Rectangle {
    let g = gains();
    let lit = on();
    let n = FREQS.len() as f32;
    let bw = (w / n).floor();
    let top_h = 18.0;
    let bot_h = 18.0;
    let dot = (bw * 0.36).clamp(10.0, 16.0);
    let track_h = (h - top_h - bot_h - dot).max(30.0);
    let half = track_h / 2.0;
    let ink = if lit { th.accent.c() } else { th.text_dim.c() };
    let line_c = th.text_dim.a(0.35);
    let cols: Vec<Box<dyn Widget>> = FREQS.iter().enumerate().map(|(i, f)| {
        let v = g[i];
        let y = half - v / MAX_DB * half;
        let area_w = bw.min(44.0);
        let cx = area_w / 2.0;
        let layers: Vec<Box<dyn Widget>> = vec![
            // линия / the line
            Box::new(Rectangle::new().width(2.0).height(track_h).translate(cx - 1.0, dot / 2.0).radius(amane::Round).fill(line_c)),
            // ноль / the zero
            Box::new(Rectangle::new().width(12.0).height(2.0).translate(cx - 6.0, dot / 2.0 + half - 1.0).radius(amane::Round).fill(th.text_dim.a(0.7))),
            // точка / the dot
            Box::new(Rectangle::new().width(dot).height(dot).translate(cx - dot / 2.0, y).radius(amane::Round).fill(ink)),
        ];
        let mut track = Rectangle::new().width(area_w).height(track_h + dot).child(amane::Stack::new(layers));
        if interactive {
            track = track.cursor(Pointer).on_drag(move |p| {
                let v = ((half - (p.y - dot / 2.0)) / half * MAX_DB).clamp(-MAX_DB, MAX_DB);
                let v = (v * 2.0).round() / 2.0;
                if (v - gains()[i]).abs() >= 0.5 {
                    set_gain(i, v);
                }
            });
        }
        let db = if v.abs() < 0.05 { "0".to_string() } else { format!("{:+}", (v * 2.0).round() / 2.0) };
        Box::new(Column::new(children![
            Rectangle::new().width(bw).height(top_h).align_child(Center, Center).child(label(db, 11.0, if v.abs() < 0.05 { th.text_dim.c() } else { th.text.c() })),
            Rectangle::new().width(bw).height(track_h + dot).align_child(Center, amane::Align::Start).child(track),
            Rectangle::new().width(bw).height(bot_h).align_child(Center, Center).child(label(freq_text(*f), 11.0, th.text_dim.c())),
        ])) as Box<dyn Widget>
    }).collect();
    Rectangle::new().width(w).height(h).child(Row::new(cols))
}

#[cfg(test)]
mod tests {
    use super::*;

    // конфиг: десять полос цепочкой, полки по краям, цель — переданное устройство / the config: ten bands chained, shelves at
    // the ends, the target is the given device
    #[test]
    fn conf_chains_ten_bands() {
        let c = conf(&[1.0; 10], "alsa_output.test");
        assert_eq!(c.matches("type = builtin").count(), 10);
        assert_eq!(c.matches("output = \"eq_band_").count(), 9);
        assert!(c.contains("label = bq_lowshelf") && c.contains("label = bq_highshelf"));
        assert!(c.contains("target.object = \"alsa_output.test\""));
        assert!(c.contains(&format!("node.name = \"{SINK}\"")));
    }

    #[test]
    fn presets_stay_in_range() {
        for (_, _, g) in PRESETS {
            assert!(g.iter().all(|v| v.abs() <= MAX_DB));
        }
    }
}
