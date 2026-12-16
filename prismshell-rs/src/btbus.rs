// Bluetooth по событиям BlueZ (D-Bus), без опроса / Bluetooth from BlueZ's events (D-Bus), with no polling
//
// Раньше раз в 10 с запускалась цепочка bluetoothctl: show, devices Paired, devices Connected и info на каждое сопряжённое
// устройство — несколько процессов каждые 10 секунд, а подключение наушников было видно с опозданием до 10 с. Поиск ждал 12 с
// и только потом показывал всё разом. Теперь шелл один раз берёт у BlueZ все объекты (GetManagedObjects) и дальше слушает его
// сигналы: InterfacesAdded/InterfacesRemoved (устройство появилось или ушло) и PropertiesChanged (подключилось, сменился заряд,
// адаптер выключили). Изменения видны сразу, а найденные при поиске устройства появляются по одному, как только BlueZ их увидел.
// Нет системной шины или BlueZ — Bt по-старому опрашивает bluetoothctl (alive() = false).
// A bluetoothctl chain used to run every 10 s: show, devices Paired, devices Connected and info for every paired device, several
// processes every 10 seconds, and connected headphones showed up to 10 s late. A scan waited 12 s and then showed everything at
// once. Now the shell takes all of BlueZ's objects once (GetManagedObjects) and then listens to its signals: InterfacesAdded/
// InterfacesRemoved (a device appeared or left) and PropertiesChanged (it connected, its charge changed, the adapter was switched
// off). Changes show at once, and devices found by a scan appear one by one as soon as BlueZ sees them.
// No system bus or no BlueZ: Bt polls bluetoothctl the old way (alive() = false).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use amane::Service;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::bt::{Bt, Device};

type Props = HashMap<String, OwnedValue>;
type Ifaces = HashMap<String, Props>;

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

static ALIVE: AtomicBool = AtomicBool::new(false);
// всё, что BlueZ рассказал: путь объекта → интерфейс → свойства / everything BlueZ told: object path → interface → properties
static MODEL: Mutex<Option<HashMap<String, Ifaces>>> = Mutex::new(None);
static BUS: Mutex<Option<Connection>> = Mutex::new(None);

pub fn alive() -> bool {
    ALIVE.load(Ordering::Relaxed)
}

pub fn start() {
    crate::sys::bg(|| loop {
        if let Err(e) = run() {
            eprintln!("prismshell: bluez: {e}");
        }
        ALIVE.store(false, Ordering::Relaxed);
        // BlueZ перезапускают (restart_service) — ждём и подключаемся снова / BlueZ gets restarted: wait and connect again
        std::thread::sleep(Duration::from_secs(5));
    });
}

fn run() -> zbus::Result<()> {
    let conn = Connection::system()?;
    // подписка — до первого снимка, чтобы не потерять изменения между ними / subscribe before the first snapshot, so nothing
    // between the two is lost
    let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.bluez")?.build();
    let signals = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(256))?;
    let reply = conn.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())?;
    let all: HashMap<OwnedObjectPath, Ifaces> = reply.body().deserialize()?;
    *MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(all.into_iter().map(|(p, i)| (p.to_string(), i)).collect());
    *BUS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(conn.clone());
    ALIVE.store(true, Ordering::Relaxed);
    publish();
    for msg in signals {
        let Ok(msg) = msg else { continue };
        let h = msg.header();
        let (Some(member), Some(path)) = (h.member().map(|m| m.to_string()), h.path().map(|p| p.to_string())) else { continue };
        let changed = {
            let mut guard = MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(model) = guard.as_mut() else { continue };
            match member.as_str() {
                "InterfacesAdded" => match msg.body().deserialize::<(OwnedObjectPath, Ifaces)>() {
                    Ok((p, ifaces)) => {
                        model.entry(p.to_string()).or_default().extend(ifaces);
                        true
                    }
                    Err(_) => false,
                },
                "InterfacesRemoved" => match msg.body().deserialize::<(OwnedObjectPath, Vec<String>)>() {
                    Ok((p, gone)) => {
                        let key = p.to_string();
                        if let Some(obj) = model.get_mut(&key) {
                            for i in gone {
                                obj.remove(&i);
                            }
                            if obj.is_empty() {
                                model.remove(&key);
                            }
                        }
                        true
                    }
                    Err(_) => false,
                },
                "PropertiesChanged" => match msg.body().deserialize::<(String, Props, Vec<String>)>() {
                    Ok((iface, props, invalid)) => {
                        let obj = model.entry(path).or_default().entry(iface).or_default();
                        obj.extend(props);
                        for k in invalid {
                            obj.remove(&k);
                        }
                        true
                    }
                    Err(_) => false,
                },
                _ => false,
            }
        };
        if changed {
            publish();
        }
    }
    Ok(())
}

fn s(p: &Props, k: &str) -> String {
    p.get(k).and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default()
}

fn b(p: &Props, k: &str) -> bool {
    p.get(k).and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
}

// снимок BlueZ → то, что показывают окна / BlueZ's snapshot → what the windows show
fn publish() {
    let guard = MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(model) = guard.as_ref() else { return };
    let adapter = model.values().find_map(|i| i.get(ADAPTER));
    let present = adapter.is_some();
    let powered = adapter.is_some_and(|a| b(a, "Powered"));
    let discovering = adapter.is_some_and(|a| b(a, "Discovering"));
    let mut paired: Vec<Device> = Vec::new();
    let mut seen: Vec<(i16, Device)> = Vec::new();
    for ifaces in model.values() {
        let Some(d) = ifaces.get(DEVICE) else { continue };
        let mac = s(d, "Address");
        let alias = s(d, "Alias");
        let name = if alias.is_empty() { s(d, "Name") } else { alias };
        let battery = ifaces.get(BATTERY).and_then(|p| p.get("Percentage")).and_then(|v| u8::try_from(v).ok());
        let dev = Device { mac, name, connected: b(d, "Connected"), kind: s(d, "Icon"), battery };
        if b(d, "Paired") || b(d, "Bonded") {
            paired.push(dev);
        } else if let Some(rssi) = d.get("RSSI").and_then(|v| i16::try_from(v).ok()) {
            // не сопряжённые, но слышные сейчас (у BlueZ есть RSSI только у тех, кого он видел в этом поиске); без настоящего
            // имени не показываем / not paired but heard right now (BlueZ only keeps an RSSI for what this scan saw); none shown
            // without a real name
            if !dev.name.is_empty() && dev.name.replace('-', ":") != dev.mac {
                seen.push((rssi, dev));
            }
        }
    }
    drop(guard);
    // сопряжённые — по имени, найденные — ближние выше / paired ones by name, found ones nearest first
    paired.sort_by_key(|d| d.name.to_lowercase());
    seen.sort_by_key(|(rssi, _)| std::cmp::Reverse(*rssi));
    let mut bt = Bt::write();
    crate::bt::note_order(&mut bt, &paired);
    let found: Vec<Device> = seen.into_iter().map(|(_, d)| d).collect();
    let found = if bt.scanning || discovering { found } else { bt.found.clone() };
    if bt.present == present && bt.powered == powered && bt.devices == paired && bt.found == found {
        bt.quiet();
        return;
    }
    bt.present = present;
    bt.powered = powered;
    bt.devices = paired;
    bt.found = found;
}

fn adapter_path() -> Option<String> {
    let guard = MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.as_ref()?.iter().find(|(_, i)| i.contains_key(ADAPTER)).map(|(p, _)| p.clone())
}

fn bus() -> Option<Connection> {
    BUS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

// поиск: устройства появляются по мере того, как BlueZ их слышит; сам выключается через 20 с
// a scan: devices appear as BlueZ hears them; it stops itself after 20 s
pub fn scan() -> bool {
    let (Some(conn), Some(path)) = (bus(), adapter_path()) else { return false };
    let call = |m: &str| conn.call_method(Some("org.bluez"), path.as_str(), Some(ADAPTER), m, &());
    if call("StartDiscovery").is_err() {
        return false;
    }
    std::thread::sleep(Duration::from_secs(20));
    let _ = call("StopDiscovery");
    true
}

// Device1.Connect/Disconnect и т. п. напрямую — без процесса и сразу видно по сигналам / Device1.Connect/Disconnect and the like
// straight away: no process, and the result shows through the signals
pub fn device_call(mac: &str, method: &str) -> Result<(), String> {
    let conn = bus().ok_or("no bus")?;
    let path = {
        let guard = MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_ref().and_then(|m| m.iter().find(|(_, i)| i.get(DEVICE).is_some_and(|d| s(d, "Address") == mac)).map(|(p, _)| p.clone()))
    }.ok_or("no device")?;
    conn.call_method(Some("org.bluez"), path.as_str(), Some(DEVICE), method, &()).map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // против настоящего или поддельного BlueZ: DBUS_SYSTEM_BUS_ADDRESS=… cargo test btbus -- --ignored
    #[test]
    #[ignore]
    fn reads_bluez() {
        let conn = Connection::system().unwrap_or_else(|e| panic!("{e}"));
        let reply = conn.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())
            .unwrap_or_else(|e| panic!("{e}"));
        let all: HashMap<OwnedObjectPath, Ifaces> = reply.body().deserialize().unwrap_or_else(|e| panic!("{e}"));
        for (p, i) in &all {
            if let Some(d) = i.get(DEVICE) {
                eprintln!("{p} {} {} paired={} batt={:?}", s(d, "Address"), s(d, "Alias"), b(d, "Paired"),
                    i.get(BATTERY).and_then(|p| p.get("Percentage")).and_then(|v| u8::try_from(v).ok()));
            }
        }
        assert!(all.values().any(|i| i.contains_key(ADAPTER)));
    }
}

#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore]
    fn run_fills_the_model() {
        std::thread::spawn(|| eprintln!("run ended: {:?}", super::run()));
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(super::alive(), "not alive");
        let n = super::MODEL.lock().map(|m| m.as_ref().map_or(0, |m| m.len())).unwrap_or(0);
        assert!(n >= 3, "{n}");
    }
}
