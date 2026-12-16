// сеть через nmcli (NetworkManager) — как Net.qml в старом шелле: Wi-Fi (список, подключение, пароль, настройки сети)
// и провод (кабель, USB-модем, мобильная сеть). Опрос: провод — раз в 5 с, список Wi-Fi — раз в 15 с (и сразу после действий)
// the network via nmcli (NetworkManager), like Net.qml in the old shell: Wi-Fi (list, connect, password, network settings)
// and wired (cable, USB modem, mobile network). Polling: wired every 5 s, the Wi-Fi list every 15 s (and right after actions)

use std::time::{Duration, Instant};

use amane::Service;
use md5::Digest;

use crate::l10n::t;
use crate::sys::{self, bg, fields};

#[derive(Clone, Debug, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
    pub saved: bool,
    // защита как есть (WPA2…) и частота, МГц / the security as is (WPA2…) and the frequency, MHz
    pub security: String,
    pub freq: u32,
    // скорость соединения с точкой, Мбит/с (о чём договорились адаптер и роутер) — грубая оценка «сколько можно выжать»
    // the link rate with the access point, Mbit/s (what the adapter and the router agreed on): a rough "how much you can get"
    pub rate: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wired {
    pub kind: String, // ethernet | usb | gsm
    pub dev: String,
    pub state: String,
    pub con: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub auto: bool,
    pub metered: bool,
    pub dns: String,
    pub random_mac: bool,
    pub security: String,
    pub active: bool,
    pub ip: String,
    pub gateway: String,
    pub cur_dns: String,
    pub ip6: String,
    pub mac: String,
    // для окна сети (вкладки IPv4/IPv6, как в настройках сети KDE): способ, свой адрес и шлюз, автоподключение
    // for the network window (the IPv4/IPv6 tabs, as in KDE's network settings): the method, an own address and gateway, autoconnect
    pub autoconnect: bool,
    pub ip4_method: String,
    pub ip4_addr: String,
    pub ip4_gw: String,
    pub ip6_method: String,
}

pub struct Net {
    pub enabled: bool,
    pub nets: Vec<Wifi>,
    pub wired: Vec<Wired>,
    // сеть, для которой спрашиваем пароль / the network we're asking a password for
    pub asking: String,
    pub status: String,
    pub pending: String,
    pub dev: String,
    pub info: Info,
    pub info_for: String,
    // адрес и шлюз текущего Wi-Fi / the current Wi-Fi's address and gateway
    pub cur_ip: String,
    pub cur_gw: String,
    // открытый пароль и файл QR для открытой сети / the revealed password and QR file for the open network
    pub secret: Option<(String, String)>,
    next_scan: Instant,
    next_wired: Instant,
    scanning: bool,
}

impl Service for Net {
    fn new() -> Self {
        let now = Instant::now();
        let dev = sys::sh("nmcli -t -f DEVICE,TYPE dev 2>/dev/null | grep ':wifi$' | head -1 | cut -d: -f1", &[]).out.trim().to_string();
        Net {
            enabled: true,
            nets: Vec::new(),
            wired: Vec::new(),
            asking: String::new(),
            status: String::new(),
            pending: String::new(),
            dev,
            info: Info::default(),
            info_for: String::new(),
            cur_ip: String::new(),
            cur_gw: String::new(),
            secret: None,
            next_scan: now,
            next_wired: now,
            scanning: false,
        }
        .demo()
    }

    fn interval() -> Duration {
        Duration::from_millis(500)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        if now >= self.next_wired {
            self.next_wired = now + Duration::from_secs(5);
            static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            sys::bg_once(&BUSY, scan_wired);
        }
        if now >= self.next_scan && !self.scanning {
            self.next_scan = now + Duration::from_secs(15);
            self.scanning = true;
            bg(|| scan(false));
        }
        false
    }
}

impl Net {
    // выдуманные сети для показа (sys::demo_devices) / made-up networks for a demo (sys::demo_devices)
    fn demo(mut self) -> Self {
        if !sys::demo_devices() {
            return self;
        }
        let w = |ssid: &str, signal: u8, secure: bool, active: bool, saved: bool, freq: u32| Wifi {
            ssid: ssid.into(), signal, secure, active, saved, security: if secure { "WPA2".into() } else { String::new() }, freq,
            rate: if freq > 5000 { 866 } else { 144 },
        };
        self.dev = "wlan0".into();
        self.nets = vec![
            w("nyanet", 84, true, true, true, 5180),
            w("Кофейня у дома", 61, true, false, true, 2437),
            w("TP-Link_3A2F", 42, true, false, false, 2412),
            w("free_wifi", 23, false, false, false, 2462),
        ];
        self.cur_ip = "192.168.1.42".into();
        self.cur_gw = "192.168.1.1".into();
        self.next_scan = sys::far_future();
        self.next_wired = sys::far_future();
        self
    }
}

pub fn current(n: &Net) -> Option<&Wifi> {
    n.nets.iter().find(|w| w.active)
}

pub fn wired_up(n: &Net) -> Option<&Wired> {
    n.wired.iter().find(|w| w.state == "connected")
}

fn scan(rescan: bool) {
    if sys::demo_devices() {
        return;
    }
    let o = sys::sh(
        "nmcli -t -f WIFI g; echo ==; \
         nmcli -t -f NAME,TYPE con show | grep ':802-11-wireless$' | sed 's/:802-11-wireless$//'; echo ==; \
         nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY,FREQ,RATE dev wifi list --rescan \"$1\"; echo ==; \
         d=$(nmcli -t -f DEVICE,TYPE dev 2>/dev/null | grep ':wifi$' | head -1 | cut -d: -f1); \
         [ -n \"$d\" ] && nmcli -t -f IP4.ADDRESS,IP4.GATEWAY dev show \"$d\" 2>/dev/null",
        &[if rescan { "yes" } else { "no" }],
    );
    let parts: Vec<&str> = o.out.split("==\n").collect();
    let enabled = parts.first().map(|s| s.trim() == "enabled").unwrap_or(false);
    let saved: Vec<&str> = parts.get(1).map(|s| s.lines().filter(|l| !l.is_empty()).collect()).unwrap_or_default();
    let mut list: Vec<Wifi> = Vec::new();
    for l in parts.get(2).map(|s| s.lines().collect::<Vec<_>>()).unwrap_or_default() {
        let f = fields(l);
        let Some(ssid) = f.get(1).filter(|s| !s.is_empty()) else { continue };
        if list.iter().any(|w| &w.ssid == ssid) {
            continue;
        }
        let sec = f.get(3).cloned().unwrap_or_default();
        list.push(Wifi {
            ssid: ssid.clone(),
            active: f.first().map(|s| s == "*").unwrap_or(false),
            signal: f.get(2).and_then(|s| s.parse().ok()).unwrap_or(0),
            secure: !sec.is_empty() && sec != "--",
            saved: saved.contains(&ssid.as_str()),
            security: if sec == "--" { String::new() } else { sec.clone() },
            freq: f.get(4).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
            rate: f.get(5).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
        });
    }
    // подключённая, потом сохранённые, потом по силе сигнала / connected first, then saved, then by signal strength
    list.sort_by(|a, b| b.active.cmp(&a.active).then(b.saved.cmp(&a.saved)).then(b.signal.cmp(&a.signal)));
    // адрес и шлюз подключённого Wi-Fi / the connected Wi-Fi's address and gateway
    let mut ip = String::new();
    let mut gw = String::new();
    for l in parts.get(3).map(|s| s.lines().collect::<Vec<_>>()).unwrap_or_default() {
        if let Some(v) = l.strip_prefix("IP4.ADDRESS[1]:") {
            ip = v.to_string();
        } else if let Some(v) = l.strip_prefix("IP4.GATEWAY:") {
            gw = v.to_string();
        }
    }
    let mut n = Net::write();
    n.enabled = enabled;
    n.nets = list;
    n.cur_ip = ip;
    n.cur_gw = gw;
    n.scanning = false;
}

fn scan_wired() {
    if sys::demo_devices() {
        return;
    }
    let o = sys::sh(
        "nmcli -t -f DEVICE,TYPE,STATE,CONNECTION dev 2>/dev/null | while IFS= read -r l; do \
           d=${l%%:*}; t=$(echo \"$l\" | cut -d: -f2); case \"$t\" in ethernet|gsm|cdma|bt) ;; *) continue ;; esac; \
           k=$t; [ \"$t\" = ethernet ] && readlink -f \"/sys/class/net/$d/device\" 2>/dev/null | grep -q /usb && k=usb; \
           [ \"$t\" = cdma ] && k=gsm; [ \"$t\" = bt ] && k=usb; echo \"$k:$l\"; done",
        &[],
    );
    let wired: Vec<Wired> = o.out.lines().filter(|l| !l.is_empty()).map(|l| {
        let f = fields(l);
        Wired {
            kind: f.first().cloned().unwrap_or_default(),
            dev: f.get(1).cloned().unwrap_or_default(),
            state: f.get(3).cloned().unwrap_or_default(),
            con: f.get(4).cloned().unwrap_or_default(),
        }
    }).filter(|w| w.state != "unmanaged").collect();
    let mut n = Net::write();
    if n.wired == wired {
        n.quiet();
        return;
    }
    n.wired = wired;
}

// Wi-Fi не подключён: если и провода нет — сети нет совсем, голос это и скажет (docs/dev/VOICE.md)
// Wi-Fi isn't connected: with no cable either there's no network at all, and the voice says so (docs/dev/VOICE.md)
pub fn not_connected(n: &Net) -> String {
    if n.wired.iter().any(|w| w.state == "connected") {
        t("не подключено").to_string()
    } else {
        crate::l10n::v("не подключено", "нет сети. ты {один|одна|один(а)}.").to_string()
    }
}

// действие nmcli: «…» в статусе, потом ошибка или пусто; просьба пароля — открыть поле пароля
// an nmcli action: "…" in the status, then an error or nothing; a password request opens the password field
fn act(args: Vec<String>, ssid: &str) {
    {
        let mut n = Net::write();
        // уже подключаемся к ней — второй раз не дёргаем / already connecting to it: don't poke it twice
        if !ssid.is_empty() && n.pending == ssid {
            drop(n);
            crate::toast::already();
            return;
        }
        n.status = String::from("…");
        n.pending = ssid.to_string();
    }
    bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let o = sys::run(&refs);
        {
            let mut n = Net::write();
            let err = o.err.trim();
            if o.ok {
                n.status.clear();
                n.asking.clear();
            } else if !err.is_empty() {
                let low = err.to_lowercase();
                if (low.contains("secret") || low.contains("password") || low.contains("пароль")) && !n.pending.is_empty() {
                    n.asking = n.pending.clone();
                    n.status = t("нужен пароль — сохраню его в системе").to_string();
                } else {
                    n.status = err.lines().last().unwrap_or("").to_string();
                }
            } else {
                n.status.clear();
            }
            n.pending.clear();
        }
        scan(false);
        let info_for = Net::read().info_for.clone();
        if !info_for.is_empty() {
            load_info(&info_for);
        }
    });
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

pub fn refresh() {
    bg(|| scan(true));
}

pub fn toggle() {
    let on = Net::read().enabled;
    act(v(&["nmcli", "radio", "wifi", if on { "off" } else { "on" }]), "");
}

pub fn choose(w: &Wifi) {
    if w.active {
        act(v(&["nmcli", "con", "down", "id", &w.ssid]), &w.ssid);
    } else if w.saved {
        act(v(&["nmcli", "con", "up", "id", &w.ssid]), &w.ssid);
    } else if w.secure {
        let mut n = Net::write();
        n.asking = w.ssid.clone();
        n.status.clear();
    } else {
        act(v(&["nmcli", "dev", "wifi", "connect", &w.ssid]), &w.ssid);
    }
}

pub fn connect(ssid: &str, password: &str) {
    let saved = Net::read().nets.iter().any(|w| w.ssid == ssid && w.saved);
    if saved {
        act(v(&["sh", "-c", "nmcli con modify id \"$1\" wifi-sec.psk-flags 0 wifi-sec.psk \"$2\" && nmcli con up id \"$1\"",
                "sh", ssid, password]), ssid);
    } else {
        act(v(&["nmcli", "dev", "wifi", "connect", ssid, "password", password]), ssid);
    }
}

pub fn cancel_password() {
    let mut n = Net::write();
    n.asking.clear();
    n.status.clear();
}

pub fn forget(ssid: &str) {
    act(v(&["nmcli", "con", "delete", "id", ssid]), ssid);
}

pub fn add(ssid: &str, password: &str, hidden: bool) {
    let mut a = v(&["nmcli", "dev", "wifi", "connect", ssid]);
    if !password.is_empty() {
        a.extend(v(&["password", password]));
    }
    if hidden {
        a.extend(v(&["hidden", "yes"]));
    }
    act(a, ssid);
}

pub fn toggle_wired(w: &Wired) {
    let a = if w.state == "connected" { v(&["nmcli", "dev", "disconnect", &w.dev]) } else { v(&["nmcli", "dev", "connect", &w.dev]) };
    act(a, "");
}

// поменять настройки сохранённой сети; reconnect — переподключить, если она сейчас активна
// change a saved network's settings; reconnect: reconnect if it's active right now
fn modify(ssid: &str, pairs: &[&str], reconnect: bool) {
    let mut a = v(&["sh", "-c",
        "id=\"$1\"; r=\"$2\"; shift 2; nmcli con modify id \"$id\" \"$@\" && \
         { [ \"$r\" = 1 ] && nmcli -t -f NAME con show --active | grep -qx \"$id\" && nmcli con up id \"$id\" || true; }",
        "sh", ssid, if reconnect { "1" } else { "0" }]);
    a.extend(v(pairs));
    act(a, ssid);
}

pub fn set_default(ssid: &str, on: bool) {
    modify(ssid, &["connection.autoconnect", "yes", "connection.autoconnect-priority", if on { "100" } else { "0" }], false);
}

pub fn set_metered(ssid: &str, on: bool) {
    modify(ssid, &["connection.metered", if on { "yes" } else { "no" }], false);
}

pub fn set_random_mac(ssid: &str, on: bool) {
    modify(ssid, &["802-11-wireless.cloned-mac-address", if on { "random" } else { "permanent" }], true);
}

// автоподключение вообще (без приоритета) / autoconnect at all (no priority)
pub fn set_autoconnect(ssid: &str, on: bool) {
    modify(ssid, &["connection.autoconnect", if on { "yes" } else { "no" }], false);
}

// IPv4: None — автоматически (DHCP), Some((адрес/маска, шлюз)) — вручную / IPv4: None is automatic (DHCP), Some((addr/mask,
// gateway)) is manual
pub fn set_ipv4(ssid: &str, manual: Option<(&str, &str)>) {
    match manual {
        None => modify(ssid, &["ipv4.method", "auto", "ipv4.addresses", "", "ipv4.gateway", ""], true),
        Some((addr, gw)) => {
            let addr = if addr.contains('/') { addr.to_string() } else { format!("{addr}/24") };
            modify(ssid, &["ipv4.method", "manual", "ipv4.addresses", &addr, "ipv4.gateway", gw], true)
        }
    }
}

// IPv6: auto | disabled
pub fn set_ipv6(ssid: &str, method: &str) {
    modify(ssid, &["ipv6.method", method], true);
}

pub fn set_dns(ssid: &str, dns: &str) {
    let d: String = dns.replace([',', ';'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if d.is_empty() {
        modify(ssid, &["ipv4.dns", "", "ipv4.ignore-auto-dns", "no"], true);
    } else {
        modify(ssid, &["ipv4.dns", &d, "ipv4.ignore-auto-dns", "yes"], true);
    }
}

pub fn open_info(ssid: &str) {
    if sys::demo_devices() {
        let mut n = Net::write();
        n.info_for = ssid.to_string();
        let active = n.nets.iter().any(|w| w.ssid == ssid && w.active);
        n.info = Info { auto: active, security: "wpa-psk".into(), active, ip: if active { "192.168.1.42/24".into() } else { String::new() },
            gateway: if active { "192.168.1.1".into() } else { String::new() }, cur_dns: if active { "192.168.1.1".into() } else { String::new() },
            mac: "3C:A9:F4:12:7B:90".into(), autoconnect: true, ip4_method: "auto".into(), ip6_method: "auto".into(), ..Info::default() };
        return;
    }
    Net::write().info_for = ssid.to_string();
    let s = ssid.to_string();
    bg(move || load_info(&s));
}

pub fn close_info() {
    let mut n = Net::write();
    n.info_for.clear();
    n.secret = None;
    n.info = Info::default();
}

fn load_info(ssid: &str) {
    let dev = Net::read().dev.clone();
    let o = sys::sh(
        "nmcli -t -f connection.autoconnect,connection.autoconnect-priority,connection.metered,ipv4.dns,ipv4.ignore-auto-dns,\
802-11-wireless.cloned-mac-address,802-11-wireless-security.key-mgmt,ipv4.method,ipv4.addresses,ipv4.gateway,ipv6.method con show id \"$1\" 2>/dev/null; \
         echo ==; [ -n \"$2\" ] && nmcli -t -f GENERAL.HWADDR,GENERAL.CONNECTION,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP6.ADDRESS dev show \"$2\"",
        &[ssid, &dev],
    );
    let mut map: Vec<(String, String)> = Vec::new();
    let parts: Vec<&str> = o.out.split("==\n").collect();
    for (pi, prefix) in [(0usize, ""), (1usize, "dev.")] {
        for l in parts.get(pi).map(|s| s.lines().collect::<Vec<_>>()).unwrap_or_default() {
            if l.is_empty() {
                continue;
            }
            let f = fields(l);
            // IP4.ADDRESS[1] → IP4.ADDRESS; повторы склеиваем через запятую / repeats are joined with commas
            let key = format!("{prefix}{}", f[0].split('[').next().unwrap_or(""));
            let val = f[1..].join(":");
            if let Some(e) = map.iter_mut().find(|(k, _)| *k == key) {
                e.1 = format!("{}, {val}", e.1);
            } else {
                map.push((key, val));
            }
        }
    }
    let get = |k: &str| map.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let active = get("dev.GENERAL.CONNECTION") == ssid;
    let info = Info {
        auto: get("connection.autoconnect") == "yes" && get("connection.autoconnect-priority").parse::<i32>().unwrap_or(0) > 0,
        metered: get("connection.metered").starts_with("yes"),
        dns: if get("ipv4.ignore-auto-dns") == "yes" { get("ipv4.dns").replace(',', " ") } else { String::new() },
        random_mac: get("802-11-wireless.cloned-mac-address") == "random",
        security: get("802-11-wireless-security.key-mgmt"),
        active,
        ip: if active { get("dev.IP4.ADDRESS") } else { String::new() },
        gateway: if active { get("dev.IP4.GATEWAY") } else { String::new() },
        cur_dns: if active { get("dev.IP4.DNS") } else { String::new() },
        ip6: if active { get("dev.IP6.ADDRESS").split(", ").next().unwrap_or("").to_string() } else { String::new() },
        mac: get("dev.GENERAL.HWADDR"),
        autoconnect: get("connection.autoconnect") != "no",
        ip4_method: get("ipv4.method"),
        ip4_addr: get("ipv4.addresses"),
        ip4_gw: get("ipv4.gateway").replace("--", ""),
        ip6_method: get("ipv6.method"),
    };
    let mut n = Net::write();
    if n.info_for == ssid {
        n.info = info;
    }
}

// пароль сохранённой сети (NetworkManager отдаёт его своему пользователю без запроса)
// a saved network's password (NetworkManager hands it to its own user without asking)
pub fn password(ssid: &str) -> String {
    sys::run(&["nmcli", "-s", "-g", "802-11-wireless-security.psk", "con", "show", "id", ssid]).out.trim().to_string()
}

// пароль и QR-код для телефона (если есть qrencode) — в настройки сети / the password and a QR code for a phone (if qrencode is there), for the network settings
pub fn reveal(ssid: &str) {
    let s = ssid.to_string();
    bg(move || {
        let pw = password(&s);
        let mut qr = String::new();
        if !pw.is_empty() {
            let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
            // своё имя на каждую сеть: картинки запоминаются по пути / a name per network: images are cached by path
            let tag: String = md5::Md5::digest(s.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect();
            let file = format!("{dir}/prismshell-wifi-qr-{tag}.png");
            let esc = |x: &str| x.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace(':', "\\:");
            let payload = format!("WIFI:T:WPA;S:{};P:{};;", esc(&s), esc(&pw));
            if sys::run(&["qrencode", "-s", "8", "-m", "2", "-o", &file, &payload]).ok {
                qr = file;
            }
        }
        let mut n = Net::write();
        if n.info_for == s {
            n.secret = Some((pw, qr));
        }
    });
}

// ─── скорость: байты интерфейса маршрута по умолчанию раз в секунду / speed: the default-route interface's bytes once a second ───
#[derive(Default)]
pub struct Speed {
    pub dev: String,
    pub rx: f64, // байт/с / bytes/s
    pub tx: f64,
    last: Option<(std::time::Instant, u64, u64)>,
}

impl amane::Service for Speed {
    fn new() -> Self {
        Speed::default()
    }
    fn interval() -> std::time::Duration {
        std::time::Duration::from_secs(1)
    }
    fn update(&mut self) -> bool {
        // интерфейс маршрута по умолчанию / the default route's interface
        let dev = std::fs::read_to_string("/proc/net/route").ok().and_then(|r| {
            r.lines().skip(1).find(|l| l.split_whitespace().nth(1) == Some("00000000")).and_then(|l| l.split_whitespace().next().map(String::from))
        }).unwrap_or_default();
        if dev.is_empty() {
            let changed = !self.dev.is_empty();
            *self = Speed::default();
            return changed;
        }
        let read = |what: &str| -> u64 {
            std::fs::read_to_string(format!("/sys/class/net/{dev}/statistics/{what}_bytes")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
        };
        let (rx, tx, now) = (read("rx"), read("tx"), std::time::Instant::now());
        if dev != self.dev {
            self.dev = dev;
            self.last = Some((now, rx, tx));
            return true;
        }
        if let Some((t0, r0, x0)) = self.last {
            let dt = now.duration_since(t0).as_secs_f64().max(0.2);
            self.rx = rx.saturating_sub(r0) as f64 / dt;
            self.tx = tx.saturating_sub(x0) as f64 / dt;
        }
        self.last = Some((now, rx, tx));
        true
    }
}

// «1.2 МБ/с» / "1.2 MB/s"
// скорость коротко для панели, как в строке состояния Android: число и единица отдельно, число не длиннее трёх знаков
// the speed in short for the bar, like Android's status bar: the number and the unit apart, the number at most three digits
pub fn rate_short(b: f64) -> (String, &'static str) {
    let (v, unit) = if b >= 1e6 { (b / 1e6, t("МБ/с")) } else { (b / 1e3, t("КБ/с")) };
    (if v < 10.0 { format!("{v:.1}") } else { format!("{:.0}", v.min(999.0)) }, unit)
}

pub fn rate(b: f64) -> String {
    if b >= 1e6 {
        format!("{:.1} {}", b / 1e6, t("МБ/с"))
    } else if b >= 1e3 {
        format!("{:.0} {}", b / 1e3, t("КБ/с"))
    } else {
        format!("{:.0} {}", b, t("Б/с"))
    }
}
