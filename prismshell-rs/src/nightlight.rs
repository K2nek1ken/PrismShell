// ночной свет (неко, 15.11: сверка с KDE). Тёплый экран ведёт wlsunset (или gammastep) через wlr-gamma-control — mango его
// держит. Шелл только следит, чтобы работал ровно один такой процесс с нужными параметрами: по закату и рассвету в месте
// погоды, по своему расписанию или всё время. Поменял настройку — процесс перезапускается с новыми
// night light (neko, 15 Nov: compared with KDE). The warm screen is run by wlsunset (or gammastep) through wlr-gamma-control,
// which mango supports. The shell only makes sure exactly one such process runs with the right arguments: by sunset and sunrise
// at the weather's place, on its own schedule, or all the time. Change a setting and the process restarts with the new ones

use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use crate::theme::Theme;

static RUNNING: Mutex<Option<(Vec<String>, Child)>> = Mutex::new(None);

pub fn tool() -> Option<&'static str> {
    ["wlsunset", "gammastep"].into_iter().find(|t| crate::sys::run(&["sh", "-c", &format!("command -v {t}")]).ok)
}

fn hhmm(s: &str, def: &str) -> String {
    let ok = s.len() == 5 && s.as_bytes()[2] == b':' && s[..2].parse::<u8>().is_ok_and(|h| h < 24) && s[3..].parse::<u8>().is_ok_and(|m| m < 60);
    if ok { s.to_string() } else { def.to_string() }
}

// нужная команда; None — ночной свет выключен / the command wanted; None means night light is off
pub fn wanted(th: &Theme, tool: &str, coords: (f64, f64)) -> Option<Vec<String>> {
    if !th.b("nightLight", false) {
        return None;
    }
    let temp = (th.n("nightTemp", 4000.0) as i64).clamp(1500, 6400);
    let mode = { let m = th.s("nightMode"); if m.is_empty() { String::from("sun") } else { m } };
    let from = hhmm(&th.s("nightFrom"), "21:00");
    let to = hhmm(&th.s("nightTo"), "07:00");
    let mut a: Vec<String> = vec![tool.to_string()];
    if tool == "wlsunset" {
        // всё время: дневная температура на градус выше ночной — разницы не видно / all the time: the day temperature a degree
        // above the night one, no visible difference
        let high = if mode == "always" { temp + 1 } else { 6500 };
        a.extend(["-t".into(), temp.to_string(), "-T".into(), high.to_string()]);
        match mode.as_str() {
            "time" => a.extend(["-S".into(), to, "-s".into(), from]),
            "always" => a.extend(["-S".into(), "00:00".into(), "-s".into(), "00:01".into()]),
            _ => a.extend(["-l".into(), format!("{:.2}", coords.0), "-L".into(), format!("{:.2}", coords.1)]),
        }
    } else {
        // gammastep: -O — сразу и всё время; иначе расписание dawn/dusk или место / -O: now and always; otherwise a dawn/dusk
        // schedule or the place
        match mode.as_str() {
            "always" => a.extend(["-O".into(), temp.to_string()]),
            "time" => {}
            _ => a.extend(["-t".into(), format!("6500:{temp}"), "-l".into(), format!("{:.2}:{:.2}", coords.0, coords.1)]),
        }
        if mode == "time" {
            // у gammastep расписание задаётся только в конфиге — пишем свой / gammastep takes a schedule only from a config: write ours
            let cfg = format!("{}/.cache/prismshell/gammastep.ini", std::env::var("HOME").unwrap_or_default());
            let _ = std::fs::write(&cfg, format!("[general]\ntemp-day=6500\ntemp-night={temp}\ndawn-time={to}\ndusk-time={from}\n"));
            a = vec![tool.to_string(), "-c".into(), cfg];
        }
    }
    Some(a)
}

fn sync() {
    let th = <Theme as amane::Service>::read();
    let on = th.b("nightLight", false);
    let want = if on { tool().and_then(|t| wanted(&th, t, crate::weather::coords())) } else { None };
    drop(th);
    let mut r = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // процесс умер сам — забыть / the process died by itself: forget it
    if let Some((_, child)) = r.as_mut() {
        if child.try_wait().ok().flatten().is_some() {
            *r = None;
        }
    }
    let same = match (&*r, &want) {
        (Some((args, _)), Some(w)) => args == w,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    if let Some((_, mut child)) = r.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if let Some(w) = want {
        // чужой экземпляр (запущенный руками или автозапуском) мешал бы — гасим / someone else's instance (started by hand or
        // autostart) would fight ours: stop it
        crate::sys::run(&["pkill", "-x", &w[0]]);
        if let Ok(child) = Command::new(&w[0]).args(&w[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            *r = Some((w, child));
        }
    }
}

pub fn start() {
    std::thread::spawn(|| loop {
        sync();
        std::thread::sleep(Duration::from_secs(2));
    });
}

#[cfg(test)]
mod tests {
    use super::hhmm;

    #[test]
    fn times_are_checked() {
        assert_eq!(hhmm("21:30", "x"), "21:30");
        assert_eq!(hhmm("25:00", "21:00"), "21:00");
        assert_eq!(hhmm("9:00", "21:00"), "21:00");
    }
}
