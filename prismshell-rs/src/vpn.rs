// VPN: состояние, ядро, скорость и пинг (ROADMAP → «VPN по образцу Exclave»). Это первый шаг переезда: та же папка и тот же
// state.json, что у старого шелла (~/.config/prismshell-vpn), поэтому серверы, подписки, цепочки и правила видны в обоих
// шеллах одинаково, а запускается шелл, который сейчас работает. Конфиги собирает vpncfg.rs, ядро — sing-box (для узлов,
// которые он не умеет, — ещё и Xray рядом, как раньше).
// Здесь: загрузка и сохранение, выбор сервера, подключение и отключение, скорость из API sing-box, проверка текущего
// подключения и пинг всей группы настоящим запросом через каждый узел. Окно с меню «+» и «⋮», импорт из буфера и файла,
// подписки, своя конфигурация и сортировка — следующим шагом.
// VPN: the state, the core, the speed and the ping (ROADMAP → "VPN after Exclave"). The first step of the move: the same folder
// and the same state.json as the old shell (~/.config/prismshell-vpn), so servers, subscriptions, chains and rules look the
// same in both shells, and whichever shell is running runs it. vpncfg.rs builds the configs, the core is sing-box (with Xray
// alongside for nodes it can't do, as before).
// Here: loading and saving, picking a server, connecting and disconnecting, the speed from the sing-box API, checking the
// current connection and pinging a whole group with a real request through each node. The window with the "+" and "⋮"
// menus, importing from the clipboard and files, subscriptions, a custom configuration and sorting come next.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Duration;

use amane::Service;
use serde_json::{Value, json};

use crate::l10n::t;
use crate::vpncfg::{self, Opts, TEST_URL};

const XRAY_PORT: u16 = 10808;
const PING_API: u16 = 9091;

pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config/prismshell-vpn")
}

// ─── то, что живёт вне сервиса: процессы и потоки ядра / what lives outside the service: the core's processes and threads ───
static CORE: Mutex<Option<Child>> = Mutex::new(None);
static XRAY: Mutex<Option<Child>> = Mutex::new(None);
static TRAFFIC: Mutex<Option<Child>> = Mutex::new(None);
static UP: AtomicU64 = AtomicU64::new(0);
// сколько прошло за подключение, байт — пишется в узел при отключении (статистика трафика, как в Exclave)
// how much went through during the connection, bytes: written into the node on disconnect (traffic stats, as in Exclave)
static TOT_UP: AtomicU64 = AtomicU64::new(0);
static TOT_DOWN: AtomicU64 = AtomicU64::new(0);
static DOWN: AtomicU64 = AtomicU64::new(0);
// задержка текущего подключения, мс: 0 — ещё не мерили, -1 — не отвечает / the current connection's latency, ms: 0 not
// measured yet, -1 no answer
static LIVE: AtomicI64 = AtomicI64::new(0);
static STATUS: Mutex<String> = Mutex::new(String::new());
static PINGING: Mutex<String> = Mutex::new(String::new());
static TOUCHED: AtomicBool = AtomicBool::new(false);
// когда запускали ядро: ошибки первых 8 секунд идут в строку состояния / when the core was started: errors in the first 8
// seconds go to the status line
static STARTED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
// журнал ядра: последние строки / the core's log: the last lines
static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

fn set_status(s: impl Into<String>) {
    *STATUS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = s.into();
    TOUCHED.store(true, Ordering::Relaxed);
}

// «выбери сервер» больше не к месту, когда сервер выбран / "pick a server" is out of place once one is picked
pub fn forget_pick_hint() {
    let mut g = STATUS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if g.as_str() == t("выбери сервер") {
        g.clear();
        TOUCHED.store(true, Ordering::Relaxed);
    }
}

fn log_line(l: String) {
    let mut g = LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if g.len() >= 600 {
        g.pop_front();
    }
    g.push_back(l);
    // быстрый журнал в окне живой (как в NekoBox) / the quick log in the window is live (as in NekoBox)
    TOUCHED.store(true, Ordering::Relaxed);
}

pub fn log_text() -> String {
    LOG.lock().map(|g| g.iter().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

pub struct Vpn {
    pub st: Value,
    pub running: bool,
    pub status: String,
    pub up: u64,
    pub down: u64,
    pub live: i64,
    pub pinging: String,
    pub has_core: bool,
    #[allow(dead_code)] // для окна VPN: random и leastLoad — только с Xray / for the VPN window: random and leastLoad need Xray
    pub has_xray: bool,
}

fn has(cmd: &str) -> bool {
    crate::sys::sh(r#"command -v "$1" >/dev/null"#, &[cmd]).ok
}

// настройки ядра по умолчанию — те же, что у старого шелла (Vpn.qml), чтобы оба шелла видели одно и то же
// the core settings' defaults: the same as the old shell's (Vpn.qml), so both shells see the same thing
pub fn opt_defaults() -> Value {
    json!({ "remoteDns": "tcp://1.1.1.1", "directDns": "local", "strategy": "prefer_ipv4", "fakeDns": false, "fragment": false,
            "ipv6": false, "bypassLan": true, "mtu": 9000, "stack": "mixed", "mode": "rule", "logLevel": "warn" })
}

// показ без настоящих серверов (песочница, снимки): PRISM_DEMO_VPN=on|off — выдуманная группа серверов, «работает» или нет;
// state.json при этом не читается и не пишется / showing without real servers (a sandbox, screenshots): PRISM_DEMO_VPN=on|off
// gives a made-up server group, "running" or not; state.json is then neither read nor written
fn demo() -> Option<bool> {
    static D: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *D.get_or_init(|| match std::env::var("PRISM_DEMO_VPN").ok()?.as_str() { "on" => Some(true), "off" => Some(false), _ => None })
}

fn demo_state() -> Value {
    let protos = ["vless", "vmess", "trojan", "ss", "hysteria2", "vless"];
    let k = std::cell::Cell::new(0usize);
    let node = |name: &str, ping: i64, down: u64, up: u64| {
        let i = k.get();
        k.set(i + 1);
        json!({ "name": name, "proto": protos[i % protos.len()], "ping": ping, "server": format!("{}.example.net", ["nl", "de", "fi", "jp", "se", "us"][i % 6]),
            "port": 443, "outbound": { "transport": { "type": if i % 2 == 0 { "grpc" } else { "ws" } }, "tls": { "enabled": true, "reality": { "enabled": i == 0 } } },
            "traffic": { "down": down, "up": up } })
    };
    let group = |id: &str, name: &str, nodes: Vec<Value>| json!({ "id": id, "name": name, "type": "manual", "nodes": nodes });
    json!({ "groups": [
        group("demo", "Мои серверы", vec![
            node("Нидерланды", 42, 104_857_600, 524_288_000), node("Германия", 57, 0, 0), node("Финляндия", 73, 0, 0), node("Япония", -1, 0, 0),
        ]),
        // PRISM_DEMO_VPN_NODES=300 — большая подписка, чтобы мерить скорость окон / a big subscription to measure the windows' speed
        ({
            let mut g = group("demo2", "Подписка", {
                let n: usize = std::env::var("PRISM_DEMO_VPN_NODES").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
                (0..n).map(|i| node(&format!("Швеция {}", i + 1), 70 + (i % 50) as i64, 0, 0)).collect()
            });
            // выдуманная подписка: ссылка-пример, без настоящих ключей / a made-up subscription: an example link, no real keys
            g["type"] = json!("sub");
            g["url"] = json!("https://sub.example.net/demo");
            g["interval"] = json!(12);
            g
        }),
        group("demo3", "Работа", vec![node("США", 120, 0, 0)]),
        group("demo4", "Игры", vec![]),
        group("demo5", "Резерв", vec![]),
    ], "selGroup": if std::env::var("PRISM_DEMO_VPN_NODES").is_ok() { "demo2" } else { "demo" }, "selNode": 0, "tun": true, "port": 2080 })
}

fn load() -> Value {
    if demo().is_some() {
        return demo_state();
    }
    let mut st = std::fs::read_to_string(dir().join("state.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({ "groups": [], "selGroup": "", "selNode": -1, "tun": true, "port": 2080 }));
    // недостающие настройки — по умолчанию; старое tls://1.1.1.1 → tcp://, как в Exclave (так же делает старый шелл)
    // missing settings get the defaults; the old tls://1.1.1.1 → tcp://, as in Exclave (the old shell does the same)
    let mut o = opt_defaults();
    if let (Some(m), Some(have)) = (o.as_object_mut(), st.get("opts").and_then(Value::as_object)) {
        for (k, v) in have {
            m.insert(k.clone(), v.clone());
        }
    }
    if o["remoteDns"] == "tls://1.1.1.1" {
        o["remoteDns"] = json!("tcp://1.1.1.1");
    }
    st["opts"] = o;
    st
}

// читать опцию ядра (с умолчанием) / read a core option (with its default)
pub fn opt(st: &Value, k: &str) -> Value {
    st.pointer(&format!("/opts/{k}")).cloned().or_else(|| opt_defaults().get(k).cloned()).unwrap_or(Value::Null)
}

// флаг верхнего уровня: tun, restore (по умолчанию да), sysProxy / a top-level flag: tun, restore (yes by default), sysProxy
pub fn flag(st: &Value, k: &str) -> bool {
    st.get(k).and_then(Value::as_bool).unwrap_or(matches!(k, "tun" | "restore"))
}

fn save(st: &Value) {
    if demo().is_some() {
        return;
    }
    let _ = std::fs::create_dir_all(dir());
    if let Ok(t) = serde_json::to_string_pretty(st) {
        let _ = std::fs::write(dir().join("state.json"), t);
    }
}

impl Service for Vpn {
    fn new() -> Self {
        Vpn {
            st: load(),
            running: false,
            status: String::new(),
            up: 0,
            down: 0,
            live: 0,
            pinging: String::new(),
            has_core: has("sing-box"),
            has_xray: has("xray"),
        }
        .demo()
    }

    fn interval() -> Duration {
        Duration::from_millis(1000)
    }

    fn update(&mut self) -> bool {
        if demo().is_some() {
            return false;
        }
        let running = CORE.lock().ok().and_then(|mut c| c.as_mut().map(|ch| matches!(ch.try_wait(), Ok(None)))).unwrap_or(false);
        let (up, down) = if running { (UP.load(Ordering::Relaxed), DOWN.load(Ordering::Relaxed)) } else { (0, 0) };
        let live = LIVE.load(Ordering::Relaxed);
        let status = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
        let pinging = PINGING.lock().map(|s| s.clone()).unwrap_or_default();
        let touched = TOUCHED.swap(false, Ordering::Relaxed);
        let changed = running != self.running || up != self.up || down != self.down || live != self.live
            || status != self.status || pinging != self.pinging || touched;
        if self.running && !running && !self.st.get("wanted").and_then(Value::as_bool).unwrap_or(false) {
            // ядро остановили мы сами — не ошибка / we stopped the core ourselves: not an error
        } else if self.running && !running {
            let last = LOG.lock().ok().and_then(|g| g.back().cloned()).unwrap_or_default();
            set_status(format!("{}{}", t("ядро остановилось: "), last.chars().take(160).collect::<String>()));
        }
        if touched {
            // пинг или другой поток поменял state.json — перечитываем / the ping or another thread changed state.json: reread
            self.st = load();
        }
        self.running = running;
        self.up = up;
        self.down = down;
        self.live = live;
        self.status = status;
        self.pinging = pinging;
        changed
    }
}

// ─── чтение состояния / reading the state ───

impl Vpn {
    fn demo(mut self) -> Self {
        if let Some(on) = demo() {
            self.running = on;
            self.has_core = true;
            if on {
                (self.down, self.up, self.live) = (2_400_000, 180_000, 42);
            }
        }
        self
    }
}

pub fn groups(st: &Value) -> Vec<Value> {
    st.get("groups").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn group<'a>(st: &'a Value, id: &str) -> Option<&'a Value> {
    st.get("groups")?.as_array()?.iter().find(|g| g.get("id").and_then(Value::as_str) == Some(id))
}

pub fn selected(st: &Value) -> Option<Value> {
    let gid = st.get("selGroup").and_then(Value::as_str).unwrap_or("");
    let i = st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
    if i < 0 {
        return None;
    }
    group(st, gid)?.get("nodes")?.as_array()?.get(i as usize).cloned()
}

// балансировщик: участники — ссылки {group, index} или целая группа; подставляем их выходы
// the balancer: members are {group, index} references or a whole group; their outbounds are filled in
fn resolve(st: &Value, node: &Value) -> Value {
    if node.get("proto").and_then(Value::as_str) != Some("balancer") {
        return node.clone();
    }
    let usable = |n: &Value| n.get("outbound").is_some() && !n.get("needsXray").and_then(Value::as_bool).unwrap_or(false)
        && !matches!(n.get("proto").and_then(Value::as_str), Some("chain" | "balancer" | "custom"));
    let mut members: Vec<Value> = Vec::new();
    if let Some(gid) = node.get("group").and_then(Value::as_str).filter(|g| !g.is_empty()) {
        if let Some(nodes) = group(st, gid).and_then(|g| g.get("nodes")).and_then(Value::as_array) {
            members.extend(nodes.iter().filter(|n| usable(n)).filter_map(|n| n.get("outbound").cloned()));
        }
    }
    for r in node.get("refs").and_then(Value::as_array).into_iter().flatten() {
        let gid = r.get("group").and_then(Value::as_str).unwrap_or("");
        let i = r.get("index").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
        if let Some(n) = group(st, gid).and_then(|g| g.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(i)) {
            if usable(n) {
                members.extend(n.get("outbound").cloned());
            }
        }
    }
    let mut out = node.clone();
    out["members"] = json!(members);
    // стратегии Xray (random, roundRobin, leastLoad): участники — выходами Xray, годятся и серверы XHTTP. Нет Xray или ни один
    // участник не переводится — остаётся «наименьший пинг» sing-box / Xray strategies: the members as Xray outbounds, XHTTP
    // servers fit too. No Xray or no member converts: sing-box's "least ping" stays
    if vpncfg::xray_strategy(node).is_some() && has("xray") {
        let plain = |n: &Value| !matches!(n.get("proto").and_then(Value::as_str), Some("chain" | "balancer" | "custom"));
        let mut xm: Vec<Value> = Vec::new();
        if let Some(gid) = node.get("group").and_then(Value::as_str).filter(|g| !g.is_empty()) {
            if let Some(nodes) = group(st, gid).and_then(|g| g.get("nodes")).and_then(Value::as_array) {
                xm.extend(nodes.iter().filter(|n| plain(n)).filter_map(vpncfg::xray_outbound));
            }
        }
        for r in node.get("refs").and_then(Value::as_array).into_iter().flatten() {
            let gid = r.get("group").and_then(Value::as_str).unwrap_or("");
            let i = r.get("index").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
            if let Some(n) = group(st, gid).and_then(|g| g.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(i)) {
                if plain(n) {
                    xm.extend(vpncfg::xray_outbound(n));
                }
            }
        }
        if !xm.is_empty() {
            out["xmembers"] = json!(xm);
            out["viaXray"] = json!(true);
        }
    }
    out
}

// ─── действия / actions ───

// выбрать сервер; VPN включён или должен быть включён (ядро упало) — сразу переключиться, как в старом шелле
// pick a server; if the VPN is on or meant to be on (the core fell over), switch right away, as in the old shell
pub fn select(gid: &str, i: usize) {
    forget_pick_hint();
    let mut v = Vpn::write();
    v.st["selGroup"] = json!(gid);
    v.st["selNode"] = json!(i);
    save(&v.st);
    let reconnect = v.running || flag(&v.st, "wanted");
    drop(v);
    if reconnect {
        self::reconnect();
    }
}

pub fn connect() {
    let mut v = Vpn::write();
    if selected(&v.st).is_none() {
        drop(v);
        set_status(t("выбери сервер"));
        return;
    }
    v.st["wanted"] = json!(true);
    save(&v.st);
    drop(v);
    reconnect();
}

pub fn disconnect() {
    let mut v = Vpn::write();
    v.st["wanted"] = json!(false);
    save(&v.st);
    let proxy = flag(&v.st, "sysProxy");
    drop(v);
    crate::sys::bg(move || {
        if proxy {
            apply_sys_proxy(false, 0);
        }
        stop_core();
    });
    set_status("");
}

pub fn toggle() {
    if Vpn::read().running { disconnect() } else { connect() }
}

fn kill(slot: &Mutex<Option<Child>>) {
    if let Some(mut c) = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

// аккуратная остановка ядра, как в старом шелле: сначала просим выйти самому (SIGINT) — тогда sing-box снимает маршруты и
// правила TUN; убить сразу — правила остаются, и трафик уходит в туннель, которого уже нет. Не вышел за 1,5 с — убиваем
// (nice заменяет себя ядром через exec, так что номер процесса — самого ядра)
// a gentle core stop, as in the old shell: first ask it to exit by itself (SIGINT), so sing-box removes its routes and TUN
// rules; killed straight away, the rules stay and traffic goes into a tunnel that no longer exists. Not gone in 1.5 s: kill
// it (nice replaces itself with the core via exec, so the process id is the core's own)
fn stop_gently(slot: &Mutex<Option<Child>>) {
    let Some(mut c) = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() else { return };
    if matches!(c.try_wait(), Ok(None)) {
        // SAFETY: kill(2) с номером нашего же дочернего процесса, который ещё не собран wait — номер не мог уйти другому
        // SAFETY: kill(2) on our own child's id that hasn't been reaped by wait yet, so the id can't belong to anyone else
        unsafe { libc::kill(c.id() as libc::pid_t, libc::SIGINT) };
        for _ in 0..15 {
            if !matches!(c.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = c.kill();
    let _ = c.wait();
}

// осталось от прошлого запуска шелла (упал, убили) — гасим так же аккуратно, иначе занят TUN и порт
// left over from a previous shell run (crashed, killed): stop it just as gently, otherwise the TUN and the port are taken
fn stop_leftovers() {
    let d = dir();
    let (b, x) = (d.join("sing-box.json"), d.join("xray.json"));
    crate::sys::sh(r#"pkill -INT -f "sing-box run -c $1" && sleep 1.5; pkill -INT -f "xray run -c $2"; true"#,
        &[&b.to_string_lossy(), &x.to_string_lossy()]);
}

fn stop_core() {
    // накопленный трафик — в выбранный узел / the accumulated traffic goes into the chosen node
    let (tu, td) = (TOT_UP.swap(0, Ordering::Relaxed), TOT_DOWN.swap(0, Ordering::Relaxed));
    if tu + td > 0 {
        let mut st = load();
        let gid = st.get("selGroup").and_then(Value::as_str).unwrap_or("").to_string();
        let i = st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
        if let Some(n) = nodes_mut(&mut st, &gid).and_then(|ns| ns.get_mut(i.max(0) as usize)).filter(|_| i >= 0) {
            let up = n.pointer("/traffic/up").and_then(Value::as_u64).unwrap_or(0) + tu;
            let down = n.pointer("/traffic/down").and_then(Value::as_u64).unwrap_or(0) + td;
            n["traffic"] = json!({ "up": up, "down": down });
            save(&st);
        }
    }
    kill(&TRAFFIC);
    stop_gently(&CORE);
    stop_gently(&XRAY);
    UP.store(0, Ordering::Relaxed);
    DOWN.store(0, Ordering::Relaxed);
    LIVE.store(0, Ordering::Relaxed);
    TOUCHED.store(true, Ordering::Relaxed);
}

// собрать конфиг выбранного узла и (пере)запустить ядро / build the chosen node's config and (re)start the core
pub fn reconnect() {
    let (st, has_core) = {
        let v = Vpn::read();
        (v.st.clone(), v.has_core)
    };
    let Some(node) = selected(&st) else { return };
    if !has_core {
        set_status(crate::l10n::v("нет sing-box — поставь пакет sing-box", "sing-box не найден. pacman -S sing-box — и попробуй ещё раз."));
        return;
    }
    let node = resolve(&st, &node);
    let empty = json!({});
    let rules: Vec<Value> = st.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    let o = st.get("opts").unwrap_or(&empty);
    let tun = st.get("tun").and_then(Value::as_bool).unwrap_or(true);
    let port = st.get("port").and_then(Value::as_u64).unwrap_or(2080) as u16;
    // своя конфигурация целиком — как есть (ядро — твоё, правила — твои) / a whole custom configuration goes as is (your
    // core config, your rules)
    let cfg = match node.get("config").filter(|_| node.get("proto").and_then(Value::as_str) == Some("custom")) {
        Some(full) => full.clone(),
        None => vpncfg::build_config(&node, &Opts { tun, port, xray_port: XRAY_PORT, rules: &rules, o }),
    };
    let via_xray = node.get("viaXray").and_then(Value::as_bool).unwrap_or(false);
    // стратегия Xray выбрана, а Xray нет (или серверы ему не подходят) — честно сказать, что работает «наименьший пинг»
    // an Xray strategy is chosen but there's no Xray (or the servers don't fit it): say honestly that "least ping" is working
    if vpncfg::xray_strategy(&node).is_some() && !via_xray {
        toast("sliders", t("эта стратегия требует Xray — пока работает «наименьший пинг»").to_string());
    }
    let needs_xray = via_xray || node.get("needsXray").and_then(Value::as_bool).unwrap_or(false);
    let level = o.get("logLevel").and_then(Value::as_str).unwrap_or("warn").to_string();
    let xray_cfg = if needs_xray { vpncfg::build_xray_config(&node, XRAY_PORT, &level) } else { None };
    let proxy = flag(&st, "sysProxy");
    set_status(t("подключаюсь…"));
    crate::sys::bg(move || {
        stop_core();
        *STARTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
        let d = dir();
        let _ = std::fs::create_dir_all(&d);
        let box_cfg = d.join("sing-box.json");
        if std::fs::write(&box_cfg, serde_json::to_string_pretty(&cfg).unwrap_or_default()).is_err() {
            set_status(t("не удалось записать конфиг"));
            return;
        }
        // сначала проверка конфига: ошибки sing-box показываем, а не молчим / check the config first: sing-box errors are
        // shown rather than swallowed
        let check = crate::sys::run(&["sing-box", "check", "-c", &box_cfg.to_string_lossy()]);
        if !check.ok {
            let last = check.err.lines().last().unwrap_or("").to_string();
            set_status(format!("sing-box: {last}"));
            return;
        }
        if let Some(x) = xray_cfg {
            let xf = d.join("xray.json");
            let _ = std::fs::write(&xf, serde_json::to_string_pretty(&x).unwrap_or_default());
            match Command::new("nice").args(["-n", "5", "xray", "run", "-c"]).arg(&xf).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
                Ok(mut c) => {
                    pipe_log(c.stderr.take(), "[xray] ");
                    *XRAY.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
                }
                Err(_) => {
                    set_status(t("этому серверу нужен Xray, а его нет"));
                    return;
                }
            }
        }
        // ядро — отдельный процесс, чуть ниже приоритетом, чтобы под нагрузкой не отбирать процессор у ввода и отрисовки
        // the core is a separate process, slightly lower priority so under load it doesn't take the CPU from input and drawing
        match Command::new("nice").args(["-n", "5", "sing-box", "run", "-c"]).arg(&box_cfg).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
            Ok(mut c) => {
                pipe_log(c.stderr.take(), "");
                *CORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
                set_status("");
                if proxy {
                    apply_sys_proxy(true, port);
                }
            }
            Err(e) => {
                set_status(format!("sing-box: {e}"));
                return;
            }
        }
        start_traffic();
        std::thread::sleep(Duration::from_millis(1500));
        test_current();
    });
}

fn pipe_log(err: Option<std::process::ChildStderr>, prefix: &'static str) {
    let Some(err) = err else { return };
    std::thread::spawn(move || {
        for l in BufReader::new(err).lines().map_while(Result::ok) {
            // цвета ANSI из журнала долой / strip ANSI colours from the log
            let mut clean = String::with_capacity(l.len());
            let mut esc = false;
            for ch in l.chars() {
                if ch == '\u{1b}' {
                    esc = true;
                } else if esc {
                    if ch.is_ascii_alphabetic() {
                        esc = false;
                    }
                } else {
                    clean.push(ch);
                }
            }
            // ошибки при запуске (первые 8 с) — в строку состояния; дальше ERROR — это обычные оборванные соединения.
            // FATAL — всегда (как в старом шелле)
            // errors at start (the first 8 s) go to the status line; after that ERROR is just ordinary dropped connections.
            // FATAL always does (as in the old shell)
            let early = STARTED.lock().ok().and_then(|s| *s).is_some_and(|t0| t0.elapsed() < Duration::from_secs(8));
            if let Some(at) = clean.find("FATAL").or_else(|| clean.find("ERROR").filter(|_| early)) {
                set_status(format!("{prefix}{}", clean[at..].chars().take(200).collect::<String>()));
            }
            log_line(format!("{prefix}{clean}"));
        }
    });
}

// скорость — из API sing-box: строка JSON раз в секунду / the speed from the sing-box API: a JSON line once a second
fn start_traffic() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(1000));
        let Ok(mut c) = Command::new("curl").args(["-sN", "http://127.0.0.1:9090/traffic"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let out = c.stdout.take();
        *TRAFFIC.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
        let Some(out) = out else { return };
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&l) {
                let (u, d) = (v.get("up").and_then(Value::as_u64).unwrap_or(0), v.get("down").and_then(Value::as_u64).unwrap_or(0));
                UP.store(u, Ordering::Relaxed);
                DOWN.store(d, Ordering::Relaxed);
                TOT_UP.fetch_add(u, Ordering::Relaxed);
                TOT_DOWN.fetch_add(d, Ordering::Relaxed);
            }
        }
    });
}

fn delay(api: u16, tag: &str) -> i64 {
    let url = format!("http://127.0.0.1:{api}/proxies/{tag}/delay?timeout=4500&url={}", urlencode(TEST_URL));
    let o = crate::sys::run(&["curl", "-s", "-m", "6", &url]);
    serde_json::from_str::<Value>(&o.out).ok().and_then(|v| v.get("delay").and_then(Value::as_i64)).filter(|d| *d > 0).unwrap_or(-1)
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// проверка текущего подключения — как «подключено, нажмите для проверки» в Exclave
// checking the current connection, like "connected, tap to check" in Exclave
pub fn test_current() {
    crate::sys::bg(|| {
        LIVE.store(delay(9090, "proxy"), Ordering::Relaxed);
        TOUCHED.store(true, Ordering::Relaxed);
    });
}

// пинг группы: временный sing-box со всеми узлами, задержка — настоящим запросом через каждый, по 8 разом. Узлам через
// Xray — время TCP-соединения с сервером (Xray на время проверки не поднимаем); цепочки и балансировщики не меряем
// pinging a group: a temporary sing-box with every node, latency by a real request through each, 8 at a time. Nodes via
// Xray get the TCP connect time to the server (Xray isn't brought up for the check); chains and balancers aren't measured
pub fn ping(gid: &str) {
    if !PINGING.lock().map(|p| p.is_empty()).unwrap_or(false) {
        return;
    }
    let nodes: Vec<Value> = group(&Vpn::read().st, gid).and_then(|g| g.get("nodes")).and_then(Value::as_array).cloned().unwrap_or_default();
    if nodes.is_empty() {
        return;
    }
    *PINGING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = gid.to_string();
    TOUCHED.store(true, Ordering::Relaxed);
    let gid = gid.to_string();
    crate::sys::bg(move || {
        let f = dir().join("ping.json");
        let _ = std::fs::write(&f, vpncfg::build_test_config(&nodes, PING_API).to_string());
        let child = Command::new("sing-box").args(["run", "-c"]).arg(&f).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        std::thread::sleep(Duration::from_millis(1200));
        let mut results: Vec<(usize, i64)> = Vec::new();
        let idx: Vec<usize> = (0..nodes.len()).collect();
        for chunk in idx.chunks(8) {
            let handles: Vec<_> = chunk.iter().map(|&i| {
                let n = nodes[i].clone();
                std::thread::spawn(move || {
                    let proto = n.get("proto").and_then(Value::as_str).unwrap_or("");
                    if matches!(proto, "chain" | "balancer" | "custom") {
                        return (i, i64::MIN);
                    }
                    if n.get("needsXray").and_then(Value::as_bool).unwrap_or(false) {
                        return (i, tcp_ping(&n));
                    }
                    (i, delay(PING_API, &format!("n{i}")))
                })
            }).collect();
            results.extend(handles.into_iter().filter_map(|h| h.join().ok()));
        }
        if let Some(mut c) = child {
            let _ = c.kill();
            let _ = c.wait();
        }
        // записываем в state.json и перечитываем в сервисе / write into state.json and reread in the service
        let mut st = load();
        if let Some(g) = st.get_mut("groups").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|g| g.get("id").and_then(Value::as_str) == Some(&gid))) {
            if let Some(ns) = g.get_mut("nodes").and_then(Value::as_array_mut) {
                for (i, ms) in results.into_iter().filter(|(_, ms)| *ms != i64::MIN) {
                    if let Some(n) = ns.get_mut(i) {
                        n["ping"] = json!(ms);
                    }
                }
            }
        }
        save(&st);
        *PINGING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = String::new();
        TOUCHED.store(true, Ordering::Relaxed);
    });
}

fn tcp_ping(n: &Value) -> i64 {
    use std::net::{TcpStream, ToSocketAddrs};
    let host = n.get("server").and_then(Value::as_str).unwrap_or("");
    let port = n.get("port").and_then(Value::as_u64).unwrap_or(0) as u16;
    let Some(addr) = (host, port).to_socket_addrs().ok().and_then(|mut a| a.next()) else { return -1 };
    let t0 = std::time::Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
        Ok(_) => t0.elapsed().as_millis() as i64,
        Err(_) => -1,
    }
}

// остановить ядро при выходе шелла, чтобы не висел туннель / stop the core when the shell exits so no tunnel is left hanging
pub fn shutdown() {
    stop_core();
}

// для `prismshell ipc vpn`: короткое состояние / for `prismshell ipc vpn`: a short state
pub fn describe() -> String {
    let v = Vpn::read();
    let name = selected(&v.st).and_then(|n| n.get("name").and_then(Value::as_str).map(String::from)).unwrap_or_default();
    if v.running {
        format!("on · {name} · ↓{} ↑{}{}", crate::net::rate(v.down as f64), crate::net::rate(v.up as f64),
                if v.live > 0 { format!(" · {} ms", v.live) } else { String::new() })
    } else if !v.status.is_empty() {
        format!("off · {}", v.status)
    } else {
        format!("off{}", if name.is_empty() { String::new() } else { format!(" · {name}") })
    }
}

// ─── правка списка (окно VPN: «+» и «⋮») / editing the list (the VPN window: "+" and "⋮") ───

fn nodes_mut<'a>(st: &'a mut Value, gid: &str) -> Option<&'a mut Vec<Value>> {
    st.get_mut("groups")?.as_array_mut()?.iter_mut().find(|g| g.get("id").and_then(Value::as_str) == Some(gid))?
        .get_mut("nodes")?.as_array_mut()
}

fn uid() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}", t)
}

// поменять узлы группы и сохранить выбор: выбранный узел ищется в новом списке по своему ключу
// change a group's nodes and keep the selection: the chosen node is looked up in the new list by its key
fn edit_nodes(gid: &str, f: impl FnOnce(&mut Vec<Value>)) {
    let mut v = Vpn::write();
    let sel_key = selected(&v.st).filter(|_| v.st.get("selGroup").and_then(Value::as_str) == Some(gid)).map(|n| crate::vpnparse::node_key(&n));
    let Some(ns) = nodes_mut(&mut v.st, gid) else { return };
    f(ns);
    if let Some(k) = sel_key {
        let i = ns.iter().position(|n| crate::vpnparse::node_key(n) == k).map(|i| i as i64).unwrap_or(-1);
        v.st["selNode"] = json!(i);
    }
    save(&v.st);
}

// группа для добавленного вручную: открытая ручная, иначе первая ручная, иначе новая «мои»
// the group for things added by hand: the open manual one, else the first manual one, else a new "mine"
fn manual_group(st: &mut Value, prefer: &str) -> String {
    let is_manual = |g: &Value| g.get("type").and_then(Value::as_str) != Some("sub");
    let gs = groups(st);
    if let Some(g) = gs.iter().find(|g| g.get("id").and_then(Value::as_str) == Some(prefer)).filter(|g| is_manual(g)) {
        return g.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    }
    if let Some(g) = gs.iter().find(|g| is_manual(g)) {
        return g.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    }
    let id = uid();
    if !st.get("groups").is_some_and(Value::is_array) {
        st["groups"] = json!([]);
    }
    if let Some(a) = st.get_mut("groups").and_then(Value::as_array_mut) {
        a.push(json!({ "id": id, "name": t("мои"), "type": "manual", "nodes": [] }));
    }
    id
}

// добавить узлы; вернуть группу, куда легли / add nodes; return the group they went into
pub fn add_nodes(prefer: &str, nodes: Vec<Value>) -> String {
    let mut v = Vpn::write();
    let gid = manual_group(&mut v.st, prefer);
    if let Some(ns) = nodes_mut(&mut v.st, &gid) {
        ns.extend(nodes);
    }
    save(&v.st);
    gid
}

fn toast(icon: &str, text: String) {
    crate::toast::show(icon, text, Duration::from_millis(2600));
}

fn import_text(prefer: &str, text: &str, from: &str) -> Option<String> {
    let nodes = crate::vpnparse::parse_text(text);
    if nodes.is_empty() {
        toast("info", format!("{}{from}", t("серверов не нашлось: ")));
        return None;
    }
    let n = nodes.len();
    let gid = add_nodes(prefer, nodes);
    toast("check", format!("{}{n}", t("добавлено серверов: ")));
    Some(gid)
}

pub fn import_clipboard(prefer: &str) -> Option<String> {
    let text = crate::sys::run(&["wl-paste", "-n"]).out;
    if let Some(url) = sub_url(&text) {
        return Some(add_subscription(&url));
    }
    import_text(prefer, &text, t("в буфере обмена"))
}

// ссылка на подписку — один адрес http(s) с путём или запросом (/sub/…, ?token=…). Без пути — это может быть сервер-прокси
// https://логин:пароль@хост:порт, его разбирает vpnparse
// a subscription link: a single http(s) address with a path or a query (/sub/…, ?token=…). Without a path it may be a proxy
// server https://login:password@host:port, which vpnparse handles
fn sub_url(text: &str) -> Option<String> {
    let u = text.trim();
    let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://"))?;
    if u.chars().any(char::is_whitespace) {
        return None;
    }
    let rest = rest.split('#').next().unwrap_or("");
    let (auth, tail) = rest.find(['/', '?']).map(|i| rest.split_at(i)).unwrap_or((rest, ""));
    (tail.len() > 1 && !auth.contains('@')).then(|| u.to_string())
}

// новая подписка: имя — по адресу, обновление — сразу / a new subscription: named after the address, updated right away
pub fn add_subscription(url: &str) -> String {
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', '?', ':']).next().unwrap_or("").to_string();
    let id = uid();
    {
        let mut v = Vpn::write();
        if !v.st.get("groups").is_some_and(Value::is_array) {
            v.st["groups"] = json!([]);
        }
        if let Some(a) = v.st.get_mut("groups").and_then(Value::as_array_mut) {
            a.push(json!({ "id": id, "name": if host.is_empty() { t("подписка").to_string() } else { host }, "type": "sub", "url": url,
                           "ua": "", "headers": "", "interval": 12, "updated": 0, "info": {}, "nodes": [] }));
        }
        save(&v.st);
    }
    toast("refresh", t("подписка добавлена — обновляю").to_string());
    update_sub(&id);
    id
}

pub fn import_file(prefer: String, done: impl FnOnce(String) + Send + 'static) {
    crate::sys::bg(move || {
        let o = crate::sys::sh(r#"if command -v zenity >/dev/null; then zenity --file-selection --title="$1";
            elif command -v kdialog >/dev/null; then kdialog --title "$1" --getopenfilename "$HOME"; else exit 3; fi"#, &[t("Файл с серверами")]);
        let path = o.out.trim().to_string();
        if path.is_empty() {
            if !o.ok && o.err.is_empty() {
                toast("info", crate::l10n::v("нужен zenity или kdialog", "выбрать файл нечем. поставь zenity или kdialog.").to_string());
            }
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if let Some(gid) = import_text(&prefer, &text, t("в файле")) {
            done(gid);
        }
    });
}

// своя конфигурация — JSON из буфера: целый конфиг ядра или один выход
// a custom configuration: JSON from the clipboard, a whole core config or a single outbound
pub fn add_custom(prefer: &str) -> Option<String> {
    let text = crate::sys::run(&["wl-paste", "-n"]).out;
    let node = match crate::vpnparse::custom(&text) {
        Some(crate::vpnparse::Custom::Full(j)) => json!({ "name": t("своя конфигурация"), "proto": "custom", "config": j }),
        Some(crate::vpnparse::Custom::Outbound(o)) => {
            let ty = o.get("type").and_then(Value::as_str).unwrap_or("").to_string();
            let name = o.get("tag").and_then(Value::as_str).filter(|x| !x.is_empty()).map(String::from).unwrap_or_else(|| ty.clone());
            let mut ob = o.clone();
            if let Some(m) = ob.as_object_mut() {
                m.remove("tag");
            }
            json!({ "name": name, "proto": if ty == "shadowsocks" { "ss" } else { &ty }, "server": o.get("server").cloned().unwrap_or(json!("")),
                    "port": o.get("server_port").cloned().unwrap_or(json!(0)), "outbound": ob, "needsXray": false })
        }
        None => {
            toast("info", crate::l10n::v("скопируй JSON конфига или выхода и нажми ещё раз",
                "в буфере не JSON. скопируй конфиг sing-box или один выход — и нажми ещё раз.").to_string());
            return None;
        }
    };
    let gid = add_nodes(prefer, vec![node]);
    toast("check", t("своя конфигурация добавлена").to_string());
    Some(gid)
}

// балансировщик над группой: «наименьший пинг», проверка раз в 3 минуты
// a balancer over a group: "least ping", checked every 3 minutes
pub fn add_balancer(over: &str) -> Option<String> {
    let name = group(&Vpn::read().st, over).and_then(|g| g.get("name").and_then(Value::as_str).map(String::from)).unwrap_or_default();
    let node = json!({ "name": format!("{}{name}", t("балансировщик · ")), "proto": "balancer", "strategy": "leastPing", "group": over, "interval": 180 });
    let gid = add_nodes(over, vec![node]);
    toast("check", t("балансировщик добавлен").to_string());
    Some(gid)
}

// ─── прокси-цепочка: собирается кликами по серверам / a proxy chain: assembled by clicking servers ───
static DRAFT: Mutex<Option<Vec<(String, usize)>>> = Mutex::new(None);

pub fn draft() -> Option<Vec<(String, usize)>> {
    DRAFT.lock().ok().and_then(|d| d.clone())
}

pub fn draft_start() {
    *DRAFT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Vec::new());
    TOUCHED.store(true, Ordering::Relaxed);
}

pub fn draft_cancel() {
    *DRAFT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    TOUCHED.store(true, Ordering::Relaxed);
}

pub fn draft_add(gid: &str, i: usize) {
    if let Some(d) = DRAFT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
        d.push((gid.to_string(), i));
    }
    TOUCHED.store(true, Ordering::Relaxed);
}

pub fn draft_save(prefer: &str) {
    let Some(d) = DRAFT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() else { return };
    let st = Vpn::read().st.clone();
    let picked: Vec<Value> = d.iter().filter_map(|(g, i)| group(&st, g).and_then(|g| g.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(*i)).cloned()).collect();
    let usable: Vec<&Value> = picked.iter().filter(|n| n.get("outbound").is_some() && !n.get("needsXray").and_then(Value::as_bool).unwrap_or(false)).collect();
    if usable.len() < 2 {
        toast("info", crate::l10n::v("в цепочке нужно хотя бы два сервера", "цепочка из одного звена — это просто сервер. нужно хотя бы два.").to_string());
        TOUCHED.store(true, Ordering::Relaxed);
        return;
    }
    let name = usable.iter().map(|n| n.get("name").and_then(Value::as_str).unwrap_or("?")).collect::<Vec<_>>().join(" → ");
    let hops: Vec<Value> = usable.iter().filter_map(|n| n.get("outbound").cloned()).collect();
    add_nodes(prefer, vec![json!({ "name": name, "proto": "chain", "hops": hops })]);
    toast("check", t("цепочка добавлена").to_string());
}

// ─── «⋮» для группы / "⋮" for a group ───

pub fn reset_traffic(gid: &str) {
    edit_nodes(gid, |ns| ns.iter_mut().for_each(|n| { n.as_object_mut().map(|m| m.remove("traffic")); }));
}

pub fn dedup(gid: &str) {
    let mut removed = 0;
    edit_nodes(gid, |ns| {
        let mut seen = std::collections::HashSet::new();
        let before = ns.len();
        ns.retain(|n| seen.insert(crate::vpnparse::node_key(n)));
        removed = before - ns.len();
    });
    toast("check", format!("{}{removed}", t("убрано повторов: ")));
}

pub fn reset_tests(gid: &str) {
    edit_nodes(gid, |ns| ns.iter_mut().for_each(|n| { n.as_object_mut().map(|m| m.remove("ping")); }));
}

pub fn remove_unavailable(gid: &str) {
    let mut removed = 0;
    edit_nodes(gid, |ns| {
        let before = ns.len();
        ns.retain(|n| n.get("ping").and_then(Value::as_i64) != Some(-1));
        removed = before - ns.len();
    });
    toast("check", format!("{}{removed}", t("убрано недоступных: ")));
}

pub fn remove_node(gid: &str, i: usize) {
    let mut v = Vpn::write();
    let sel = v.st.get("selGroup").and_then(Value::as_str) == Some(gid);
    let cur = v.st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
    let Some(ns) = nodes_mut(&mut v.st, gid) else { return };
    if i >= ns.len() {
        return;
    }
    ns.remove(i);
    if sel {
        let ni = if cur == i as i64 { -1 } else if cur > i as i64 { cur - 1 } else { cur };
        v.st["selNode"] = json!(ni);
    }
    save(&v.st);
}

// перенести сервер в другую группу (перетаскиванием на вкладку, неко, 15.12); выбранный для подключения едет с выбором
// move a server to another group (by dragging it onto a tab, neko, 15 Dec); the one chosen for connecting keeps being chosen
pub fn move_node(from: &str, i: usize, to: &str) -> bool {
    if from == to {
        return false;
    }
    let mut v = Vpn::write();
    let sel_here = v.st.get("selGroup").and_then(Value::as_str) == Some(from);
    let cur = v.st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
    let Some(node) = nodes_mut(&mut v.st, from).and_then(|ns| (i < ns.len()).then(|| ns.remove(i))) else { return false };
    let Some(dst) = nodes_mut(&mut v.st, to) else {
        // группы нет — вернуть на место / no such group: put it back
        if let Some(ns) = nodes_mut(&mut v.st, from) {
            ns.insert(i.min(ns.len()), node);
        }
        return false;
    };
    dst.push(node);
    let at = dst.len() - 1;
    if sel_here {
        if cur == i as i64 {
            v.st["selGroup"] = json!(to);
            v.st["selNode"] = json!(at);
        } else if cur > i as i64 {
            v.st["selNode"] = json!(cur - 1);
        }
    }
    save(&v.st);
    true
}

pub fn set_sort(gid: &str, mode: &str) {
    let mut v = Vpn::write();
    if let Some(g) = v.st.get_mut("groups").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|g| g.get("id").and_then(Value::as_str) == Some(gid))) {
        g["sort"] = json!(mode);
    }
    save(&v.st);
}

// порядок показа: индексы узлов (выбор — всегда по настоящему индексу) / the display order: node indices (selection always uses
// the real index)
pub fn order(g: &Value) -> Vec<usize> {
    let ns: Vec<Value> = g.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut idx: Vec<usize> = (0..ns.len()).collect();
    match g.get("sort").and_then(Value::as_str).unwrap_or("") {
        "ping" => idx.sort_by_key(|&i| match ns[i].get("ping").and_then(Value::as_i64) { None => i64::MAX - 1, Some(p) if p < 0 => i64::MAX, Some(p) => p }),
        "name" => idx.sort_by_key(|&i| ns[i].get("name").and_then(Value::as_str).unwrap_or("").to_lowercase()),
        _ => {}
    }
    idx
}

// обновить подписку — как в старом шелле: тот же адрес, User-Agent и заголовки из группы; не вышло напрямую, а VPN
// включён — ещё раз через сам VPN. Трафик и срок — из заголовка subscription-userinfo. Форматы — все, что понимает
// vpnparse.rs: ссылки, base64, JSON sing-box и Xray (Happ, v2rayNG), YAML Clash
// update a subscription, as in the old shell: the same address, User-Agent and headers from the group; if it fails directly
// and the VPN is on, try again through the VPN itself. Traffic and expiry come from the subscription-userinfo header.
// Formats: everything vpnparse.rs understands: links, base64, sing-box and Xray JSON (Happ, v2rayNG), Clash YAML
pub fn update_sub(gid: &str) {
    let gid = gid.to_string();
    crate::sys::bg(move || fetch_sub(&gid, false));
}

// то же, но в этом потоке; quiet — без тоста (автообновление) / the same, but in this thread; quiet: no toast (auto-update)
fn fetch_sub(gid: &str, quiet: bool) {
    let (g, running, port) = {
        let v = Vpn::read();
        (group(&v.st, gid).cloned(), v.running, v.st.get("port").and_then(Value::as_u64).unwrap_or(2080))
    };
    let Some(g) = g else { return };
    let url = g.get("url").and_then(Value::as_str).unwrap_or("").to_string();
    if url.is_empty() {
        return;
    }
    let gid = gid.to_string();
    // автообновление идёт молча: его неудача — строка в журнале, а не красная надпись, о которой не просили
    // an auto-update runs quietly: its failure is a line in the log, not a red message nobody asked for
    let fail = |msg: String| if quiet { log_line(format!("[sub] {msg}")) } else { set_status(msg) };
    if !quiet {
        set_status(t("обновляю подписку…"));
    }
    {
        // у каждой подписки своя временная папка: автообновление может идти рядом с ручным
        // each subscription gets its own temp folder: an auto-update may run next to a manual one
        let tmp = dir().join(format!("sub-tmp-{gid}"));
        let _ = std::fs::create_dir_all(&tmp);
        let (hf, bf) = (tmp.join("h"), tmp.join("b"));
        let mut base: Vec<String> = ["-sS", "-L", "--connect-timeout", "5", "--speed-time", "5", "--speed-limit", "1", "--max-time", "25", "-D"]
            .iter().map(|x| x.to_string()).collect();
        base.push(hf.to_string_lossy().into_owned());
        base.push("-o".into());
        base.push(bf.to_string_lossy().into_owned());
        let ua = g.get("ua").and_then(Value::as_str).unwrap_or("");
        if !ua.is_empty() {
            base.push("-A".into());
            base.push(ua.into());
        }
        for h in g.get("headers").and_then(Value::as_str).unwrap_or("").lines().map(str::trim).filter(|h| h.contains(':')) {
            base.push("-H".into());
            base.push(h.into());
        }
        let fetch = |proxy: Option<String>| {
            let mut args: Vec<String> = vec!["curl".into()];
            if let Some(p) = proxy {
                args.push("-x".into());
                args.push(p);
            }
            args.extend(base.iter().cloned());
            args.push(url.clone());
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            crate::sys::run(&refs)
        };
        let mut o = fetch(None);
        if !o.ok && running {
            o = fetch(Some(format!("socks5h://127.0.0.1:{port}")));
        }
        let body = std::fs::read_to_string(&bf).unwrap_or_default();
        let heads: std::collections::HashMap<String, String> = std::fs::read_to_string(&hf).unwrap_or_default().lines()
            .filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))).collect();
        let _ = std::fs::remove_dir_all(&tmp);
        if !o.ok {
            let err = o.err.lines().last().unwrap_or("").to_string();
            log_line(format!("[sub] curl: {err}"));
            if !quiet {
                set_status(format!("{}{err}", t("подписка не ответила: ")));
            }
            return;
        }
        let nodes = crate::vpnparse::parse_text(&body);
        if nodes.is_empty() {
            let b = body.trim_start();
            fail(String::from(if b.is_empty() { t("сервер прислал пустой ответ — возможно, не нравится User-Agent или заголовки") }
                else if b.contains("happ://crypt") { t("сервер прислал зашифрованные ссылки Happ (happ://crypt) — их открывает только Happ") }
                else if b.starts_with('<') { t("вместо подписки пришла веб-страница — проверь ссылку или User-Agent") }
                else { t("формат подписки не распознан") }));
            return;
        }
        // трафик и срок: upload=…; download=…; total=…; expire=… / traffic and expiry
        let mut info = serde_json::Map::new();
        for kv in heads.get("subscription-userinfo").map(String::as_str).unwrap_or("").split(';') {
            if let Some((k, v)) = kv.trim().split_once('=') {
                if let Ok(n) = v.trim().parse::<u64>() {
                    info.insert(k.trim().to_string(), json!(n));
                }
            }
        }
        let n = nodes.len();
        edit_nodes(&gid, move |ns| *ns = nodes);
        {
            let mut v = Vpn::write();
            if let Some(g) = v.st.get_mut("groups").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|g| g.get("id").and_then(Value::as_str) == Some(&gid))) {
                g["updated"] = json!(chrono::Local::now().timestamp_millis());
                if !info.is_empty() {
                    g["info"] = Value::Object(info);
                }
            }
            save(&v.st);
        }
        if !quiet {
            set_status("");
            toast("check", format!("{}{n}", t("подписка обновлена, серверов: ")));
        }
    }
}

// правка балансировщика: чьи серверы в нём и как часто проверять / editing a balancer: whose servers are in it and how often
// to check
pub fn set_balancer(gid: &str, i: usize, over: Option<String>, interval: Option<u64>) {
    let mut v = Vpn::write();
    if let Some(n) = nodes_mut(&mut v.st, gid).and_then(|ns| ns.get_mut(i)) {
        if let Some(g) = over {
            n["group"] = json!(g);
        }
        if let Some(iv) = interval {
            n["interval"] = json!(iv);
        }
    }
    save(&v.st);
    let reconnect = v.running && v.st.get("selGroup").and_then(Value::as_str) == Some(gid) && v.st.get("selNode").and_then(Value::as_i64) == Some(i as i64);
    drop(v);
    if reconnect {
        self::reconnect();
    }
}

// стратегия балансировщика: leastPing (sing-box) или random / roundRobin / leastLoad (Xray) / a balancer's strategy
pub fn set_balancer_strategy(gid: &str, i: usize, strategy: &str) {
    let mut v = Vpn::write();
    if let Some(n) = nodes_mut(&mut v.st, gid).and_then(|ns| ns.get_mut(i)) {
        n["strategy"] = json!(strategy);
    }
    save(&v.st);
    let reconnect = v.running && v.st.get("selGroup").and_then(Value::as_str) == Some(gid) && v.st.get("selNode").and_then(Value::as_i64) == Some(i as i64);
    drop(v);
    if reconnect {
        self::reconnect();
    }
}

// ─── имена и группы / names and groups ───

// переименовать сервер; у подписки имя вернётся при следующем обновлении — это её список
// rename a server; in a subscription the name comes back on the next update: it's the subscription's list
pub fn rename_node(gid: &str, i: usize, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let mut v = Vpn::write();
    if let Some(n) = nodes_mut(&mut v.st, gid).and_then(|ns| ns.get_mut(i)) {
        n["name"] = json!(name);
    }
    save(&v.st);
}

fn group_mut<'a>(st: &'a mut Value, gid: &str) -> Option<&'a mut Value> {
    st.get_mut("groups")?.as_array_mut()?.iter_mut().find(|g| g.get("id").and_then(Value::as_str) == Some(gid))
}

// поле группы (подписки): ссылка, User-Agent, заголовки, интервал / a group's (subscription's) field: the link, User-Agent,
// headers, the interval
pub fn set_group_field(gid: &str, key: &str, val: Value) {
    let mut v = Vpn::write();
    if let Some(g) = group_mut(&mut v.st, gid) {
        g[key] = val;
    }
    save(&v.st);
}

pub fn rename_group(gid: &str, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let mut v = Vpn::write();
    if let Some(g) = group_mut(&mut v.st, gid) {
        g["name"] = json!(name);
    }
    save(&v.st);
}

// удалить группу; была выбрана — выбор снимается, а VPN выключается (старый шелл делал так же)
// remove a group; if it was the chosen one the choice is cleared and the VPN goes off (the old shell did the same)
pub fn remove_group(gid: &str) {
    let mut v = Vpn::write();
    if let Some(a) = v.st.get_mut("groups").and_then(Value::as_array_mut) {
        a.retain(|g| g.get("id").and_then(Value::as_str) != Some(gid));
    }
    let was = v.st.get("selGroup").and_then(Value::as_str) == Some(gid);
    if was {
        v.st["selGroup"] = json!("");
        v.st["selNode"] = json!(-1);
    }
    save(&v.st);
    let off = was && v.running;
    drop(v);
    if off {
        disconnect();
    }
}

// ─── настройки (Настройки → VPN) / settings (Settings → VPN) ───

// поменял настройку при включённом VPN — переподключаемся, но не на каждый щелчок: через 0,7 с тишины
// a setting changed while the VPN is on: reconnect, but not on every click: after 0.7 s of quiet
static APPLY: AtomicU64 = AtomicU64::new(0);

fn apply_later() {
    let n = APPLY.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        if APPLY.load(Ordering::Relaxed) == n && Vpn::read().running {
            reconnect();
        }
    });
}

fn edit_state(f: impl FnOnce(&mut Value)) {
    let mut v = Vpn::write();
    f(&mut v.st);
    save(&v.st);
}

pub fn set_opt(k: &str, val: Value) {
    edit_state(|st| st["opts"][k] = val);
    apply_later();
}

pub fn set_port(p: u16) {
    if p < 1024 {
        return;
    }
    edit_state(|st| st["port"] = json!(p));
    let v = Vpn::read();
    if v.running && flag(&v.st, "sysProxy") {
        crate::sys::bg(move || apply_sys_proxy(true, p));
    }
    drop(v);
    apply_later();
}

// tun — весь трафик или только прокси; restore — подниматься после перезагрузки; sysProxy — системный прокси, пока VPN включён
// tun: all traffic or only the proxy; restore: come back after a reboot; sysProxy: the system proxy while the VPN is on
pub fn set_flag(k: &'static str, on: bool) {
    edit_state(|st| st[k] = json!(on));
    match k {
        "tun" => apply_later(),
        "sysProxy" => {
            let v = Vpn::read();
            let (running, port) = (v.running, v.st.get("port").and_then(Value::as_u64).unwrap_or(2080) as u16);
            drop(v);
            if running || !on {
                crate::sys::bg(move || apply_sys_proxy(on && running, port));
            }
        }
        _ => {}
    }
}

// системный прокси: программы, которые его слушают (GNOME/GTK, KDE, многие браузеры), идут через 127.0.0.1:порт. В отличие
// от старого шелла — только пока VPN включён: прокси без ядра — это интернет, который не работает
// the system proxy: apps that listen to it (GNOME/GTK, KDE, many browsers) go through 127.0.0.1:port. Unlike the old shell,
// only while the VPN is on: a proxy without the core is an internet that doesn't work
fn apply_sys_proxy(on: bool, port: u16) {
    crate::sys::sh(r#"on="$1"; p="$2"
        if [ "$on" = 1 ]; then gsettings set org.gnome.system.proxy mode manual
          for t in http https socks; do gsettings set org.gnome.system.proxy.$t host 127.0.0.1; gsettings set org.gnome.system.proxy.$t port "$p"; done
        else gsettings set org.gnome.system.proxy mode none; fi 2>/dev/null
        if command -v kwriteconfig6 >/dev/null; then
          kwriteconfig6 --file kioslaverc --group "Proxy Settings" --key ProxyType "$([ "$on" = 1 ] && echo 1 || echo 0)"
          for k in httpProxy httpsProxy socksProxy; do kwriteconfig6 --file kioslaverc --group "Proxy Settings" --key $k "http://127.0.0.1 $p"; done
        fi; true"#, &[if on { "1" } else { "0" }, &port.to_string()]);
}

// ─── маршруты: {id, name, on, domains, ips, processes, outbound: direct | proxy | block}, сверху вниз, первое совпадение ───
// ─── routes: {id, name, on, domains, ips, processes, outbound: direct | proxy | block}, top to bottom, first match ───

pub fn rules(st: &Value) -> Vec<Value> {
    st.get("rules").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn edit_rules(f: impl FnOnce(&mut Vec<Value>)) {
    edit_state(|st| {
        let mut rs = rules(st);
        f(&mut rs);
        st["rules"] = json!(rs);
    });
    apply_later();
}

pub fn add_rule(mut r: Value) {
    r["id"] = json!(uid());
    if r.get("on").is_none() {
        r["on"] = json!(true);
    }
    edit_rules(|rs| rs.push(r));
}

pub fn set_rule(id: &str, patch: Value) {
    edit_rules(|rs| {
        if let (Some(r), Some(p)) = (rs.iter_mut().find(|r| r.get("id").and_then(Value::as_str) == Some(id)), patch.as_object()) {
            for (k, v) in p {
                r[k] = v.clone();
            }
        }
    });
}

pub fn remove_rule(id: &str) {
    edit_rules(|rs| rs.retain(|r| r.get("id").and_then(Value::as_str) != Some(id)));
}

pub fn move_rule(id: &str, d: i64) {
    edit_rules(|rs| {
        if let Some(i) = rs.iter().position(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
            let j = i as i64 + d;
            if j >= 0 && (j as usize) < rs.len() {
                rs.swap(i, j as usize);
            }
        }
    });
}

// ─── запуск шелла / the shell's start ───

// VPN в шелле можно выключить целиком (Настройки → VPN): тогда ни значка, ни плитки, ни автоподключения
// the VPN can be turned off in the shell entirely (Settings → VPN): then no icon, no tile, no auto-connect
pub fn enabled() -> bool {
    crate::theme::Theme::read().b("vpnEnabled", true)
}

pub fn set_enabled(on: bool) {
    if !on && Vpn::read().running {
        disconnect();
    }
    crate::theme::set_setting("vpnEnabled", json!(on));
}

// при запуске: прибрать ядро, оставшееся от прошлого запуска; был подключён при выключении и «восстанавливать» включено —
// подключиться снова (так же переживается и перезапуск шелла). Раз в 30 минут — подписки, у которых вышел их интервал
// at start: clean up a core left from the previous run; if it was connected at shutdown and "restore" is on, connect again
// (a shell restart survives the same way). Every 30 minutes: subscriptions whose interval has passed
pub fn start() {
    if !enabled() {
        return;
    }
    std::thread::spawn(|| {
        let st = load();
        stop_leftovers();
        if flag(&st, "sysProxy") {
            apply_sys_proxy(false, 0);
        }
        if flag(&st, "restore") && flag(&st, "wanted") && selected(&st).is_some() {
            reconnect();
        }
        // первая проверка — чуть погодя: сеть после входа поднимается не сразу / the first check a bit later: the network
        // isn't up right after login
        std::thread::sleep(Duration::from_secs(45));
        loop {
            if enabled() {
                let now = chrono::Local::now().timestamp_millis();
                let due: Vec<String> = groups(&Vpn::read().st).iter()
                    .filter(|g| g.get("type").and_then(Value::as_str) == Some("sub"))
                    .filter(|g| {
                        let upd = g.get("updated").and_then(Value::as_i64).unwrap_or(0);
                        // 0 — только вручную (Подписки → «Обновлять: вручную») / 0 means manual only
                        let hours = match g.get("interval").and_then(Value::as_i64) { Some(0) => return false, Some(h) if h > 0 => h, _ => 12 };
                        now - upd > hours * 3_600_000
                    })
                    .filter_map(|g| g.get("id").and_then(Value::as_str).map(String::from)).collect();
                for gid in due {
                    fetch_sub(&gid, true);
                }
            }
            std::thread::sleep(Duration::from_secs(30 * 60));
        }
    });
}
