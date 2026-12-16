// Bluetooth через bluetoothctl — как Bt.qml в старом шелле: адаптер, сопряжённые устройства, поиск новых, сведения.
// Опрос раз в 10 с и сразу после действий. Нет адаптера через 4 с после запуска — один раз снимаем блокировку rfkill
// Bluetooth via bluetoothctl, like Bt.qml in the old shell: the adapter, paired devices, scanning for new ones, details.
// Polled every 10 s and right after actions. No adapter 4 s after start: unblock rfkill once

use std::time::{Duration, Instant};

use amane::Service;

use crate::sys::{self, bg};

// опрос раз в 10 с не идёт вторым потоком, пока не кончился прошлый / the 10 s poll never runs on a second thread while the last one is still going
static POLLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    // тип по BlueZ (audio-headset, input-mouse…) и заряд, если устройство его сообщает
    // the BlueZ type (audio-headset, input-mouse…) and the charge, if the device reports it
    pub kind: String,
    pub battery: Option<u8>,
}

// значок по типу устройства / an icon by the device type
pub fn kind_glyph(kind: &str) -> &'static str {
    match kind {
        k if k.starts_with("audio-head") || k == "audio-card" => "headphones",
        "input-mouse" => "mouse",
        "input-keyboard" => "keyboard",
        "input-gaming" => "sports_esports",
        "phone" => "phone",
        "computer" => "laptop",
        // остальное (и устройства, не сообщившие тип) — знак Bluetooth / the rest (and devices that didn't report a kind): the
        // Bluetooth sign
        _ => "bluetooth",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub trusted: bool,
    pub connected: bool,
    pub paired: bool,
    pub battery: Option<u8>,
    pub icon: String,
    // заблокировано (не подключится, пока не разблокируешь) / blocked (won't connect until unblocked)
    pub blocked: bool,
}

pub struct Bt {
    // порядок подключения: MAC → номер (больше — позже подключилось); для выбора главного устройства
    // the connection order: MAC → a number (bigger connected later), for picking the main device
    pub since: std::collections::HashMap<String, u64>,
    since_next: u64,
    pub present: bool,
    pub powered: bool,
    pub devices: Vec<Device>,
    pub found: Vec<Device>,
    pub scanning: bool,
    pub busy: String,
    pub info: Info,
    pub info_for: String,
    next_poll: Instant,
    started: Instant,
    healed: bool,
}

impl Service for Bt {
    fn new() -> Self {
        let now = Instant::now();
        Bt {
            since: std::collections::HashMap::new(),
            since_next: 0,
            present: false,
            powered: false,
            devices: Vec::new(),
            found: Vec::new(),
            scanning: false,
            busy: String::new(),
            info: Info::default(),
            info_for: String::new(),
            next_poll: now + Duration::from_millis(1500),
            started: now,
            healed: false,
        }
        .demo()
        .listen_bluez()
    }

    fn interval() -> Duration {
        Duration::from_millis(500)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        // BlueZ сам говорит об изменениях (btbus.rs) — опрашивать нечего / BlueZ reports changes itself (btbus.rs): nothing to poll
        if now >= self.next_poll && !crate::btbus::alive() {
            self.next_poll = now + Duration::from_secs(10);
            sys::bg_once(&POLLING, poll);
        }
        if !self.present && !self.healed && !crate::btbus::alive() && now.duration_since(self.started) > Duration::from_secs(4) {
            self.healed = true;
            bg(|| {
                sys::run(&["rfkill", "unblock", "bluetooth"]);
                poll();
            });
        }
        false
    }
}

impl Bt {
    fn listen_bluez(self) -> Self {
        if !sys::demo_devices() {
            crate::btbus::start();
        }
        self
    }

    // выдуманные устройства для показа (sys::demo_devices) / made-up devices for a demo (sys::demo_devices)
    fn demo(mut self) -> Self {
        if !sys::demo_devices() {
            return self;
        }
        let d = |mac: &str, name: &str, connected: bool, kind: &str, battery: Option<u8>| Device {
            mac: mac.into(), name: name.into(), connected, kind: kind.into(), battery,
        };
        self.present = true;
        self.powered = true;
        self.devices = vec![
            d("00:00:00:00:00:01", "Наушники", true, "audio-headset", Some(72)),
            d("00:00:00:00:00:02", "Мышка", false, "input-mouse", None),
            d("00:00:00:00:00:03", "Геймпад", true, "input-gaming", Some(40)),
        ];
        self.found = vec![d("00:00:00:00:00:04", "Колонка", false, "audio-card", None), d("00:00:00:00:00:05", "4C:9A:12:00:7E:31", false, "", None)];
        self.since = [("00:00:00:00:00:01".to_string(), 1), ("00:00:00:00:00:03".to_string(), 2)].into_iter().collect();
        self.since_next = 2;
        self.next_poll = sys::far_future();
        self.healed = true;
        self
    }
}

// запомнить, кто когда подключился; отключённых забыть / remember who connected when; forget the disconnected ones
pub(crate) fn note_order(b: &mut Bt, devices: &[Device]) {
    b.since.retain(|mac, _| devices.iter().any(|d| d.connected && &d.mac == mac));
    for d in devices.iter().filter(|d| d.connected) {
        if !b.since.contains_key(&d.mac) {
            b.since_next += 1;
            let n = b.since_next;
            b.since.insert(d.mac.clone(), n);
        }
    }
}

// главное подключённое устройство — в крупную карточку (неко, 13.11: «рисовать несколько героев — перегрузить интерфейс»).
// Сначала по типу: звук (наушники, колонка — им важны заряд и вывод), потом геймпад, телефон, клавиатура и мышь, прочее; при
// равенстве — подключённое последним: его, скорее всего, и ищут
// the main connected device goes into the big card (neko, 13 Nov: "drawing several heroes overloads the interface"). By kind
// first: audio (headphones, a speaker: their charge and output matter), then a gamepad, a phone, a keyboard and a mouse, the
// rest; on a tie, the one connected last: that's most likely what you're looking for
pub fn kind_rank(kind: &str) -> u8 {
    match kind {
        k if k.starts_with("audio") => 0,
        "input-gaming" => 1,
        "phone" => 2,
        "input-keyboard" | "input-mouse" | "input-tablet" => 3,
        _ => 4,
    }
}

pub fn main_device(b: &Bt) -> Option<&Device> {
    b.devices.iter().filter(|d| d.connected)
        .min_by_key(|d| (kind_rank(&d.kind), std::cmp::Reverse(b.since.get(&d.mac).copied().unwrap_or(0))))
}

// имя для показа: безымянное устройство (BlueZ подставляет вместо имени адрес) называется по типу, неизвестный тип —
// «устройство без имени» / the name to show: a nameless device (BlueZ puts the address instead of a name) is named by its kind,
// an unknown kind is "a nameless device"
pub fn display_name(d: &Device) -> String {
    let n = d.name.trim();
    let mac_like = n.len() == 17 && n.chars().enumerate().all(|(i, c)| if i % 3 == 2 { c == ':' || c == '-' } else { c.is_ascii_hexdigit() });
    if !n.is_empty() && !mac_like {
        return n.to_string();
    }
    crate::l10n::t(match d.kind.as_str() {
        k if k.starts_with("audio-head") => "наушники без имени",
        k if k.starts_with("audio") => "колонка без имени",
        "input-mouse" => "мышь без имени",
        "input-keyboard" => "клавиатура без имени",
        "input-gaming" => "геймпад без имени",
        "phone" => "телефон без имени",
        "computer" => "компьютер без имени",
        _ => "устройство без имени",
    }).to_string()
}

pub fn connected(b: &Bt) -> Vec<&Device> {
    b.devices.iter().filter(|d| d.connected).collect()
}

fn poll() {
    // BlueZ на шине — правда у него, опрос только затёр бы её (так «адаптера нет» перебивало живой адаптер)
    // BlueZ on the bus holds the truth; a poll would only overwrite it (that's how "no adapter" clobbered a live adapter)
    if sys::demo_devices() || crate::btbus::alive() {
        return;
    }
    let o = sys::sh_for("bluetoothctl show 2>&1; echo ==; bluetoothctl devices Paired; echo ==; bluetoothctl devices Connected; echo ==; \
                     for m in $(bluetoothctl devices Paired | cut -d' ' -f2); do echo \"@$m\"; \
                       bluetoothctl info \"$m\" | grep -E 'Icon:|Battery Percentage:'; done", &[], Duration::from_secs(10));
    // @MAC, потом «Icon: …» и «Battery Percentage: 0x55 (85)» / @MAC, then "Icon: …" and "Battery Percentage: 0x55 (85)"
    let mut extra: std::collections::HashMap<String, (String, Option<u8>)> = std::collections::HashMap::new();
    let mut cur = String::new();
    for l in o.out.split("==\n").nth(3).unwrap_or("").lines() {
        let l = l.trim();
        if let Some(m) = l.strip_prefix('@') {
            cur = m.to_string();
        } else if let Some(v) = l.strip_prefix("Icon:") {
            extra.entry(cur.clone()).or_default().0 = v.trim().to_string();
        } else if l.starts_with("Battery Percentage:") {
            extra.entry(cur.clone()).or_default().1 = l.rsplit('(').next().and_then(|x| x.trim_end_matches(')').parse().ok());
        }
    }
    let p: Vec<&str> = o.out.split("==\n").collect();
    let show = p.first().copied().unwrap_or("");
    let present = show.contains("Controller");
    let powered = show.lines().any(|l| l.trim().starts_with("Powered:") && l.contains("yes"));
    let conn: Vec<&str> = p.get(2).map(|s| s.lines().filter_map(|l| l.split(' ').nth(1)).collect()).unwrap_or_default();
    let devices: Vec<Device> = p.get(1).map(|s| s.lines().filter(|l| l.starts_with("Device ")).map(|l| {
        let mut it = l.splitn(3, ' ');
        it.next();
        let mac = it.next().unwrap_or("").to_string();
        let name = it.next().unwrap_or("").to_string();
        let (kind, battery) = extra.get(&mac).cloned().unwrap_or_default();
        Device { connected: conn.contains(&mac.as_str()), mac, name, kind, battery }
    }).collect()).unwrap_or_default();
    let mut b = Bt::write();
    note_order(&mut b, &devices);
    if b.present == present && b.powered == powered && b.devices == devices {
        b.quiet();
        return;
    }
    b.present = present;
    b.powered = powered;
    b.devices = devices;
}

fn act(args: Vec<String>, mac: &str) {
    {
        let mut b = Bt::write();
        // прошлое действие ещё идёт / the last action is still running
        if !b.busy.is_empty() {
            drop(b);
            crate::toast::already();
            return;
        }
        b.busy = mac.to_string();
    }
    bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        // подключить/отключить — прямо через BlueZ: без процесса, а результат приходит сигналом / connect/disconnect straight through
        // BlueZ: no process, and the result arrives as a signal
        let direct = match refs.as_slice() {
            ["bluetoothctl", "connect", mac] if crate::btbus::alive() => Some(crate::btbus::device_call(mac, "Connect")),
            ["bluetoothctl", "disconnect", mac] if crate::btbus::alive() => Some(crate::btbus::device_call(mac, "Disconnect")),
            _ => None,
        };
        if direct.is_none_or(|r| r.is_err()) {
            sys::run(&refs);
        }
        Bt::write().busy.clear();
        if !crate::btbus::alive() {
            poll();
        }
        let info_for = Bt::read().info_for.clone();
        if !info_for.is_empty() {
            load_info(&info_for);
        }
    });
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

pub fn refresh() {
    bg(poll);
}

pub fn toggle() {
    let on = Bt::read().powered;
    act(v(&["bluetoothctl", "power", if on { "off" } else { "on" }]), "");
}

pub fn choose(d: &Device) {
    act(v(&["bluetoothctl", if d.connected { "disconnect" } else { "connect" }, &d.mac]), &d.mac);
}

pub fn forget(mac: &str) {
    act(v(&["bluetoothctl", "remove", mac]), mac);
}

pub fn block(mac: &str, on: bool) {
    act(v(&["bluetoothctl", if on { "block" } else { "unblock" }, mac]), mac);
}

// своё имя устройства — свойство Alias у BlueZ (по D-Bus, адаптер hci0) / the device's own name: BlueZ's Alias property (over
// D-Bus, the hci0 adapter)
pub fn rename(mac: &str, name: &str) {
    let path = format!("/org/bluez/hci0/dev_{}", mac.replace(':', "_"));
    act(v(&["busctl", "set-property", "org.bluez", &path, "org.bluez.Device1", "Alias", "s", name]), mac);
}

pub fn trust(mac: &str, on: bool) {
    act(v(&["bluetoothctl", if on { "trust" } else { "untrust" }, mac]), mac);
}

// новое устройство: сопрячь без ввода кода, доверять и подключить / a new device: pair with no code entry, trust and connect
pub fn pair(mac: &str) {
    let m = mac.to_string();
    Bt::write().found.retain(|d| d.mac != m);
    act(v(&["sh", "-c", "bluetoothctl --agent NoInputNoOutput pair \"$1\" && bluetoothctl trust \"$1\" && bluetoothctl connect \"$1\"",
            "sh", mac]), mac);
}

pub fn scan() {
    {
        let mut b = Bt::write();
        if b.scanning {
            return;
        }
        b.scanning = true;
        b.found.clear();
    }
    bg(|| {
        // через BlueZ найденные появляются в списке сразу, по одному (btbus::publish) / through BlueZ the found ones appear in the
        // list at once, one by one (btbus::publish)
        if crate::btbus::alive() && crate::btbus::scan() {
            Bt::write().scanning = false;
            return;
        }
        let o = sys::sh("bluetoothctl --timeout 12 scan on >/dev/null 2>&1; bluetoothctl devices", &[]);
        let known: Vec<String> = Bt::read().devices.iter().map(|d| d.mac.clone()).collect();
        let found: Vec<Device> = o.out.lines().filter(|l| l.starts_with("Device ")).filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            it.next();
            let mac = it.next()?.to_string();
            let name = it.next().unwrap_or("").to_string();
            // безымянные (имя = адрес) не показываем / nameless ones (name = address) aren't shown
            if known.contains(&mac) || name.is_empty() || name.replace('-', ":") == mac {
                return None;
            }
            Some(Device { mac, name, connected: false, kind: String::new(), battery: None })
        }).collect();
        let mut b = Bt::write();
        b.found = found;
        b.scanning = false;
    });
}

pub fn open_info(mac: &str) {
    if sys::demo_devices() {
        let mut b = Bt::write();
        b.info_for = mac.to_string();
        let d = b.devices.iter().chain(b.found.iter()).find(|d| d.mac == mac).cloned();
        let paired = b.devices.iter().any(|d| d.mac == mac);
        if let Some(d) = d {
            b.info = Info { name: d.name.clone(), trusted: paired, connected: d.connected, paired, battery: d.battery, icon: d.kind.clone(), blocked: false };
        }
        return;
    }
    Bt::write().info_for = mac.to_string();
    let m = mac.to_string();
    bg(move || load_info(&m));
}

pub fn close_info() {
    let mut b = Bt::write();
    b.info_for.clear();
    b.info = Info::default();
}

fn load_info(mac: &str) {
    let o = sys::run(&["bluetoothctl", "info", mac]);
    let mut map: Vec<(String, String)> = Vec::new();
    for l in o.out.lines() {
        if !l.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some((k, val)) = l.trim().split_once(':') {
            if !map.iter().any(|(kk, _)| kk == k) {
                map.push((k.to_string(), val.trim().to_string()));
            }
        }
    }
    let get = |k: &str| map.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone()).unwrap_or_default();
    // «Battery Percentage: 0x55 (85)» → 85
    let battery = get("Battery Percentage").split('(').nth(1).and_then(|s| s.trim_end_matches(')').parse().ok());
    let name = if !get("Alias").is_empty() { get("Alias") } else if !get("Name").is_empty() { get("Name") } else { mac.to_string() };
    let info = Info {
        name,
        trusted: get("Trusted") == "yes",
        connected: get("Connected") == "yes",
        paired: get("Paired") == "yes",
        battery,
        icon: get("Icon"),
        blocked: get("Blocked") == "yes",
    };
    let mut b = Bt::write();
    if b.info_for == mac {
        b.info = info;
    }
}

// служба не поднялась — перезапустить через pkexec (svc.sh — свой скрипт шелла) / the service didn't come up: restart it via
// pkexec (svc.sh is the shell's own script)
pub fn restart_service() {
    let svc = crate::sys::script("svc.sh");
    bg(move || {
        sys::run(&["pkexec", "sh", &svc, "restart", "bluetooth", "bluetoothd"]);
        std::thread::sleep(Duration::from_secs(3));
        poll();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(mac: &str, name: &str, connected: bool, kind: &str) -> Device {
        Device { mac: mac.into(), name: name.into(), connected, kind: kind.into(), battery: None }
    }

    #[test]
    fn main_device_prefers_audio_then_latest() {
        let mut b = Bt::new();
        let devs = vec![dev("A", "Геймпад", true, "input-gaming"), dev("B", "Наушники", true, "audio-headset"), dev("C", "Мышь", false, "input-mouse")];
        note_order(&mut b, &devs);
        b.devices = devs;
        assert_eq!(main_device(&b).map(|d| d.mac.as_str()), Some("B"));
        // два одинаковых по типу — главное то, что подключилось позже / two of the same kind: the later one is the main
        let devs = vec![dev("A", "Мышь", true, "input-mouse"), dev("D", "Клава", true, "input-keyboard")];
        let mut b = Bt::new();
        note_order(&mut b, &devs[..1]);
        note_order(&mut b, &devs);
        b.devices = devs;
        assert_eq!(main_device(&b).map(|d| d.mac.as_str()), Some("D"));
    }

    #[test]
    fn nameless_devices_get_a_name() {
        assert_eq!(display_name(&dev("x", "Наушники", false, "")), "Наушники");
        assert_eq!(display_name(&dev("x", "4C:9A:12:00:7E:31", false, "")), crate::l10n::t("устройство без имени"));
        assert_eq!(display_name(&dev("x", "4C-9A-12-00-7E-31", false, "input-gaming")), crate::l10n::t("геймпад без имени"));
        assert_eq!(display_name(&dev("x", "  ", false, "audio-headset")), crate::l10n::t("наушники без имени"));
    }
}
