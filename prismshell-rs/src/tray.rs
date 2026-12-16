// трей по протоколу StatusNotifierItem (как у KDE и большинства панелей).
// Мы сами — «наблюдатель» (org.kde.StatusNotifierWatcher): программы регистрируют у нас свои значки.
// Если наблюдатель уже есть (например, старый шелл ещё запущен), просто читаем его список.
// Раз в 1,5 с перечитываем свойства значков (картинка, название, меню) — просто и надёжно, без сотни подписок.
// Меню значков — протокол dbusmenu: забираем дерево пунктов и рисуем его своим всплывающим окном (menu.rs)
// the tray over the StatusNotifierItem protocol (as in KDE and most panels).
// We are the "watcher" ourselves (org.kde.StatusNotifierWatcher): programs register their icons with us.
// If a watcher already exists (e.g. the old shell is still running), we just read its list.
// Every 1.5 s we re-read the icons' properties (picture, title, menu): simple and reliable, without a hundred subscriptions.
// Icon menus use the dbusmenu protocol: we fetch the item tree and draw it in our own popup (menu.rs)

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use amane::Service;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

use crate::menu::{self, Anchor, Menu};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";
const MENU_IFACE: &str = "com.canonical.dbusmenu";

#[derive(Clone, PartialEq, Debug)]
pub struct TrayItem {
    pub key: String,        // «шина/путь» — как программа зарегистрировалась / "bus/path", as the program registered
    pub dest: String,
    pub path: String,
    pub title: String,
    pub icon: Option<String>, // файл картинки / an image file
    pub menu: Option<String>, // путь меню dbusmenu / the dbusmenu menu path
    pub item_is_menu: bool,
    pub attention: bool,
}


pub struct Tray {
    pub items: Vec<TrayItem>,
}

impl Service for Tray {
    fn new() -> Self {
        Tray { items: Vec::new() }
    }

    fn listen() {
        let Some(conn) = conn() else { return };
        let registry: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let own = serve_watcher(conn, registry.clone());
        // и мы же «хозяин» значков — без него программы считают, что трея нет
        // we're also the icons' "host": without one, programs assume there's no tray
        let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        let _ = conn.request_name(host.as_str());
        let _ = conn.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierHost", &(host.as_str(),));

        let mut icon_cache: HashMap<String, Option<String>> = HashMap::new();
        let mut own = own;
        let mut last: HashMap<String, TrayItem> = HashMap::new();
        loop {
            // prismshell (19.11, «трей часто ломается»): имя наблюдателя могло быть занято старым шеллом, который ещё закрывался —
            // тогда мы навсегда оставались «читателем» чужого списка, а его хозяин исчезал. Теперь пробуем забрать имя снова
            // the watcher name could be held by an old shell still closing: then we stayed a "reader" of someone else's list
            // forever, and its owner vanished. Now we try to take the name again
            if !own && !watcher_alive(conn) {
                own = serve_watcher(conn, registry.clone());
                if own {
                    let _ = conn.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierHost", &(host.as_str(),));
                }
            }
            let keys: Vec<String> = if own {
                prune(conn, &registry);
                registry.lock().map(|r| r.clone()).unwrap_or_default()
            } else {
                foreign_items(conn)
            };
            // значок, который на миг не ответил, остаётся прежним, а не пропадает / an icon that briefly didn't answer stays as it
            // was instead of vanishing
            let items: Vec<TrayItem> = keys.iter().filter_map(|k| match read_item(conn, k, &mut icon_cache) {
                Read::Item(it) => {
                    last.insert(k.clone(), it.clone());
                    Some(it)
                }
                Read::Hidden => {
                    last.remove(k);
                    None
                }
                Read::Silent => last.get(k).cloned(),
            }).collect();
            last.retain(|k, _| keys.contains(k));
            if items != Tray::read().items {
                Tray::write().items = items;
            }
            thread::sleep(Duration::from_millis(1500));
        }
    }
}

// одно соединение с сеансовой шиной на весь трей / one session bus connection for the whole tray
fn conn() -> Option<&'static Connection> {
    static CONN: OnceLock<Option<Connection>> = OnceLock::new();
    // prismshell: вызов к зависшей программе ждал ответа 25 с, и весь трей стоял; теперь — не дольше 2 с
    // a call to a hung program waited 25 s for an answer and the whole tray stood still; now no longer than 2 s
    CONN.get_or_init(|| zbus::blocking::connection::Builder::session().ok()?.method_timeout(Duration::from_secs(2)).build().ok()).as_ref()
}

fn watcher_alive(conn: &Connection) -> bool {
    conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(WATCHER,))
        .ok().and_then(|m| m.body().deserialize::<bool>().ok()).unwrap_or(false)
}

enum Read {
    Item(TrayItem),
    // программа сама прячет значок (Passive) / the program hides its icon itself (Passive)
    Hidden,
    // не ответила — оставить, что было / didn't answer: keep what was there
    Silent,
}

// ─── наблюдатель / the watcher ───
struct Watcher {
    registry: Arc<Mutex<Vec<String>>>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    // программа присылает либо имя на шине, либо путь объекта (тогда имя — отправитель)
    // the program sends either a bus name or an object path (then the name is the sender)
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] hdr: zbus::message::Header<'_>) {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        let key = if service.starts_with('/') {
            format!("{sender}{service}")
        } else if service.contains('/') {
            service.to_string()
        } else {
            format!("{service}/StatusNotifierItem")
        };
        if let Ok(mut r) = self.registry.lock() {
            if !r.contains(&key) {
                r.push(key.clone());
            }
        }
        if let Some(c) = conn() {
            let _ = c.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierItemRegistered", &(key.as_str(),));
        }
    }

    fn register_status_notifier_host(&self, _service: &str) {
        if let Some(c) = conn() {
            let _ = c.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierHostRegistered", &());
        }
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.registry.lock().map(|r| r.clone()).unwrap_or_default()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

fn serve_watcher(conn: &Connection, registry: Arc<Mutex<Vec<String>>>) -> bool {
    if conn.object_server().at(WATCHER_PATH, Watcher { registry }).is_err() {
        return false;
    }
    conn.request_name(WATCHER).is_ok()
}

// чужой наблюдатель: его список / someone else's watcher: its list
fn foreign_items(conn: &Connection) -> Vec<String> {
    let reply = conn.call_method(Some(WATCHER), WATCHER_PATH, Some("org.freedesktop.DBus.Properties"), "Get",
                                 &(WATCHER, "RegisteredStatusNotifierItems"));
    reply.ok()
        .and_then(|m| m.body().deserialize::<OwnedValue>().ok())
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default()
}

// программа закрылась — убираем её значок / the program closed: remove its icon
fn prune(conn: &Connection, registry: &Arc<Mutex<Vec<String>>>) {
    let keys = registry.lock().map(|r| r.clone()).unwrap_or_default();
    let mut gone = Vec::new();
    for k in keys {
        let (dest, _) = split_key(&k);
        let alive = conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"),
                                     "NameHasOwner", &(dest.as_str(),))
            .ok()
            .and_then(|m| m.body().deserialize::<bool>().ok())
            .unwrap_or(false);
        if !alive {
            gone.push(k);
        }
    }
    if gone.is_empty() {
        return;
    }
    if let Ok(mut r) = registry.lock() {
        r.retain(|k| !gone.contains(k));
    }
    for k in gone {
        let _ = conn.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, "StatusNotifierItemUnregistered", &(k.as_str(),));
    }
}

fn split_key(key: &str) -> (String, String) {
    match key.find('/') {
        Some(i) => (key[..i].to_string(), key[i..].to_string()),
        None => (key.to_string(), "/StatusNotifierItem".to_string()),
    }
}

fn read_item(conn: &Connection, key: &str, cache: &mut HashMap<String, Option<String>>) -> Read {
    let (dest, path) = split_key(key);
    let Ok(reply) = conn.call_method(Some(dest.as_str()), path.as_str(), Some("org.freedesktop.DBus.Properties"), "GetAll",
                                 &(ITEM_IFACE,)) else { return Read::Silent };
    let Ok(props) = reply.body().deserialize::<HashMap<String, OwnedValue>>() else { return Read::Silent };
    let text = |k: &str| props.get(k).and_then(|v| String::try_from(v.clone()).ok()).unwrap_or_default();
    let status = text("Status");
    if status == "Passive" {
        return Read::Hidden; // программа сама просит не показывать значок / the program itself asks to hide the icon
    }
    let icon_name = if status == "NeedsAttention" && !text("AttentionIconName").is_empty() {
        text("AttentionIconName")
    } else {
        text("IconName")
    };
    let theme_path = text("IconThemePath");
    // prismshell: «не нашли» больше не запоминается навсегда — Electron и Telegram пишут файл значка чуть позже, чем
    // регистрируются, и значок так и не появлялся; найденный файл, который исчез (временные значки), ищется снова
    // "not found" is no longer remembered forever: Electron and Telegram write the icon file a little after registering, and the
    // icon never showed; a found file that vanished (temporary icons) is looked up again
    let icon = if !icon_name.is_empty() {
        let ck = format!("{icon_name}|{theme_path}");
        let cached = cache.get(&ck).cloned().flatten().filter(|p| Path::new(p).exists());
        match cached {
            Some(p) => Some(p),
            None => {
                let found = find_icon(&icon_name, &theme_path);
                if found.is_some() {
                    cache.insert(ck, found.clone());
                }
                found
            }
        }
    } else {
        None
    }
    .or_else(|| props.get("IconPixmap").and_then(|v| pixmap_file(v)));
    let menu = props.get("Menu").and_then(|v| {
        match &**v {
            Value::ObjectPath(p) => Some(p.to_string()),
            _ => None,
        }
    });
    let title = {
        let t = text("Title");
        if t.is_empty() { text("Id") } else { t }
    };
    Read::Item(TrayItem {
        key: key.to_string(),
        dest,
        path,
        title,
        icon,
        menu,
        item_is_menu: props.get("ItemIsMenu").and_then(|v| bool::try_from(v.clone()).ok()).unwrap_or(false),
        attention: status == "NeedsAttention",
    })
}

// то же с запоминанием — для видов, которые рисуются каждый кадр / the same with a cache, for views drawn every frame
pub fn find_icon_cached(name: &str) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    if name.is_empty() {
        return None;
    }
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(name).cloned()) {
        return v;
    }
    let found = find_icon(name, "");
    if let Ok(mut c) = cache.lock() {
        c.insert(name.to_string(), found.clone());
    }
    found
}

// ─── поиск значка по имени в темах значков / looking up an icon by name in icon themes ───

// темы, где искать: выбранная (настройки, GTK или dconf) и всё, от чего она наследует (nyacoins → Zafiro или Qogir → hicolor), потом запасные
// the themes to look in: the one chosen in GTK and everything it inherits from (nyacoins → Zafiro or Qogir → hicolor), then fallbacks
fn icon_themes() -> &'static Vec<String> {
    static THEMES: OnceLock<Vec<String>> = OnceLock::new();
    THEMES.get_or_init(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        let roots = [format!("{home}/.local/share/icons"), format!("{home}/.icons"), String::from("/usr/share/icons")];
        // та же тема, что у значков приложений (theme::icon_theme: настройки → GTK → dconf) / the same theme as the app icons
        let chosen = crate::theme::icon_theme();
        let mut list: Vec<String> = vec![String::new()];
        let mut next = list.len();
        if let Some(c) = chosen {
            list.push(c);
        }
        // по строкам Inherits= / by the Inherits= lines
        while next < list.len() {
            let cur = list[next].clone();
            next += 1;
            let index = roots.iter().find_map(|r| fs::read_to_string(format!("{r}/{cur}/index.theme")).ok()).unwrap_or_default();
            if let Some(line) = index.lines().find_map(|l| l.strip_prefix("Inherits=")) {
                for p in line.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    if !list.iter().any(|t| t == p) {
                        list.push(p.to_string());
                    }
                }
            }
        }
        for f in ["hicolor", "Papirus-Dark", "Papirus", "breeze-dark", "breeze", "Adwaita", "AdwaitaLegacy"] {
            if !list.iter().any(|t| t == f) {
                list.push(f.to_string());
            }
        }
        list
    })
}
pub fn find_icon(name: &str, theme_path: &str) -> Option<String> {
    if name.starts_with('/') && Path::new(name).exists() {
        return Some(name.to_string());
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let mut roots: Vec<PathBuf> = Vec::new();
    if !theme_path.is_empty() {
        // файл прямо в папке программы (так делают Electron и Telegram) / a file right in the program's folder (Electron and
        // Telegram do this)
        for ext in ["png", "svg"] {
            let p = Path::new(theme_path).join(format!("{name}.{ext}"));
            if p.exists() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
        // и её собственная тема hicolor / and its own hicolor theme
        for size in ["scalable", "48x48", "64x64", "32x32", "24x24", "22x22", "128x128", "256x256", "16x16"] {
            for cat in ["apps", "status", "panel"] {
                for ext in ["png", "svg"] {
                    let p = Path::new(theme_path).join("hicolor").join(size).join(cat).join(format!("{name}.{ext}"));
                    if p.exists() {
                        return Some(p.to_string_lossy().into_owned());
                    }
                }
            }
        }
        roots.push(PathBuf::from(theme_path));
    }
    roots.push(PathBuf::from(format!("{home}/.local/share/icons")));
    roots.push(PathBuf::from(format!("{home}/.icons")));
    roots.push(PathBuf::from("/usr/share/icons"));
    let themes = icon_themes();
    let sizes = ["", "scalable", "symbolic", "48x48", "64x64", "32x32", "24x24", "22x22", "128x128", "256x256", "16x16", "48", "96", "128", "32", "24", "22", "16"];
    let cats = ["", "apps", "status", "panel", "devices", "actions", "places"];
    // сначала тема, потом папка: выбранная тема в /usr/share важнее hicolor в домашней папке (как в спецификации)
    // the theme first, then the folder: the chosen theme in /usr/share beats hicolor in the home folder (as the spec says)
    for theme in themes {
        for root in &roots {
            let theme = theme.as_str();
            for size in sizes {
                for cat in cats {
                    for ext in ["png", "svg"] {
                        let p = root.join(theme).join(size).join(cat).join(format!("{name}.{ext}"));
                        if p.exists() {
                            return Some(p.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
    }
    for ext in ["png", "svg", "xpm"] {
        let p = PathBuf::from(format!("/usr/share/pixmaps/{name}.{ext}"));
        if p.exists() && ext != "xpm" {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    None
}

// значок, пришедший картинкой: [(ширина, высота, ARGB32 big-endian)] → PNG во временной папке.
// Имя файла — от содержимого: новая картинка = новый путь (Аманэ кэширует картинки по пути)
// an icon that arrived as pixels: [(width, height, ARGB32 big-endian)] → PNG in a temp folder.
// The file name comes from the contents: a new picture = a new path (Amane caches images by path)
fn pixmap_file(v: &OwnedValue) -> Option<String> {
    let list: Vec<(i32, i32, Vec<u8>)> = Vec::try_from(v.clone()).ok()?;
    let (w, h, argb) = list.into_iter()
        .filter(|(w, h, d)| *w > 0 && *h > 0 && d.len() >= (*w * *h * 4) as usize)
        .min_by_key(|(w, _, _)| (w - 48).abs())?;
    let mut rgba = Vec::with_capacity(argb.len());
    for px in argb.chunks_exact(4) {
        rgba.extend_from_slice(&[px[1], px[2], px[3], px[0]]);
    }
    let mut hash: u64 = 1469598103934665603;
    for b in &rgba {
        hash = (hash ^ *b as u64).wrapping_mul(1099511628211);
    }
    let dir = PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("prismshell-tray");
    let _ = fs::create_dir_all(&dir);
    let file = dir.join(format!("{hash:016x}.png"));
    if !file.exists() {
        let f = fs::File::create(&file).ok()?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(&rgba).ok()?;
    }
    Some(file.to_string_lossy().into_owned())
}

// ─── действия / actions ───
// всё в отдельном потоке: вызов по шине может ждать ответа, а обработчик клика должен вернуться сразу
// everything on a separate thread: a bus call may wait for an answer, while a click handler must return at once
fn call_async(dest: String, path: String, iface: &'static str, method: &'static str, args: (i32, i32)) {
    thread::spawn(move || {
        if let Some(c) = conn() {
            let _ = c.call_method(Some(dest.as_str()), path.as_str(), Some(iface), method, &args);
        }
    });
}

pub fn activate(item: &TrayItem) {
    call_async(item.dest.clone(), item.path.clone(), ITEM_IFACE, "Activate", (0, 0));
}

pub fn secondary(item: &TrayItem) {
    call_async(item.dest.clone(), item.path.clone(), ITEM_IFACE, "SecondaryActivate", (0, 0));
}

pub fn scroll(item: &TrayItem, delta: i32) {
    let (dest, path) = (item.dest.clone(), item.path.clone());
    thread::spawn(move || {
        if let Some(c) = conn() {
            let _ = c.call_method(Some(dest.as_str()), path.as_str(), Some(ITEM_IFACE), "Scroll", &(delta, "vertical"));
        }
    });
}

// ПКМ: есть меню dbusmenu — забираем его и показываем своим окном (заголовок — имя программы, подменю — сбоку);
// нет — просим программу показать своё
// right click: if there's a dbusmenu menu, fetch it and show it in our own popup (the header is the program's name, submenus
// fly out to the side); if not, ask the program to show its own
pub fn open_menu(item: &TrayItem, right: f32, done: fn(Option<Menu>)) {
    let item = item.clone();
    thread::spawn(move || {
        let Some(c) = conn() else { return };
        let Some(path) = item.menu.clone() else {
            let _ = c.call_method(Some(item.dest.as_str()), item.path.as_str(), Some(ITEM_IFACE), "ContextMenu", &(0i32, 0i32));
            return;
        };
        let _ = c.call_method(Some(item.dest.as_str()), path.as_str(), Some(MENU_IFACE), "AboutToShow", &(0i32,));
        let empty: Vec<&str> = Vec::new();
        let reply = c.call_method(Some(item.dest.as_str()), path.as_str(), Some(MENU_IFACE), "GetLayout", &(0i32, -1i32, empty));
        let mut items = Vec::new();
        if let Ok(m) = reply {
            if let Ok((_rev, root)) = m.body().deserialize::<(u32, OwnedValue)>() {
                // корень — сам «контейнер», показываем только его детей / the root is just the "container": only its children are shown
                if let Some(node) = node(&root) {
                    items = node.children.iter().filter_map(|ch| to_item(ch, &item.dest, &path, 0)).collect();
                }
            }
        }
        if items.is_empty() {
            return;
        }
        let title = if item.title.is_empty() { item.key.clone() } else { item.title.clone() };
        let mut all = vec![menu::header(title, "")];
        all.extend(items);
        done(Some(Menu { items: all, anchor: Anchor::Bar { right } }));
    });
}

// пункт dbusmenu: номер, свойства, дети / a dbusmenu item: id, properties, children
struct Node<'a> {
    id: i32,
    props: HashMap<String, Value<'a>>,
    children: Vec<Value<'a>>,
}

fn node<'a>(v: &Value<'a>) -> Option<Node<'a>> {
    let s = match v {
        Value::Structure(s) => s,
        Value::Value(inner) => return node(inner),
        _ => return None,
    };
    let f = s.fields();
    if f.len() < 3 {
        return None;
    }
    let id = match &f[0] {
        Value::I32(i) => *i,
        _ => return None,
    };
    let mut props: HashMap<String, Value<'a>> = HashMap::new();
    if let Value::Dict(d) = &f[1] {
        for (k, val) in d.iter() {
            if let Value::Str(key) = k {
                let val = match val {
                    Value::Value(inner) => (**inner).clone(),
                    other => other.clone(),
                };
                props.insert(key.to_string(), val);
            }
        }
    }
    let children = match &f[2] {
        Value::Array(a) => a.iter().cloned().collect(),
        _ => Vec::new(),
    };
    Some(Node { id, props, children })
}

// пункт → пункт нашего меню; у кого есть дети — подменю ▸ (глубже одного уровня — плоским списком внутри)
// an item → an item of our menu; one with children becomes a submenu ▸ (deeper than one level: a flat list inside it)
fn to_item(v: &Value<'_>, dest: &str, path: &str, depth: u8) -> Option<menu::Item> {
    let n = node(v)?;
    let get_str = |k: &str| match n.props.get(k) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let get_bool = |k: &str, def: bool| match n.props.get(k) {
        Some(Value::Bool(b)) => *b,
        _ => def,
    };
    if !get_bool("visible", true) {
        return None;
    }
    if get_str("type") == "separator" {
        return Some(menu::sep());
    }
    // «_» в подписи — подчёркнутая буква для клавиатуры, нам не нужна / "_" in a label marks a keyboard letter, not needed here
    let label = get_str("label").replace("__", "\u{0}").replace('_', "").replace('\u{0}', "_");
    if !n.children.is_empty() && depth == 0 {
        let kids: Vec<menu::Item> = n.children.iter().filter_map(|ch| to_item(ch, dest, path, depth + 1)).collect();
        return Some(menu::sub("", label, kids));
    }
    let (d, p, id) = (dest.to_string(), path.to_string(), n.id);
    let mut it = menu::item("", label, move || menu_click(&d, &p, id)).enabled(get_bool("enabled", true));
    if !get_str("toggle-type").is_empty() {
        it = it.checked(matches!(n.props.get("toggle-state"), Some(Value::I32(1))));
    }
    Some(it)
}

pub fn menu_click(dest: &str, path: &str, id: i32) {
    let (dest, path) = (dest.to_string(), path.to_string());
    thread::spawn(move || {
        if let Some(c) = conn() {
            let data = Value::from(0i32);
            let _ = c.call_method(Some(dest.as_str()), path.as_str(), Some(MENU_IFACE), "Event",
                                  &(id, "clicked", data, 0u32));
        }
    });
}
