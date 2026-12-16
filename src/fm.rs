// «Файлы» — свой файловый менеджер шелла по мотивам Nemo (неко, 14.12: «перед выкладкой сделать свой эксплорер на расте,
// основываясь на Nemo, чтобы система хотя бы чуть-чуть выглядела законченной»). Окно того же макета, что настройки и
// «Музыка»: слева своей зоной — места (папки пользователя, закладки GTK, диски, корзина), справа — панель с «назад/вперёд/
// вверх», путь кнопками (Ctrl+L — ввести руками), поиск, вид и скрытые; вкладки; список или сетка с миниатюрами; строка
// состояния. Выделение — щелчок, Ctrl и Shift, Ctrl+A; копировать/вырезать/вставить, переименовать (F2), в корзину (Delete),
// удалить насовсем (Shift+Delete, с вопросом), новая папка, сжать и распаковать (движок nyarc.py), свойства с правами,
// корзина с «восстановить» и «очистить», перетаскивание файлов из других программ внутрь. Копирование и перенос идут в
// своём потоке с прогрессом
// "Files", the shell's own file manager after Nemo (neko, 14 Dec: "before publishing, make our own explorer in Rust based on
// Nemo, so the system looks at least a bit finished"). A window of the same layout as the settings and "Music": places on the
// left as their own zone (the user's folders, GTK bookmarks, drives, the trash); on the right a bar with back/forward/up, the
// path as buttons (Ctrl+L to type it), search, the view and hidden files; tabs; a list or a grid with thumbnails; a status line.
// Selection by click, Ctrl and Shift, Ctrl+A; copy/cut/paste, rename (F2), to the trash (Delete), delete for good
// (Shift+Delete, asked first), a new folder, compress and extract (the nyarc.py engine), properties with permissions, the trash
// with "restore" and "empty", files dragged in from other programs. Copying and moving run on their own thread with progress

use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use amane::{
    Button, Center, Color, Column, Key, Padding, Parent, Pointer, Rectangle, Row, Service, TextInput, Widget, Window,
    children, open_window,
};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label, text_width};

pub const ID: &str = "prismshell-files";
const TRASH: &str = "trash:///";
const ROW_H: f32 = 40.0;
const CELL_W: f32 = 116.0;
const CELL_H: f32 = 124.0;
const PATH_INPUT: &str = "fm-path";
const SEARCH_INPUT: &str = "fm-search";
const RENAME_INPUT: &str = "fm-rename";

// ─── данные / data ───

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub link: bool,
    pub size: u64,
    pub mtime: i64,
    pub exec: bool,
    // в корзине: откуда пришёл / in the trash: where it came from
    pub origin: Option<PathBuf>,
}

#[derive(Clone, Default)]
struct Tab {
    path: String,
    back: Vec<String>,
    fwd: Vec<String>,
    entries: Vec<Entry>,
    sel: BTreeSet<PathBuf>,
    anchor: Option<usize>,
    cursor: usize,
    query: String,
    // найденное поиском по подпапкам (Enter в поиске) / what a search through subfolders found (Enter in the search)
    found: Option<Vec<Entry>>,
    stamp: Option<SystemTime>,
    error: Option<String>,
    scroll: f32,
}

#[derive(Clone)]
struct Props {
    path: PathBuf,
    size: Option<(u64, u64)>, // байты, файлов / bytes, files
}

#[derive(Clone)]
enum Ask {
    Delete(Vec<PathBuf>),
    EmptyTrash,
}

#[derive(Clone)]
struct Task {
    label: String,
    done: u64,
    total: u64,
}

pub struct Fm {
    open: bool,
    tabs: Vec<Tab>,
    cur: usize,
    clip: Option<(Vec<PathBuf>, bool)>,
    hidden: bool,
    grid: bool,
    sort: u8, // 0 имя, 1 размер, 2 время, 3 тип / 0 name, 1 size, 2 time, 3 type
    desc: bool,
    renaming: Option<PathBuf>,
    props: Option<Props>,
    typing_path: bool,
    ask: Option<Ask>,
    task: Option<Task>,
    note: Option<(String, Instant)>,
}

impl Service for Fm {
    fn new() -> Self {
        let set = crate::theme::all_settings();
        Fm {
            open: false,
            tabs: Vec::new(),
            cur: 0,
            clip: None,
            hidden: set.get("fmHidden").and_then(|v| v.as_bool()).unwrap_or(false),
            grid: set.get("fmGrid").and_then(|v| v.as_bool()).unwrap_or(false),
            sort: set.get("fmSort").and_then(|v| v.as_u64()).unwrap_or(0) as u8,
            desc: false,
            renaming: None,
            props: None,
            typing_path: false,
            ask: None,
            task: None,
            note: None,
        }
    }

    fn interval() -> Duration {
        Duration::from_millis(1200)
    }

    // папка изменилась снаружи — перечитать (по времени изменения самой папки) / the folder changed outside: re-read (by the
    // folder's own modification time)
    fn update(&mut self) -> bool {
        if !self.open {
            return false;
        }
        let hidden = self.hidden;
        let (sort, desc) = (self.sort, self.desc);
        let mut changed = false;
        if let Some(tab) = self.tabs.get_mut(self.cur) {
            let now = stamp_of(&tab.path);
            if now != tab.stamp {
                load(tab, hidden, sort, desc);
                changed = true;
            }
        }
        if self.note.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(4)) {
            self.note = None;
            changed = true;
        }
        changed
    }
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| String::from("/"))
}

fn trash_dir() -> PathBuf {
    let data = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{}/.local/share", home()));
    PathBuf::from(data).join("Trash")
}

fn stamp_of(path: &str) -> Option<SystemTime> {
    let p = if path == TRASH { trash_dir().join("files") } else { PathBuf::from(path) };
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn entry_of(path: PathBuf) -> Option<Entry> {
    let lm = std::fs::symlink_metadata(&path).ok()?;
    let link = lm.file_type().is_symlink();
    let m = if link { std::fs::metadata(&path).unwrap_or(lm) } else { lm };
    use std::os::unix::fs::PermissionsExt;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
    Some(Entry {
        name,
        dir: m.is_dir(),
        link,
        size: if m.is_dir() { 0 } else { m.len() },
        mtime: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0),
        exec: !m.is_dir() && m.permissions().mode() & 0o111 != 0,
        path,
        origin: None,
    })
}

fn sort_entries(v: &mut [Entry], sort: u8, desc: bool) {
    v.sort_by(|a, b| {
        // папки всегда сверху / folders always on top
        b.dir.cmp(&a.dir).then_with(|| {
            let o = match sort {
                1 => a.size.cmp(&b.size),
                2 => a.mtime.cmp(&b.mtime),
                3 => ext_of(&a.name).cmp(&ext_of(&b.name)).then_with(|| natural(&a.name, &b.name)),
                _ => natural(&a.name, &b.name),
            };
            if desc { o.reverse() } else { o }
        })
    });
}

// «файл2» раньше «файл10», без учёта регистра / "file2" before "file10", case-insensitive
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut n1 = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) { n1.push(c); x.next(); }
                let mut n2 = String::new();
                while let Some(d) = y.peek().copied().filter(char::is_ascii_digit) { n2.push(d); y.next(); }
                let o = n1.trim_start_matches('0').len().cmp(&n2.trim_start_matches('0').len()).then(n1.trim_start_matches('0').cmp(n2.trim_start_matches('0')));
                if o != std::cmp::Ordering::Equal { return o; }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != std::cmp::Ordering::Equal { return o; }
                x.next();
                y.next();
            }
        }
    }
}

fn ext_of(name: &str) -> String {
    name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn load(tab: &mut Tab, hidden: bool, sort: u8, desc: bool) {
    tab.stamp = stamp_of(&tab.path);
    tab.error = None;
    let mut v = Vec::new();
    if tab.path == TRASH {
        let files = trash_dir().join("files");
        if let Ok(rd) = std::fs::read_dir(&files) {
            for e in rd.flatten() {
                if let Some(mut en) = entry_of(e.path()) {
                    let info = trash_dir().join("info").join(format!("{}.trashinfo", en.name));
                    en.origin = std::fs::read_to_string(info).ok()
                        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("Path=").map(|p| PathBuf::from(unescape(p)))));
                    v.push(en);
                }
            }
        }
    } else {
        match std::fs::read_dir(&tab.path) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !hidden && name.starts_with('.') {
                        continue;
                    }
                    if let Some(en) = entry_of(e.path()) {
                        v.push(en);
                    }
                }
            }
            Err(e) => tab.error = Some(match e.kind() {
                std::io::ErrorKind::PermissionDenied => t("нет доступа к этой папке").to_string(),
                std::io::ErrorKind::NotFound => t("такой папки нет").to_string(),
                _ => e.to_string(),
            }),
        }
    }
    sort_entries(&mut v, sort, desc);
    // выделенное, которого больше нет, — забываем / forget a selection that's gone
    tab.sel.retain(|p| v.iter().any(|e| &e.path == p));
    tab.entries = v;
    tab.cursor = tab.cursor.min(tab.entries.len().saturating_sub(1));
}

// %20 и прочее из .trashinfo / %20 and the like from .trashinfo
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn escape(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"/-_.~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}

pub fn human_size(b: u64) -> String {
    let u = if crate::l10n::english() { ["B", "KB", "MB", "GB", "TB"] } else { ["Б", "КБ", "МБ", "ГБ", "ТБ"] };
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < u.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} {}", u[0]) } else if v < 10.0 { format!("{v:.1} {}", u[i]) } else { format!("{v:.0} {}", u[i]) }
}

fn when(secs: i64) -> String {
    use chrono::TimeZone;
    let Some(dt) = chrono::Local.timestamp_opt(secs, 0).single() else { return String::new() };
    let now = chrono::Local::now();
    if dt.date_naive() == now.date_naive() {
        format!("{} {}", t("сегодня"), dt.format("%H:%M"))
    } else if dt.format("%Y").to_string() == now.format("%Y").to_string() {
        dt.format("%d.%m %H:%M").to_string()
    } else {
        dt.format("%d.%m.%Y").to_string()
    }
}

// вид файла по расширению: значок и подпись / a file's kind by extension: the icon and the caption
fn kind(e: &Entry) -> (&'static str, &'static str) {
    if e.dir {
        return ("folder", t("папка"));
    }
    match ext_of(&e.name).as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "avif" | "heic" | "tiff" | "ico" => ("image", t("картинка")),
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => ("music", t("звук")),
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" => ("movie", t("видео")),
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "tgz" => ("archive", t("архив")),
        "rs" | "py" | "sh" | "c" | "h" | "cpp" | "js" | "ts" | "json" | "toml" | "yaml" | "yml" | "qml" | "lua" | "go" | "java" | "kt" => ("code", t("код")),
        "txt" | "md" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" => ("description", t("документ")),
        "desktop" | "appimage" => ("apps", t("приложение")),
        _ if e.exec => ("code", t("программа")),
        _ => ("file", t("файл")),
    }
}

fn is_image(e: &Entry) -> bool {
    !e.dir && matches!(ext_of(&e.name).as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp")
}

fn is_archive(e: &Entry) -> bool {
    kind(e).0 == "archive"
}

// ─── вкладки и переходы / tabs and navigation ───

fn cur_tab(fm: &mut Fm) -> &mut Tab {
    if fm.tabs.is_empty() {
        fm.tabs.push(Tab { path: home(), ..Tab::default() });
        fm.cur = 0;
    }
    let i = fm.cur.min(fm.tabs.len() - 1);
    &mut fm.tabs[i]
}

pub fn open(path: Option<String>) {
    {
        let mut fm = Fm::write();
        fm.open = true;
        let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
        match path {
            Some(p) => {
                // уже открыто — новой вкладкой; файл — его папка, а он выделен / already open: as a new tab; a file opens its
                // folder with the file selected
                let p = canonical(&p);
                let mut tab = Tab { path: p.clone(), ..Tab::default() };
                if p != TRASH && Path::new(&p).is_file() {
                    tab.path = Path::new(&p).parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(home);
                    tab.sel.insert(PathBuf::from(&p));
                }
                fm.tabs.push(tab);
                fm.cur = fm.tabs.len() - 1;
            }
            None => {
                cur_tab(&mut fm);
            }
        }
        let tab = cur_tab(&mut fm);
        load(tab, hidden, sort, desc);
    }
    open_window(ID, view);
}

// открыть папку из любого места шелла: своими «Файлами» или Nemo — как выбрано в настройках
// open a folder from anywhere in the shell: with our "Files" or Nemo, as chosen in the settings
pub fn open_folder(dir: &str) {
    if crate::theme::setting_str("fileManager", "") == "nemo" {
        crate::sys::sh(r#"command -v nemo >/dev/null && exec nemo "$1"; exec xdg-open "$1""#, &[dir]);
    } else {
        open(Some(dir.to_string()));
    }
}

fn canonical(p: &str) -> String {
    if p == TRASH || p.starts_with("trash:") {
        return TRASH.to_string();
    }
    let p = p.strip_prefix("file://").map(unescape).unwrap_or_else(|| p.to_string());
    let p = if let Some(r) = p.strip_prefix("~/") { format!("{}/{r}", home()) } else if p == "~" { home() } else { p };
    std::fs::canonicalize(&p).map(|x| x.to_string_lossy().into_owned()).unwrap_or(p)
}

fn go(path: &str) {
    let path = canonical(path);
    let mut fm = Fm::write();
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    fm.typing_path = false;
    fm.renaming = None;
    let tab = cur_tab(&mut fm);
    if tab.path == path {
        return;
    }
    let old = std::mem::replace(&mut tab.path, path);
    tab.back.push(old);
    tab.fwd.clear();
    tab.sel.clear();
    tab.anchor = None;
    tab.cursor = 0;
    tab.query.clear();
    tab.found = None;
    tab.scroll = 0.0;
    load(tab, hidden, sort, desc);
    drop(fm);
    TextInput::set_text(SEARCH_INPUT, "");
}

fn back() {
    let mut fm = Fm::write();
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    let tab = cur_tab(&mut fm);
    if let Some(p) = tab.back.pop() {
        let old = std::mem::replace(&mut tab.path, p);
        tab.fwd.push(old);
        tab.sel.clear();
        tab.found = None;
        tab.scroll = 0.0;
        load(tab, hidden, sort, desc);
    }
}

fn forward() {
    let mut fm = Fm::write();
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    let tab = cur_tab(&mut fm);
    if let Some(p) = tab.fwd.pop() {
        let old = std::mem::replace(&mut tab.path, p);
        tab.back.push(old);
        tab.sel.clear();
        tab.found = None;
        tab.scroll = 0.0;
        load(tab, hidden, sort, desc);
    }
}

fn up() {
    let p = here();
    if p == TRASH {
        go(&home());
        return;
    }
    if let Some(parent) = Path::new(&p).parent() {
        go(&parent.to_string_lossy());
    }
}

fn new_tab() {
    let mut fm = Fm::write();
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    let path = fm.tabs.get(fm.cur).map(|t| t.path.clone()).unwrap_or_else(home);
    fm.tabs.push(Tab { path, ..Tab::default() });
    fm.cur = fm.tabs.len() - 1;
    let tab = cur_tab(&mut fm);
    load(tab, hidden, sort, desc);
}

fn close_tab(i: usize) {
    let mut fm = Fm::write();
    if fm.tabs.len() <= 1 {
        drop(fm);
        amane::close_window(ID);
        Fm::write().open = false;
        return;
    }
    fm.tabs.remove(i);
    fm.cur = fm.cur.min(fm.tabs.len() - 1);
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    let tab = cur_tab(&mut fm);
    load(tab, hidden, sort, desc);
}

fn reload() {
    let mut fm = Fm::write();
    let (hidden, sort, desc) = (fm.hidden, fm.sort, fm.desc);
    let tab = cur_tab(&mut fm);
    load(tab, hidden, sort, desc);
}

fn note(s: impl Into<String>) {
    Fm::write().note = Some((s.into(), Instant::now()));
}

// что сейчас видно в списке: найденное поиском или папка, отфильтрованная по строке поиска
// what the list shows now: search results or the folder filtered by the search line
fn visible(tab: &Tab) -> Vec<Entry> {
    if let Some(f) = &tab.found {
        return f.clone();
    }
    let q = tab.query.trim().to_lowercase();
    if q.is_empty() {
        return tab.entries.clone();
    }
    tab.entries.iter().filter(|e| e.name.to_lowercase().contains(&q)).cloned().collect()
}

fn selected() -> Vec<PathBuf> {
    let fm = Fm::read();
    fm.tabs.get(fm.cur).map(|t| t.sel.iter().cloned().collect()).unwrap_or_default()
}

fn here() -> String {
    let fm = Fm::read();
    fm.tabs.get(fm.cur).map(|t| t.path.clone()).unwrap_or_else(home)
}

// ─── выделение / selection ───

fn click_entry(i: usize, e: &Entry, b: Button) {
    let held = amane::held();
    let mut fm = Fm::write();
    fm.renaming = None;
    let tab = cur_tab(&mut fm);
    let list = visible(tab);
    if b == Button::Right {
        if !tab.sel.contains(&e.path) {
            tab.sel.clear();
            tab.sel.insert(e.path.clone());
            tab.anchor = Some(i);
        }
        tab.cursor = i;
        drop(fm);
        context_menu(Some(e.clone()));
        return;
    }
    if held.shift {
        let a = tab.anchor.unwrap_or(i);
        if !held.ctrl {
            tab.sel.clear();
        }
        for x in list.iter().take(a.max(i) + 1).skip(a.min(i)) {
            tab.sel.insert(x.path.clone());
        }
    } else if held.ctrl {
        if !tab.sel.remove(&e.path) {
            tab.sel.insert(e.path.clone());
        }
        tab.anchor = Some(i);
    } else {
        // второй щелчок по уже выделенному одиночному — открыть (двойной щелчок) / a second click on the lone selected one opens
        // it (the double click)
        let again = tab.sel.len() == 1 && tab.sel.contains(&e.path) && LAST_CLICK.with(|c| c.get().is_some_and(|(j, at)| j == i && at.elapsed() < Duration::from_millis(450)));
        tab.sel.clear();
        tab.sel.insert(e.path.clone());
        tab.anchor = Some(i);
        if again {
            tab.cursor = i;
            drop(fm);
            LAST_CLICK.with(|c| c.set(None));
            activate(e);
            return;
        }
    }
    tab.cursor = i;
    LAST_CLICK.with(|c| c.set(Some((i, Instant::now()))));
}

thread_local! {
    static LAST_CLICK: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
    // где курсор в окне и размер окна — для меню по ПКМ / where the cursor is in the window and its size, for right-click menus
    static PTR: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    static WIN: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    // плавная прокрутка списка: (анимация, цель) / the list's smooth scroll: (the animation, the target)
    static GLIDE: std::cell::RefCell<(amane::Animation, f32)> = std::cell::RefCell::new((amane::Animation::new(0.0), 0.0));
}

fn activate(e: &Entry) {
    if e.dir {
        go(&e.path.to_string_lossy());
    } else if here() == TRASH {
        note(t("это в корзине — сначала восстанови"));
    } else {
        crate::sys::spawn(&["xdg-open", &e.path.to_string_lossy()]);
    }
}

fn select_all() {
    let mut fm = Fm::write();
    let tab = cur_tab(&mut fm);
    let list = visible(tab);
    tab.sel = list.iter().map(|e| e.path.clone()).collect();
}

// ─── действия с файлами / file actions ───

fn copy_cut(cut: bool) {
    let sel = selected();
    if sel.is_empty() {
        return;
    }
    // и в общий буфер — списком файлов, как копирует любой файловый менеджер / and onto the shared clipboard as a file list,
    // the way any file manager copies
    let uris: String = sel.iter().map(|p| format!("file://{}\r\n", escape(&p.to_string_lossy()))).collect();
    crate::sys::bg(move || {
        let mut c = std::process::Command::new("wl-copy");
        c.args(["-t", "text/uri-list"]).stdin(std::process::Stdio::piped());
        if let Ok(mut ch) = c.spawn() {
            use std::io::Write;
            if let Some(mut i) = ch.stdin.take() {
                let _ = i.write_all(uris.as_bytes());
            }
            let _ = ch.wait();
        }
    });
    let n = sel.len();
    Fm::write().clip = Some((sel, cut));
    note(if cut { format!("{}: {n}", t("вырезано")) } else { format!("{}: {n}", t("скопировано")) });
}

// свободное имя: «имя (2).ext» / a free name: "name (2).ext"
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() && std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 2.. {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
    }
    first
}

fn tree_size(p: &Path) -> (u64, u64) {
    let Ok(m) = std::fs::symlink_metadata(p) else { return (0, 0) };
    if m.is_dir() {
        let mut s = (0, 0);
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                let (a, b) = tree_size(&e.path());
                s.0 += a;
                s.1 += b;
            }
        }
        s
    } else {
        (m.len(), 1)
    }
}

fn copy_tree(from: &Path, to: &Path, done: &mut u64, report: &mut dyn FnMut(u64)) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(from)?;
    if m.file_type().is_symlink() {
        let target = std::fs::read_link(from)?;
        std::os::unix::fs::symlink(target, to)?;
    } else if m.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_tree(&e.path(), &to.join(e.file_name()), done, report)?;
        }
        std::fs::set_permissions(to, m.permissions())?;
    } else {
        std::fs::copy(from, to)?;
        *done += m.len();
        report(*done);
    }
    Ok(())
}

fn paste() {
    let Some((files, cut)) = Fm::read().clip.clone() else {
        return;
    };
    let dest = here();
    if dest == TRASH {
        return;
    }
    transfer(files, PathBuf::from(dest), cut);
    if cut {
        Fm::write().clip = None;
    }
}

// копирование или перенос в своём потоке, с прогрессом в строке состояния / copying or moving on its own thread, with progress
// in the status line
fn transfer(files: Vec<PathBuf>, dest: PathBuf, cut: bool) {
    crate::sys::bg(move || {
        let total: u64 = files.iter().map(|f| tree_size(f).0).sum();
        let label = if cut { t("переношу") } else { t("копирую") }.to_string();
        Fm::write().task = Some(Task { label: label.clone(), done: 0, total });
        let mut done = 0u64;
        let mut fails = 0;
        let mut last = Instant::now();
        for f in &files {
            let Some(name) = f.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            // в саму себя не копируем / never into itself
            if dest.starts_with(f) {
                fails += 1;
                continue;
            }
            let same_dir = f.parent() == Some(dest.as_path());
            if cut && same_dir {
                continue;
            }
            let to = free_name(&dest, &name);
            let res = if cut {
                std::fs::rename(f, &to).or_else(|_| {
                    let mut report = |_d: u64| {};
                    copy_tree(f, &to, &mut done, &mut report).and_then(|_| if f.is_dir() { std::fs::remove_dir_all(f) } else { std::fs::remove_file(f) })
                })
            } else {
                let mut report = |d: u64| {
                    if last.elapsed() > Duration::from_millis(100) {
                        last = Instant::now();
                        if let Some(t) = Fm::write().task.as_mut() {
                            t.done = d;
                        }
                    }
                };
                copy_tree(f, &to, &mut done, &mut report)
            };
            if res.is_err() {
                fails += 1;
            }
        }
        Fm::write().task = None;
        if fails > 0 {
            note(format!("{}: {fails}", t("не получилось")));
        }
        reload();
    });
}

fn trash(paths: Vec<PathBuf>) {
    crate::sys::bg(move || {
        let base = trash_dir();
        let _ = std::fs::create_dir_all(base.join("files"));
        let _ = std::fs::create_dir_all(base.join("info"));
        let mut fails = 0;
        let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        for p in &paths {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            // по спецификации freedesktop: файл — в files/, сведения — в info/ / per the freedesktop spec: the file into files/,
            // the record into info/
            let to = free_name(&base.join("files"), &name);
            let tn = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name);
            let info = format!("[Trash Info]\nPath={}\nDeletionDate={stamp}\n", escape(&p.to_string_lossy()));
            if std::fs::write(base.join("info").join(format!("{tn}.trashinfo")), info).is_err() {
                fails += 1;
                continue;
            }
            if std::fs::rename(p, &to).is_err() {
                // другой диск — через gio, он знает про корзины на других томах / another drive: through gio, which knows the
                // other volumes' trash
                let _ = std::fs::remove_file(base.join("info").join(format!("{tn}.trashinfo")));
                if !crate::sys::run(&["gio", "trash", &p.to_string_lossy()]).ok {
                    fails += 1;
                }
            }
        }
        note(if fails > 0 { format!("{}: {fails}", t("не убралось в корзину")) } else { format!("{}: {}", t("в корзине"), paths.len()) });
        reload();
    });
}

fn restore(paths: Vec<PathBuf>) {
    crate::sys::bg(move || {
        let base = trash_dir();
        for p in &paths {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let info = base.join("info").join(format!("{name}.trashinfo"));
            let origin = std::fs::read_to_string(&info).ok()
                .and_then(|s| s.lines().find_map(|l| l.strip_prefix("Path=").map(|x| PathBuf::from(unescape(x)))));
            let Some(origin) = origin else { continue };
            if let Some(dir) = origin.parent() {
                let _ = std::fs::create_dir_all(dir);
                let to = free_name(dir, &origin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name));
                if std::fs::rename(p, &to).is_ok() {
                    let _ = std::fs::remove_file(&info);
                }
            }
        }
        reload();
    });
}

fn delete_now(paths: Vec<PathBuf>) {
    crate::sys::bg(move || {
        let base = trash_dir();
        for p in &paths {
            let res = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
            if res.is_ok() && p.starts_with(base.join("files")) {
                if let Some(n) = p.file_name() {
                    let _ = std::fs::remove_file(base.join("info").join(format!("{}.trashinfo", n.to_string_lossy())));
                }
            }
        }
        reload();
    });
}

fn empty_trash() {
    let files: Vec<PathBuf> = std::fs::read_dir(trash_dir().join("files")).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    delete_now(files);
}

fn new_folder() {
    let dir = here();
    if dir == TRASH {
        return;
    }
    let p = free_name(Path::new(&dir), t("Новая папка"));
    if std::fs::create_dir(&p).is_ok() {
        reload();
        let mut fm = Fm::write();
        let tab = cur_tab(&mut fm);
        tab.sel.clear();
        tab.sel.insert(p.clone());
        drop(fm);
        start_rename(p);
    } else {
        note(t("папку не создать — нет прав?"));
    }
}

fn start_rename(p: PathBuf) {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // курсор — перед расширением, как в Nemo / the cursor before the extension, as in Nemo
    let stem_len = if p.is_dir() { name.chars().count() } else { name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map(|(s, _)| s.chars().count()).unwrap_or(name.chars().count()) };
    TextInput::set_text_at(RENAME_INPUT, &name, stem_len);
    Fm::write().renaming = Some(p);
    crate::qs::focus_once(RENAME_INPUT);
}

fn finish_rename(new: &str) {
    let Some(p) = Fm::write().renaming.take() else { return };
    let new = new.trim();
    if new.is_empty() || new.contains('/') {
        return;
    }
    let Some(dir) = p.parent() else { return };
    let to = dir.join(new);
    if to == p {
        return;
    }
    if to.exists() {
        note(t("такое имя уже занято"));
        return;
    }
    if std::fs::rename(&p, &to).is_err() {
        note(t("не переименовалось — нет прав?"));
    }
    reload();
    let mut fm = Fm::write();
    let tab = cur_tab(&mut fm);
    tab.sel.clear();
    tab.sel.insert(to);
}

fn nyarc() -> String {
    format!("{}/.local/share/prismshell/files/nyarc.py", home())
}

fn extract(paths: Vec<PathBuf>) {
    crate::sys::bg(move || {
        Fm::write().task = Some(Task { label: t("распаковываю").to_string(), done: 0, total: 0 });
        let mut bad = 0;
        for p in &paths {
            let r = crate::sys::run(&["python3", &nyarc(), "smart", &p.to_string_lossy()]);
            if !r.out.contains("\"ok\": true") {
                bad += 1;
            }
        }
        Fm::write().task = None;
        note(if bad > 0 { t("не всё распаковалось").to_string() } else { t("распаковано").to_string() });
        reload();
    });
}

fn compress(paths: Vec<PathBuf>) {
    let dir = here();
    crate::sys::bg(move || {
        let base = if paths.len() == 1 {
            paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| String::from("archive"))
        } else {
            t("Архив").to_string()
        };
        let out = free_name(Path::new(&dir), &format!("{base}.zip"));
        Fm::write().task = Some(Task { label: t("сжимаю").to_string(), done: 0, total: 0 });
        let mut args: Vec<String> = vec![nyarc(), "create".into(), out.to_string_lossy().into_owned()];
        args.extend(paths.iter().map(|p| p.to_string_lossy().into_owned()));
        let refs: Vec<&str> = std::iter::once("python3").chain(args.iter().map(String::as_str)).collect();
        let r = crate::sys::run(&refs);
        Fm::write().task = None;
        note(if r.out.contains("\"ok\": true") { t("сжато").to_string() } else { t("не сжалось").to_string() });
        reload();
    });
}

fn terminal_here() {
    let dir = here();
    if dir == TRASH {
        return;
    }
    crate::sys::spawn(&["sh", "-c", "cd \"$1\" && exec ${TERMINAL:-kitty}", "sh", &dir]);
}

fn copy_paths() {
    let s: Vec<String> = selected().iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if s.is_empty() {
        return;
    }
    crate::sys::spawn(&["wl-copy", &s.join("\n")]);
    note(t("путь скопирован"));
}

fn props_open(p: PathBuf) {
    Fm::write().props = Some(Props { path: p.clone(), size: None });
    crate::sys::bg(move || {
        let s = tree_size(&p);
        if let Some(pr) = Fm::write().props.as_mut().filter(|pr| pr.path == p) {
            pr.size = Some(s);
        }
    });
}

fn chmod_bit(p: &Path, bit: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(m) = std::fs::metadata(p) {
        let mode = m.permissions().mode() ^ bit;
        if std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).is_err() {
            note(t("права не поменять — файл не твой?"));
        }
    }
}

// ─── меню по ПКМ / the right-click menu ───

fn anchor() -> crate::menu::Anchor {
    let (px, py) = PTR.with(|c| c.get());
    let (sw, sh) = crate::ui::screen();
    let (w, h) = WIN.with(|c| c.get());
    let zk = crate::ui::zoom_k();
    let (x0, y0) = ((sw - w * zk) / 2.0, (sh - h * zk) / 2.0);
    crate::menu::Anchor::BottomLeft { left: x0 + px * zk, bottom: sh - (y0 + py * zk), screen_w: sw }
}

fn context_menu(on: Option<Entry>) {
    use crate::menu::{item, sep};
    let sel = selected();
    let in_trash = here() == TRASH;
    let has_clip = Fm::read().clip.is_some();
    let mut items = Vec::new();
    if in_trash {
        if !sel.is_empty() {
            let (a, b) = (sel.clone(), sel.clone());
            items.push(item("history", t("Восстановить"), move || restore(a.clone())));
            items.push(crate::menu::Item::Action { icon: "bin".into(), label: t("Удалить насовсем").into(), hint: String::new(), checked: None,
                danger: true, enabled: true, on: crate::menu::act(move || Fm::write().ask = Some(Ask::Delete(b.clone()))) });
            items.push(sep());
        }
        items.push(crate::menu::Item::Action { icon: "bin".into(), label: t("Очистить корзину").into(), hint: String::new(), checked: None,
            danger: true, enabled: true, on: crate::menu::act(|| Fm::write().ask = Some(Ask::EmptyTrash)) });
        crate::menu::open(items, anchor());
        return;
    }
    match &on {
        Some(e) => {
            let (e1, e2) = (e.clone(), e.clone());
            items.push(item(if e.dir { "folder_open" } else { "open_in_browser" }, t("Открыть"), move || activate(&e1)));
            if e.dir {
                items.push(item("open_in_full", t("Открыть в новой вкладке"), move || open(Some(e2.path.to_string_lossy().into_owned()))));
            } else {
                let p = e.path.to_string_lossy().into_owned();
                items.push(item("apps", t("Открыть с помощью…"), move || { crate::sys::spawn(&["sh", "-c", "exec gio open \"$1\" 2>/dev/null || exec xdg-open \"$1\"", "sh", &p]); }));
            }
            items.push(sep());
            items.push(item("copy", t("Копировать"), || copy_cut(false)));
            items.push(item("edit", t("Вырезать"), || copy_cut(true)));
            if has_clip && e.dir {
                let dest = e.path.clone();
                items.push(item("clipboard", t("Вставить в папку"), move || {
                    if let Some((f, cut)) = Fm::read().clip.clone() {
                        transfer(f, dest.clone(), cut);
                    }
                }));
            }
            items.push(item("description", t("Копировать путь"), copy_paths));
            items.push(sep());
            let p = e.path.clone();
            items.push(item("edit", t("Переименовать…"), move || start_rename(p.clone())));
            if is_archive(e) {
                let s = sel.clone();
                items.push(item("archive", t("Распаковать сюда"), move || extract(s.clone())));
            }
            let s2 = sel.clone();
            items.push(item("archive", t("Сжать в zip"), move || compress(s2.clone())));
            items.push(sep());
            let s3 = sel.clone();
            items.push(item("bin", t("В корзину"), move || trash(s3.clone())));
            let s4 = sel.clone();
            items.push(crate::menu::Item::Action { icon: "bin".into(), label: t("Удалить насовсем…").into(), hint: String::new(), checked: None,
                danger: true, enabled: true, on: crate::menu::act(move || Fm::write().ask = Some(Ask::Delete(s4.clone()))) });
            items.push(sep());
            let p2 = e.path.clone();
            items.push(item("info", t("Свойства"), move || props_open(p2.clone())));
        }
        None => {
            if has_clip {
                items.push(item("clipboard", t("Вставить"), paste));
            }
            items.push(item("folder", t("Новая папка"), new_folder));
            items.push(item("code", t("Открыть терминал здесь"), terminal_here));
            items.push(sep());
            let hidden = Fm::read().hidden;
            items.push(crate::menu::Item::Action { icon: "eye".into(), label: t("Скрытые файлы").into(), hint: String::from("Ctrl+H"),
                checked: Some(hidden), danger: false, enabled: true, on: crate::menu::act(toggle_hidden) });
            let d = PathBuf::from(here());
            items.push(item("info", t("Свойства папки"), move || props_open(d.clone())));
        }
    }
    crate::menu::open(items, anchor());
}

fn toggle_hidden() {
    let h = !Fm::read().hidden;
    Fm::write().hidden = h;
    crate::theme::set_setting("fmHidden", serde_json::json!(h));
    reload();
}

fn toggle_grid() {
    let g = !Fm::read().grid;
    Fm::write().grid = g;
    crate::theme::set_setting("fmGrid", serde_json::json!(g));
}

fn set_sort(s: u8) {
    let mut fm = Fm::write();
    if fm.sort == s {
        fm.desc = !fm.desc;
    } else {
        fm.sort = s;
        fm.desc = s == 1 || s == 2;
    }
    let s = fm.sort;
    drop(fm);
    crate::theme::set_setting("fmSort", serde_json::json!(s));
    reload();
}

// поиск по подпапкам (Enter в поле поиска), в фоне, до 2000 найденных / a search through subfolders (Enter in the search
// field), in the background, up to 2000 hits
fn deep_search(q: String) {
    let root = here();
    if root == TRASH || q.trim().is_empty() {
        return;
    }
    Fm::write().task = Some(Task { label: t("ищу").to_string(), done: 0, total: 0 });
    crate::sys::bg(move || {
        let ql = q.trim().to_lowercase();
        let hidden = Fm::read().hidden;
        let mut out = Vec::new();
        let mut stack = vec![PathBuf::from(&root)];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !hidden && name.starts_with('.') {
                    continue;
                }
                let ft = e.file_type().ok();
                if ft.is_some_and(|f| f.is_dir() && !f.is_symlink()) {
                    stack.push(e.path());
                }
                if name.to_lowercase().contains(&ql) {
                    if let Some(en) = entry_of(e.path()) {
                        out.push(en);
                    }
                }
                if out.len() >= 2000 {
                    break;
                }
            }
            if out.len() >= 2000 {
                break;
            }
        }
        let (sort, desc) = { let f = Fm::read(); (f.sort, f.desc) };
        sort_entries(&mut out, sort, desc);
        let mut fm = Fm::write();
        fm.task = None;
        let tab = cur_tab(&mut fm);
        if tab.path == root {
            tab.found = Some(out);
            tab.sel.clear();
            tab.scroll = 0.0;
        }
    });
}

// ─── места / places ───

struct Place {
    glyph: &'static str,
    title: String,
    path: String,
    eject: Option<String>,
}

fn user_dir(key: &str, fallback: &str) -> String {
    let h = home();
    let conf = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{h}/.config"));
    std::fs::read_to_string(format!("{conf}/user-dirs.dirs")).ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix(&format!("XDG_{key}_DIR=")).map(|v| v.trim_matches('"').replace("$HOME", &h))))
        .unwrap_or_else(|| format!("{h}/{fallback}"))
}

fn places() -> Vec<(String, Vec<Place>)> {
    let h = home();
    let mut mine = vec![Place { glyph: "place", title: t("Домашняя").to_string(), path: h.clone(), eject: None }];
    for (key, fb, glyph, title) in [("DESKTOP", "Desktop", "window", t("Рабочий стол")), ("DOCUMENTS", "Documents", "description", t("Документы")),
        ("DOWNLOAD", "Downloads", "arrow_down", t("Загрузки")), ("MUSIC", "Music", "music", t("Музыка")), ("PICTURES", "Pictures", "image", t("Изображения")),
        ("VIDEOS", "Videos", "movie", t("Видео"))] {
        let p = user_dir(key, fb);
        if p != h && Path::new(&p).is_dir() {
            mine.push(Place { glyph, title: title.to_string(), path: p, eject: None });
        }
    }
    mine.push(Place { glyph: "bin", title: t("Корзина").to_string(), path: TRASH.to_string(), eject: None });
    let mut out = vec![(t("Места").to_string(), mine)];
    // закладки GTK (их же видят Nemo и диалоги) / GTK bookmarks (the same ones Nemo and file dialogs see)
    let conf = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{h}/.config"));
    let marks: Vec<Place> = std::fs::read_to_string(format!("{conf}/gtk-3.0/bookmarks")).unwrap_or_default().lines().filter_map(|l| {
        let (uri, name) = l.split_once(' ').map(|(a, b)| (a, Some(b))).unwrap_or((l, None));
        let p = uri.strip_prefix("file://").map(unescape)?;
        let title = name.map(String::from).unwrap_or_else(|| Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone()));
        Some(Place { glyph: "star", title, path: p, eject: None })
    }).collect();
    if !marks.is_empty() {
        out.push((t("Закладки").to_string(), marks));
    }
    // диски: смонтированное в /run/media, /media, /mnt и сам корень / drives: what's mounted under /run/media, /media, /mnt, and
    // the root itself
    let mut drives = vec![Place { glyph: "hdd", title: t("Файловая система").to_string(), path: String::from("/"), eject: None }];
    for l in std::fs::read_to_string("/proc/mounts").unwrap_or_default().lines() {
        let mut f = l.split_whitespace();
        let (Some(dev), Some(mp)) = (f.next(), f.next()) else { continue };
        let mp = unescape_octal(mp);
        if mp.starts_with("/run/media/") || mp.starts_with("/media/") || mp.starts_with("/mnt/") {
            let title = Path::new(&mp).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| mp.clone());
            drives.push(Place { glyph: "usb", title, path: mp, eject: Some(dev.to_string()) });
        }
    }
    out.push((t("Диски").to_string(), drives));
    out
}

// /proc/mounts пишет пробел как \040 / /proc/mounts writes a space as \040
fn unescape_octal(s: &str) -> String {
    let mut out = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 4], 8) {
                out.push(v as char);
                i += 4;
                continue;
            }
        }
        out.push(b[i] as char);
        i += 1;
    }
    out
}

fn eject(dev: String, mp: String) {
    crate::sys::bg(move || {
        let ok = crate::sys::run(&["udisksctl", "unmount", "-b", &dev]).ok || crate::sys::run(&["umount", &mp]).ok;
        if ok {
            let _ = crate::sys::run(&["udisksctl", "power-off", "-b", &dev]);
            note(t("можно вынимать"));
            if here().starts_with(&mp) {
                go(&home());
            }
        } else {
            note(t("не отключилось — диск занят?"));
        }
    });
}

fn free_space(path: &str) -> Option<u64> {
    let p = if path == TRASH { trash_dir() } else { PathBuf::from(path) };
    let c = std::ffi::CString::new(p.to_string_lossy().as_bytes()).ok()?;
    // SAFETY: statvfs fills a plain struct; the path is a valid C string
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) == 0 {
            return Some(s.f_bavail as u64 * s.f_frsize as u64);
        }
    }
    None
}

// ─── клавиши / keys ───

pub(crate) fn letter(k: &str) -> &str {
    match k {
        "Cyrillic_es" => "c",
        "Cyrillic_che" => "x",
        "Cyrillic_em" => "v",
        "Cyrillic_ef" => "a",
        "Cyrillic_er" => "h",
        "Cyrillic_de" => "l",
        "Cyrillic_ie" => "t",
        "Cyrillic_tse" => "w",
        "Cyrillic_te" => "n",
        "Cyrillic_a" => "f",
        "Cyrillic_ka" => "r",
        "Cyrillic_softsign" => "m",
        other => other,
    }
}

fn on_key(k: Key) {
    let chord = amane::last_chord();
    let (ctrl, shift, alt) = chord.as_ref().map(|c| (c.ctrl, c.shift, c.alt)).unwrap_or((false, false, false));
    let name = chord.as_ref().map(|c| c.key.to_lowercase()).unwrap_or_default();
    let name = letter(&name).to_string();

    let typing = amane::text_focused(PATH_INPUT) || amane::text_focused(SEARCH_INPUT) || amane::text_focused(RENAME_INPUT);
    // Escape: закрыть то, что открыто сверху / Escape closes whatever is open on top
    if k == Key::Escape {
        let mut fm = Fm::write();
        if fm.ask.is_some() { fm.ask = None; } else if fm.props.is_some() { fm.props = None; } else if fm.renaming.is_some() { fm.renaming = None; }
        else if fm.typing_path { fm.typing_path = false; }
        else {
            let tab = cur_tab(&mut fm);
            if tab.found.is_some() || !tab.query.is_empty() {
                tab.found = None;
                tab.query.clear();
                drop(fm);
                TextInput::set_text(SEARCH_INPUT, "");
            } else {
                tab.sel.clear();
            }
        }
        return;
    }
    if ctrl {
        match name.as_str() {
            "l" => { Fm::write().typing_path = true; TextInput::set_text(PATH_INPUT, &here()); crate::qs::focus_once(PATH_INPUT); }
            "f" => crate::qs::focus_once(SEARCH_INPUT),
            "t" => new_tab(),
            "w" => { let c = Fm::read().cur; close_tab(c); }
            "h" => toggle_hidden(),
            "r" => reload(),
            _ if typing => {}
            "a" => select_all(),
            "c" => copy_cut(false),
            "x" => copy_cut(true),
            "v" => paste(),
            "n" if shift => new_folder(),
            "tab" => { let mut fm = Fm::write(); let n = fm.tabs.len().max(1); fm.cur = if shift { (fm.cur + n - 1) % n } else { (fm.cur + 1) % n }; drop(fm); reload(); }
            _ => {}
        }
        return;
    }
    if alt {
        match k {
            Key::Left => back(),
            Key::Right => forward(),
            Key::Up => up(),
            _ => {}
        }
        return;
    }
    if typing {
        return;
    }
    if name == "f2" {
        if let Some(p) = selected().first().cloned() {
            start_rename(p);
        }
        return;
    }
    if name == "f5" {
        reload();
        return;
    }
    let mut fm = Fm::write();
    let grid = fm.grid;
    let per = PER_ROW.with(|c| c.get()).max(1);
    let tab = cur_tab(&mut fm);
    let list = visible(tab);
    let n = list.len();
    let step = |cur: usize, d: i64| -> usize { (cur as i64 + d).clamp(0, n.saturating_sub(1) as i64) as usize };
    let to = match k {
        Key::Down => Some(step(tab.cursor, if grid { per as i64 } else { 1 })),
        Key::Up => Some(step(tab.cursor, if grid { -(per as i64) } else { -1 })),
        Key::Right if grid => Some(step(tab.cursor, 1)),
        Key::Left if grid => Some(step(tab.cursor, -1)),
        Key::Home => Some(0),
        Key::End => Some(n.saturating_sub(1)),
        _ => None,
    };
    if let Some(i) = to.filter(|_| n > 0) {
        tab.cursor = i;
        if shift {
            let a = tab.anchor.unwrap_or(i);
            tab.sel.clear();
            for x in list.iter().take(a.max(i) + 1).skip(a.min(i)) {
                tab.sel.insert(x.path.clone());
            }
        } else {
            tab.sel.clear();
            tab.sel.insert(list[i].path.clone());
            tab.anchor = Some(i);
        }
        KEEP_CURSOR.with(|c| c.set(true));
        KEYBOARD.with(|c| c.set(true));
        return;
    }
    match k {
        Key::Enter => {
            let e = list.get(tab.cursor).cloned();
            drop(fm);
            if let Some(e) = e {
                activate(&e);
            }
        }
        Key::Backspace => {
            drop(fm);
            back();
        }
        Key::Delete => {
            let sel: Vec<PathBuf> = tab.sel.iter().cloned().collect();
            let in_trash = tab.path == TRASH;
            if sel.is_empty() {
                return;
            }
            if shift || in_trash {
                fm.ask = Some(Ask::Delete(sel));
            } else {
                drop(fm);
                trash(sel);
            }
        }
        _ => {}
    }
}

thread_local! {
    // сколько ячеек в ряду сетки (для стрелок) / how many cells per grid row (for the arrows)
    static PER_ROW: Cell<usize> = const { Cell::new(1) };
    // курсор сдвинули клавишами — прокрутить к нему / the cursor moved by keys: scroll to it
    static KEEP_CURSOR: Cell<bool> = const { Cell::new(false) };
}

// ─── вид / the view ───

fn view() -> Window {
    let zk = crate::ui::zoom_k();
    let (ww, wh) = crate::ui::window_size_or((1100.0, 700.0));
    let (w, h) = (ww / zk, wh / zk);
    WIN.with(|c| c.set((w, h)));
    amane::set_radius_family(Some(crate::parts::family_radius(crate::parts::Sz::of(h))));
    let th = Theme::read();
    let hov = Hover::read();
    let sz = crate::parts::Sz::of(h);
    let rail = w < 720.0;
    let side_w = if rail { 76.0 } else { sz.side_w(w).min(260.0) };
    let pad = sz.pad();

    // ── места / places ──
    let cur_path = here();
    let mut side: Vec<Box<dyn Widget>> = Vec::new();
    if !rail {
        side.push(Box::new(crate::parts::heading_pill(&th, sz, "Prism")));
        side.push(Box::new(gap(1.0, pad)));
    }
    let item_h = (sz.item() * 0.78).round();
    for (gi, (group, list)) in places().into_iter().enumerate() {
        if !rail {
            side.push(Box::new(Rectangle::new().width(Parent).height(26.0).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 8.0 })
                .align_child(amane::Start, Center).child(label(group, 12.0, th.text_dim.c()).weight(amane::Weight::Bold))));
        } else if gi > 0 {
            side.push(Box::new(gap(1.0, 10.0)));
        }
        for (pi, pl) in list.into_iter().enumerate() {
            let id = crate::ui::id(format!("fm-pl-{gi}-{pi}"));
            let on = cur_path == pl.path || (pl.path != "/" && pl.path != home() && cur_path.starts_with(&format!("{}/", pl.path)) && false);
            let p = pl.path.clone();
            let mut r = crate::parts::nav_h(&th, &hov, sz, item_h, id, pl.glyph, &pl.title, on, rail, None, move || go(&p));
            if let (Some(dev), false) = (pl.eject.clone(), rail) {
                let mp = pl.path.clone();
                let eid = crate::ui::id(format!("fm-ej-{gi}-{pi}"));
                r = Rectangle::new().width(Parent).height(item_h).child(amane::Stack::new(vec![
                    Box::new(r) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(Parent).height(item_h).align_child(amane::End, Center).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 0.0 })
                        .child(Rectangle::new().width(28.0).height(28.0).radius(amane::Full).fill(if hov.is(eid) { th.tonal_hi() } else { Color::TRANSPARENT })
                            .cursor(Pointer).align_child(Center, Center).on_hover(move |i| Hover::set(eid, i))
                            .on_click(move |_| eject(dev.clone(), mp.clone())).child(icon("arrow_up", 12.0, th.text_dim.c())))),
                ]));
            }
            side.push(Box::new(r));
            side.push(Box::new(gap(1.0, 3.0)));
        }
    }
    let side_body = amane::ScrollArea::new("fm-side", Column::new(side).width(Parent)).width(Parent).height(h - 2.0 * if rail { 12.0 } else { pad });
    let sidebar = crate::parts::zone(&th, sz, side_w, h, rail, side_body);

    // ── правая часть / the right side ──
    let (cl, cr) = sz.margins();
    let cw = w - side_w - cl - cr;
    let top_pad = (pad * 0.9).round();
    let fm = Fm::read();
    let tabs_n = fm.tabs.len();
    let cur = fm.cur.min(tabs_n.saturating_sub(1));
    let Some(tab) = fm.tabs.get(cur).cloned() else {
        drop(fm);
        return Window::new().title("Prism").app_id(ID).size(1100.0, 700.0)
            .child(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c()));
    };
    let grid = fm.grid;
    let (sort, desc) = (fm.sort, fm.desc);
    let typing_path = fm.typing_path;
    let renaming = fm.renaming.clone();
    let props = fm.props.clone();
    let ask = fm.ask.clone();
    let task = fm.task.clone();
    let note_text = fm.note.as_ref().map(|(s, _)| s.clone());
    let clip_cut: Vec<PathBuf> = fm.clip.as_ref().filter(|(_, cut)| *cut).map(|(f, _)| f.clone()).unwrap_or_default();
    let tab_titles: Vec<String> = fm.tabs.iter().map(|t| tab_title(&t.path)).collect();
    drop(fm);

    let c = sz.ctl();
    // панель: назад, вперёд, вверх; путь; поиск; вид / the bar: back, forward, up; the path; search; the view
    let nav_btn = |id: &'static str, glyph: &str, enabled: bool, f: fn()| -> Box<dyn Widget> {
        Box::new(crate::motion::pressable(Rectangle::new().width(c).height(c).radius(amane::Full)
            .fill(if hov.is(id) && enabled { th.tonal_hi() } else { th.surface.c() }).opacity(if enabled { 1.0 } else { 0.4 })
            .cursor(Pointer).align_child(Center, Center).on_hover(move |i| Hover::set(id, i))
            .on_click(move |_| if enabled { f() }).child(icon(glyph, (c * 0.36).round(), th.text.c())), id))
    };
    let search_w = (cw * 0.24).clamp(160.0, 280.0);
    let nav_w = 3.0 * c + 2.0 * 6.0;
    let tools_w = 2.0 * c + 6.0;
    let path_w = (cw - nav_w - search_w - tools_w - 3.0 * 10.0).max(120.0);
    let path_bar: Box<dyn Widget> = if typing_path {
        Box::new(Rectangle::new().width(path_w).height(c).radius(amane::Own(c / 2.0)).fill(th.surface.c()).border(1.0, th.accent.a(0.5))
            .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
            .child(crate::qs::focus_if(TextInput::new(PATH_INPUT), PATH_INPUT).size(crate::ui::fs(13.0)).color(th.text.c())
                .on_submit(|s| go(&s))))
    } else {
        Box::new(crumbs(&th, &hov, &tab.path, path_w, c))
    };
    let search = Rectangle::new().width(search_w).height(c).radius(amane::Own(c / 2.0)).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            icon("search", 12.0, th.text_dim.c()),
            gap(8.0, 1.0),
            TextInput::new(SEARCH_INPUT).size(crate::ui::fs(12.5)).color(th.text.c())
                .placeholder(t("найти…  Enter — в подпапках"))
                .on_change(|s| { let mut fm = Fm::write(); let tab = cur_tab(&mut fm); tab.query = s; tab.found = None; tab.scroll = 0.0; })
                .on_submit(deep_search),
        ]).align(Center));
    let tools = Row::new(vec![
        nav_btn("fm-view", if grid { "list" } else { "l_grid" }, true, toggle_grid),
        Box::new(gap(6.0, 1.0)),
        nav_btn("fm-more", "more_vert", true, || context_menu(None)),
    ]);
    let bar = Row::new(vec![
        nav_btn("fm-back", "chevron_left", !tab.back.is_empty(), back),
        Box::new(gap(6.0, 1.0)),
        nav_btn("fm-fwd", "chevron_right", !tab.fwd.is_empty(), forward),
        Box::new(gap(6.0, 1.0)),
        nav_btn("fm-up", "arrow_up", tab.path != "/", up),
        Box::new(gap(10.0, 1.0)),
        path_bar,
        Box::new(gap(10.0, 1.0)),
        Box::new(search),
        Box::new(gap(10.0, 1.0)),
        Box::new(tools),
    ]).width(cw).height(c).align(Center);

    // вкладки — когда их больше одной / tabs, when there's more than one
    let tabs_h = if tabs_n > 1 { 34.0 } else { 0.0 };
    let tabs_row: Option<Box<dyn Widget>> = (tabs_n > 1).then(|| {
        let tw = ((cw - 40.0) / tabs_n as f32).min(220.0);
        let mut row: Vec<Box<dyn Widget>> = tab_titles.iter().enumerate().map(|(i, title)| -> Box<dyn Widget> {
            let id = crate::ui::id(format!("fm-tab-{i}"));
            let xid = crate::ui::id(format!("fm-tabx-{i}"));
            let on = i == cur;
            Box::new(Rectangle::new().width(tw - 4.0).height(30.0).radius(amane::Own(15.0))
                .fill(if on { th.quiet() } else if hov.is(id) { th.tonal_hi() } else { th.surface.c() }).cursor(Pointer)
                .on_hover(move |x| Hover::set(id, x))
                .on_click(move |b| if b == Button::Middle { close_tab(i) } else { Fm::write().cur = i; reload(); })
                .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
                .child(Row::new(children![
                    Rectangle::new().width(tw - 4.0 - 12.0 - 6.0 - 22.0).height(30.0).align_child(amane::Start, Center)
                        .child(label(title.clone(), 12.0, if on { th.on_quiet() } else { th.text.c() }).elide()),
                    Rectangle::new().width(22.0).height(22.0).radius(amane::Full).fill(if hov.is(xid) { th.tonal_hi() } else { Color::TRANSPARENT })
                        .cursor(Pointer).align_child(Center, Center).on_hover(move |x| Hover::set(xid, x)).on_click(move |_| close_tab(i))
                        .child(icon("close", 9.0, if on { th.on_quiet() } else { th.text_dim.c() })),
                ]).align(Center)))
        }).collect();
        row.push(Box::new(Rectangle::new().width(30.0).height(30.0).radius(amane::Full).fill(if hov.is("fm-tab-new") { th.tonal_hi() } else { th.surface.c() })
            .cursor(Pointer).align_child(Center, Center).on_hover(|x| Hover::set("fm-tab-new", x)).on_click(|_| new_tab()).child(icon("plus", 11.0, th.text.c()))));
        Box::new(Row::new(row).gap(4.0).height(30.0).align(Center)) as Box<dyn Widget>
    });

    // строка состояния / the status line
    let status_h = 28.0;
    let list = visible(&tab);
    let sel_n = tab.sel.len();
    let sel_size: u64 = list.iter().filter(|e| tab.sel.contains(&e.path)).map(|e| e.size).sum();
    let mut status = if tab.found.is_some() { format!("{}: {}", t("найдено"), list.len()) } else { format!("{} {}", list.len(), t("объектов")) };
    if sel_n > 0 {
        status.push_str(&format!(" · {} {} ({})", t("выбрано"), sel_n, human_size(sel_size)));
    }
    if let Some(free) = free_space(&tab.path) {
        status.push_str(&format!(" · {} {}", t("свободно"), human_size(free)));
    }
    let mut status_row: Vec<Box<dyn Widget>> = vec![Box::new(label(status, 12.0, th.text_dim.c()))];
    if let Some(tk) = &task {
        status_row.push(Box::new(gap(amane::Parent, 1.0)));
        let k = if tk.total > 0 { (tk.done as f32 / tk.total as f32).clamp(0.0, 1.0) } else { 0.0 };
        let txt = if tk.total > 0 { format!("{} · {}%", tk.label, (k * 100.0).round()) } else { format!("{}…", tk.label) };
        status_row.push(Box::new(label(txt, 12.0, th.accent.c())));
        status_row.push(Box::new(gap(10.0, 1.0)));
        status_row.push(Box::new(Rectangle::new().width(140.0).height(6.0).radius(3.0).fill(th.surface_hi.c()).align_child(amane::Start, Center)
            .child(Rectangle::new().width((140.0 * if tk.total > 0 { k } else { 0.35 }).max(6.0)).height(6.0).radius(3.0).fill(th.accent.c()))));
    }

    // содержимое / the contents
    let body_h = h - top_pad - c - 12.0 - if tabs_n > 1 { tabs_h + 8.0 } else { 0.0 } - 8.0 - status_h - pad;
    let content: Box<dyn Widget> = if let Some(err) = &tab.error {
        Box::new(Rectangle::new().width(cw).height(body_h).align_child(Center, Center).child(label(err.clone(), 13.0, th.text_dim.c())))
    } else if list.is_empty() {
        let msg = if tab.path == TRASH { t("корзина пуста") } else if !tab.query.is_empty() || tab.found.is_some() { t("ничего не нашлось") } else { t("тут пусто") };
        Box::new(empty_area(&th, cw, body_h, msg))
    } else if grid {
        Box::new(grid_view(&th, &hov, &tab, &list, cw, body_h, renaming.as_ref(), &clip_cut))
    } else {
        Box::new(list_view(&th, &hov, &tab, &list, cw, body_h, sort, desc, renaming.as_ref(), &clip_cut))
    };
    let dest = tab.path.clone();
    let content = Rectangle::new().width(cw).height(body_h)
        .on_drop(move |files| if dest != TRASH { transfer(files, PathBuf::from(&dest), false) })
        .child(content);

    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(bar), Box::new(gap(1.0, 12.0))];
    if let Some(r) = tabs_row {
        col.push(r);
        col.push(Box::new(gap(1.0, 8.0)));
    }
    col.push(Box::new(content));
    col.push(Box::new(gap(1.0, 8.0)));
    col.push(Box::new(Row::new(status_row).width(cw).height(status_h).align(Center)));
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Column::new(col).width(cw))];

    // поверх: свойства, вопрос, заметка / on top: properties, a question, a note
    if let Some(pr) = &props {
        layers.push(Box::new(props_sheet(&th, &hov, pr, cw, h - top_pad - pad)));
    }
    if let Some(a) = &ask {
        layers.push(Box::new(ask_card(&th, &hov, a, cw, h - top_pad - pad)));
    }
    if let Some(n) = note_text {
        let nw = text_width(&n, 13.0) + 40.0;
        layers.push(Box::new(Rectangle::new().width(cw).height(h - top_pad - pad - status_h - 16.0).align_child(Center, amane::End)
            .child(Rectangle::new().width(nw).height(36.0).radius(amane::Own(18.0)).fill(th.quiet()).align_child(Center, Center)
                .child(label(n, 13.0, th.on_quiet())))));
    }
    let right = Rectangle::new().width(w - side_w).height(h).padding(Padding { top: top_pad, right: cr, bottom: pad, left: cl })
        .on_move(move |p| PTR.with(|c| c.set((p.x + side_w, p.y))))
        .child(amane::Stack::new(layers).width(cw).height(h - top_pad - pad));
    drop(hov);
    Window::new()
        .title(&format!("{} — {}", tab_title(&tab.path), "Prism"))
        .app_id(ID)
        .size(1100.0, 700.0)
        .on_key(on_key)
        .child(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c())
            .child(crate::ui::zoomed(w, h, zk, Row::new(children![sidebar, right]))))
}

fn tab_title(path: &str) -> String {
    if path == TRASH {
        return t("Корзина").to_string();
    }
    if path == home() {
        return t("Домашняя").to_string();
    }
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| String::from("/"))
}

// путь кнопками; щелчок по пустому месту — ввести руками / the path as buttons; a click on empty space types it in
fn crumbs(th: &Theme, hov: &Hover, path: &str, w: f32, h: f32) -> Rectangle {
    let mut parts: Vec<(String, String)> = Vec::new();
    if path == TRASH {
        parts.push((t("Корзина").to_string(), TRASH.to_string()));
    } else {
        let hm = home();
        let (start, rest) = if path == hm || path.starts_with(&format!("{hm}/")) {
            parts.push((t("Домашняя").to_string(), hm.clone()));
            (hm.clone(), path[hm.len()..].to_string())
        } else {
            parts.push((String::from("/"), String::from("/")));
            (String::new(), path.to_string())
        };
        let mut acc = start;
        for seg in rest.split('/').filter(|s| !s.is_empty()) {
            acc = format!("{acc}/{seg}");
            parts.push((seg.to_string(), acc.clone()));
        }
    }
    // не влезает — с конца, начало — «…» / doesn't fit: from the end, the start as "…"
    let widths: Vec<f32> = parts.iter().map(|(n, _)| text_width(n, 12.5).min(200.0) * 1.08 + 30.0).collect();
    let mut used = 34.0;
    let mut first = parts.len();
    while first > 0 && used + widths[first - 1] + 14.0 < w - 20.0 {
        first -= 1;
        used += widths[first] + 14.0;
    }
    let mut row: Vec<Box<dyn Widget>> = Vec::new();
    if first > 0 {
        row.push(Box::new(label("…", 12.5, th.text_dim.c())));
        row.push(Box::new(Rectangle::new().width(14.0).height(h).align_child(Center, Center).child(icon("chevron_right", 9.0, th.text_dim.c()))));
    }
    let n = parts.len();
    for (i, (name, p)) in parts.into_iter().enumerate().skip(first) {
        let id = crate::ui::id(format!("fm-crumb-{i}"));
        let last = i + 1 == n;
        let bw = text_width(&name, 12.5).min(200.0) * 1.08 + 30.0;
        row.push(Box::new(Rectangle::new().width(bw).height(h - 8.0).radius(amane::Own((h - 8.0) / 2.0))
            .fill(if last { th.quiet() } else if hov.is(id) { th.tonal_hi() } else { Color::TRANSPARENT }).cursor(Pointer)
            .on_hover(move |x| Hover::set(id, x)).on_click(move |_| go(&p)).align_child(Center, Center)
            .child(label(name, 12.5, if last { th.on_quiet() } else { th.text.c() }).weight(if last { amane::Weight::Bold } else { crate::theme::base_weight() }))));
        if !last {
            row.push(Box::new(Rectangle::new().width(14.0).height(h).align_child(Center, Center).child(icon("chevron_right", 9.0, th.text_dim.c()))));
        }
    }
    Rectangle::new().width(w).height(h).radius(amane::Own(h / 2.0)).fill(th.surface.c()).cursor(amane::Cursor::Text)
        .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 6.0 }).align_child(amane::Start, Center)
        .on_click(|_| { Fm::write().typing_path = true; TextInput::set_text(PATH_INPUT, &here()); crate::qs::focus_once(PATH_INPUT); })
        .child(Row::new(row).align(Center))
}

fn empty_area(th: &Theme, w: f32, h: f32, msg: &str) -> Rectangle {
    Rectangle::new().width(w).height(h).radius(20.0).fill(th.surface.c()).align_child(Center, Center)
        .on_click(|b| if b == Button::Right { context_menu(None) })
        .child(Column::new(children![
            Rectangle::new().width(w).height(40.0).align_child(Center, Center).child(icon("folder_open", 28.0, th.text_dim.a(0.6))),
            Rectangle::new().width(w).height(22.0).align_child(Center, Center).child(label(msg.to_string(), 13.0, th.text_dim.c())),
        ]).gap(6.0))
}

// плавная прокрутка: цель меняется колесом, видимое доезжает / smooth scrolling: the wheel moves the target, the view glides
fn glide_to(target: f32) -> f32 {
    GLIDE.with(|g| {
        let mut g = g.borrow_mut();
        if (g.1 - target).abs() > 0.5 {
            let now = g.0.value();
            g.0 = if (now - target).abs() > 4000.0 { amane::Animation::new(target) } else { crate::motion::glide(now) };
            g.0.to(target);
            g.1 = target;
        }
        g.0.value()
    })
}

fn scroll_by(dy: f32, max: f32) {
    let mut fm = Fm::write();
    let tab = cur_tab(&mut fm);
    tab.scroll = (tab.scroll + dy * 3.0).clamp(0.0, max.max(0.0));
}

// держать курсор в поле зрения после стрелок / keep the cursor in view after the arrows
fn follow_cursor(tab: &Tab, row_top: f32, row_h: f32, view_h: f32) -> f32 {
    if !KEEP_CURSOR.with(|c| c.replace(false)) {
        return tab.scroll;
    }
    let mut s = tab.scroll;
    if row_top < s {
        s = row_top;
    } else if row_top + row_h > s + view_h {
        s = row_top + row_h - view_h;
    }
    let mut fm = Fm::write();
    cur_tab(&mut fm).scroll = s;
    s
}

#[allow(clippy::too_many_arguments)]
fn list_view(th: &Theme, hov: &Hover, tab: &Tab, list: &[Entry], w: f32, h: f32, sort: u8, desc: bool, renaming: Option<&PathBuf>,
             cut: &[PathBuf]) -> Rectangle {
    let head_h = 30.0;
    let (size_w, time_w, kind_w) = (90.0, 130.0, 100.0);
    let name_w = w - 16.0 - 28.0 - 12.0 - size_w - time_w - kind_w - 16.0;
    let col = |id: &'static str, text: &str, cw: f32, s: u8| -> Box<dyn Widget> {
        let on = sort == s;
        let arrow = if on { if desc { " ↓" } else { " ↑" } } else { "" };
        Box::new(Rectangle::new().width(cw).height(head_h).cursor(Pointer).align_child(amane::Start, Center)
            .on_hover(move |x| Hover::set(id, x)).on_click(move |_| set_sort(s))
            .child(label(format!("{text}{arrow}"), 12.0, if on || hov.is(id) { th.text.c() } else { th.text_dim.c() }).weight(amane::Weight::Bold)))
    };
    let header = Row::new(vec![
        Box::new(gap(16.0 + 28.0 + 12.0, 1.0)) as Box<dyn Widget>,
        col("fm-h-name", t("Имя"), name_w, 0),
        col("fm-h-size", t("Размер"), size_w, 1),
        col("fm-h-time", t("Изменён"), time_w, 2),
        col("fm-h-kind", t("Тип"), kind_w, 3),
    ]).height(head_h);
    let view_h = h - head_h - 4.0;
    let pitch = ROW_H + 2.0;
    let total = list.len() as f32 * pitch;
    let max = (total - view_h).max(0.0);
    let target = follow_cursor(tab, tab.cursor as f32 * pitch, pitch, view_h).clamp(0.0, max);
    let top = glide_to(target).clamp(0.0, max);
    let first = (top / pitch).floor() as usize;
    let shift = top - first as f32 * pitch;
    let count = ((view_h / pitch).ceil() as usize + 2).min(list.len().saturating_sub(first));
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    for (k, e) in list.iter().enumerate().skip(first).take(count) {
        let i = k;
        let id = crate::ui::id(format!("fm-row-{}", e.path.display()));
        let sel = tab.sel.contains(&e.path);
        let is_cursor = i == tab.cursor && KEYBOARD.with(|c| c.get());
        let (glyph, kname) = kind(e);
        let fill = if sel { th.quiet() } else if hov.is(id) { th.surface_hi.c() } else { Color::TRANSPARENT };
        let (ink, dim) = if sel { (th.on_quiet(), th.on_quiet()) } else { (th.text.c(), th.text_dim.c()) };
        let faded = cut.contains(&e.path);
        let name_cell: Box<dyn Widget> = if renaming == Some(&e.path) {
            Box::new(Rectangle::new().width(name_w - 8.0).height(28.0).radius(amane::Own(8.0)).fill(th.frame.c()).border(1.0, th.accent.c())
                .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 }).align_child(amane::Start, Center)
                .child(crate::qs::focus_if(TextInput::new(RENAME_INPUT), RENAME_INPUT).size(crate::ui::fs(13.0)).color(th.text.c()).on_submit(|s| finish_rename(&s))))
        } else {
            let name = if let (Some(o), true) = (&e.origin, tab.path == TRASH) { format!("{}  ←  {}", e.name, o.parent().map(|p| p.display().to_string()).unwrap_or_default()) } else { e.name.clone() };
            Box::new(Rectangle::new().width(name_w).height(ROW_H).align_child(amane::Start, Center)
                .child(label(name, 13.0, ink).weight(if sel { amane::Weight::Bold } else { crate::theme::base_weight() }).elide()))
        };
        let e2 = e.clone();
        let ic = if e.dir { th.accent.c() } else if sel { th.on_quiet() } else { th.text_dim.c() };
        rows.push(Box::new(Rectangle::new().width(w).height(ROW_H).radius(amane::Own(12.0)).fill(fill)
            .border(if is_cursor && !sel { 1.0 } else { 0.0 }, th.accent.a(0.5))
            .opacity(if faded { 0.5 } else { 1.0 }).cursor(Pointer)
            .on_hover(move |x| Hover::set(id, x))
            .on_click(move |b| { KEYBOARD.with(|c| c.set(false)); click_entry(i, &e2, b) })
            .padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 16.0 }).align_child(amane::Start, Center)
            .child(Row::new(children![
                Rectangle::new().width(28.0).height(28.0).align_child(Center, Center).child(icon(if e.link && e.dir { "folder_open" } else { glyph }, 15.0, ic)),
                gap(12.0, 1.0),
                name_cell,
                Rectangle::new().width(size_w).height(ROW_H).align_child(amane::Start, Center).child(label(if e.dir { String::new() } else { human_size(e.size) }, 12.0, dim)),
                Rectangle::new().width(time_w).height(ROW_H).align_child(amane::Start, Center).child(label(when(e.mtime), 12.0, dim)),
                Rectangle::new().width(kind_w).height(ROW_H).align_child(amane::Start, Center).child(label(kname, 12.0, dim).elide()),
            ]).align(Center))));
    }
    let max2 = max;
    let body = Rectangle::new().width(w).height(view_h).clip()
        .on_scroll(move |s| scroll_by(s.y, max2))
        .on_click(|b| if b == Button::Right { context_menu(None) } else { let mut fm = Fm::write(); cur_tab(&mut fm).sel.clear(); })
        .child(Rectangle::new().width(w).height(view_h + 2.0 * pitch).translate(0.0, -shift).child(Column::new(rows).gap(2.0)));
    Rectangle::new().width(w).height(h).radius(20.0).fill(th.surface.c()).padding(Padding { top: 0.0, right: 0.0, bottom: 4.0, left: 0.0 })
        .child(Column::new(children![header, body]))
}

thread_local! {
    // курсор двигали клавишами — показываем его рамкой / the cursor was moved by keys: show it with an outline
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
}

#[allow(clippy::too_many_arguments)]
fn grid_view(th: &Theme, hov: &Hover, tab: &Tab, list: &[Entry], w: f32, h: f32, renaming: Option<&PathBuf>, cut: &[PathBuf]) -> Rectangle {
    let inner = w - 16.0;
    let per = ((inner / CELL_W).floor() as usize).max(1);
    PER_ROW.with(|c| c.set(per));
    let cw = (inner / per as f32).floor();
    let rows_n = list.len().div_ceil(per);
    let total = rows_n as f32 * CELL_H;
    let view_h = h - 16.0;
    let max = (total - view_h).max(0.0);
    let target = follow_cursor(tab, (tab.cursor / per) as f32 * CELL_H, CELL_H, view_h).clamp(0.0, max);
    let top = glide_to(target).clamp(0.0, max);
    let first = (top / CELL_H).floor() as usize;
    let shift = top - first as f32 * CELL_H;
    let take = ((view_h / CELL_H).ceil() as usize + 2).min(rows_n.saturating_sub(first));
    let mut lines: Vec<Box<dyn Widget>> = Vec::new();
    for r in first..first + take {
        let mut cells: Vec<Box<dyn Widget>> = Vec::new();
        for c in 0..per {
            let i = r * per + c;
            let Some(e) = list.get(i) else { break };
            let id = crate::ui::id(format!("fm-cell-{}", e.path.display()));
            let sel = tab.sel.contains(&e.path);
            let (glyph, _) = kind(e);
            let pic: Box<dyn Widget> = if is_image(e) {
                Box::new(Rectangle::new().width(64.0).height(64.0).radius(amane::Own(12.0)).fill(crate::ui::small_cover(e.path.clone(), 64.0, 64.0)))
            } else {
                Box::new(Rectangle::new().width(64.0).height(64.0).radius(amane::Own(18.0))
                    .fill(if e.dir { th.accent.a(0.16) } else { th.surface_hi.c() }).align_child(Center, Center)
                    .child(icon(glyph, 26.0, if e.dir { th.accent.c() } else { th.text_dim.c() })))
            };
            let name: Box<dyn Widget> = if renaming == Some(&e.path) {
                Box::new(Rectangle::new().width(cw - 12.0).height(28.0).radius(amane::Own(8.0)).fill(th.frame.c()).border(1.0, th.accent.c())
                    .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 6.0 }).align_child(amane::Start, Center)
                    .child(crate::qs::focus_if(TextInput::new(RENAME_INPUT), RENAME_INPUT).size(crate::ui::fs(12.0)).color(th.text.c()).on_submit(|s| finish_rename(&s))))
            } else {
                Box::new(crate::ui::para_c(e.name.clone(), 12.0, if sel { th.on_quiet() } else { th.text.c() }, cw - 14.0, 2))
            };
            let e2 = e.clone();
            let is_cursor = i == tab.cursor && KEYBOARD.with(|k| k.get());
            cells.push(Box::new(Rectangle::new().width(cw).height(CELL_H).padding(4.0).child(
                Rectangle::new().width(cw - 8.0).height(CELL_H - 8.0).radius(amane::Own(16.0))
                    .fill(if sel { th.quiet() } else if hov.is(id) { th.surface_hi.c() } else { Color::TRANSPARENT })
                    .border(if is_cursor && !sel { 1.0 } else { 0.0 }, th.accent.a(0.5))
                    .opacity(if cut.contains(&e.path) { 0.5 } else { 1.0 }).cursor(Pointer)
                    .on_hover(move |x| Hover::set(id, x))
                    .on_click(move |b| { KEYBOARD.with(|k| k.set(false)); click_entry(i, &e2, b) })
                    .padding(Padding { top: 10.0, right: 0.0, bottom: 0.0, left: 0.0 }).align_child(Center, amane::Start)
                    .child(Column::new(vec![
                        Box::new(Rectangle::new().width(cw - 8.0).height(64.0).align_child(Center, Center).child(pic)) as Box<dyn Widget>,
                        Box::new(gap(1.0, 6.0)),
                        Box::new(Rectangle::new().width(cw - 8.0).height(34.0).align_child(Center, amane::Start).child(name)),
                    ])))));
        }
        lines.push(Box::new(Row::new(cells)));
    }
    let body = Rectangle::new().width(inner).height(view_h).clip()
        .on_scroll(move |s| scroll_by(s.y, max))
        .on_click(|b| if b == Button::Right { context_menu(None) } else { let mut fm = Fm::write(); cur_tab(&mut fm).sel.clear(); })
        .child(Rectangle::new().width(inner).height(view_h + 2.0 * CELL_H).translate(0.0, -shift).child(Column::new(lines)));
    Rectangle::new().width(w).height(h).radius(20.0).fill(th.surface.c()).padding(8.0).child(body)
}

fn props_sheet(th: &Theme, hov: &Hover, pr: &Props, w: f32, h: f32) -> Rectangle {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let pw = 380.0_f32.min(w - 40.0);
    let inner = pw - 40.0;
    let p = pr.path.clone();
    let m = std::fs::metadata(&p).ok();
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
    let e = entry_of(p.clone());
    let (glyph, kname) = e.as_ref().map(kind).unwrap_or(("file", t("файл")));
    let kv = |k: &str, v: String| -> Box<dyn Widget> {
        Box::new(Row::new(children![
            Rectangle::new().width(110.0).height(22.0).align_child(amane::Start, Center).child(label(k.to_string(), 12.0, th.text_dim.c())),
            Rectangle::new().width(inner - 110.0).height(22.0).align_child(amane::Start, Center).child(label(v, 12.5, th.text.c()).elide()),
        ]))
    };
    let mut col: Vec<Box<dyn Widget>> = vec![
        Box::new(Row::new(children![
            Rectangle::new().width(44.0).height(44.0).radius(amane::Full).fill(th.accent.a(0.18)).align_child(Center, Center).child(icon(glyph, 18.0, th.accent.c())),
            gap(12.0, 1.0),
            Column::new(children![
                crate::ui::para(name, 15.0, th.text.c(), inner - 56.0, 2),
                label(kname, 12.0, th.text_dim.c()),
            ]).gap(2.0),
        ]).align(Center)),
        Box::new(gap(1.0, 14.0)),
    ];
    let size = match pr.size {
        Some((b, n)) if m.as_ref().is_some_and(|m| m.is_dir()) => format!("{} · {} {}", human_size(b), n, t("файлов")),
        Some((b, _)) => human_size(b),
        None => t("считаю…").to_string(),
    };
    col.push(kv(t("Размер"), size));
    col.push(kv(t("Где"), p.parent().map(|x| x.display().to_string()).unwrap_or_default()));
    if let Some(m) = &m {
        let fmt = |s: i64| { use chrono::TimeZone; chrono::Local.timestamp_opt(s, 0).single().map(|d| d.format("%d.%m.%Y %H:%M").to_string()).unwrap_or_default() };
        col.push(kv(t("Изменён"), fmt(m.mtime())));
        col.push(kv(t("Открыт"), fmt(m.atime())));
        let owner = crate::sys::run(&["id", "-nu", &m.uid().to_string()]).out.trim().to_string();
        col.push(kv(t("Владелец"), if owner.is_empty() { m.uid().to_string() } else { owner }));
        col.push(Box::new(gap(1.0, 12.0)));
        col.push(Box::new(label(t("Права"), 12.0, th.text_dim.c()).weight(amane::Weight::Bold)));
        col.push(Box::new(gap(1.0, 6.0)));
        let mode = m.permissions().mode();
        for (who, shift) in [(t("владелец"), 6u32), (t("группа"), 3), (t("остальные"), 0)] {
            let mut row: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(110.0).height(30.0).align_child(amane::Start, Center).child(label(who.to_string(), 12.0, th.text.c())))];
            for (i, (bit_name, bit)) in [(t("чтение"), 4u32), (t("запись"), 2), (t("запуск"), 1)].into_iter().enumerate() {
                let b = bit << shift;
                let on = mode & b != 0;
                let id = crate::ui::id(format!("fm-perm-{shift}-{bit}"));
                let p2 = p.clone();
                let side = match i { 0 => crate::parts::Side::Left, 2 => crate::parts::Side::Right, _ => crate::parts::Side::Middle };
                row.push(Box::new(crate::parts::seg_button(th, hov, id, bit_name, 11.5, ((inner - 110.0 - 6.0) / 3.0).floor(), 30.0, side, on, move || {
                    chmod_bit(&p2, b);
                    let p3 = p2.clone();
                    if let Some(pr) = Fm::write().props.as_mut() { pr.path = p3; }
                })));
                if i < 2 {
                    row.push(Box::new(gap(crate::parts::TILE_GAP, 1.0)));
                }
            }
            col.push(Box::new(Row::new(row).align(Center)));
            col.push(Box::new(gap(1.0, 4.0)));
        }
    }
    col.push(Box::new(gap(1.0, 12.0)));
    col.push(Box::new(Row::new(children![
        gap(amane::Parent, 1.0),
        Rectangle::new().width(96.0).height(36.0).radius(amane::Own(18.0)).fill(if hov.is("fm-props-ok") { th.tonal_hi() } else { th.accent.c() })
            .cursor(Pointer).on_hover(|x| Hover::set("fm-props-ok", x)).on_click(|_| Fm::write().props = None).align_child(Center, Center)
            .child(label(t("готово"), 13.0, th.on_accent.c()).weight(amane::Weight::Bold)),
    ]).width(inner)));
    Rectangle::new().width(w).height(h).fill(Color::rgba(0, 0, 0, 90)).align_child(Center, Center).on_click(|_| Fm::write().props = None)
        .child(Rectangle::new().width(pw).height((h - 40.0).min(500.0)).radius(28.0).fill(th.frame.c()).border(1.0, th.line.c()).padding(20.0)
            .on_click(|_| {})
            .child(amane::ScrollArea::new("fm-props", Column::new(col).width(inner)).width(inner).height((h - 40.0).min(500.0) - 40.0)))
}

fn ask_card(th: &Theme, hov: &Hover, a: &Ask, w: f32, h: f32) -> Rectangle {
    let (title, body, yes): (String, String, String) = match a {
        Ask::Delete(v) => (t("Удалить насовсем?").to_string(), if v.len() == 1 {
            format!("«{}» {}", v[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), t("пропадёт без корзины."))
        } else {
            format!("{} {}", v.len(), t("объектов пропадут без корзины."))
        }, t("удалить").to_string()),
        Ask::EmptyTrash => (t("Очистить корзину?").to_string(), t("всё в ней пропадёт насовсем.").to_string(), t("очистить").to_string()),
    };
    let a2 = a.clone();
    let cw = 380.0_f32.min(w - 40.0);
    Rectangle::new().width(w).height(h).fill(Color::rgba(0, 0, 0, 110)).align_child(Center, Center).on_click(|_| Fm::write().ask = None)
        .child(Rectangle::new().width(cw).height(170.0).radius(28.0).fill(th.frame.c()).border(1.0, th.line.c()).padding(22.0).on_click(|_| {})
            .child(Column::new(children![
                label(title, 17.0, th.text.c()).weight(amane::Weight::Bold),
                gap(1.0, 8.0),
                crate::ui::para(body, 13.0, th.text_dim.c(), cw - 44.0, 3),
                gap(1.0, amane::Parent),
                Row::new(children![
                    gap(amane::Parent, 1.0),
                    Rectangle::new().width(96.0).height(36.0).radius(amane::Own(18.0)).fill(if hov.is("fm-ask-no") { th.tonal_hi() } else { th.surface.c() })
                        .cursor(Pointer).on_hover(|x| Hover::set("fm-ask-no", x)).on_click(|_| Fm::write().ask = None).align_child(Center, Center)
                        .child(label(t("отмена"), 13.0, th.text.c())),
                    gap(8.0, 1.0),
                    Rectangle::new().width(110.0).height(36.0).radius(amane::Own(18.0)).fill(if hov.is("fm-ask-yes") { th.danger.a(0.8) } else { th.danger.c() })
                        .cursor(Pointer).on_hover(|x| Hover::set("fm-ask-yes", x)).align_child(Center, Center)
                        .on_click(move |_| {
                            Fm::write().ask = None;
                            match &a2 {
                                Ask::Delete(v) => delete_now(v.clone()),
                                Ask::EmptyTrash => empty_trash(),
                            }
                        })
                        .child(label(yes, 13.0, th.on_accent.c()).weight(amane::Weight::Bold)),
                ]).width(cw - 44.0),
            ]).height(170.0 - 44.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_and_free_names() {
        let mut v = vec!["file10", "file2", "File1", "a"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a", "File1", "file2", "file10"]);
        let d = std::env::temp_dir().join(format!("prism-fm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "").unwrap();
        assert_eq!(free_name(&d, "a.txt"), d.join("a (2).txt"));
        assert_eq!(free_name(&d, "b.txt"), d.join("b.txt"));
        assert_eq!(unescape("/home/x/my%20file"), "/home/x/my file");
        assert_eq!(escape("/a b"), "/a%20b");
        assert_eq!(unescape_octal("/run/media/x/My\\040Disk"), "/run/media/x/My Disk");
        let _ = std::fs::remove_dir_all(&d);
    }
}
