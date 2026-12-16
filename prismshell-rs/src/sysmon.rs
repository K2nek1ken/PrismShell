// монитор системы (Super+W, клик по цифрам нагрузки на панели) — как SysMon.qml старого шелла: «ящик» растёт из панели
// прямо над цифрами. Процессор (история и ядра), память и swap, сеть, диски, датчики, самые прожорливые процессы.
// Лучше старого: нагрузка процесса — текущая (по разнице за секунду из /proc), а не средняя за всю жизнь, как у ps
// the system monitor (Super+W, a click on the load numbers on the bar), like the old shell's SysMon.qml: a "drawer" grows out
// of the bar right above the numbers. CPU (history and cores), memory and swap, network, disks, sensors, the hungriest
// processes. Better than the old one: a process's load is current (the difference over a second from /proc), not its lifetime
// average as ps reports

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use amane::{
    Canvas, Center, Color, Column, Full, InputArea, Key, Keyboard, Layer, LayerWindow, Margin, Monitor, Padding, Parent,
    Path, Pointer, Rectangle, Row, ScrollArea, Service, Shape, Vertical, Widget, Zone, children,
};

use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, label};

const HIST: usize = 60;
static OPEN: AtomicBool = AtomicBool::new(false);
static ANCHOR: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);

// где на панели цифры нагрузки (центр от левого края) / where the load numbers are on the bar (centre from the left edge)
pub fn set_anchor(monitor: &str, x: f32) {
    let mut a = ANCHOR.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    a.get_or_insert_with(HashMap::new).insert(monitor.to_string(), x);
}

fn anchor(monitor: &str) -> f32 {
    ANCHOR.lock().ok().and_then(|a| a.as_ref().and_then(|m| m.get(monitor).copied())).unwrap_or(400.0)
}

pub fn toggle_on(monitor: &str) {
    let open = !Ui::read().monitor;
    let mut ui = Ui::write();
    ui.close_all();
    if open {
        ui.monitor_on = monitor.to_string();
        ui.monitor_to(true);
    }
    OPEN.store(open, Ordering::Relaxed);
}

// Super+W: на мониторе с окном в фокусе / Super+W: on the monitor with the focused window
pub fn toggle() {
    let mon = {
        let m = crate::mango::Mango::read();
        m.clients.iter().find(|c| c.focused).map(|c| c.monitor.clone()).or_else(|| m.tags.keys().next().cloned()).unwrap_or_default()
    };
    toggle_on(&mon);
}

pub fn close() {
    Ui::write().monitor_to(false);
    OPEN.store(false, Ordering::Relaxed);
}

// ─── данные / data ───

#[derive(Clone, Default)]
pub struct Disk {
    mount: String,
    used: f64,
    size: f64,
}

#[derive(Clone, Default)]
pub struct Proc {
    pid: u32,
    name: String,
    cpu: f32,
    mem: f32,
    // остановлен (SIGSTOP) — «заморожен» / stopped (SIGSTOP): "frozen"
    frozen: bool,
}

#[derive(Default)]
pub struct Mon {
    cpu: f32,
    cores: Vec<f32>,
    cpu_hist: VecDeque<f32>,
    ghz: f32,
    load: String,
    mem: f32,
    mem_used: f64,
    mem_total: f64,
    mem_hist: VecDeque<f32>,
    swap_used: f64,
    swap_total: f64,
    rx: f64,
    tx: f64,
    rx_hist: VecDeque<f32>,
    disks: Vec<Disk>,
    procs: Vec<Proc>,
    pub sort_mem: bool,
    prev: Vec<(u64, u64)>,
    prev_net: Option<(u64, u64)>,
    prev_proc: HashMap<u32, u64>,
    prev_total: u64,
    tick: u32,
}

fn push(h: &mut VecDeque<f32>, v: f32) {
    h.push_back(v);
    while h.len() > HIST {
        h.pop_front();
    }
}

impl Service for Mon {
    fn new() -> Self {
        // история сразу во всю ширину (нулями) / the history spans the full width from the start (zeros)
        let z: VecDeque<f32> = std::iter::repeat_n(0.0, HIST).collect();
        Mon { cpu_hist: z.clone(), mem_hist: z.clone(), rx_hist: z, ..Mon::default() }
    }
    fn interval() -> Duration {
        Duration::from_secs(1)
    }
    fn update(&mut self) -> bool {
        // процессор: всего и по ядрам (разница с прошлой секундой) / CPU: total and per core (the difference from the last second)
        let stat = std::fs::read_to_string("/proc/stat").unwrap_or_default();
        let mut now: Vec<(u64, u64)> = Vec::new();
        for l in stat.lines().take_while(|l| l.starts_with("cpu")) {
            let f: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            let idle = f.get(3).copied().unwrap_or(0) + f.get(4).copied().unwrap_or(0);
            now.push((idle, f.iter().sum()));
        }
        let usage = |i: usize| -> f32 {
            match (self.prev.get(i), now.get(i)) {
                (Some(a), Some(b)) if b.1 > a.1 => 1.0 - (b.0.saturating_sub(a.0)) as f32 / (b.1 - a.1) as f32,
                _ => 0.0,
            }
        };
        self.cpu = usage(0).clamp(0.0, 1.0);
        self.cores = (1..now.len()).map(|i| usage(i).clamp(0.0, 1.0)).collect();
        let total_now = now.first().map(|x| x.1).unwrap_or(0);
        let d_total = total_now.saturating_sub(self.prev_total).max(1);
        self.prev_total = total_now;
        self.prev = now;
        push(&mut self.cpu_hist, self.cpu);
        let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let mhz: Vec<f32> = info.lines().filter(|l| l.starts_with("cpu MHz")).filter_map(|l| l.split(':').nth(1)?.trim().parse().ok()).collect();
        self.ghz = if mhz.is_empty() { 0.0 } else { mhz.iter().sum::<f32>() / mhz.len() as f32 / 1000.0 };
        self.load = std::fs::read_to_string("/proc/loadavg").ok().map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" ")).unwrap_or_default();

        // память и swap / memory and swap
        let mi = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let kb = |k: &str| -> f64 { mi.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0.0) };
        self.mem_total = kb("MemTotal:") / 1048576.0;
        self.mem_used = (kb("MemTotal:") - kb("MemAvailable:")) / 1048576.0;
        self.mem = (self.mem_used / self.mem_total.max(0.001)) as f32;
        self.swap_total = kb("SwapTotal:") / 1048576.0;
        self.swap_used = (kb("SwapTotal:") - kb("SwapFree:")) / 1048576.0;
        push(&mut self.mem_hist, self.mem);

        // сеть: все интерфейсы, кроме lo / network: every interface except lo
        let nd = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
        let (mut rx, mut tx) = (0u64, 0u64);
        for l in nd.lines().skip(2) {
            let Some((name, rest)) = l.split_once(':') else { continue };
            if name.trim() == "lo" {
                continue;
            }
            let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            rx += f.first().copied().unwrap_or(0);
            tx += f.get(8).copied().unwrap_or(0);
        }
        if let Some((r0, t0)) = self.prev_net {
            self.rx = rx.saturating_sub(r0) as f64;
            self.tx = tx.saturating_sub(t0) as f64;
        }
        self.prev_net = Some((rx, tx));
        push(&mut self.rx_hist, self.rx as f32);

        // процессы и диски — только пока монитор открыт / processes and disks only while the monitor is open
        if OPEN.load(Ordering::Relaxed) {
            self.read_procs(d_total);
            if self.tick % 5 == 0 || self.disks.is_empty() {
                self.disks = read_disks();
            }
            self.tick += 1;
            return true;
        }
        self.prev_proc.clear();
        false
    }
}

impl Mon {
    fn read_procs(&mut self, d_total: u64) {
        let ncpu = self.cores.len().max(1) as f32;
        let page = 4096.0;
        let mem_total_b = self.mem_total * 1073741824.0;
        let mut seen: HashMap<u32, u64> = HashMap::new();
        let mut list: Vec<Proc> = Vec::new();
        for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
            let Ok(st) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
            // имя — в скобках (может содержать пробелы) / the name is in parentheses (may contain spaces)
            let (Some(a), Some(b)) = (st.find('('), st.rfind(')')) else { continue };
            // срезы через get: процесс мог умереть посреди чтения, и строка оборвана / slices through get: the process may have
            // died mid-read, leaving the line cut short
            let (Some(name), Some(tail)) = (st.get(a + 1..b).map(String::from), st.get(b + 2..)) else { continue };
            let f: Vec<&str> = tail.split_whitespace().collect();
            let frozen = f.first().is_some_and(|s| *s == "T" || *s == "t");
            let ticks: u64 = f.get(11).and_then(|x| x.parse().ok()).unwrap_or(0) + f.get(12).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
            let rss: f64 = f.get(21).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            seen.insert(pid, ticks);
            let cpu = self.prev_proc.get(&pid).map(|p| ticks.saturating_sub(*p) as f32 / d_total as f32 * ncpu * 100.0).unwrap_or(0.0);
            let mem = (rss * page / mem_total_b.max(1.0) * 100.0) as f32;
            if rss > 0.0 {
                list.push(Proc { pid, name, cpu, mem, frozen });
            }
        }
        self.prev_proc = seen;
        if self.sort_mem {
            list.sort_by(|a, b| b.mem.partial_cmp(&a.mem).unwrap_or(std::cmp::Ordering::Equal));
        } else {
            list.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal).then(b.mem.partial_cmp(&a.mem).unwrap_or(std::cmp::Ordering::Equal)));
        }
        list.truncate(80);
        self.procs = list;
    }
}

fn read_disks() -> Vec<Disk> {
    let o = crate::sys::sh("df -P -x tmpfs -x devtmpfs -x efivarfs -x overlay -x squashfs 2>/dev/null | tail -n +2", &[]).out;
    o.lines().filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        let size = f.get(1)?.parse::<f64>().ok()? / 1048576.0;
        let used = f.get(2)?.parse::<f64>().ok()? / 1048576.0;
        let mount = f.get(5)?.to_string();
        (size > 0.5 && !mount.starts_with("/boot") && !mount.starts_with("/run")).then_some(Disk { mount, used, size })
    }).collect()
}

fn human(b: f64) -> String {
    if b >= 1e6 { format!("{:.1} {}", b / 1e6, t("МБ/с")) } else if b >= 1e3 { format!("{:.0} {}", b / 1e3, t("КБ/с")) } else { format!("{:.0} {}", b, t("Б/с")) }
}

// ─── вид / the view ───

// линия истории с заливкой под ней / a history line with a fill under it
fn spark(values: &VecDeque<f32>, w: f32, h: f32, color: Color, fill: Color) -> Canvas {
    let n = HIST as f32 - 1.0;
    let pts: Vec<(f32, f32)> = values.iter().enumerate().map(|(i, v)| {
        let x = w - (values.len() - 1 - i) as f32 * w / n;
        (x, h - 2.0 - v.clamp(0.0, 1.0) * (h - 4.0))
    }).collect();
    if pts.len() < 2 {
        return Canvas::new().width(w).height(h);
    }
    let mut line = Path::new().move_to(pts[0].0, pts[0].1);
    let mut area = Path::new().move_to(pts[0].0, h).line_to(pts[0].0, pts[0].1);
    for (x, y) in &pts[1..] {
        line = line.line_to(*x, *y);
        area = area.line_to(*x, *y);
    }
    area = area.line_to(pts[pts.len() - 1].0, h).close();
    Canvas::new().width(w).height(h).shapes(vec![Box::new(area.fill(fill)), Box::new(line.stroke(2.0, color))])
}

fn bar(th: &Theme, w: f32, h: f32, v: f32, tint: Color) -> Rectangle {
    Rectangle::new().width(w).height(h).radius(h / 2.0).fill(th.surface_hi.c()).align_child(amane::Start, Center)
        .child(Rectangle::new().width((w * v.clamp(0.0, 1.0)).max(h)).height(h).radius(h / 2.0).fill(tint))
}

fn card(th: &Theme, title: &str, right: Option<Box<dyn Widget>>, w: f32, h: f32, body: impl Widget + 'static) -> Rectangle {
    let mut head: Vec<Box<dyn Widget>> = vec![Box::new(label(title.to_string(), 11.0, th.accent.c()).weight(amane::Weight::Bold)),
                                              Box::new(gap(Parent, 1.0))];
    if let Some(r) = right {
        head.push(r);
    }
    Rectangle::new().width(w).height(h).radius(16.0).fill(th.surface.c()).clip()
        .padding(Padding { top: 8.0, right: 12.0, bottom: 10.0, left: 12.0 })
        .child(Column::new(children![
            Row::new(head).width(Parent).height(22.0).align(Center),
            gap(1.0, 4.0),
            body,
        ]).width(Parent))
}

thread_local! {
    static PTR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
    static ORIGIN: std::cell::Cell<(f32, f32, f32)> = const { std::cell::Cell::new((0.0, 0.0, 0.0)) };
}

// ─── меню процесса / the process menu ───

// родитель процесса / a process's parent
fn ppid(pid: i64) -> Option<i64> {
    let st = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let b = st.rfind(')')?;
    st.get(b + 2..)?.split_whitespace().nth(1)?.parse().ok()
}

// окна процесса: свои и его потомков (браузер, игра через лаунчер), по порядку появления
// the process's windows: its own and its descendants' (a browser, a game through a launcher), in the order they appeared
fn windows_of(pid: u32) -> Vec<crate::mango::Client> {
    let mut out: Vec<crate::mango::Client> = crate::mango::Mango::read().clients.iter().filter(|c| {
        let mut cur = c.pid;
        for _ in 0..32 {
            if cur == pid as i64 {
                return true;
            }
            match ppid(cur) {
                Some(p) if p > 1 => cur = p,
                _ => return false,
            }
        }
        false
    }).cloned().collect();
    out.sort_by_key(|c| c.id);
    out
}

// главное окно: первое обычное (не плавающее и не свёрнутое), иначе самое старое
// the main window: the first ordinary one (not floating, not minimised), else the oldest
fn main_window(ws: &[crate::mango::Client]) -> Option<i64> {
    ws.iter().find(|c| !c.floating && !c.minimized).or(ws.first()).map(|c| c.id)
}

// перезапуск: та же команда в той же папке, после того как старый процесс завершился
// a restart: the same command in the same folder, once the old process has exited
fn restart(pid: u32) {
    std::thread::spawn(move || {
        let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else { return };
        let args: Vec<String> = raw.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
        let cwd = std::fs::read_link(format!("/proc/{pid}/cwd")).ok();
        if args.is_empty() {
            return;
        }
        let _ = std::process::Command::new("kill").args(["-CONT", &pid.to_string()]).status();
        let _ = std::process::Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        for _ in 0..30 {
            if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut cmd = std::process::Command::new("setsid");
        cmd.arg("-f").args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if let Some(d) = cwd {
            cmd.current_dir(d);
        }
        let _ = cmd.spawn();
    });
}

/*
 * пункты по порядку важности: окна (перейти к главному, к самому новому, к самому старому), потом заморозка и
 * перезапуск, в самом низу — завершение и принудительное убийство (красным). Сам шелл, композитор и init трогать нельзя
 * items in order of importance: windows (go to the main, the newest, the oldest), then freezing and restarting, at the
 * very bottom ending and force-killing (in red). The shell itself, the compositor and init can't be touched
 */
fn proc_menu(p: &Proc) {
    use crate::menu::{header, item, sep, Anchor};
    let (px, py) = PTR.with(|c| c.get());
    let (left, bottom, sw) = ORIGIN.with(|c| c.get());
    let pid = p.pid;
    let ws = windows_of(pid);
    let sacred = pid == 1 || pid == std::process::id() || p.name == "mango" || p.name.starts_with("systemd") || p.name == "Xwayland";
    let state = if p.frozen { format!(" · {}", t("заморожен")) } else { String::new() };
    let mut items = vec![header(p.name.clone(), format!("PID {pid} · {} {:.1}% · {} {:.1}%{state}", t("ЦП"), p.cpu, t("ОЗУ"), p.mem))];
    if let Some(main) = main_window(&ws) {
        items.push(item("window", t("перейти к главному окну"), move || crate::mango::focus(main)));
        if ws.len() > 1 {
            let (newest, oldest) = (ws[ws.len() - 1].id, ws[0].id);
            items.push(item("newest", format!("{} ({})", t("к самому новому окну"), ws.len()), move || crate::mango::focus(newest)));
            items.push(item("oldest", t("к самому старому окну"), move || crate::mango::focus(oldest)));
        }
        items.push(sep());
    }
    let s = pid.to_string();
    if p.frozen {
        items.push(item("play_arrow", t("разморозить"), move || crate::sys::spawn(&["kill", "-CONT", &s])).enabled(!sacred));
    } else {
        items.push(item("snowflake", t("заморозить"), move || crate::sys::spawn(&["kill", "-STOP", &s])).enabled(!sacred));
    }
    items.push(item("restart", t("перезапустить"), move || restart(pid)).enabled(!sacred));
    items.push(sep());
    let (s1, s2) = (pid.to_string(), pid.to_string());
    items.push(item("close", t("завершить"), move || {
        crate::sys::spawn(&["kill", "-CONT", &s1]);
        crate::sys::spawn(&["kill", "-TERM", &s1]);
    }).enabled(!sacred));
    items.push(item("bin", t("убить принудительно"), move || crate::sys::spawn(&["kill", "-KILL", &s2])).danger().enabled(!sacred));
    crate::menu::open(items, Anchor::BottomLeft { left: left + px, bottom: bottom - py, screen_w: sw });
}

// ─── сетка-бенто / the bento grid ───

pub fn view(monitor: &Monitor) -> LayerWindow {
    let ns = "prismshell-sysmon";
    let ui = Ui::read();
    let k = ui.monitor_k.value();
    if (!ui.monitor && k < 0.01) || ui.monitor_on != monitor.name {
        return crate::popup::idle(ns);
    }
    let open = ui.monitor;
    drop(ui);
    let th = crate::glass::themed(&Theme::read());
    let hov = Hover::read();
    let m = Mon::read();
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    // на четверть уже старого (880): плитки плотнее, процессы листаются / a quarter narrower than the old one (880): tighter tiles, the processes scroll
    let w = 660.0f32.min(sw - 80.0);
    let full_h = 540.0f32.min(sh - th.bar_h - 60.0);
    let r = th.frame_r;
    let (x0, edge) = crate::popup::bar_place(&th, anchor(&monitor.name), w, sw);
    ORIGIN.with(|c| c.set((x0, th.bar_h + full_h, sw)));
    let hh = (full_h * k).max(0.0);
    let cr = r.min(hh);
    let big = 28.0f32.min(hh / 2.0);

    let pad = 14.0;
    let g = 10.0;
    let pw = w - 2.0 * pad;
    let ph = full_h - 2.0 * pad;
    let wide = ((pw - g) * 0.61).floor();
    let narrow = pw - g - wide;
    let top_h = 166.0;
    let low_h = ph - top_h - g;
    let a2 = crate::theme::accent2(&th);
    let pct = |v: f32| format!("{}%", (v * 100.0).round() as i32);

    // ── процессор: история и ядра / the CPU: history and cores ──
    let in_w = wide - 24.0;
    let cols = 4usize;
    let cell_w = ((in_w - (cols as f32 - 1.0) * 10.0) / cols as f32).floor();
    let mut core_rows: Vec<Box<dyn Widget>> = Vec::new();
    for (ri, chunk) in m.cores.chunks(cols).enumerate().take(4) {
        let cells: Vec<Box<dyn Widget>> = chunk.iter().enumerate().map(|(ci, v)| Box::new(Row::new(children![
            Rectangle::new().width(16.0).height(10.0).align_child(amane::Start, Center).child(label((ri * cols + ci).to_string(), 9.0, th.text_dim.c())),
            bar(&th, cell_w - 20.0, 6.0, *v, if *v > 0.85 { th.danger.c() } else { th.accent.c() }),
        ]).gap(4.0).align(Center)) as Box<dyn Widget>).collect();
        core_rows.push(Box::new(Row::new(cells).gap(10.0)));
    }
    // история занимает всё, что не нужно ядрам (у 4 потоков — почти всю плитку) / the history takes whatever the cores don't need (with 4 threads, almost the whole tile)
    let spark_h = (top_h - 18.0 - 26.0 - 8.0 - core_rows.len() as f32 * 12.0).max(40.0);
    let cpu_card = card(&th, &format!("{}  ·  {}  ·  {:.1} {}", t("ЦП"), pct(m.cpu), m.ghz, t("ГГц")),
        Some(Box::new(label(m.load.clone(), 9.0, th.text_dim.c()))), wide, top_h,
        Column::new(children![
            spark(&m.cpu_hist, in_w, spark_h, th.accent.c(), th.accent.a(0.15)),
            gap(1.0, 8.0),
            Column::new(core_rows).gap(6.0),
        ]));

    // ── память / memory ──
    let in_n = narrow - 24.0;
    let swap_v = if m.swap_total > 0.0 { (m.swap_used / m.swap_total) as f32 } else { 0.0 };
    let swap_text = format!("swap  {:.1} / {:.1} {}", m.swap_used, m.swap_total, t("ГБ"));
    let mem_spark_h = (top_h - 18.0 - 26.0 - crate::ui::para_h("0", 14.0, in_n, 1) - crate::ui::para_h(&swap_text, 10.0, in_n, 2) - 4.0 - 6.0 - 6.0 - 8.0 - 4.0 - 6.0 - 4.0).max(24.0);
    let mem_card = card(&th, t("ОЗУ"), Some(Box::new(label(pct(m.mem), 11.0, a2).weight(amane::Weight::Bold))), narrow, top_h,
        Column::new(children![
            crate::ui::para_b(format!("{:.1} / {:.1} {}", m.mem_used, m.mem_total, t("ГБ")), 14.0, th.text.c(), in_n, 1),
            gap(1.0, 4.0),
            spark(&m.mem_hist, in_n, mem_spark_h, a2, th.accent2.a(0.15)),
            gap(1.0, 6.0),
            bar(&th, in_n, 6.0, m.mem, a2),
            gap(1.0, 8.0),
            crate::ui::para(swap_text.clone(), 10.0, th.text_dim.c(), in_n, 2),
            gap(1.0, 4.0),
            bar(&th, in_n, 6.0, swap_v, th.text_dim.c()),
        ]));

    // ── левая колонка: сеть, диски, датчики / the left column: network, disks, sensors ──
    let net_h = 90.0;
    let disk_h = 106.0;
    let sens_h = low_h - net_h - disk_h - 2.0 * g;
    let peak = m.rx_hist.iter().cloned().fold(1.0f32, f32::max);
    let rxn: VecDeque<f32> = m.rx_hist.iter().map(|v| v / peak).collect();
    let net_card = card(&th, t("сеть"), None, narrow, net_h, Column::new(children![
        spark(&rxn, in_n, 26.0, th.accent.c(), th.accent.a(0.15)),
        gap(1.0, 6.0),
        Row::new(children![
            label(format!("↓ {}", human(m.rx)), 11.0, th.text.c()),
            gap(Parent, 1.0),
            label(format!("↑ {}", human(m.tx)), 11.0, th.text_dim.c()),
        ]).width(in_n),
    ]));
    let mut disk_rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut room = disk_h - 44.0;
    for d in m.disks.iter() {
        let pctd = (d.used / d.size.max(0.001)) as f32;
        let text = crate::ui::para(format!("{}  {:.0}/{:.0} {}", d.mount, d.used, d.size, t("ГБ")), 10.0, th.text.c(), in_n, 2);
        let th_ = match text.height() { amane::Size::Fixed(v) => v, _ => 14.0 } + 3.0 + 5.0;
        if th_ > room {
            break;
        }
        room -= th_ + 6.0;
        disk_rows.push(Box::new(Column::new(children![
            text,
            gap(1.0, 3.0),
            bar(&th, in_n, 5.0, pctd, if pctd > 0.9 { th.danger.c() } else { th.accent.c() }),
        ])));
    }
    let disk_card = card(&th, t("диски"), None, narrow, disk_h, Column::new(disk_rows).gap(6.0));
    let (temp, gpu, uptime) = {
        let si = crate::sysinfo::SysInfo::read();
        (si.temp, si.gpu, si.uptime)
    };
    let up = { let (d, h, mi) = (uptime / 86400, uptime % 86400 / 3600, uptime % 3600 / 60);
               format!("{}{}{mi}{}", if d > 0 { format!("{d}{}", t(" д ")) } else { String::new() }, if h > 0 { format!("{h}{}", t(" ч ")) } else { String::new() }, t(" мин")) };
    let sensor = |glyph: &str, v: String, warn: bool| -> Box<dyn Widget> {
        Box::new(Row::new(children![
            Rectangle::new().width(22.0).height(22.0).radius(7.0).fill(th.tonal()).align_child(Center, Center)
                .child(crate::ui::icon(glyph, 10.0, if warn { th.danger.c() } else { th.accent.c() })),
            gap(8.0, 1.0),
            crate::ui::para(v, 11.0, if warn { th.danger.c() } else { th.text.c() }, in_n - 30.0, 1),
        ]).align(Center))
    };
    let sens_card = card(&th, t("датчики"), None, narrow, sens_h, Column::new(vec![
        sensor("thermo", format!("{} °C", temp.round() as i32), temp > 85.0),
        sensor("memory", format!("GPU {}%", (gpu * 100.0).round() as i32), false),
        sensor("clock", up, false),
    ]).gap(5.0));

    // ── процессы: листаются колесом, ПКМ — меню / processes: scroll with the wheel, right click for a menu ──
    let sort_mem = m.sort_mem;
    let chip = |id: &'static str, text: &str, on: bool, mem: bool| -> Box<dyn Widget> {
        Box::new(Rectangle::new().width(44.0).height(20.0).radius(10.0)
            .fill(if on { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.surface_hi.c() })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| Mon::write().sort_mem = mem)
            .child(label(text.to_string(), 9.0, if on { th.on_accent.c() } else { th.text.c() })))
    };
    let sort = Row::new(vec![chip("mon-s-cpu", t("ЦП"), !sort_mem, false), chip("mon-s-mem", t("ОЗУ"), sort_mem, true)]).gap(6.0);
    let row_w = wide - 24.0;
    let name_w = row_w - 16.0 - 56.0 - 8.0;
    // наведение — по номеру строки, не по PID: строки-имена Аманэ запоминает навсегда, а PID-ов за день набегают тысячи
    // hover goes by the row number, not the PID: Amane keeps id strings forever, and a day brings thousands of PIDs
    let rows: Vec<Box<dyn Widget>> = m.procs.iter().enumerate().map(|(row, p)| {
        let id = crate::ui::id(format!("mon-p-{row}"));
        let p2 = p.clone();
        let name = crate::ui::para(p.name.clone(), 11.0, if p.frozen { th.text_dim.c() } else { th.text.c() }, name_w, 2);
        let sub = crate::ui::para(if p.frozen { format!("PID {} · {}", p.pid, t("заморожен")) } else { format!("PID {}", p.pid) }, 9.0, th.text_dim.c(), name_w, 1);
        let text_h = match (name.height(), sub.height()) { (amane::Size::Fixed(a), amane::Size::Fixed(b)) => a + b + 1.0, _ => 26.0 };
        let rh = (text_h + 10.0).max(34.0);
        Box::new(Rectangle::new().width(row_w).height(rh).radius(10.0)
            .fill(if hov.is(id) { th.surface_hi.c() } else { Color::TRANSPARENT })
            .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |b| if matches!(b, amane::Button::Right) { proc_menu(&p2) })
            .child(Row::new(children![
                Rectangle::new().width(name_w).height(rh).align_child(amane::Start, Center).child(Column::new(children![name, sub]).gap(1.0)),
                gap(8.0, 1.0),
                Rectangle::new().width(56.0).height(rh).align_child(amane::End, Center).child(Column::new(children![
                    Rectangle::new().width(56.0).height(14.0).align_child(amane::End, Center)
                        .child(label(format!("{:.1}%", p.cpu), 11.0, if p.cpu > 50.0 { th.danger.c() } else { th.accent.c() })),
                    Rectangle::new().width(56.0).height(12.0).align_child(amane::End, Center).child(label(format!("{:.1}%", p.mem), 9.0, a2)),
                ])),
            ]).align(Center))) as Box<dyn Widget>
    }).collect();
    let proc_card = card(&th, t("процессы"), Some(Box::new(sort)), wide, low_h,
        ScrollArea::new("mon-procs", Column::new(rows).gap(1.0).width(Parent)).width(Parent).height((low_h - 44.0).max(40.0)));
    drop(m);

    let page = Rectangle::new().width(w).height(full_h).padding(pad).opacity(k.clamp(0.0, 1.0))
        .child(Column::new(children![
            Row::new(children![cpu_card, mem_card]).gap(g),
            gap(1.0, g),
            Row::new(children![
                proc_card,
                Column::new(children![net_card, gap(1.0, g), disk_card, gap(1.0, g), sens_card]),
            ]).gap(g),
        ]));
    let body = Rectangle::new().width(w).height(hh).clip()
        .align_child(amane::Start, amane::Start)
        .on_move(|p| PTR.with(|c| c.set((p.x, p.y))));
    let body = crate::glass::dress_grow(&th, body, w, hh, full_h, (x0, crate::ui::screen().1 - th.bar_h - hh), crate::glass::glow_spot(edge, w), page);
    let row = crate::popup::bar_drawer(&th, body, w, edge, cr, big);
    let (ix, iw, above) = crate::popup::bar_input(x0, w, edge, cr);
    let win_h = full_h * 1.08 + r;
    drop(hov);
    LayerWindow::new()
        .width(Full)
        .height(win_h)
        .anchor_vertical(Vertical::Bottom)
        .margin(Margin { top: 0, right: 0, bottom: th.bar_h as i32, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if open { Keyboard::OnDemand } else { Keyboard::None })
        .namespace(ns)
        .on_key(|key| if key == Key::Escape && !crate::menu::esc_first() { close() })
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
        .input_region(vec![InputArea { x: ix as i32, y: (win_h - hh - above) as i32, width: iw as i32, height: (hh + above).ceil() as i32 }])
        .child(Rectangle::new().width(Parent).height(Parent).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: crate::popup::bar_pad(x0, edge, cr) })
            .align_child(amane::Start, amane::End).child(row))
}
