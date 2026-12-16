// замер (неко, 19.11: «нужно создать как минимум замер процессов и подпроцессов, их жор, фпс и подобное, чтобы я мог
// попользоваться ноутом минут десять и скинуть, что произошло»). `prismshell ipc perf [минуты]` (по умолчанию 10) — шелл
// раз в 2 с записывает:
//   • процессор: всего и по процессам (топ), потоки самого шелла по именам (sys::bg и службы Аманэ названы);
//   • память шелла и mango (RSS) — видно, если она растёт;
//   • видеокарта Intel: занятость по счётчику простоя rc6 (без root), частота; батарея: мощность (Вт); температура;
//   • кадры: раз в секунду строка на каждое окно — сколько кадров, сколько пропущено как одинаковые, время шагов, vello,
//     и какие службы будили окна (amane::timing).
// В конце — сводка сверху файла-отчёта ~/prismshell-perf-<время>.txt (сырые строки ниже) и уведомление с путём. Повторный
// вызов во время замера — остановить раньше
// the profiler (neko, 19 Nov: "at least a measurement of processes and subprocesses, their appetite, fps and the like, so I
// can use the laptop for ten minutes and send what happened"). `prismshell ipc perf [minutes]` (10 by default): every 2 s the
// shell records the processor (total, top processes, the shell's own threads by name), the shell's and mango's memory, the Intel
// GPU's busy share from the rc6 idle counter (no root) and frequency, the battery's power draw, the temperature, and once a
// second a line per window with frames, skipped identical ones, step times, vello work and the services that woke it. At the
// end a summary goes at the top of ~/prismshell-perf-<time>.txt (raw lines below) and a notification gives the path. Calling it
// again during a run stops it early

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// prismshell (19.11): замер — отдельный процесс (`prismshell perf-run`), а не поток шелла: неко дважды запускал его, и оба раза
// шелл умирал и поднимался заново, унося замер с собой. Теперь сборщик переживает шелл и записывает саму смерть (перезапуски,
// память перед ней, новые строки журнала падений), а поднявшийся шелл по метке сам снова включает строки кадров
// the profiler is its own process (`prismshell perf-run`), not a shell thread: neko started it twice, and both times the shell died
// and came back up, taking the run with it. Now the collector outlives the shell and records the death itself (restarts, the
// memory before it, new crash log lines), and a shell that comes back up turns the frame lines on again from the marker
static STOP: AtomicBool = AtomicBool::new(false);

fn cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell")
}

// метка идущего замера: «конец (unix-секунды) <путь строк кадров>» / the running run's marker: "end (unix seconds) <frame lines path>"
fn marker() -> PathBuf {
    cache_dir().join("perf-running")
}

fn stop_file() -> PathBuf {
    cache_dir().join("perf-stop")
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn pid_file() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"))).join("prismshell.pid")
}

// шелл (ребёнок сторожа) — пишет свой номер и, если замер идёт, снова включает строки кадров
// the shell (the guard's child) writes its pid and, if a run is going, turns the frame lines back on
pub fn on_start() {
    let _ = std::fs::write(pid_file(), std::process::id().to_string());
    let m = read(marker());
    let mut it = m.trim().splitn(2, ' ');
    let (Some(end), Some(frames)) = (it.next().and_then(|v| v.parse::<u64>().ok()), it.next()) else { return };
    let now = unix_now();
    if end <= now {
        return;
    }
    let frames = PathBuf::from(frames);
    amane::timing::summary_to(Some(&frames));
    crate::sys::bg(move || {
        std::thread::sleep(Duration::from_secs(end - now + 2));
        amane::timing::summary_to(None);
    });
}

fn shell_pid() -> Option<u32> {
    read(pid_file()).trim().parse().ok().filter(|p| Path::new(&format!("/proc/{p}")).exists())
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

// (utime+stime в тиках, имя) из /proc/<pid>/stat / (utime+stime in ticks, name) from /proc/<pid>/stat
fn stat_of(path: &Path) -> Option<(u64, String)> {
    let s = read(path);
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let name = s[open + 1..close].to_string();
    let rest: Vec<&str> = s[close + 2..].split_whitespace().collect();
    let ut: u64 = rest.get(11)?.parse().ok()?;
    let st: u64 = rest.get(12)?.parse().ok()?;
    Some((ut + st, name))
}

fn total_ticks() -> u64 {
    read("/proc/stat").lines().next().map(|l| l.split_whitespace().skip(1).filter_map(|v| v.parse::<u64>().ok()).sum()).unwrap_or(0)
}

fn rss_kb(pid: u32) -> u64 {
    read(format!("/proc/{pid}/status")).lines().find_map(|l| l.strip_prefix("VmRSS:").and_then(|v| v.split_whitespace().next()?.parse().ok())).unwrap_or(0)
}

fn pid_of(name: &str) -> Option<u32> {
    std::fs::read_dir("/proc").ok()?.flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .find(|pid| read(format!("/proc/{pid}/comm")).trim() == name)
}

// счётчик простоя видеокарты Intel (мс в rc6) и частота / the Intel GPU's idle counter (ms in rc6) and frequency
fn gpu_idle_ms() -> Option<u64> {
    let globs = ["/sys/class/drm/card0/gt/gt0/rc6_residency_ms", "/sys/class/drm/card1/gt/gt0/rc6_residency_ms",
                 "/sys/class/drm/card0/power/rc6_residency_ms", "/sys/class/drm/card1/power/rc6_residency_ms",
                 "/sys/class/drm/card0/device/tile0/gt0/gtidle/idle_residency_ms", "/sys/class/drm/card1/device/tile0/gt0/gtidle/idle_residency_ms"];
    globs.iter().find_map(|p| read(p).trim().parse().ok())
}

fn gpu_mhz() -> Option<u64> {
    ["/sys/class/drm/card0/gt_act_freq_mhz", "/sys/class/drm/card1/gt_act_freq_mhz", "/sys/class/drm/card0/gt/gt0/rps_act_freq_mhz", "/sys/class/drm/card1/gt/gt0/rps_act_freq_mhz"]
        .iter().find_map(|p| read(p).trim().parse().ok())
}

fn battery_w() -> Option<f32> {
    for e in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = e.path();
        if !read(p.join("type")).trim().eq_ignore_ascii_case("battery") {
            continue;
        }
        if let Ok(uw) = read(p.join("power_now")).trim().parse::<f32>() {
            return Some(uw / 1e6);
        }
        let (ua, uv) = (read(p.join("current_now")).trim().parse::<f32>().ok()?, read(p.join("voltage_now")).trim().parse::<f32>().ok()?);
        return Some(ua * uv / 1e12);
    }
    None
}

fn temp_c() -> Option<f32> {
    let mut best: Option<f32> = None;
    for e in std::fs::read_dir("/sys/class/thermal").ok()?.flatten() {
        let ty = read(e.path().join("type"));
        if ty.contains("x86_pkg_temp") || ty.contains("cpu") || ty.contains("acpitz") {
            if let Ok(m) = read(e.path().join("temp")).trim().parse::<f32>() {
                best = Some(best.map_or(m / 1000.0, |b: f32| b.max(m / 1000.0)));
            }
        }
    }
    best
}

fn cpus() -> f32 {
    std::thread::available_parallelism().map(|n| n.get() as f32).unwrap_or(1.0)
}

// начать замер на `minutes` минут (или остановить идущий) / start a run for `minutes` minutes (or stop the running one)
pub fn toggle(minutes: u64) -> String {
    let m = read(marker());
    if m.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()).is_some_and(|end| end > unix_now()) {
        let _ = std::fs::write(stop_file(), "");
        amane::timing::summary_to(None);
        return String::from("stopping");
    }
    let _ = std::fs::remove_file(stop_file());
    let home = std::env::var("HOME").unwrap_or_default();
    let stamp = crate::sys::run(&["date", "+%Y%m%d-%H%M"]).out.trim().to_string();
    let report = PathBuf::from(&home).join(format!("prismshell-perf-{stamp}.txt"));
    let frames = PathBuf::from(&home).join(format!(".cache/prismshell/perf-frames-{stamp}.txt"));
    let _ = std::fs::create_dir_all(PathBuf::from(&home).join(".cache/prismshell"));
    let minutes = minutes.clamp(1, 120);
    let _ = std::fs::write(marker(), format!("{} {}", unix_now() + minutes * 60, frames.to_string_lossy()));
    amane::timing::summary_to(Some(&frames));
    // сборщик — отдельным процессом в своём сеансе: смерть шелла его не задевает / the collector as its own process in its own
    // session: the shell dying doesn't touch it
    let exe = crate::guard::exe();
    let _ = std::process::Command::new("setsid")
        .arg(exe).arg("perf-run").arg(minutes.to_string()).arg(&report).arg(&frames).arg(crate::l10n::t("Замер готов"))
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn();
    crate::toast::show("counter", crate::l10n::t("замер пошёл — пользуйся как обычно"), Duration::from_secs(3));
    report.to_string_lossy().into_owned()
}

// `prismshell perf-run <минуты> <отчёт> <строки кадров> <заголовок уведомления>` — сам сборщик / the collector itself
pub fn run_detached(args: &[String]) -> i32 {
    let minutes = args.first().and_then(|v| v.parse().ok()).unwrap_or(10u64);
    let (Some(report), Some(frames)) = (args.get(1), args.get(2)) else { return 2 };
    let title = args.get(3).cloned().unwrap_or_else(|| String::from("Profile ready"));
    let text = record(minutes, Path::new(frames));
    let _ = std::fs::write(report, text);
    let _ = std::fs::remove_file(frames);
    let _ = std::fs::remove_file(marker());
    let _ = std::fs::remove_file(stop_file());
    let _ = std::process::Command::new("notify-send").args(["-a", "PrismShell", "-i", "utilities-system-monitor", &title, report]).status();
    0
}

#[derive(Default)]
struct Win {
    secs: u32,
    frames: u64,
    same: u64,
    gpu_ms: f64,
    view_ms: f64,
    vello: u64,
    worst: f32,
    size: String,
}

fn record(minutes: u64, frames_file: &Path) -> String {
    let mut me = shell_pid().unwrap_or(0);
    let mut restarts: Vec<String> = Vec::new();
    let crash = crate::guard::crash_log();
    let crash_from = std::fs::metadata(&crash).map(|m| m.len()).unwrap_or(0);
    let mut last_rss = 0u64;
    let mango = pid_of("mango");
    let ncpu = cpus();
    let mut raw = String::new();
    let mut prev_total = total_ticks();
    let mut prev_proc: HashMap<u32, u64> = HashMap::new();
    let mut prev_thr: HashMap<u32, u64> = HashMap::new();
    let mut prev_gpu = gpu_idle_ms();
    let mut prev_t = Instant::now();
    // накопители для сводки / accumulators for the summary
    let mut proc_sum: HashMap<String, f32> = HashMap::new();
    let mut thr_sum: HashMap<String, f32> = HashMap::new();
    let (mut n, mut cpu_all, mut gpu_busy_sum, mut gpu_n, mut watts, mut watts_n, mut temp_max) = (0u32, 0.0f32, 0.0f32, 0u32, 0.0f32, 0u32, 0.0f32);
    let (mut rss_first, mut rss_last, mut rss_max, mut mango_rss_max) = (0u64, 0u64, 0u64, 0u64);
    let end = Instant::now() + Duration::from_secs(minutes * 60);
    while Instant::now() < end && !STOP.load(Ordering::Relaxed) && !stop_file().exists() {
        std::thread::sleep(Duration::from_secs(2));
        // шелл сменился — он умер и поднят заново (или его нет) / the shell changed: it died and came back (or it's gone)
        let now_me = shell_pid().unwrap_or(0);
        if now_me != me {
            let line = format!("t+{:>4}s шелл сменился / the shell changed: {me} → {now_me}, память перед этим / memory before {} MB",
                n * 2 + 2, last_rss / 1024);
            let _ = writeln!(raw, "!!! {line}");
            restarts.push(line);
            me = now_me;
            prev_thr.clear();
        }
        let dt = prev_t.elapsed().as_secs_f32().max(0.1);
        prev_t = Instant::now();
        let total = total_ticks();
        let dtot = total.saturating_sub(prev_total).max(1) as f32;
        prev_total = total;
        // процессы / processes
        let mut procs: Vec<(String, u32, f32)> = Vec::new();
        let mut cur_proc: HashMap<u32, u64> = HashMap::new();
        for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
            let Some((t, name)) = stat_of(&e.path().join("stat")) else { continue };
            cur_proc.insert(pid, t);
            if let Some(p) = prev_proc.get(&pid) {
                // доля всех ядер ×число ядер = проценты как в top / the share of all cores × core count = percent as in top
                let pct = t.saturating_sub(*p) as f32 / dtot * 100.0 * ncpu;
                if pct > 0.05 {
                    procs.push((name, pid, pct));
                }
            }
        }
        prev_proc = cur_proc;
        procs.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        let busy: f32 = procs.iter().map(|p| p.2).sum::<f32>() / ncpu;
        // потоки шелла / the shell's threads
        let mut thr: Vec<(String, f32)> = Vec::new();
        let mut cur_thr: HashMap<u32, u64> = HashMap::new();
        for e in std::fs::read_dir(format!("/proc/{me}/task")).into_iter().flatten().flatten() {
            let Some(tid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
            let Some((t, name)) = stat_of(&e.path().join("stat")) else { continue };
            cur_thr.insert(tid, t);
            if let Some(p) = prev_thr.get(&tid) {
                let pct = t.saturating_sub(*p) as f32 / dtot * 100.0 * ncpu;
                if pct > 0.05 {
                    thr.push((if tid == me { String::from("main (окна)") } else { name }, pct));
                }
            }
        }
        prev_thr = cur_thr;
        // одинаковые имена потоков складываем / threads with the same name add up
        let mut thr_m: HashMap<String, f32> = HashMap::new();
        for (k, v) in thr {
            *thr_m.entry(k).or_default() += v;
        }
        let mut thr: Vec<(String, f32)> = thr_m.into_iter().collect();
        thr.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        // видеокарта / the GPU
        let gi = gpu_idle_ms();
        let gpu_busy = match (prev_gpu, gi) {
            (Some(a), Some(b)) => Some((100.0 - (b.saturating_sub(a)) as f32 / (dt * 1000.0) * 100.0).clamp(0.0, 100.0)),
            _ => None,
        };
        prev_gpu = gi;
        let rss = if me > 0 { rss_kb(me) } else { 0 };
        last_rss = rss;
        let mrss = mango.map(rss_kb).unwrap_or(0);
        let w = battery_w();
        let tc = temp_c();
        // сырая строка / the raw line
        let top: Vec<String> = procs.iter().take(8).map(|(name, pid, p)| format!("{name}[{pid}]={p:.1}")).collect();
        let th: Vec<String> = thr.iter().take(8).map(|(name, p)| format!("{name}={p:.1}")).collect();
        let _ = writeln!(raw, "t+{:>4}s cpu {busy:5.1}% gpu {} {}MHz bat {} temp {} rss shell {}M mango {}M | top {} | shell {}",
            n * 2 + 2,
            gpu_busy.map_or(String::from("?"), |g| format!("{g:.0}%")),
            gpu_mhz().map_or(String::from("?"), |m| m.to_string()),
            w.map_or(String::from("?"), |w| format!("{w:.1}W")),
            tc.map_or(String::from("?"), |t| format!("{t:.0}°C")),
            rss / 1024, mrss / 1024, top.join(" "), th.join(" "));
        // накопить / accumulate
        n += 1;
        cpu_all += busy;
        for (name, _, p) in &procs {
            *proc_sum.entry(name.clone()).or_default() += p;
        }
        for (name, p) in &thr {
            *thr_sum.entry(name.clone()).or_default() += p;
        }
        if let Some(g) = gpu_busy { gpu_busy_sum += g; gpu_n += 1; }
        if let Some(w) = w { watts += w; watts_n += 1; }
        if let Some(t) = tc { temp_max = temp_max.max(t); }
        if rss_first == 0 { rss_first = rss; }
        rss_last = rss;
        rss_max = rss_max.max(rss);
        mango_rss_max = mango_rss_max.max(mrss);
    }
    // окна из сводки кадров / the windows from the frame summary
    let frames_text = read(frames_file);
    let mut wins: HashMap<String, Win> = HashMap::new();
    let mut changes: HashMap<String, u64> = HashMap::new();
    let mut seconds = std::collections::HashSet::new();
    for l in frames_text.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() > 2 {
            seconds.insert(f[0].to_string());
        }
        if f.get(1) == Some(&"win") && f.len() >= 21 {
            let w = wins.entry(f[2].to_string()).or_default();
            w.size = f[3].to_string();
            w.secs += 1;
            let num = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let fr = num(5);
            w.frames += fr as u64;
            w.same += num(7) as u64;
            w.view_ms += num(9) * fr;
            w.gpu_ms += num(13) * fr;
            w.worst = w.worst.max(num(15) as f32);
            w.vello += num(17) as u64;
        } else if f.get(1) == Some(&"changes") {
            for kv in &f[2..] {
                if let Some((k, v)) = kv.split_once('=') {
                    *changes.entry(k.to_string()).or_default() += v.parse::<u64>().unwrap_or(0);
                }
            }
        }
    }
    let span = (n as f32 * 2.0).max(1.0);
    // сводка / the summary
    let mut s = String::new();
    let _ = writeln!(s, "prismshell — замер / profile · {:.0} c / s · ядер / cores {ncpu}", span);
    let _ = writeln!(s, "версия / version {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(s);
    let _ = writeln!(s, "ЦП всего (доля всех ядер) / CPU overall (share of all cores): {:.1}%", cpu_all / n.max(1) as f32);
    let _ = writeln!(s, "видеокарта занята / GPU busy: {}", if gpu_n > 0 { format!("{:.0}%", gpu_busy_sum / gpu_n as f32) } else { String::from("нет счётчика / no counter") });
    let _ = writeln!(s, "батарея / battery: {}", if watts_n > 0 { format!("{:.1} W в среднем / average", watts / watts_n as f32) } else { String::from("? (на зарядке или нет датчика / charging or no sensor)") });
    let _ = writeln!(s, "температура / temperature: до / up to {temp_max:.0}°C");
    let _ = writeln!(s, "память шелла / shell memory: {} → {} MB (пик / peak {}); mango до / up to {} MB", rss_first / 1024, rss_last / 1024, rss_max / 1024, mango_rss_max / 1024);
    if !restarts.is_empty() {
        let _ = writeln!(s, "шелл перезапускался / the shell restarted: {} раз(а) / times", restarts.len());
        for r in &restarts {
            let _ = writeln!(s, "  {r}");
        }
    }
    // что сторож записал в журнал падений за время замера / what the guard wrote to the crash log during the run
    let crash_new = std::fs::read(&crash).ok().map(|b| String::from_utf8_lossy(&b[(crash_from as usize).min(b.len())..]).into_owned()).unwrap_or_default();
    if !crash_new.trim().is_empty() {
        let _ = writeln!(s);
        let _ = writeln!(s, "журнал падений за замер / the crash log during the run:");
        for l in crash_new.lines().take(200) {
            let _ = writeln!(s, "  {l}");
        }
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "процессы, средний % одного ядра / processes, average % of one core:");
    let mut ps: Vec<(&String, &f32)> = proc_sum.iter().collect();
    ps.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (k, v) in ps.iter().take(15) {
        let _ = writeln!(s, "  {:>6.1}%  {k}", *v / n.max(1) as f32);
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "потоки шелла / the shell's threads:");
    let mut ts: Vec<(&String, &f32)> = thr_sum.iter().collect();
    ts.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (k, v) in ts.iter().take(15) {
        let _ = writeln!(s, "  {:>6.1}%  {k}", *v / n.max(1) as f32);
    }
    let _ = writeln!(s);
    let secs = seconds.len().max(1) as f64;
    let _ = writeln!(s, "окна (кадров в секунду в среднем за замер, пропущено как одинаковые, мс ГПУ на кадр, худший кадр, сцен vello в с):");
    let _ = writeln!(s, "windows (fps averaged over the run, skipped as identical, GPU ms per frame, worst frame, vello scenes per s):");
    let mut ws: Vec<(&String, &Win)> = wins.iter().collect();
    ws.sort_by(|a, b| (b.1.frames - b.1.same).cmp(&(a.1.frames - a.1.same)));
    for (k, w) in ws {
        let drawn = (w.frames - w.same).max(1) as f64;
        let _ = writeln!(s, "  {:>6.1} fps  same {:>3.0}%  gpu {:>5.2} ms  view {:>5.2} ms  worst {:>5.1} ms  vello {:>5.1}/s  {k} {}",
            w.frames as f64 / secs, w.same as f64 * 100.0 / w.frames.max(1) as f64, w.gpu_ms / drawn, w.view_ms / w.frames.max(1) as f64,
            w.worst, w.vello as f64 / secs, w.size);
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "кто будил окна (раз в секунду) / who woke the windows (times a second):");
    let mut cs: Vec<(&String, &u64)> = changes.iter().collect();
    cs.sort_by(|a, b| b.1.cmp(a.1));
    for (k, v) in cs.iter().take(15) {
        let _ = writeln!(s, "  {:>7.1}  {k}", **v as f64 / secs);
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "──── каждые 2 с / every 2 s ────");
    s.push_str(&raw);
    let _ = writeln!(s);
    let _ = writeln!(s, "──── кадры по секундам / frames per second ────");
    s.push_str(&frames_text);
    s
}
