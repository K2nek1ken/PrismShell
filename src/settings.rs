// настройки — отдельное приложение (окно prismshell-settings): разделы слева (с подписью, что внутри), справа — группы-
// карточки со строками «значок · название + пояснение серым → переключатель / число / чипы / поле». Плотно, как
// менеджеры: меньше масштаб, больше полезного. Разделы — как в старом Settings.qml (вид, текст, панель, окна, ввод…),
// плюс то, что появилось тут (подсказки и подтверждения, блокировка). Всё хранится в общем со старым шеллом
// settings.json; то, что живёт в конфиге mango, применяется сразу (mangocfg.rs). Все «настроить <это>…» ведут сюда
// (`settings::open(Some(Section::…))`, `prismshell ipc settings power`)
// the settings: a separate app (the prismshell-settings window): sections on the left (with a caption of what's inside), on
// the right group cards with rows of "icon · name + grey explanation → switch / number / chips / field". Dense, like the
// managers: a smaller scale, more useful things. Sections as in the old Settings.qml (look, text, bar, windows, input…),
// plus what appeared here (hints and confirmations, the lock screen). Everything is stored in the settings.json shared
// with the old shell; what lives in the mango config applies right away (mangocfg.rs). Every "configure <this>…" leads
// here (`settings::open(Some(Section::…))`, `prismshell ipc settings power`)

use std::time::Instant;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use amane::{
    Center, Color, Column, Full, Key, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, TextInput, Widget,
    Window, children, open_window,
};
use serde_json::{json, Value};

use crate::l10n::t;
use crate::mangocfg::{mango_opt, set_mango};
use crate::state::{Hover, Ui};
use crate::theme::{Theme, set_setting};
use crate::ui::{gap, icon, label, text_width};

pub const ID: &str = "prismshell-settings";
const SEARCH: &str = "set-search";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    User,
    Showcase,
    Look,
    Apps,
    Text,
    Bar,
    Menu,
    Windows,
    Input,
    Screen,
    Lock,
    Power,
    Music,
    Notifs,
    Vpn,
    System,
    Keys,
    About,
}

const ALL: [Section; 18] = [
    Section::User, Section::Showcase, Section::Look, Section::Apps, Section::Text, Section::Bar, Section::Menu, Section::Windows, Section::Input, Section::Screen, Section::Lock,
    Section::Power, Section::Music, Section::Notifs, Section::Vpn, Section::System, Section::Keys, Section::About,
];

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::User => t("Пользователь"),
            Section::Showcase => t("Витрина"),
            Section::Look => t("Вид"),
            Section::Apps => t("Приложения"),
            Section::Text => t("Текст и язык"),
            Section::Bar => t("Панель и меню"),
            Section::Menu => t("Меню приложений"),
            Section::Windows => t("Окна"),
            Section::Input => t("Ввод"),
            Section::Screen => t("Экран"),
            Section::Lock => t("Блокировка"),
            Section::Power => t("Питание"),
            Section::Music => t("Звук и музыка"),
            Section::Notifs => t("Уведомления"),
            Section::Vpn => "VPN",
            Section::System => t("Система"),
            Section::Keys => t("Клавиши"),
            Section::About => t("О шелле"),
        }
    }
    // что внутри — подпись под названием раздела / what's inside: a caption under the section name
    fn sub(self) -> &'static str {
        match self {
            Section::User => t("аватар, имя, пароль"),
            Section::Showcase => t("цвета, тема и значки — с превью"),
            Section::Look => t("цвета, обои, частицы, курсор"),
            Section::Apps => t("по умолчанию, носители, автозапуск"),
            Section::Text => t("язык, регион, размер текста, голос"),
            Section::Bar => t("панель, меню, борд"),
            Section::Menu => t("группы, зона разгрузки"),
            Section::Windows => t("страницы, режимы"),
            Section::Input => t("клавиатура, мышь, тачпад, сочетания"),
            Section::Screen => t("мониторы, ночной свет, яркость, гашение"),
            Section::Lock => t("когда и что видно"),
            Section::Power => t("профиль, крышка, батарея"),
            Section::Music => t("MPD, переходы"),
            Section::Notifs => t("время, заглушённые"),
            Section::Vpn => t("подключение, маршруты, DNS"),
            Section::System => t("время, погода, подсказки, перенос"),
            Section::Keys => t("все сочетания"),
            Section::About => t("версия, папки"),
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Section::User => "pets",
            Section::Showcase => "sparkle",
            Section::Look => "palette",
            Section::Apps => "star",
            Section::Text => "description",
            Section::Bar => "apps",
            Section::Menu => "pushpin",
            Section::Windows => "l_grid",
            Section::Input => "keyboard",
            Section::Screen => "sun",
            Section::Lock => "lock",
            Section::Power => "bolt",
            Section::Music => "music",
            Section::Notifs => "bell",
            Section::Vpn => "vpn",
            Section::System => "memory",
            Section::Keys => "key",
            Section::About => "pets",
        }
    }
    pub fn parse(s: &str) -> Option<Section> {
        Some(match s {
            "showcase" | "customize" | "hub" | "vitrina" => Section::Showcase,
            "look" | "appearance" | "shape" | "cursor" => Section::Look,
            "text" | "lang" | "name" => Section::Text,
            "bar" | "panel" | "dash" | "dashboard" => Section::Bar,
            "menu" | "launcher" | "apps" => Section::Menu,
            "windows" | "pages" | "layouts" => Section::Windows,
            "input" | "keyboard" | "mouse" | "touchpad" => Section::Input,
            "screen" | "idle" | "caffeine" | "brightness" => Section::Screen,
            "lock" => Section::Lock,
            "power" | "battery" | "lid" => Section::Power,
            "music" | "mpd" | "player" | "sound" => Section::Music,
            "notifs" | "notifications" => Section::Notifs,
            "vpn" | "proxy" | "routes" | "dns" => Section::Vpn,
            "system" | "clock" | "time" | "weather" | "hints" | "confirm" => Section::System,
            "keys" | "binds" | "keybinds" => Section::Keys,
            "about" => Section::About,
            _ => return None,
        })
    }
}

thread_local! {
    // поля, в которые уже вписано текущее значение (вписываем один раз при открытии) / fields already filled with the current value (once per opening)
    static FILLED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
    // темы курсора (ищем один раз за открытие) / cursor themes (looked up once per opening)
    static CURSORS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    // текущий часовой пояс и NTP / the current timezone and NTP
    static TIME: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
}

// prismshell: последний открытый раздел переживает перезапуск шелла (неко, 19.11: «настройки всегда открываются на профиле»)
// the last open section survives a shell restart (neko, 19 Nov: "settings always open on the profile")
fn last_tab_file() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(".cache/prismshell/settings-tab")
}

static TAB_LOADED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn open(sec: Option<Section>) {
    // «настроить <это>…» открывает сразу страницу, просто «настройки» — главную (в узком окне это разные экраны)
    // "configure <this>…" opens the page straight away, plain "settings" opens the home (different screens in a narrow window)
    PAGE_OPEN.with(|p| p.set(sec.is_some()));
    if let Some(s) = sec {
        Ui::write().settings_tab = ALL.iter().position(|x| *x == s).unwrap_or(0);
    } else if !TAB_LOADED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let saved = std::fs::read_to_string(last_tab_file()).unwrap_or_default();
        if let Some(i) = ALL.iter().position(|x| format!("{x:?}") == saved.trim()) {
            Ui::write().settings_tab = i;
        }
    }
    TAB_LOADED.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::barpop::close();
    crate::launcher::close();
    crate::powermenu::close();
    FILLED.with(|f| f.borrow_mut().clear());
    crate::defapps::forget_cache();
    CURSORS.with(|c| *c.borrow_mut() = None);
    TIME.with(|c| *c.borrow_mut() = None);
    TextInput::set_text(SEARCH, "");
    close_drop();
    SUB.with(|s| *s.borrow_mut() = None);
    CAPTURE.with(|c| *c.borrow_mut() = None);
    SEARCH_FOCUS.store(true, std::sync::atomic::Ordering::Relaxed);
    open_window(ID, view);
}

fn set_tab(i: usize) {
    let i = i.min(ALL.len() - 1);
    if Ui::read().settings_tab != i {
        SUB.with(|s| *s.borrow_mut() = None);
        amane::ScrollArea::set_offset("settings-list", 0.0);
    }
    Ui::write().settings_tab = i;
    let name = format!("{:?}", ALL[i]);
    crate::sys::bg(move || {
        let f = last_tab_file();
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(f, name);
    });
}

// ─── размеры по макету неко / sizes after neko's mockup ───
// Неко: «приблизительный вид интерфейса, который я хочу видеть… речь про размеры и общий стиль». По макету: колонка разделов
// — своя зона, скруглённая справа; заголовок «Настройки» — плашкой; разделы — крупными плитками; заголовок раздела —
// огромный; элементы управления крупные (переключатель Material 3, выпадающий список со стрелкой, ряд из нескольких чипов,
// «− число +» квадратными кнопками). Всё считается от высоты окна (640 px — масштаб 1) и не мельче удобного.
// neko: "a rough look of the interface I want to see… it's about the sizes and the general style". After the mockup: the
// sections column is its own zone, rounded on the right; the "Settings" heading is a pill; sections are big tiles; the
// section heading is huge; the controls are big (a Material 3 switch, a dropdown with a chevron, a row of a few chips,
// "− number +" with square buttons). Everything follows the window height (640 px is scale 1), never smaller than comfortable.

// запись сочетания: что меняем и, если сочетание занято, чем (ждёт «заменить») / recording a shortcut: what's being changed
// and, if the shortcut is taken, by what (waits for "replace")
#[derive(Clone)]
struct Capture {
    // строка конфига, которую меняем (пусто — добавляем новую после after) / the config line being changed (empty: adding after after)
    line: String,
    after: Option<String>,
    kind: String,
    action: String,
    label: String,
    // занято: (модификаторы, клавиша, строка-владелец, кто владеет) / taken: (modifiers, key, the owner line, who owns it)
    clash: Option<(String, String, String, String)>,
}

thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static DENSE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    // открытый выпадающий список (его ключ) / the open dropdown (its key)
    static DROP: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn sc() -> f32 {
    SCALE.with(|s| s.get())
}

// размеры окна — общие части (parts::Sz) / the window's sizes are the shared parts (parts::Sz)
fn sz() -> crate::parts::Sz {
    crate::parts::Sz { s: sc(), k: DENSE.with(|d| d.get()) }
}

// плотность правой части (строк настроек) / the right side's (the settings rows') density
const CONTENT_K: f32 = 0.86;

fn dk() -> f32 {
    DENSE.with(|d| d.get())
}

// высота элементов управления / the controls' height
fn ctl() -> f32 {
    sz().ctl()
}

fn close_drop() {
    DROP.with(|d| *d.borrow_mut() = None);
    amane::request_frame();
}

// ─── строки и группы / rows and groups ───

pub(crate) struct Rows<'a> {
    th: &'a Theme,
    hov: &'a Hover,
    w: f32,
    out: Vec<Box<dyn Widget>>,
    // текущая группа: подпись, значок строк, строки (виджет, высота) / the current group: caption, row icon, rows (widget, height)
    group: Option<String>,
    glyph: &'static str,
    rows: Vec<(Box<dyn Widget>, f32)>,
    // кто под курсором — по строке (parts::tiles_lit) / what's under the cursor, per row (parts::tiles_lit)
    row_ids: Vec<&'static str>,
    // плотные строки (сочетания клавиш) / dense rows (key bindings)
    min_h: f32,
    // поиск: строки без запроса пропускаем; подписи выводим, только если под ними что-то нашлось
    // search: rows without the query are skipped; captions only show if something was found under them
    query: Option<String>,
    last: String,
    pending_section: Option<String>,
    pending_group: Option<(String, &'static str)>,
    // подпись текущей группы — ищется вместе со строками («подтвержд» найдёт всё из «подсказки и подтверждения»)
    // the current group's caption, searched along with the rows ("confirm" finds everything in "hints and confirmations")
    head_text: String,
    found: usize,
    // следующее число — «−/+», не ползунок (Rows::count) / the next number as "−/+", not a slider (Rows::count)
    exact: bool,
    // общая ширина и подпись по центру у ряда выпадающих списков («по умолчанию»): иначе каждый своей ширины, и всё вразнобой
    // (неко, 15.12) / a shared width and a centred caption for a run of dropdowns ("defaults"): otherwise each has its own width
    // and it's all over the place (neko, 15 Dec)
    drop_w: Option<f32>,
    // строка с раскрытым списком: название и элемент — к верху / a row with an open list: the name and the control to the top
    top: bool,
    // сдвиги вниз в режиме top: раскрытый список держит название и поле там же, где они стояли у закрытого (по центру строки)
    // the shifts down in top mode: an open list keeps the name and the field where they sat when closed (centred in the row)
    top_off: (f32, f32),
    // высота текста слева у последней строки / the left text's height in the last row
    last_h: f32,
    // поиск: страница, где сейчас ищем (для подписи «Страница › Группа») / search: the page being searched (for "Page › Group")
    crumb: String,
    // подстраницы (как в настройках Android): «оглавление» собирает группы и названия их строк, ничего из групп не рисуя;
    // «одна группа» рисует только её / sub-pages (as in Android's settings): the "index" collects the groups and their rows'
    // names, drawing nothing from the groups; "one group" draws just that one
    index: Option<Vec<SubGroup>>,
    only: Option<Vec<String>>,
    // в оглавлении строки вне групп рисуются / in the index, rows outside the groups are drawn
    keep_loose: bool,
    cur_group: Option<String>,
    // название последней строки (для оглавления) и подпись группы, где поиск нашёл первое
    // the last row's name (for the index) and the caption of the group where the search found its first hit
    last_title: String,
    cur_caption: String,
    first_group: Option<String>,
    first_title: Option<String>,
    // высота уже собранного в out (для прокрутки к найденной строке) и где она нашлась
    // the height already gathered in out (to scroll to the found row) and where it turned up
    out_h: f32,
    flash_y: Option<f32>,
}

// найденная строка вспыхивает акцентом после Enter в поиске, столько мс / the found row flashes in the accent after Enter in the search, ms
const FLASH_MS: f32 = 1600.0;

// группа раздела в оглавлении: подпись, значок, названия строк / a section's group in the index: caption, icon, rows' names
struct SubGroup {
    caption: String,
    glyph: &'static str,
    titles: Vec<String>,
    rows: usize,
    // группа растёт от своего же переключателя: всегда подстраницей, иначе переключатель уезжал бы со страницы прямо из-под
    // пальца (неко, 11.12: «неприятно, когда нажимаешь на переключатель, и он пропадает») / the group grows from its own
    // switch: always a sub-page, or the switch would move off the page right from under the finger (neko, 11 Dec)
    grows: bool,
}

// с какого размера раздел делится на подстраницы: меньше — проще пролистать, чем ходить туда-обратно
// from what size a section splits into sub-pages: below it scrolling is easier than going back and forth
const SUB_GROUPS: usize = 3;
const SUB_ROWS: usize = 12;

// строка, найденная по Enter: акцентная подложка, гаснет за FLASH_MS / the row Enter found: an accent backing fading over FLASH_MS
fn flash(th: &Theme, r: Rectangle, title: &str) -> (Rectangle, bool) {
    let k = FLASH.with(|f| {
        let mut f = f.borrow_mut();
        let k = match &*f {
            Some((t, at)) if t == title => 1.0 - at.elapsed().as_secs_f32() * 1000.0 / (FLASH_MS / crate::motion::speed()).max(1.0),
            _ => return None,
        };
        if k <= 0.0 {
            *f = None;
            return None;
        }
        Some(k)
    });
    let Some(k) = k else { return (r, false) };
    amane::request_frame();
    // держится, потом гаснет / holds, then fades
    let a = (k * 1.6).min(1.0) * 0.28;
    (r.fill(th.accent.a(a)).radius(sz().tile_r() * 0.45), true)
}

// подпись группы с большой буквы — заголовок подстраницы / the group caption capitalised: a sub-page's heading
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl<'a> Rows<'a> {
    // страница из строк настроек для других окон (VPN, сеть, Bluetooth): размер и плотность как у настроек
    // a page of settings rows for other windows (VPN, network, Bluetooth): the size and density as in the settings
    pub(crate) fn page(th: &'a Theme, hov: &'a Hover, sz: crate::parts::Sz, w: f32) -> Rows<'a> {
        SCALE.with(|c| c.set(sz.s));
        DENSE.with(|d| d.set(CONTENT_K));
        Rows::blank(th, hov, w, None)
    }

    fn blank(th: &'a Theme, hov: &'a Hover, w: f32, query: Option<String>) -> Rows<'a> {
        Rows { th, hov, w, out: Vec::new(), group: None, glyph: "settings", rows: Vec::new(), row_ids: Vec::new(), min_h: 0.0, query,
            last: String::new(), head_text: String::new(), pending_section: None, pending_group: None, found: 0, exact: false, drop_w: None, top: false,
            top_off: (0.0, 0.0), last_h: 0.0, crumb: String::new(), index: None, only: None, keep_loose: false, cur_group: None, last_title: String::new(),
            cur_caption: String::new(), first_group: None, first_title: None, out_h: 0.0, flash_y: None }
    }

    // ссылки на подстраницы раздела: цветной круг со значком группы, подпись, первые пункты и стрелка
    // links to a section's sub-pages: a coloured circle with the group's icon, the caption, the first items and a chevron
    fn links(&mut self, sec: Section, groups: &[SubGroup]) {
        self.flush();
        self.cur_group = None;
        let th = self.th;
        let sz = sz();
        let h = (sz.item() * 1.18).round();
        let d = (h * 0.56).round();
        let side = (h * 0.24).round();
        let (circle, ink) = sec.tint(th);
        for g in groups {
            let id = crate::ui::id(format!("set-sub-{}", g.caption));
            let mut hint = g.titles.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if g.titles.len() > 3 {
                hint.push_str(", …");
            }
            let text_w = (self.w - side * 2.0 - d - 14.0 - 26.0).max(60.0);
            let cap = g.caption.clone();
            let chevron = if self.hov.is(id) { th.text.c() } else { th.text_dim.c() };
            let row = Rectangle::new().width(self.w).height(h).cursor(Pointer)
                .padding(Padding { top: 0.0, right: side, bottom: 0.0, left: side }).align_child(amane::Start, Center)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |_| open_sub(&cap))
                .child(Row::new(children![
                    Rectangle::new().width(d).height(d).radius(amane::Round).fill(circle).align_child(Center, Center).child(icon(g.glyph, d * 0.52, ink)),
                    gap(14.0, 1.0),
                    Rectangle::new().width(text_w).height(h).align_child(amane::Start, Center).child(Column::new(children![
                        label(capital(&g.caption), (14.5 * sz.s).clamp(14.0, 17.0), th.text.c()).weight(amane::Weight::Bold).elide(),
                        label(hint, (12.0 * sz.s).clamp(11.5, 14.0), th.text_dim.c()).elide(),
                    ]).gap(3.0).width(Parent)),
                    gap(Parent, 1.0),
                    icon("chevron_right", 16.0, chevron),
                ]).align(Center).width(Parent));
            self.row_ids.push(id);
            self.rows.push((Box::new(row), h));
        }
        self.flush();
    }

    pub(crate) fn finish(mut self) -> Vec<Box<dyn Widget>> {
        self.flush();
        DENSE.with(|d| d.set(1.0));
        self.out
    }

    // новая группа: подпись и значок её строк / a new group: its caption and its rows' icon
    pub(crate) fn head(&mut self, text: &str, glyph: &'static str) {
        self.head_text = text.to_lowercase();
        self.cur_caption = text.to_string();
        if self.index.is_some() || self.only.is_some() {
            // подстраница сама подписана заголовком, группа — без подписи / a sub-page has its own heading, the group goes uncaptioned
            self.flush();
            self.cur_group = Some(text.to_string());
            if let Some(ix) = &mut self.index {
                ix.push(SubGroup { caption: text.to_string(), glyph, titles: Vec::new(), rows: 0, grows: false });
            }
            self.glyph = glyph;
            return;
        }
        if self.query.is_some() {
            self.flush();
            // значок нужен уже сейчас: строки строятся раньше, чем решится, показывать ли группу
            // the icon is needed right now: rows are built before it's decided whether the group shows
            self.glyph = glyph;
            self.pending_group = Some((text.to_string(), glyph));
            return;
        }
        self.start_group(text, glyph);
    }

    // группа после этого заголовка — подстраницей, даже если сейчас в ней одна строка / the group after this heading is a
    // sub-page even when it has one row right now
    pub(crate) fn grows(&mut self) {
        if let Some(g) = self.index.as_mut().and_then(|v| v.last_mut()) {
            g.grows = true;
        }
    }

    pub(crate) fn start_group(&mut self, text: &str, glyph: &'static str) {
        self.flush();
        self.group = Some(text.to_string());
        self.glyph = glyph;
    }

    // группа готова — плитками: у каждой строки своя, крайние скруглены сильнее (как сгруппированные списки Material 3
    // Expressive и как плитки разделов слева) / the group is done, as tiles: each row its own, the outer ones rounded more
    // (like Material 3 Expressive's grouped lists and like the section tiles on the left)
    pub(crate) fn flush(&mut self) {
        if self.rows.is_empty() {
            self.group = None;
            return;
        }
        if let Some(g) = self.group.take() {
            if !self.out.is_empty() {
                self.out.push(Box::new(gap(1.0, 28.0)));
                self.out_h += 28.0;
            }
            self.out_h += 36.0;
            self.out.push(Box::new(Rectangle::new().width(self.w).height(26.0).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 8.0 })
                .align_child(amane::Start, amane::End)
                .child(label(g, (13.0 * sc()).clamp(13.0, 16.0), self.th.text_dim.c()).weight(amane::Weight::Bold))));
            self.out.push(Box::new(gap(1.0, 10.0)));
        } else if !self.out.is_empty() {
            self.out.push(Box::new(gap(1.0, 12.0)));
            self.out_h += 12.0;
        }
        let rows = std::mem::take(&mut self.rows);
        let ids = std::mem::take(&mut self.row_ids);
        self.out_h += rows.iter().map(|(_, h)| h + crate::parts::TILE_GAP).sum::<f32>();
        self.out.push(Box::new(crate::parts::tiles_lit(self.th, self.hov, sz(), self.w, rows, &ids)));
    }

    // строка: название и пояснение, справа элемент управления шириной cw / a row: the name and the explanation, a control cw
    // wide on the right
    pub(crate) fn row(&mut self, title: &str, hint: &str, control: Box<dyn Widget>, cw: f32) -> (Rectangle, f32) {
        self.last = format!("{title} {hint}").to_lowercase();
        self.last_title = title.to_string();
        // поиск: строку, которой нет в найденном, не собираем вовсе — раскладка текста подсказок на каждую клавишу и была
        // тормозом (неко, 15.12: «при поиске список ой как лагает»); push всё равно её отбросит
        // search: a row that isn't among the results isn't built at all; laying out every hint's text on every key was the lag
        // (neko, 15 Dec: "the list lags a lot while searching"); push throws it away anyway
        if let Some(q) = &self.query {
            if !search_match(&format!("{} {}", self.last, self.head_text), q) {
                return (Rectangle::new().width(1.0).height(1.0), 0.0);
            }
        }
        let s = sc();
        let (ft, fh) = (sz().title(), sz().hint());
        let (px, py) = ((20.0 * s).clamp(18.0, 26.0) * dk(), (14.0 * s).clamp(12.0, 18.0) * dk());
        let lw = (self.w - cw - 2.0 * px - 16.0).max(160.0);
        // название — до двух строк, пояснение — сколько нужно / the name up to two lines, the explanation as long as it needs
        let tl = crate::ui::para(title.to_string(), ft, self.th.text.c(), lw, 2);
        let mut h = match tl.height() { amane::Size::Fixed(v) => v, _ => ft * 1.3 };
        let mut left: Vec<Box<dyn Widget>> = vec![Box::new(tl)];
        if !hint.is_empty() {
            let hh = amane::Text::new(hint.to_string()).font(crate::theme::font()).size(crate::ui::fs(fh)).weight(crate::theme::base_weight()).wrap().height_in(lw);
            h += 3.0 + hh;
            left.push(Box::new(gap(1.0, 3.0)));
            left.push(Box::new(crate::kit::wrap_label(hint, fh, self.th.text_dim.c(), lw)));
        }
        let rh = (h + 2.0 * py).max(self.min_h).max(ctl() + 2.0 * py * 0.7);
        self.last_h = h;
        let top = self.top;
        let (ot, oc) = if top { self.top_off } else { (0.0, 0.0) };
        (Rectangle::new().width(self.w).height(rh)
            .padding(Padding { top: 0.0, right: px, bottom: 0.0, left: px })
            .child(Row::new(children![
                Rectangle::new().width(lw).height(rh).align_child(amane::Start, if top { amane::Align::Start } else { amane::Align::Center })
                    .padding(Padding { top: if top { py * 0.7 + (ctl() - ft * 1.3).max(0.0) / 2.0 + ot } else { 0.0 }, right: 0.0, bottom: 0.0, left: 0.0 })
                    .child(Column::new(left)),
                gap(Parent, 1.0),
                Rectangle::new().width(cw).height(rh).align_child(amane::End, if top { amane::Align::Start } else { amane::Align::Center })
                    .padding(Padding { top: if top { py * 0.7 + oc } else { 0.0 }, right: 0.0, bottom: 0.0, left: 0.0 })
                    .child(Row::new(vec![control])),
            ]).width(Parent)), rh)
    }

    pub(crate) fn push(&mut self, (r, h): (Rectangle, f32)) {
        if self.index.is_some() && self.cur_group.is_some() {
            let title = std::mem::take(&mut self.last_title);
            if let Some(g) = self.index.as_mut().and_then(|v| v.last_mut()) {
                g.rows += 1;
                if !title.is_empty() && !g.titles.contains(&title) {
                    g.titles.push(title);
                }
            }
            return;
        }
        if let Some(only) = &self.only {
            let keep = match &self.cur_group {
                None => self.keep_loose,
                Some(g) => only.contains(g),
            };
            if !keep {
                return;
            }
        }
        if let Some(q) = &self.query {
            if !search_match(&format!("{} {}", self.last, self.head_text), q) {
                return;
            }
            // найденное подписано «Страница › Группа» (как в настройках Android), без огромных заголовков разделов
            // what was found is captioned "Page › Group" (as in Android's settings), with no huge section headings
            if let Some(sec) = self.pending_section.take() {
                self.crumb = sec;
                if self.pending_group.is_none() {
                    let (c, glyph) = (self.crumb.clone(), self.glyph);
                    self.start_group(&c, glyph);
                }
            }
            if let Some((g, glyph)) = self.pending_group.take() {
                let name = if self.crumb.is_empty() { g } else { format!("{} › {g}", self.crumb) };
                self.start_group(&name, glyph);
            }
            self.found += 1;
            if self.first_group.is_none() && !self.cur_caption.is_empty() {
                self.first_group = Some(self.cur_caption.clone());
            }
            if self.first_title.is_none() && !self.last_title.is_empty() {
                self.first_title = Some(self.last_title.clone());
            }
        }
        // найденное по Enter — вспышкой, гаснет плавно / what Enter found flashes and fades out
        let r = if self.query.is_none() {
            let (r, hit) = flash(self.th, r, &self.last_title);
            if hit && self.flash_y.is_none() {
                // где окажется строка: собранное + строки текущей группы (+ подпись группы, если будет) / where the row lands
                let lead = if self.group.is_some() { 36.0 + if self.out.is_empty() { 0.0 } else { 28.0 } } else if self.out.is_empty() { 0.0 } else { 12.0 };
                self.flash_y = Some(self.out_h + lead + self.rows.iter().map(|(_, h)| h + crate::parts::TILE_GAP).sum::<f32>());
            }
            r
        } else {
            r
        };
        self.row_ids.push(crate::ui::id(format!("set-row-{}-{}", self.crumb, self.last)));
        self.rows.push((Box::new(r), h));
    }

    // своя строка (витрина): ищется по названию / a custom row (the showcase): found by its name
    pub(crate) fn custom(&mut self, title: &str, row: (Rectangle, f32)) {
        self.last = title.to_lowercase();
        self.last_title = title.to_string();
        self.push(row);
    }

    // подпись без управления / a caption with no control
    pub(crate) fn note(&mut self, title: &str, hint: &str) {
        let r = self.row(title, hint, Box::new(gap(1.0, 1.0)), 1.0);
        self.push(r);
    }

    // переключатель: щёлкается вся строка / a switch: the whole row clicks
    pub(crate) fn switch(&mut self, title: &str, hint: &str, key: &'static str, def: bool) {
        let on = self.th.b(key, def);
        self.switch_fn(title, hint, on, move || set_setting(key, json!(!on)));
    }

    pub(crate) fn switch_fn(&mut self, title: &str, hint: &str, on: bool, f: impl Fn() + 'static) {
        let id = crate::ui::id(format!("set-sw-{title}"));
        let (r, h) = self.row(title, hint, Box::new(crate::parts::switch(self.th, sz(), id, on)), 60.0 * crate::parts::switch_k(sz()) + 2.0);
        self.push((r.cursor(Pointer).on_click(move |_| f()), h));
    }

    // переключатель опции mango (1/0) / a mango option switch (1/0)
    pub(crate) fn mango_switch(&mut self, title: &str, hint: &str, key: &'static str, def: f64) {
        let on = mango_opt(key, def) != 0.0;
        self.switch_fn(title, hint, on, move || set_mango(key, if on { 0.0 } else { 1.0 }));
    }

    // − число + с произвольным видом значения / − number + with any display of the value
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stepper_fn(&mut self, title: &str, hint: &str, id: &str, v: f64, min: f64, max: f64, step: f64,
                  show: String, set: impl Fn(f64) + Clone + 'static) {
        // неко, 13.11: «слайдеры там, где их не хватает». Где шагов много (проценты, пиксели, скорости), «−/+» — это десятки
        // кликов, там ползунок; где счёт мелкий или нужна точная цифра (минуты, число страниц) — Row::count оставляет «−/+»
        // neko, 13 Nov: "sliders where they're lacking". Where steps are many (percents, pixels, speeds) "−/+" means dozens of
        // clicks, so a slider; where the count is small or an exact number matters (minutes, the page count) Row::count keeps "−/+"
        if !self.exact && (max - min) / step >= 8.0 {
            let (control, cw) = crate::parts::value_slider(self.th, sz(), v, min, max, step, show, set);
            let r = self.row(title, hint, Box::new(control), cw);
            self.push(r);
            return;
        }
        // «−», значение и «+» — одна сросшаяся группа, как кнопки плеера (parts::stepper) / "−", the value and "+" are one
        // grown-together group, like the player's buttons (parts::stepper)
        let round = |x: f64| (x / step).round() * step;
        let (s1, s2) = (set.clone(), set);
        let (lo, hi) = (round(v - step).max(min), round(v + step).min(max));
        let (control, cw) = crate::parts::stepper(self.th, self.hov, sz(),
            [crate::ui::id(format!("set-{id}-minus")), crate::ui::id(format!("set-{id}-plus"))], show,
            [v > min + 1e-9, v < max - 1e-9], [Box::new(move || s1(lo)), Box::new(move || s2(hi))]);
        let r = self.row(title, hint, Box::new(control), cw);
        self.push(r);
    }

    // число в settings.json / a number in settings.json
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stepper(&mut self, title: &str, hint: &str, key: &'static str, def: f64, min: f64, max: f64, step: f64, zero: &str, suffix: &str) {
        let v = self.th.n(key, def);
        let show = if v == 0.0 && !zero.is_empty() { zero.to_string() } else { format!("{}{suffix}", v as i64) };
        self.stepper_fn(title, hint, key, v, min, max, step, show, move |x| set_setting(key, json!(x as i64)));
    }

    // число «−/+» всегда, без ползунка: минуты, счёт / a number always as "−/+", no slider: minutes, counts
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn count(&mut self, title: &str, hint: &str, key: &'static str, def: f64, min: f64, max: f64, step: f64, zero: &str, suffix: &str) {
        self.exact = true;
        self.stepper(title, hint, key, def, min, max, step, zero, suffix);
        self.exact = false;
    }

    // число опции mango; scale — во сколько раз показанное больше настоящего (скорость −10…10 = −1…1)
    // a mango option number; scale: how much bigger the shown value is than the real one (speed −10…10 = −1…1)
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mango_stepper(&mut self, title: &str, hint: &str, key: &'static str, def: f64, min: f64, max: f64, step: f64, scale: f64, fmt: fn(f64) -> String) {
        let v = (mango_opt(key, def) * scale * 1000.0).round() / 1000.0;
        self.stepper_fn(title, hint, key, v, min, max, step, fmt(v), move |x| set_mango(key, x / scale));
    }

    // выбор одного из нескольких / pick one of several
    pub(crate) fn chips(&mut self, title: &str, hint: &str, key: &'static str, cur: &str, opts: &[(&str, &str)]) {
        let opts: Vec<(String, String)> = opts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        self.chips_fn(title, hint, key, cur, &opts, move |v| set_setting(key, json!(v)));
    }

    // несколько вариантов — рядом чипов; больше четырёх или не влезают — выпадающим списком (по Material 3: ряд из восьми
    // чипов — это уже меню) / a few options as a row of chips; more than four or not fitting: a dropdown (per Material 3, a
    // row of eight chips is already a menu)
    pub(crate) fn chips_fn(&mut self, title: &str, hint: &str, idk: &str, cur: &str, opts: &[(String, String)], f: impl Fn(String) + Clone + 'static) {
        let (c, fs) = (ctl(), 13.0);
        let widths: Vec<f32> = opts.iter().map(|(_, text)| text_width(text, fs) + 40.0).collect();
        let cw = widths.iter().sum::<f32>() + 8.0 * (opts.len().max(1) - 1) as f32;
        if opts.len() > 4 || cw > self.w * 0.5 {
            self.dropdown(title, hint, idk, cur, opts, f);
            return;
        }
        // связанная группа с «волной» выбора (parts::seg_button) / the Material preset: a connected group with
        // the picking "wave" (parts::seg_button)
        {
            let n = opts.len();
            let ws: Vec<f32> = opts.iter().map(|(_, text)| (text_width(text, fs) + 40.0).max(c * 1.6)).collect();
            let cw = ws.iter().sum::<f32>() + crate::parts::seg_gap(c) * (n.max(1) - 1) as f32;
            let mut cs: Vec<Box<dyn Widget>> = Vec::new();
            for (i, ((val, text), w)) in opts.iter().zip(ws).enumerate() {
                let side = if n == 1 { crate::parts::Side::Middle } else if i == 0 { crate::parts::Side::Left } else if i + 1 == n { crate::parts::Side::Right } else { crate::parts::Side::Middle };
                let id = crate::ui::id(format!("set-{idk}-{val}"));
                let (v, f) = (val.clone(), f.clone());
                cs.push(Box::new(crate::parts::seg_button(self.th, self.hov, id, text, fs, w, c, side, *val == cur, move || f(v.clone()))));
            }
            let r = self.row(title, hint, Box::new(Row::new(cs).gap(crate::parts::seg_gap(c))), cw);
            self.push(r);
        }
    }

    // выпадающий список — одна фигура (рисунок неко, 13.11): закрыт — тёмная таблетка с выбранным и стрелкой вниз; открыт — она
    // же светлеет, скругляется меньше и пружиной вырастает вниз в плитку со списком, стрелка смотрит вверх. Плитка строки растёт
    // вместе с ней, название встаёт к верху
    // a dropdown is one shape (neko's drawing, 13 Nov): closed, a dark pill with the chosen one and a down chevron; open, the same
    // pill lightens, rounds less and springs down into a tile with the list, the chevron points up. The row's tile grows with
    // it, the name moves to the top
    pub(crate) fn dropdown(&mut self, title: &str, hint: &str, idk: &str, cur: &str, opts: &[(String, String)], f: impl Fn(String) + Clone + 'static) {
        let (c, fs) = (ctl(), 13.0);
        let open = DROP.with(|d| d.borrow().as_deref() == Some(idk));
        let k = crate::motion::morph(crate::ui::id(format!("set-dd-open-{idk}")), open).max(0.0);
        let kk = k.min(1.0);
        // текущего нет среди вариантов (например, набор вида после ручных правок) — прочерк, а не пустое поле / the current one isn't
        // among the options (say, the look preset after manual changes): a dash, not an empty field
        let shown = opts.iter().find(|(v, _)| v == cur).map(|(_, t)| t.clone())
            .unwrap_or_else(|| if cur.is_empty() { "—".to_string() } else { cur.to_string() });
        let widest = opts.iter().map(|(_, t)| text_width(t, fs)).fold(0.0f32, f32::max).max(text_width(cur, fs));
        // жирный шрифт открытого заголовка шире — запас, чтобы не резалось / the open header's bold is wider: room so it isn't cut
        let fw = self.drop_w.unwrap_or_else(|| (widest * 1.08 + 80.0).clamp(c * 4.5, (self.w * 0.45).max(c * 4.5)));
        let centre = self.drop_w.is_some();
        let fid = crate::ui::id(format!("set-dd-{idk}"));
        let key = idk.to_string();
        let th = self.th;
        let dark = if self.hov.is(fid) && !open { th.tonal_hi() } else { th.card_hi.c() };
        // раскрытый — едва тронутый акцентом, а не светлая плитка (неко: «фон слишком светлый») / open: barely touched by the
        // accent rather than a light tile (neko: "the background is too light")
        let fill = crate::parts::mix_color(dark, crate::parts::mix_color(th.card_hi.c(), th.accent.c(), 0.12), kk);
        let ink = crate::parts::mix_color(th.text.c(), th.accent.c(), kk);
        let head = Rectangle::new().width(fw).height(c)
            .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 18.0 }).align_child(amane::Start, Center).cursor(Pointer)
            .on_hover(move |inside| Hover::set(fid, inside))
            .on_click(move |_| {
                DROP.with(|d| {
                    let mut d = d.borrow_mut();
                    *d = if d.as_deref() == Some(key.as_str()) { None } else { Some(key.clone()) };
                });
                amane::request_frame();
            })
            .child(Row::new(children![
                // подпись — своей шириной: «растяжимая» подпись рядом с растяжимым промежутком делила с ним место пополам и
                // резалась («без фо…») / the caption at its own width: a stretchy caption next to a stretchy gap split the room
                // with it in half and got cut ("без фо…")
                Rectangle::new().width(fw - 32.0 - c * 0.34 - 8.0).height(c).align_child(if centre { amane::Align::from(Center) } else { amane::Align::from(amane::Start) }, Center)
                    .child(label(shown, fs, ink).weight(if kk > 0.5 { amane::Weight::Bold } else { crate::theme::base_weight() }).elide()),
                gap(8.0, 1.0),
                icon(if kk > 0.5 { "chevron_up" } else { "chevron_down" }, c * 0.34, th.accent.c()),
            ]).align(Center).width(Parent));
        let lh = opts.len() as f32 * (c + 2.0) + 6.0;
        let fh = c + lh * k;
        let mut col: Vec<Box<dyn Widget>> = vec![Box::new(head)];
        if kk > 0.01 {
            let mut items: Vec<Box<dyn Widget>> = Vec::new();
            for (val, text) in opts {
                let on = *val == cur;
                let id = crate::ui::id(format!("set-dd-{idk}-{val}"));
                let (v, f) = (val.clone(), f.clone());
                items.push(Box::new(Rectangle::new().width(Parent).height(c).radius(crate::parts::joint(c / 2.0 - 4.0))
                    .fill(if on { th.accent.c() } else if self.hov.is(id) { th.tonal_hi() } else { Color::TRANSPARENT })
                    .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center).cursor(Pointer)
                    .on_hover(move |inside| Hover::set(id, inside))
                    .on_click(move |_| {
                        f(v.clone());
                        close_drop();
                    })
                    .child(Row::new(children![
                        label(text.clone(), fs, if on { th.on_accent.c() } else { th.text.c() }).weight(if on { amane::Weight::Bold } else { crate::theme::base_weight() }).elide(),
                        gap(Parent, 1.0),
                        icon(if on { "check" } else { "" }, c * 0.32, th.on_accent.c()),
                    ]).align(Center).width(Parent))));
            }
            col.push(Box::new(Rectangle::new().width(fw).height(lh).padding(Padding { top: 0.0, right: 4.0, bottom: 6.0, left: 4.0 })
                .child(Column::new(items).gap(2.0).width(Parent))));
        }
        let r0 = c / 2.0;
        let field = Rectangle::new().width(fw).height(fh).radius(crate::parts::joint(r0 + (c * 0.4 - r0) * kk)).fill(fill).clip()
            .child(Column::new(col).width(Parent));
        if kk <= 0.01 {
            let r = self.row(title, hint, Box::new(crate::motion::pressable(field, fid)), fw);
            self.push(r);
            return;
        }
        // раскрыт: строка не ниже фигуры; поле и название остаются ровно там, где стояли у закрытого (неко: «выпадающие списки не
        // растут из кнопки, центр смещён») — сдвиги считаются от закрытой строки / open: the row is no shorter than the shape; the
        // field and the name stay exactly where they were when closed (neko: "dropdowns don't grow from the button, the centre is
        // off"): the shifts come from the closed row
        let py = (14.0 * sc()).clamp(12.0, 18.0) * dk();
        let ft = sz().title();
        let (_, rh0) = self.row(title, hint, Box::new(gap(1.0, 1.0)), fw);
        let h0 = self.last_h;
        let oc = ((rh0 - c) / 2.0 - py * 0.7).max(0.0);
        let ot = ((rh0 - h0) / 2.0 - py * 0.7 - (c - ft * 1.3).max(0.0) / 2.0).max(0.0);
        let (min_h, top, off) = (self.min_h, self.top, self.top_off);
        self.min_h = min_h.max(fh + 2.0 * py * 0.7 + oc).max(rh0);
        self.top = true;
        self.top_off = (ot, oc);
        let r = self.row(title, hint, Box::new(field), fw);
        self.min_h = min_h;
        self.top = top;
        self.top_off = off;
        self.push(r);
    }

    // текстовое поле: Enter или галочка — сохранить / a text field: Enter or the check button saves
    pub(crate) fn input(&mut self, title: &str, hint: &str, key: &'static str, id: &'static str, placeholder: &str) {
        let cur = self.th.s(key);
        self.input_fn(title, hint, id, &cur, placeholder, move |v| set_setting(key, json!(v)));
    }

    // поле из нескольких строк (заголовки подписки): Enter — новая строка, Ctrl+Enter или галочка — сохранить
    // a field of several lines (a subscription's headers): Enter breaks the line, Ctrl+Enter or the check button saves
    pub(crate) fn textarea_fn(&mut self, title: &str, hint: &str, id: &'static str, cur: &str, placeholder: &str, save: impl Fn(String) + Clone + 'static) {
        FILLED.with(|f| {
            if f.borrow_mut().insert(id) {
                TextInput::set_text(id, cur);
            }
        });
        // строки сравниваются без пробелов по краям и пустых — как их сохранит vpn / lines are compared as vpn will store them
        let changed = tidy_lines(&TextInput::text(id)) != tidy_lines(cur);
        let s1 = save.clone();
        let c = ctl();
        let fw = (self.w * 0.5).clamp(260.0, 460.0).min(self.w * 0.46);
        let inp = TextInput::new(id).size(crate::ui::fs(13.0)).width(fw - 20.0).multiline().rows(3);
        let ih = match inp.height() { amane::Size::Fixed(v) => v, _ => c };
        let fh = (ih + 16.0).max(c);
        let field = Rectangle::new().width(fw).height(fh).radius((c * 0.32).round()).fill(self.th.card_hi.c())
            .border(1.0, if changed { self.th.accent.c() } else { Color::TRANSPARENT })
            .padding(Padding { top: 8.0, right: 10.0, bottom: 8.0, left: 10.0 }).align_child(amane::Start, amane::Align::Start)
            .child(inp.color(self.th.text.c()).placeholder(placeholder.to_string())
                .on_submit(move |v| s1(tidy_lines(&v))));
        let ok_id = crate::ui::id(format!("{id}-ok"));
        let ok = Rectangle::new().width(c).height(c).radius((c * 0.3).round())
            .fill(if changed { self.th.accent.c() } else if self.hov.is(ok_id) { self.th.tonal_hi() } else { self.th.tonal() })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(ok_id, inside))
            .on_click(move |_| save(tidy_lines(&TextInput::text(id))))
            .child(icon("check", c * 0.36, if changed { self.th.on_accent.c() } else { self.th.accent.c() }));
        // галочка — у верхнего края, а не посередине высокого поля / the check sits at the top edge, not in the middle of a tall field
        let ok_col = Rectangle::new().width(c).height(fh).align_child(Center, amane::Align::Start).child(ok);
        let py = (14.0 * sc()).clamp(12.0, 18.0) * dk();
        let (min_h, top, off) = (self.min_h, self.top, self.top_off);
        self.min_h = min_h.max(fh + 2.0 * py * 0.7);
        self.top = true;
        self.top_off = (0.0, 0.0);
        let r = self.row(title, hint, Box::new(Row::new(children![field, ok_col]).gap(8.0)), fw + c + 8.0);
        self.min_h = min_h;
        self.top = top;
        self.top_off = off;
        self.push(r);
    }

    pub(crate) fn input_fn(&mut self, title: &str, hint: &str, id: &'static str, cur: &str, placeholder: &str, save: impl Fn(String) + Clone + 'static) {
        FILLED.with(|f| {
            if f.borrow_mut().insert(id) {
                TextInput::set_text(id, cur);
            }
        });
        let changed = TextInput::text(id) != cur;
        let s1 = save.clone();
        let c = ctl();
        // поле растёт вместе с текстом — длинный путь или имя шрифта видно целиком (ui::grow_input) / the field grows with its
        // text, so a long path or font name is fully visible (ui::grow_input)
        // в узкой панели (настройки группы VPN) поле не шире половины строки, иначе галочка уезжает за край
        // in a narrow panel (the VPN group settings) the field is at most half the row, or the tick slides off the edge
        let min = ((240.0 * sc()).clamp(220.0, 320.0)).max(text_width(placeholder, crate::ui::fs(13.0)) + 36.0).min(self.w * 0.46);
        let max = (self.w * 0.62).max(min).min(self.w - 230.0).max(min);
        let (inp, iw) = crate::ui::grow_input(id, 13.0, min - 20.0, max - 20.0);
        let fw = iw + 20.0;
        let field = Rectangle::new().width(fw).height(c).radius((c * 0.32).round()).fill(self.th.card_hi.c())
            .border(1.0, if changed { self.th.accent.c() } else { Color::TRANSPARENT })
            .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).align_child(amane::Start, Center)
            .child(inp.color(self.th.text.c()).placeholder(placeholder.to_string())
                .on_submit(move |v| s1(v.trim().to_string())));
        let ok_id = crate::ui::id(format!("{id}-ok"));
        let ok = Rectangle::new().width(c).height(c).radius((c * 0.3).round())
            .fill(if changed { self.th.accent.c() } else if self.hov.is(ok_id) { self.th.tonal_hi() } else { self.th.tonal() })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(ok_id, inside))
            .on_click(move |_| save(TextInput::text(id).trim().to_string()))
            .child(icon("check", c * 0.36, if changed { self.th.on_accent.c() } else { self.th.accent.c() }));
        let r = self.row(title, hint, Box::new(Row::new(children![field, ok]).gap(8.0)), fw + c + 8.0);
        self.push(r);
    }

    pub(crate) fn button(&mut self, title: &str, hint: &str, id: &'static str, glyph: &str, text: &str, f: impl Fn() + 'static) {
        let (b, bw) = crate::parts::tonal_btn(self.th, self.hov, sz(), id, glyph, text, f);
        let r = self.row(title, hint, Box::new(b), bw);
        self.push(r);
    }
}

fn pct(v: f64) -> String {
    format!("{}%", v as i64)
}
fn signed(v: f64) -> String {
    if v > 0.0 { format!("+{}", v as i64) } else { format!("{}", v as i64) }
}
fn times(v: f64) -> String {
    format!("×{:.1}", v / 10.0)
}
fn ms(v: f64) -> String {
    format!("{} {}", v as i64, t("мс"))
}
fn per_s(v: f64) -> String {
    format!("{}/{}", v as i64, t("с"))
}
fn secs(v: f64) -> String {
    if v == 0.0 { t("никогда").to_string() } else { format!("{} {}", v as i64, t("с")) }
}

// ─── разделы / sections ───

fn section(r: &mut Rows, sec: Section) {
    let th = r.th;
    match sec {
        Section::Showcase => {
            // витрина: каждая группа — одна карточка с сеткой превью (src/showcase.rs) / the showcase: each group is one card
            // with a grid of previews (src/showcase.rs)
            for (head, glyph, card) in crate::showcase::groups(th, r.hov, r.w) {
                r.head(head, glyph);
                r.custom(head, card);
            }
        }
        Section::Look => {
            r.head(t("цвета и обои"), "palette");
            let wall = crate::palette::wallpaper();
            let wname = std::path::Path::new(&wall).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            r.button(t("Обои"), if wname.is_empty() { t("не выбраны") } else { &wname }, "set-wall", "wallpaper", t("выбрать…"), crate::picker::toggle);
            // живые обои (видео): сам плеер — mpvpaper (videowall.rs) / live wallpaper (video): the player is mpvpaper (videowall.rs)
            r.switch(t("Живые обои"), t("видео (mp4, webm, mkv…) играет само, без звука и по кругу; нужен mpvpaper. Выключишь — неподвижный кадр"), "liveWall", true);
            if th.b("liveWall", true) {
                let lp = { let v = th.s("liveWallPause"); if v == "fullscreen" || v == "never" { v } else { String::from("windows") } };
                r.chips(t("Пауза живых обоев"), t("на блокировке — всегда; «есть окна» бережёт батарею: стол под окнами почти не виден"),
                    "liveWallPause", &lp, &[("windows", t("есть окна")), ("fullscreen", t("полный экран")), ("never", t("никогда"))]);
            }
            // превью видеообоев в выборе обоев: лёгкое или полное (videowall.rs) / video wallpaper previews in the picker: light
            // or full (videowall.rs)
            let wp = if th.s("wallPreview") == "full" { String::from("full") } else { String::from("light") };
            r.chips(t("Превью живых обоев"), t("в выборе обоев: «лёгкое» — движется выбранная, 5 секунд; «полное» — все плитки, всё видео до минуты и чётче, но грузит процессор, пока выбор открыт"),
                "wallPreview", &wp, &[("light", t("лёгкое")), ("full", t("полное"))]);
            if let Some(why) = crate::videowall::problem() {
                r.note(t("Видео не играет"), t(why));
            }
            let mode = crate::palette::accent_mode();
            let opts: Vec<(String, String)> = vec![("adaptive".into(), t("от обоев").into()), ("mono".into(), t("монохром").into())];
            r.chips_fn(t("Цвета"), t("от обоев — подстраивается под обои, монохром — без цвета"), "accent", &mode, &opts,
                       |v| crate::palette::set_accent(&v));
            let mode_t = { let x = th.s("themeMode"); if x == "light" || x == "amoled" { x } else { String::from("dark") } };
            r.chips(t("Тема"), t("светлая — белые плашки на сероватой рамке, акцент темнее; амолед — фоны чисто чёрные, на OLED-экране пиксели просто гаснут"), "themeMode", &mode_t,
                &[("dark", t("тёмная")), ("amoled", t("амолед")), ("light", t("светлая"))]);
            r.switch(t("Общее размытие"), t("одно на всё, что умеет: окошки панели и уведомления (у рамки однотонные, дальше — полупрозрачные), виджеты стола"), "glass", false);
            r.switch(t("Тема для kitty"), t("терминал в цветах шелла: свой файл prismshell.conf и одна строка include в kitty.conf; открытые kitty перекрашиваются сами"), "kittyTheme", true);
            r.switch(t("Шрифт шелла в kitty"), t("Prismspace Type с чуть большим межстрочным — значки приглашения fish берутся из него"), "kittyFont", true);
            r.switch(t("Тема приложений"), t("GTK и Qt в цветах палитры, светлая или тёмная — следом за шеллом; GTK- и Qt-программы перекрасятся при следующем запуске (Qt — через qt6ct, шелл подключает его сам)"), "appTheme", true);
            r.switch(t("Тема для fish"), t("подсветка команд и приглашение «таблетками» в цветах шелла; своё приглашение без строки prismshell-prompt шелл не трогает"), "fishTheme", true);
            if mode == "adaptive" {
                let scheme = { let x = th.s("scheme"); if x.is_empty() { String::from("tonal") } else { x } };
                r.chips(t("Схема цветов из обоев"), t("как у Material You: насколько ярко и чем окрашены фоны"), "scheme", &scheme,
                    &[("tonal", t("тональная")), ("neutral", t("нейтральная")), ("vibrant", t("яркая")), ("expressive", t("выразительная")),
                      ("fidelity", t("точная")), ("content", t("по обоям")), ("rainbow", t("радуга")), ("fruit", t("фруктовая"))]);
                seed_row(r);
            }
            // папки и файлы nyacoins в цвета палитры — только если тема установлена (src/nyacoins.rs) / nyacoins folders and
            // files in the palette's colours, only when the theme is installed (src/nyacoins.rs)
            if crate::nyacoins::installed() {
                let on = th.b("nyacoinsFolders", true);
                r.switch_fn(t("nyacoins в цвета палитры"), crate::l10n::v("папки и файлы в файловом менеджере идут за обоями, как панель",
                    "папки и файлы в файловом менеджере идут за обоями, как панель. серый Zafiro подождёт."), on, move || {
                    set_setting("nyacoinsFolders", json!(!on));
                    if on { crate::nyacoins::reset() } else { crate::nyacoins::start() }
                });
            }
            r.head(t("форма"), "palette");
            // формы значков в меню приложений (src/iconshape.rs) / icon shapes in the app menu (src/iconshape.rs)
            let shape = { let x = th.s("iconShape"); if x.is_empty() { String::from("none") } else { x } };
            let opts: Vec<(&str, &str)> = crate::iconshape::CHOICES.iter().map(|(k, v)| (*k, t(v))).collect();
            r.chips(t("Форма значков"), t("подложка под значками в меню приложений, как темы значков на Pixel"), "iconShape", &shape, &opts);
            r.switch(t("Значки в цвет акцента"), t("как тематические значки Android: рисунок значка в тонах акцента, светлое светлым, тёмное тёмным"), "iconTint", false);
            r.switch(t("Подписи под значками"), t("в меню приложений, папках и у виджетов приложений; переключаются и кейбиндом «Подписи приложений»"), "appLabels", true);
            r.switch(t("Разделители в меню"), t("тонкие линии между пунктами меню по правой кнопке"), "menuDividers", true);
            r.count(t("Скругление окон"), t("углы самих окон (mango)"), "windowRadius", 20.0, 0.0, 30.0, 1.0, "", " px");
            // новый виджет стола берёт вид предыдущего (патч 63); живёт в «форме»: одиночная группа висела сверху раздела
            // a new desktop widget takes the previous one's look (patch 63); lives under "shape": a one-row group hung at the top
            r.switch(t("Новый виджет — как предыдущий"), t("фон, прозрачность, «гаснуть под окнами» и настройки вида (не текст, файлы и команды) переходят на новый виджет сами; удобно, когда все виджеты в одном стиле"), "widgetInherit", true);
            // своё скругление у активного окна: опция патча mango 0.19 (prism_radius_focused), со старым mango её нет
            // the focused window's own rounding: a mango 0.19 patch option (prism_radius_focused), the old mango doesn't have it
            if crate::mangodialect::installed().prism {
                r.switch(t("Своё скругление у активного окна"), t("окно в фокусе скругляется иначе, чем остальные; меняется плавно вместе с рамкой"), "windowRadiusOwn", false);
                if th.b("windowRadiusOwn", false) {
                    r.count(t("Скругление активного окна"), t("углы окна в фокусе"), "windowRadiusFocused", 10.0, 0.0, 30.0, 1.0, "", " px");
                }
            }
            r.switch(t("Равное скругление"), t("окна, рамка, панели, карточки и кнопки — одним радиусом, как у окон; 0 — все углы прямые. у настроек и музыки — своё семейство"), "radiusFollow", true);
            // свой радиус рамки — только без равного скругления / the frame's own radius only without equal rounding
            if !th.b("radiusFollow", true) {
                r.count(t("Скругление рамки экрана"), t("внутренние углы рамки вокруг окон"), "frameRadius", 24.0, 0.0, 48.0, 2.0, "", " px");
            }
            r.head(t("прозрачность и размытие"), "eye");
            r.stepper(t("Непрозрачность активного окна"), t("100% — совсем непрозрачное; игры и видео всегда непрозрачные"), "winOpacity", 90.0, 30.0, 100.0, 5.0, "", "%");
            r.stepper(t("Непрозрачность остальных окон"), crate::l10n::v("окна не в фокусе", "окна не в фокусе. чем прозрачнее, тем легче понять, где ты."), "winOpacityInactive", 90.0, 30.0, 100.0, 5.0, "", "%");
            let lvl = th.n("blurStrength", 4.0).clamp(0.0, 10.0);
            let bpx = crate::mangocfg::blur_px(lvl as usize);
            // точность важна: каждая ступень заметно меняет картинку, неко — «−/+» / precision matters: every level visibly
            // changes the picture, neko: "−/+"
            r.exact = true;
            r.stepper_fn(t("Сила размытия"), t("за окнами и панелями; справа — примерно на сколько пикселей растекается каждая точка"),
                "blurStrength", lvl, 0.0, 10.0, 1.0, if lvl == 0.0 { t("выкл").to_string() } else { format!("{} · {bpx}px", lvl as i64) },
                |x| set_setting("blurStrength", json!(x as i64)));
            r.exact = false;
            r.switch(t("Настоящая прозрачность"), crate::l10n::v("за окнами видно размытые окна, а не только обои; тяжелее для видеокарты", "за окнами видно размытые окна, а не только обои. видеокарта это почувствует."), "realBlur", false);
            r.head(t("курсор"), "hand_pointer");
            let themes = CURSORS.with(|c| c.borrow_mut().get_or_insert_with(cursor_themes).clone());
            // не выбрана — значит своя, Nya / none chosen means our own, Nya
            let cur = crate::cursor::chosen(&th.s("cursorTheme"));
            if themes.is_empty() {
                r.note(crate::l10n::v("Темы курсора не найдены", "тем курсора нет. только стандартная стрелка."), t("положи тему в ~/.local/share/icons (папка с подпапкой cursors)"));
            } else {
                let opts: Vec<(String, String)> = themes.iter().map(|x| (x.clone(), x.clone())).collect();
                r.chips_fn(t("Тема курсора"), t("везде: на столе, в программах GTK и KDE"), "cursorTheme", &cur, &opts,
                           |v| set_setting("cursorTheme", json!(v)));
            }
            r.count(t("Размер курсора"), crate::l10n::v("везде: на столе и в программах", "везде: на столе и в программах. на большом экране мелкий не найдёшь."), "cursorSize", 24.0, 16.0, 64.0, 4.0, "", " px");

            // ── рабочий стол: частицы и визуализатор / the desktop: particles and the visualiser ──
            // носители по функции (музыка — кассета); выключено — плоская обложка / carriers by function (music is a cassette); off is a flat cover
            // движение: одна настройка на весь шелл / motion: one setting for the whole shell
            r.head(t("движение"), "sparkle");
            r.stepper(t("Скорость анимаций"), crate::l10n::v("100% — как задумано; меньше — плавнее, больше — шустрее",
                "100% — как задумано. 200% — для тех, кому некогда."), "motionSpeed", 100.0, 50.0, 200.0, 10.0, "", "%");
            r.switch(t("Меньше движения"), crate::l10n::v("без полётов, пружин и раскрытий — только короткие проявления",
                "без полётов, пружин и раскрытий — только короткие проявления. голова не закружится."), "reduceMotion", false);
            r.switch(t("Вращение"), t("цветок дня, индикатор загрузки; выключено — они стоят на месте"), "spinAnimations", true);
            r.switch(t("Блеск при открытии приложения"), t("вспышка из середины значка, когда запускаешь приложение из меню"), "launchSparkle", true);
            r.switch(t("Отзывчивые кнопки"), t("кнопка чуть подрастает под указателем и приседает от нажатия; маленькая — заметно, большая карточка — едва"), "uiFeel", true);
            // цветок дня на виджете даты медленно крутится (deco::spin); при «Меньше движения» стоит и так
            // the day's flower on the date widget turns slowly (deco::spin); with "Less motion" it stands still anyway
            r.switch(t("Цветок дня крутится"), crate::l10n::v("оборот за 15 секунд; пока на странице окна — стоит",
                "оборот за 15 секунд: видно, что живое, но не мельтешит. пока на странице окна — стоит."), "flowerSpin", true);
            r.head(t("частицы"), "sparkle");
            r.grows();
            let kind = crate::particles::kind_name();
            // частицы — только снег (неко, 15.12) / the particles are snow only (neko, 15 Dec)
            let on = kind != "off";
            r.switch_fn(t("Снег на столе"), t("снежинки летят поверх обоев; пока на странице есть окна или игра на весь экран — замирают"),
                       on, move || crate::particles::set_kind(if on { "off" } else { "snow" }));
            if kind != "off" {
                r.stepper(t("Количество частиц"), t("100% — как задумано, плотность подстраивается под размер экрана"), "partCount", 100.0, 25.0, 400.0, 25.0, "", "%");
                r.stepper(t("Размер частиц"), t("средний размер одной частицы"), "partSize", 13.0, 4.0, 40.0, 1.0, "", " px");
                r.stepper(t("Разброс размеров"), t("0 — все одного размера; 100% — от крошечных до вдвое больших"), "partSizeVar", 45.0, 0.0, 100.0, 5.0, "", "%");
                r.stepper(t("Прозрачность частиц"), t("насколько частицы видны; у каждой своя — чуть больше или меньше"), "partOpacity", 22.0, 5.0, 100.0, 5.0, "", "%");
                r.stepper(t("Скорость падения"), crate::l10n::v("100% — как задумано", "100% — как задумано. 400% — метель."), "partSpeed", 100.0, 10.0, 400.0, 10.0, "", "%");
                r.stepper(t("Скорость вращения"), t("0 — не вращаются"), "partSpin", 100.0, 0.0, 400.0, 10.0, t("нет"), "%");
                r.stepper(t("Покачивание"), t("насколько частицы сносит в стороны; 0 — падают прямо"), "partSway", 100.0, 0.0, 300.0, 10.0, t("нет"), "%");
                let col = { let c = th.s("partColor"); if c.is_empty() { String::from("auto") } else { c } };
                r.chips(t("Цвет частиц"), t("«сам» — акцент, а снег — цветом текста"), "partColor", &col,
                        &[("auto", t("сам")), ("accent", t("акцент")), ("accent2", t("второй акцент")), ("text", t("текст")), ("mix", t("смесь"))]);
                // поверх окон — только когда частицы рисует сам mango (патч 0.19) / over the windows: only when mango draws them
                let over = crate::mangodialect::installed().particles && th.b("partOverWindows", false);
                if crate::mangodialect::installed().particles {
                    r.switch(t("Частицы поверх окон"), t("падают над окнами, под панелью; щелчки проходят насквозь; в полноэкранном прячутся"), "partOverWindows", false);
                }
                if !over {
                    r.switch(t("Пауза, когда есть окна"), crate::l10n::v("пока на странице открыты окна, частицы замирают; выключи, если окна полупрозрачные — тогда частицы видны сквозь размытие",
                        "пока на странице открыты окна, частицы замирают. с полупрозрачными окнами выключи — будут видны сквозь размытие."), "partPauseWindows", true);
                }
            }
            r.head(t("визуализатор"), "music");
            r.grows();
            r.switch(t("Визуализатор звука"), t("волна над обоями, под окнами; частоты считает cava (pacman -S cava)"), "visualizer", false);
            if th.b("visualizer", false) {
                let style = { let v = th.s("vizStyle"); if v.is_empty() { String::from("wave") } else { v } };
                r.chips(t("Вид"), t("волна — плавная кривая, столбики — как в старых плеерах"), "vizStyle", &style, &[("wave", t("волна")), ("bars", t("столбики"))]);
                let place = { let v = th.s("vizPlace"); if v.is_empty() { String::from("bottom") } else { v } };
                r.chips(t("Где"), t("у нижней панели, у верхнего края или с обеих сторон"), "vizPlace", &place, &[("bottom", t("снизу")), ("top", t("сверху")), ("both", t("сверху и снизу"))]);
                r.stepper(t("Высота"), t("сколько места волна может занять на самом громком месте"), "vizHeight", 140.0, 40.0, 400.0, 10.0, "", " px");
                r.stepper(t("Непрозрачность"), t("100% — сплошная; меньше — сквозь неё видно обои"), "vizOpacity", 60.0, 10.0, 100.0, 5.0, "", "%");
                r.switch(t("Молчит, когда есть окна"), t("пока на странице открыты окна, визуализатор не рисуется; с полупрозрачными окнами оставь выключенным — он виден сквозь них"), "vizPauseWindows", false);
            }
        }
        Section::Text => {
            r.head(t("язык"), "description");
            let lang = if th.lang == "en" { "en" } else { "ru" };
            r.chips(t("Язык шелла"), t("меняется сразу, без перезапуска"), "lang", lang, &[("ru", "Русский"), ("en", "English")]);
            // регион (неко, 15.11: сверка с KDE — форматы и единицы) / the region (neko, 15 Nov: compared with KDE, formats and units)
            r.head(t("регион"), "public");
            let ws = { let v = th.s("weekStart"); if v.is_empty() { String::from("mon") } else { v } };
            r.chips(t("Неделя начинается"), t("в календаре борда"), "weekStart", &ws, &[("mon", t("с понедельника")), ("sun", t("с воскресенья"))]);
            let tu = { let v = th.s("tempUnit"); if v.is_empty() { String::from("c") } else { v } };
            r.chips(t("Температура"), t("погода везде: панель, борд, стол, блокировка"), "tempUnit", &tu, &[("c", "°C"), ("f", "°F")]);
            let wu = { let v = th.s("windUnit"); if v.is_empty() { String::from("ms") } else { v } };
            r.chips(t("Скорость ветра"), "", "windUnit", &wu, &[("ms", t("м/с")), ("kmh", t("км/ч"))]);
            // шрифт один — свой PrismFont (неко, 14.12: «удалим возможность смены шрифта… нужно стать эгоистами, но в меру»);
            // остаются размер текста и интерфейса / the font is one, our PrismFont (neko, 14 Dec); the text and interface size stay
            r.head(t("текст"), "description");
            let size = { let v = th.s("textSize"); if v == "compact" || v == "large" { v } else { String::from("normal") } };
            r.chips(t("Размер текста"), crate::l10n::v("обычный — спокойно читается с метра; компактный — как было раньше, влезает больше",
                "обычный — спокойно читается с метра; компактный — как было раньше, влезает больше, но глазам тяжелее."),
                "textSize", &size, &[("compact", t("компактный")), ("normal", t("обычный")), ("large", t("крупный"))]);
            r.stepper(t("Размер интерфейса"), t("всё разом — кнопки, текст, значки: в настройках, менеджерах и мини-менеджерах; 100% — как задумано"),
                "uiScale", 100.0, 75.0, 160.0, 5.0, "", "%");
            r.head(t("ты"), "pets");
            r.input(t("Как тебя называть"), t("в приветствии, на блокировке и в меню питания; пусто — имя пользователя системы"),
                "userName", "set-userName", &crate::theme::user_name());
            let addr = { let a = th.s("address"); if a.is_empty() { String::from("n") } else { a } };
            r.chips(t("Обращаться ко мне"), t("в репликах шелла: «ты что-то перепутал{а}»"), "address", &addr,
                &[("m", t("он")), ("f", t("она")), ("n", t("не указано"))]);
            r.head(t("голос"), "chat");
            let style = if crate::l10n::voice() { "playful" } else { "strict" };
            r.chips(t("Стиль подписей"),
                crate::l10n::v("строгий — только факт: что случилось и что делать", "игривый — пустые места, ошибки и подтверждения говорят с тобой; строгий — только факт"),
                "voiceStyle", style, &[("playful", t("игривый")), ("strict", t("строгий"))]);
        }
        Section::Menu => {
            // своя зона меню приложений в настройках (неко); сюда ведёт ПКМ по пустому месту меню → «настроить меню…»
            // the app menu's own zone in the settings (neko); a right click on the menu's empty space → "set up the menu…" leads here
            r.head(t("группы"), "apps");
            let hidden = crate::launcher::hidden_cats();
            for (key, title, _) in crate::launcher::cat_list() {
                let on = !hidden.iter().any(|h| h == key);
                let hid = hidden.clone();
                r.switch_fn(t(title), "", on, move || {
                    let mut v = hid.clone();
                    if on { v.push(key.to_string()) } else { v.retain(|h| h != key) }
                    set_setting("menuHiddenCats", json!(v));
                });
            }
            r.head(t("папки"), "folder");
            r.input(t("Название зоны разгрузки"), t("зона под раскрытой папкой: перенеси в неё значок, чтобы убрать из папки, нажми — чтобы выйти из папки; пусто — «Разгрузка»"),
                "offloadName", "set-offloadName", t("Разгрузка"));
        }
        Section::Bar => {
            r.head(t("панель"), "apps");
            r.count(t("Высота панели"), t("кнопки и значки растут вместе с панелью; мини-менеджеры над ней — тоже, если не выключить ниже"), "barHeight", 60.0, 40.0, 80.0, 2.0, "", " px");
            let wm = { let x = th.s("wideMode"); if x == "on" || x == "off" { x } else { String::from("auto") } };
            r.chips(t("Широкий экран"), t("панель — отростком по центру, а не во всю ширину: меню и лоток рядом с рабочей областью; «сам» — на экранах шире 2:1"),
                "wideMode", &wm, &[("auto", t("сам")), ("on", t("всегда")), ("off", t("никогда"))]);
            r.stepper(t("Ширина панели на широком экране"), t("доля ширины экрана; не уже 1100 px"), "wideBarWidth", 50.0, 30.0, 90.0, 5.0, "", "%");
            r.switch(t("Мини-менеджеры растут с панелью"), t("при 60 px — обычный размер; выше панель — крупнее текст, кнопки, ширина и высота менеджеров"), "popupFollowBar", true);
            let load = { let v = th.s("barLoad"); if v == "busy" || v == "off" { v } else { String::from("always") } };
            r.chips(t("Нагрузка на панели"), t("по делу — цифры появляются, только когда компьютер напрягается; в остальное время — значок монитора"),
                "barLoad", &load, &[("busy", t("по делу")), ("always", t("всегда")), ("off", t("нет"))]);
            // фигуры страниц: разные (по убыванию углов) или одна на всех (неко) / the pages' shapes: varied (by falling corner
            // count) or one for all (neko)
            let pm = { let v = th.s("pageShape"); if v.is_empty() { String::from("vary") } else { v } };
            let opts: Vec<(&str, &str)> = crate::iconshape::PAGE_CHOICES.iter().map(|(k, v)| (*k, t(v))).collect();
            r.chips(t("Фигуры страниц"), t("фигура видна у текущей страницы и у страниц с окнами, у остальных — точка"),
                "pageShape", &pm, &opts);
            r.switch(t("Превью окон на панели"), t("курсор задержался на значке — над ним миниатюры окон программы; снимаются только видимые окна, для остальных — последний снимок"), "taskPeek", true);
            r.switch(t("Проценты в батарее"), t("заряд числом внутри значка батареи; без него — только уровень заливкой"), "barBatteryPercent", true);
            r.switch(t("Скорость сети"), t("сколько сейчас качается и отдаётся — двумя строчками у значка сети, как на Android; считается по счётчикам ядра раз в секунду"), "barNetSpeed", false);
            r.input(t("Значок меню приложений"), t("имя значка (settings, pets, apps…) или путь к своей картинке; пусто — шестерёнка"),
                "launcherIcon", "set-launcherIcon", "settings");
            order_editor(r, t("Значки справа и их порядок"), t("глаз — показать или спрятать; тяни строку, чтобы переставить (сверху вниз = слева направо)"),
                "trayOrder", Some("trayHidden"), &TRAY_KEYS, tray_name);
            r.head(t("меню приложений"), "search");
            r.switch(t("Поиск всегда на виду"), t("иначе строка поиска появляется, только когда начинаешь печатать"), "launcherSearchAlways", false);
            r.switch(t("Кнопки питания в меню"), t("выход, перезагрузка и выключение рядом с поиском"), "launcherPower", true);
            // скрытые программы — каждая с кнопкой «вернуть» / hidden programs, each with a "bring back" button
            let hidden = crate::launcher::hidden();
            if !hidden.is_empty() {
                let apps = <amane::Apps as amane::Service>::read();
                for (k, id) in hidden.iter().enumerate() {
                    let name = apps.list().iter().find(|a| a.id() == id).map(|a| a.name().to_string()).unwrap_or_else(|| id.clone());
                    let id2 = id.clone();
                    r.button(&name, t("скрыта из меню приложений"), crate::ui::id(format!("set-unhide-{k}")), "eye", t("вернуть"),
                        move || crate::launcher::toggle_hidden(&id2));
                }
            }
            r.head(t("Быстрые настройки"), "sliders");
            order_editor_d(r, t("Плитки и их порядок"), t("клик по часам на панели; глаз — показать или спрятать; тяни строку, чтобы переставить"),
                "qsTiles", Some("qsTilesHidden"), &crate::qs::QS_TILES, crate::qs::tile_name, &crate::qs::QS_HIDDEN);
            r.head(t("меню питания"), "power");
            order_editor(r, t("Кнопки и их порядок"), t("Super+Space; глаз — показать или спрятать; тяни строку, чтобы переставить"),
                "powerOrder", None, &POWER_KEYS, power_name);
            r.head(t("борд"), "dashboard");
            for (key, name) in [("home", t("Главная")), ("player", t("Плеер")), ("weather", t("Погода"))] {
                let on = dash_tab_on(th, key);
                r.switch_fn(&format!("{}{name}", t("Вкладка: ")), "", on, move || toggle_dash_tab(key));
            }
            r.switch(t("Система на главной борда"), t("процессор, память, диск и температура рядом с календарём; без этого они — в мониторе по щелчку на панели"),
                "dashSystem", false);
        }
        Section::Windows => {
            r.head(t("страницы"), "dashboard");
            r.count(t("Число страниц"), t("точки на панели становятся мельче, когда страниц больше девяти"), "pageCount", 9.0, 2.0, 31.0, 1.0, "", "");
            r.head(t("режимы"), "l_grid");
            r.switch(t("Режим «мастер + стек»"), t("добавляет его в переключение Super+Tab"), "masterStack", false);
            r.switch(t("Режим «стопка»"), t("окна во всю ширину друг под другом: одно — на весь экран, с двумя и больше — по половине высоты; листаются Ctrl+Shift+W/S; добавляет его в Super+Tab"), "stackLayout", false);
            if th.b("stackLayout", false) && !crate::mangocfg::mango_has("nya_vstack_proportion") {
                r.note(t("mango без патча «стопки»"), t("окна в стопке пока по трети высоты, как в горизонтальной ленте; пересобери mango: sh ~/prism.sh --mango"));
            }
            r.switch(t("Плавающий режим"), t("окна страницы плавают, как в обычном рабочем столе; добавляет его в Super+Tab"), "floatLayout", true);
            if th.b("floatLayout", true) {
                if crate::mangocfg::mango_has("nya_float_remember_size") {
                    r.switch(t("Плавающие окна запоминают размер"), t("новое окно приложения открывается того же размера, что и его последнее закрытое"), "floatRememberSize", true);
                    r.switch(t("…и место"), t("и там же, где его закрыли"), "floatRememberPos", false);
                } else {
                    r.note(t("Плавающие окна запоминают размер"), t("нужен свежий патч mango: sh ~/prism.sh --mango"));
                }
            }
            r.count(t("Окон на странице, не больше"), t("лишнее новое окно уезжает на следующую страницу со свободным местом; 0 — без предела. в ленте, стопке и плавающем режиме предела нет — они бесконечные"), "pageLimit", 6.0, 0.0, 20.0, 1.0, t("без предела"), "");
            if crate::mangocfg::mango_has("nya_fs_new_page") {
                r.switch(t("Полноэкранное — на свою страницу"), t("игра или видео, открывшиеся на весь экран, уходят на пустую страницу, экран — за ними; окна текущей страницы остаются как были"), "fsNewPage", true);
            }
            r.switch(t("Два окна в ленте — по половине"), t("с третьим окном все снова по 1/3"), "halfForTwo", true);
            r.switch(t("Скриншот — сразу в редактор"), t("после снимка области открывается правка: стрелки, рамки, текст, пиксели и размытие, обрезка; выключено — кнопка «Править» в уведомлении"), "shotEditNow", false);
            r.switch(t("Запись экрана — в буфер обмена"), t("готовое видео кладётся файлом: Ctrl+V в чате или папке вставляет само видео"), "recClip", true);
            r.switch(t("Кодировать запись процессором"), t("если видео с видеокарты выходит блеклым: процессор точнее передаёт цвета, но грузится сильнее"), "recCpu", false);
            r.switch(t("Настройки — плавающим окном"), t("по центру экрана, примерно в четверть его; правило окна в конфиге mango"), "settingsFloat", true);
            r.head(t("закрытие"), "close");
            r.switch(t("Полноэкранное окно — закрывать двойным нажатием"),
                t("Alt+Q / Super+Q в игре или видео сначала покажут подсказку, закроет второе нажатие за секунду"), "closeTwice", true);
            window_rules(r);
        }
        Section::Input => {
            r.head(t("клавиатура"), "keyboard");
            let layouts: Vec<String> = th.settings.get("kbLayouts").and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_else(|| vec!["us".into()]);
            r.input_fn(t("Раскладки"), t("коды через запятую: us, ru, de, us(dvorak)…; Enter — применить"), "set-kb", &layouts.join(", "), "us, ru",
                |v| {
                    let list: Vec<String> = v.split([',', ' ']).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
                    if !list.is_empty() {
                        set_setting("kbLayouts", json!(list));
                    }
                });
            let tg = th.settings.get("kbToggle").and_then(|v| v.as_str()).unwrap_or("grp:alt_shift_toggle").to_string();
            r.chips(t("Переключение раскладки"), t("сочетание для смены раскладки; Super+Space занят меню питания — с ним оно перестанет открываться"), "kbToggle", &tg, &[("grp:alt_shift_toggle", "Alt+Shift"), ("grp:ctrl_shift_toggle", "Ctrl+Shift"),
                ("grp:caps_toggle", "Caps Lock"), ("grp:win_space_toggle", "Super+Space")]);
            r.mango_stepper(t("Задержка перед повтором"), t("сколько держать клавишу, пока она не начнёт повторяться"), "repeat_delay", 600.0, 150.0, 1000.0, 50.0, 1.0, ms);
            r.mango_stepper(t("Скорость повтора"), t("символов в секунду, пока клавиша зажата"), "repeat_rate", 25.0, 5.0, 60.0, 5.0, 1.0, per_s);
            r.mango_switch(t("NumLock при входе"), "", "numlockon", 0.0);
            r.switch(t("Ctrl+W/A/S/D — стрелки"), t("в командной строке fish и в консоли на столе: W ↑, S ↓, A ←, D →; запущенные программы (vim, htop) получают их как обычно. Взамен: стереть слово — Alt+Backspace, в начало строки — Home; Ctrl+D на пустой строке всё так же закрывает терминал"),
                "wasdArrows", false);
            r.head(t("мышь"), "hand_pointer");
            r.mango_switch(t("Естественная прокрутка"), t("содержимое едет за колесом, как на телефоне"), "mouse_natural_scrolling", 0.0);
            r.mango_stepper(t("Скорость указателя"), t("0 — как задумано устройством"), "mouse_accel_speed", 0.0, -10.0, 10.0, 1.0, 10.0, signed);
            r.mango_stepper(t("Скорость прокрутки колесом"), t("×1.0 — как есть"), "axis_scroll_factor", 1.0, 1.0, 30.0, 1.0, 10.0, times);
            let accel = mango_opt("mouse_accel_profile", 2.0) == 2.0;
            r.switch_fn(t("Ускорение указателя"), t("выключено — указатель едет ровно на столько, на сколько сдвинули мышь"), accel,
                move || set_mango("mouse_accel_profile", if accel { 1.0 } else { 2.0 }));
            r.mango_switch(t("Левша"), t("поменять местами левую и правую кнопки"), "mouse_left_handed", 0.0);
            r.mango_stepper(t("Прятать курсор без движения"), t("через столько секунд"), "cursor_hide_timeout", 0.0, 0.0, 30.0, 1.0, 1.0, secs);
            r.head(t("тачпад"), "hand_pointer");
            r.mango_switch(t("Касание — клик"), "", "tap_to_click", 1.0);
            r.mango_switch(t("Перетаскивание касанием"), t("двойное касание и вести палец"), "tap_and_drag", 1.0);
            r.mango_switch(t("Естественная прокрутка"), t("содержимое едет за пальцами"), "trackpad_natural_scrolling", 0.0);
            r.mango_switch(t("Выключать, пока печатаешь"), "", "trackpad_disable_while_typing", 1.0);
            r.mango_stepper(t("Скорость указателя"), t("0 — как задумано устройством"), "trackpad_accel_speed", 0.0, -10.0, 10.0, 1.0, 10.0, signed);
            r.mango_stepper(t("Скорость прокрутки"), t("×1.0 — как есть"), "trackpad_scroll_factor", 1.0, 1.0, 30.0, 1.0, 10.0, times);
            // сочетания — подгруппа ввода (неко, 15.12: «давно напрашивается»): отдельной страницей, отсюда
            // shortcuts are a sub-group of input (neko, 15 Dec: "long overdue"): their own page, from here
            r.head(t("сочетания клавиш"), "key");
            r.button(t("Все сочетания"), t("нажми на сочетание — и новое; конфликты видно сразу"), "set-keys-go", "key", t("открыть"),
                || set_tab(ALL.iter().position(|x| *x == Section::Keys).unwrap_or(0)));
        }
        Section::Screen => {
            let b = amane::Brightness::read();
            if b.present() {
                let v = b.percent() as f64;
                drop(b);
                r.head(t("яркость"), "sun");
                r.stepper_fn(t("Яркость экрана"), t("то же, что ползунок в быстрых настройках"), "bright", v, 1.0, 100.0, 5.0, pct(v),
                    |x| amane::Brightness::set(x.max(1.0) as u8));
            } else {
                drop(b);
            }
            displays_rows(r);
            night_rows(r);
            r.head(t("простой"), "moon");
            r.count(t("Гасить экран через"), t("минут без мыши и клавиатуры; видео и игры, которые просят не гасить, учитываются"),
                "idleDim", 5.0, 0.0, 60.0, 1.0, t("никогда"), t(" мин"));
            r.count(t("Блокировать через"), t("минут без мыши и клавиатуры"), "idleLock", 10.0, 0.0, 120.0, 1.0, t("никогда"), t(" мин"));
            // быстрые значения в менеджере питания (неко: «возможность изменить фиксированные значения») — по две кнопки,
            // третья всегда «никогда» / the quick values in the power manager (neko: "being able to change the fixed values"):
            // two buttons each, the third is always "never"
            r.head(t("кнопки в менеджере питания"), "bolt");
            r.count(t("«Гасить экран»: первая кнопка"), t("третья кнопка — всегда «никогда»"), "idleDimA", 5.0, 1.0, 120.0, 1.0, "", t(" мин"));
            r.count(t("«Гасить экран»: вторая кнопка"), "", "idleDimB", 15.0, 1.0, 120.0, 1.0, "", t(" мин"));
            r.count(t("«Блокировать»: первая кнопка"), "", "idleLockA", 10.0, 1.0, 240.0, 1.0, "", t(" мин"));
            r.count(t("«Блокировать»: вторая кнопка"), "", "idleLockB", 30.0, 1.0, 240.0, 1.0, "", t(" мин"));
            // гашение — шторкой сверху (волна в угол убрана, неко 14.12) / screen-off as a curtain from the top (the corner wave is gone)
            r.head(t("гашение экрана"), "moon");
            let on = th.s("screenOffTo") != "off";
            r.switch_fn(t("Гасить плавно"), t("чёрное опускается сверху, обратно картинка выходит снизу вверх — при блокировке, перед сном и от простоя; тронешь мышь во время гашения — экран вернётся"), on,
                move || set_setting("screenOffTo", json!(if on { "off" } else { "fade" })));
            if on {
                r.button(t("Посмотреть"), crate::l10n::v("погасить и сразу включить обратно", "погаснет и тут же вернётся. ничего не сломается."),
                    "set-wave-try", "moon", t("погасить"), crate::wave::try_it);
            }
            r.head(t("не гасить"), "eye");
            let on = crate::idle::caffeine_on();
            r.switch_fn(t("«Не гасить» сейчас"), &crate::idle::state_text(&crate::idle::Idle::read()), on, crate::idle::toggle_caffeine);
            r.switch(t("Выключать «не гасить» на садящейся батарее"), t("и сказать об этом уведомлением"), "caffeineLowOff", true);
            // PrismShell (patch 66): геймпад как ввод / a gamepad as input
            r.switch(t("Геймпад не даёт экрану гаснуть"), t("игра на геймпаде считается вводом: экран не гаснет и не блокируется, пока играешь, и ещё столько, сколько стоит минут до блокировки (нужен модуль ядра joydev)"), "gamepadKeepsAwake", true);
        }
        Section::Lock => {
            r.head(t("когда блокировать"), "lock");
            r.switch(t("Перед сном"), t("крышка, кнопка питания, сон по таймеру: сначала экран блокировки, потом сон"), "lockOnSleep", true);
            // блокировка простая (неко, 15.12): аватар, часы и пароль — показывать больше нечего / the lock is simple (neko, 15 Dec):
            // the avatar, the clock and the password, there's nothing more to show
            r.head(t("вид"), "eye");
            r.switch(t("Обои фоном"), t("размытые обои, окна сжимаются в точки; выключишь — чёрный фон"), "lockShot", true);
            r.switch(t("Анимация входа в сеанс"), t("первый запуск шелла в сеансе начинается с темноты, и свет приходит волной, как после разблокировки"), "loginAnim", true);
            r.button(t("Проверить"), crate::l10n::v("посмотреть, как выглядит блокировка; выйти — паролем", "посмотреть, как выглядит блокировка. пароль ты, надеюсь, помнишь."), "set-lock-now", "lock", t("заблокировать"), crate::lock::lock);
        }
        Section::Power => {
            let (profiles, cur) = {
                let p = crate::power::Power::read();
                (p.profiles.clone(), p.profile.clone())
            };
            r.head(t("режим"), "bolt");
            if profiles.is_empty() {
                r.note(t("Профили питания недоступны"), t("нужен power-profiles-daemon или TLP"));
            } else {
                let opts: Vec<(String, String)> = profiles.iter().map(|p| (p.clone(), crate::power::profile_label(p))).collect();
                r.chips_fn(t("Профиль питания"), t("экономия, баланс или производительность"), "profile", &cur, &opts, |v| crate::power::set_profile(&v));
            }
            r.head(t("ноутбук"), "laptop");
            // что на самом деле записано в системе, а не то, что шелл когда-то запомнил / what's really set in the system,
            // not what the shell once remembered
            let lid = system_lid().unwrap_or_else(|| th.settings.get("lidAction").and_then(|v| v.as_str()).unwrap_or("suspend").to_string());
            r.chips_fn(t("Когда закрываешь крышку"),
                if lid == "lock" { crate::l10n::v("сейчас: только блокировка, без сна. «сон» тоже сначала блокирует", "сейчас ноут не засыпает, только блокируется. «сон» тоже сначала блокирует.") }
                else { t("системная настройка — спросит пароль; «сон» сначала показывает блокировку") }, "lid", &lid,
                &[("suspend".into(), t("сон").into()), ("lock".into(), t("только блокировка").into()), ("ignore".into(), t("ничего").into()), ("poweroff".into(), t("выкл").into())],
                |v| set_lid(&v));
            r.count(t("Предупредить, когда заряд ниже"), t("уведомлением"), "batteryLow", 15.0, 5.0, 50.0, 5.0, "", "%");
            r.count(t("Уснуть, когда заряд ниже"), crate::l10n::v("чтобы не потерять работу; 0 — не засыпать", "чтобы не потерять работу. 0 — не засыпать, и будь что будет."), "batteryCritical", 5.0, 0.0, 20.0, 1.0, t("никогда"), "%");
            r.head(t("кадры"), "eco");
            r.count(t("Предел кадров от батареи"), t("анимации шелла идут по часам и на батарее просто делают меньше шагов; 0 — как у экрана"), "fpsBattery", 40.0, 0.0, 144.0, 5.0, t("как у экрана"), " fps");
            r.count(t("Предел кадров от сети"), t("0 — как у экрана"), "fpsAc", 0.0, 0.0, 240.0, 5.0, t("как у экрана"), " fps");
            r.count(t("Кадры частиц"), t("частицы ползут на 1–3 точки за кадр, больше 24 глазу почти не нужно"), "partFps", 24.0, 5.0, 60.0, 1.0, "", " fps");
            r.switch(t("Будить застрявший MPD"), t("mpd «играет», а время стоит — пауза и снова игра"), "mpdUnstall", true);
        }
        Section::Music => {
            r.head(t("звуки системы"), "bell");
            if crate::sounds::has_theme() {
                r.switch(t("Звуки системы"), t("короткие звуки темы freedesktop; «не беспокоить» глушит звук уведомлений"), "systemSounds", false);
                if th.b("systemSounds", false) {
                    r.switch(t("Уведомление"), "", "sound_notify", true);
                    r.switch(t("Флешка подключена и вынута"), "", "sound_plug", true);
                    r.switch(t("Скриншот"), "", "sound_shot", true);
                    r.switch(t("Звук при запросе прав"), t("окно пароля polkit и пароль sudo в fish (если пароль сейчас и правда спросят)"), "sound_auth", false);
                }
            } else {
                r.note(t("Звуки системы"), t("нужна тема звуков: sudo pacman -S sound-theme-freedesktop"));
            }
            let alive = crate::mpd::Mpd::read().alive;
            r.head("MPD", "music");
            if alive {
                let dir = crate::mpd::music_dir().to_string_lossy().into_owned();
                let d2 = dir.clone();
                r.button(t("Папка музыки"), &dir, "set-mus-dir", "folder", t("открыть"), move || crate::fm::open_folder(&d2));
                r.button(t("Библиотека"), t("MPD сам замечает новые файлы не всегда; обновить — перечитать папку"), "set-mus-upd", "refresh", t("обновить"), crate::mpd::update_db);
            } else {
                r.button(crate::l10n::v("MPD не запущен", "MPD не отвечает. разбуди его."), t("фоновый проигрыватель для очереди, библиотеки и плейлистов; другие плееры видны через MPRIS"),
                    "set-mus-start", "play_arrow", t("запустить"), crate::mpd::start_mpd);
            }
            // своя обложка трекам без картинки (gencover.rs) / our own cover for tracks without a picture (gencover.rs)
            r.chips(t("Своя обложка"), t("для треков без картинки: у каждого — своя и всегда та же"), "genCover", &{ let x = th.s("genCover"); if x == "glow" { x } else { String::from("gothic") } },
                &[("gothic", t("готика")), ("glow", t("огоньки"))]);
            // свои детали для готики: картинки серебром на прозрачном по папкам видов / our own parts for gothic: silver-on-
            // transparent pictures in folders by kind
            let pd = crate::gencover::parts_dir();
            let _ = std::fs::create_dir_all(&pd);
            let pds = pd.to_string_lossy().into_owned();
            r.button(t("Свои детали"), t("для готики: картинки серебром на прозрачном в папках ring, vertical, wings, sparkle, corner, band, shard; пусто — встроенные детали"),
                "set-cover-parts", "folder", t("открыть"), move || crate::fm::open_folder(&pds));
            r.head(t("воспроизведение"), "shuffle");
            r.count(t("Плавный переход"), t("секунды: конец трека перетекает в следующий; ручное переключение тоже плавное"),
                "crossfade", 3.0, 0.0, 15.0, 1.0, t("нет"), t(" с"));
            let sh_on = crate::mpd::shuffle_on();
            r.switch_fn(t("Вперемешку"), t("очередь переставляется по-настоящему (её и видно в списке); выключишь — вернётся прежний порядок"),
                sh_on, crate::mpd::toggle_shuffle);
            r.head(t("текст песен"), "description");
            r.switch(t("Запасной поиск в Genius"), t("если ни в файлах, ни в LRCLIB текста нет; у Genius текст без времени — без караоке"), "lyricsGenius", true);
            r.input(t("Свой ключ Genius"), t("Client Access Token с genius.com/api-clients; пусто — общий ключ шелла"), "geniusToken", "set-geniusToken", t("пусто — общий"));
            r.head(t("плеер в борде"), "queue");
            r.switch(t("Показывать очередь"), t("рядом с плеером; выключишь — плеер на всю вкладку. То же — кнопкой в углу плеера"), "playerQueue", true);
            r.switch(t("Прятать очередь из одного трека"), t("смотреть там не на что — плеер сам растягивается"), "playerQueueAuto", true);
            r.head(t("после выхода"), "restart");
            r.switch(t("Восстанавливать окна"), t("выход, перезагрузка и выключение из меню питания запоминают открытые программы — после входа они откроются на своих страницах"), "sessionRestore", true);
            r.switch(t("Полоски под прогрессом"), t("вместо волны — тонкая линия и квадратики, прыгающие под музыку (нужна cava)"), "playerBars", false);
            r.switch(t("Продолжить музыку после выхода"), t("играющий MPD встаёт на паузу и продолжает после входа"), "mpdResumeLogout", true);
            r.switch(t("Продолжить после перезагрузки и выключения"), t("MPD запомнит трек и место и продолжит после включения"), "mpdResumeBoot", true);
        }
        Section::Notifs => {
            r.head(t("всплывающие"), "bell");
            r.count(t("Сколько висит уведомление"), t("пока курсор над ним, время стоит; срочные висят, пока не закроешь"),
                "notifTimeout", 6.0, 2.0, 30.0, 1.0, "", t(" с"));
            let dnd = crate::notif::NotifUi::read().dnd;
            r.switch_fn(t("Не беспокоить"), if dnd { t("всплывающих нет, всё копится в истории") } else { "" }, dnd, crate::notif::toggle_dnd);
            r.head(t("заглушённые приложения"), "bell_off");
            let muted = th.muted_apps.clone();
            if muted.is_empty() {
                r.note(crate::l10n::v("Никто не заглушён", "никто не заглушён. ты {терпеливый|терпеливая|терпеливый(-ая)}."), t("ПКМ по уведомлению → «не показывать от …»"));
            }
            for app in muted {
                let id = crate::ui::id(format!("set-unmute-{app}"));
                let a = app.clone();
                r.button(&app, t("уведомления от него не показываются"), id, "bell", t("разрешить"), move || crate::notif::unmute(&a));
            }
        }
        Section::Vpn => vpn_section(r),
        Section::System => {
            r.head(t("часы"), "calendar");
            r.switch(t("24 часа"), t("иначе — 12 часов с AM/PM"), "clock24", true);
            r.switch(t("Секунды"), t("на панели и в быстрых настройках"), "clockSeconds", false);
            let (tz, ntp) = TIME.with(|c| c.borrow_mut().get_or_insert_with(read_time).clone());
            r.input_fn(t("Часовой пояс"), t("например, Europe/Samara; Enter — применить (спросит пароль)"), "set-tz", &tz, "Europe/Moscow", set_timezone);
            r.switch_fn(t("Синхронизировать время по сети"), t("часы сами сверяются с серверами времени"), ntp, move || set_ntp(!ntp));
            r.head(t("погода"), "w_partly");
            r.input(t("Город"), t("пусто — определить по Wi-Fi или IP"), "weatherCity", "set-weatherCity", t("например, Ижевск"));
            let p = crate::theme::weather_provider();
            r.chips(t("Откуда брать погоду"), t("«сам» — Open-Meteo, а если он молчит — следующий"), "weatherProvider", &p,
                &[("auto", t("сам")), ("openmeteo", "Open-Meteo"), ("wttr", "wttr.in"), ("metno", "MET Norway")]);
            r.head(t("подсказки и подтверждения"), "info");
            let hints_on = th.b("showHints", false);
            r.switch_fn(t("Подсказки клавиш"), t("буквы на кнопках меню питания, строки-подсказки внизу окошек, сочетания справа в меню"), hints_on, move || {
                // включил заново — закрытые крестиком подсказки возвращаются / on again: the hints closed with the cross come back
                if !hints_on {
                    crate::parts::reopen_hints();
                }
                set_setting("showHints", json!(!hints_on));
            });
            r.switch(t("Спрашивать перед выходом, перезагрузкой и выключением"),
                t("меню питания сначала скажет, что закроется; выключи — кнопка сработает сразу"), "confirmPower", false);
            // перенос: все настройки одним файлом (src/look.rs) / moving: every setting in one file (src/look.rs)
            r.head(t("перенос настроек"), "folder");
            r.button(t("Сохранить в файл"), crate::l10n::v("все настройки, цвета и частицы — одним файлом; обои — отдельно",
                "все настройки, цвета и частицы — одним файлом. обои не влезли: это файл, а не настройка."),
                "set-export", "folder", t("сохранить…"), crate::look::export);
            r.button(t("Загрузить из файла"), crate::l10n::v("свой экспорт или settings.json; вид поменяется сразу",
                "свой экспорт или чужой settings.json. вид поменяется сразу, а назад — только своим файлом."),
                "set-import", "folder_open", t("загрузить…"), crate::look::import);
        }
        Section::Keys => {
            r.head(t("откуда"), "folder");
            let path = crate::keys::file().to_string_lossy().into_owned();
            r.button(t("Сочетания из конфига mango"),
                t("нажми на сочетание — и новое; «+» — ещё одно для того же; при записи Esc — отмена, Backspace — убрать"),
                "set-keys-open", "folder", t("открыть конфиг"), move || crate::sys::spawn(&["xdg-open", &path]));
            // одно сочетание на двух делах — сработает только одно; говорим, а не молчим / one shortcut on two jobs: only one
            // fires, so say it instead of staying quiet
            let clash = crate::keys::conflicts();
            if !clash.is_empty() {
                r.head(t("конфликты"), "info");
                for c in &clash {
                    r.note(c, crate::l10n::v("сочетание занято дважды — сработает только одно; поправь конфиг или раскладку",
                        "сочетание занято дважды. сработает что-то одно, и не факт, что нужное."));
                }
            }
            let capture = CAPTURE.with(|c| c.borrow().clone());
            let mut cur: Option<crate::keys::Group> = None;
            for e in crate::keys::entries() {
                if cur != Some(e.group) {
                    cur = Some(e.group);
                    r.head(e.group.title(), "key");
                }
                key_row(r, &e, capture.as_ref());
            }
        }
        Section::User => user_section(r),
        Section::Apps => apps_section(r),
        Section::About => {
            // PrismShell: так шелл называется теперь (раньше nyashell, имя было заглушкой); папки переехали на новое имя (rename.rs)
            // PrismShell: the shell's name now (it was nyashell, a placeholder); the folders moved to the new name (rename.rs)
            r.head("PrismShell", "pets");
            r.note(&format!("PrismShell {} · prismshell-rs", env!("CARGO_PKG_VERSION")), t("на Аманэ (Rust); идеи — Неко, код — вместе с Сайей"));
            let dir = crate::theme::config_dir().to_string_lossy().into_owned();
            let d2 = dir.clone();
            r.button(t("Папка настроек"), &dir, "set-open-dir", "folder", t("открыть"), move || crate::fm::open_folder(&d2));
            let log = format!("{}/prismshell.log", std::env::var("XDG_RUNTIME_DIR").unwrap_or_default());
            let l2 = log.clone();
            r.button(t("Журнал"), &log, "set-open-log", "info", t("открыть"), move || crate::sys::spawn(&["xdg-open", &l2]));
        }
    }
    r.flush();
}

// ─── VPN: подключение, маршруты, DNS (то, что в старом шелле было вкладками «маршруты» и «настройки» окна VPN) ───
// Серверы и подписки живут в окне VPN (как в Exclave), а то, что настраивается раз и надолго, — здесь, рядом с остальными
// настройками. Хранится всё в том же state.json, что у старого шелла.
// ─── VPN: connection, routes, DNS (what the old shell had as the VPN window's "routes" and "settings" tabs) ───
// Servers and subscriptions live in the VPN window (as in Exclave), and what's set once and for long lives here, next to the
// other settings. Everything is kept in the same state.json as the old shell's.

thread_local! {
    // какой маршрут правится: Some("") — новый; куда он ведёт / which route is being edited: Some("") is a new one; where it leads
    static RULE_EDIT: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

const R_NAME: &str = "set-vpn-r-name";
const R_DOM: &str = "set-vpn-r-dom";
const R_IP: &str = "set-vpn-r-ip";
const R_PROC: &str = "set-vpn-r-proc";

fn rule_edit_start(r: Option<&serde_json::Value>) {
    let get = |k: &str| r.and_then(|r| r.get(k)).and_then(|v| v.as_str()).unwrap_or("").to_string();
    // в старом шелле поля многострочные — здесь одна строка через запятую (ядро понимает оба вида)
    // the old shell's fields are multi-line; here it's one line with commas (the core understands both)
    let flat = |k: &str| get(k).split(['\n', ',']).map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    TextInput::set_text(R_NAME, &get("name"));
    TextInput::set_text(R_DOM, &flat("domains"));
    TextInput::set_text(R_IP, &flat("ips"));
    TextInput::set_text(R_PROC, &flat("processes"));
    let out = { let o = get("outbound"); if o.is_empty() { String::from("direct") } else { o } };
    RULE_EDIT.with(|e| *e.borrow_mut() = Some((get("id"), out)));
    crate::theme::touch();
}

fn rule_edit_close() {
    RULE_EDIT.with(|e| *e.borrow_mut() = None);
    crate::theme::touch();
}

fn rule_edit_save() {
    let Some((id, out)) = RULE_EDIT.with(|e| e.borrow().clone()) else { return };
    let r = json!({ "name": TextInput::text(R_NAME).trim(), "domains": TextInput::text(R_DOM), "ips": TextInput::text(R_IP),
                    "processes": TextInput::text(R_PROC), "outbound": out });
    if id.is_empty() { crate::vpn::add_rule(r) } else { crate::vpn::set_rule(&id, r) }
    rule_edit_close();
}

fn out_name(o: &str) -> &'static str {
    match o {
        "proxy" => t("прокси"),
        "block" => t("блок"),
        _ => t("обход"),
    }
}

// приложение из открытых окон: имя исполняемого файла окна и его дочерних процессов (у Electron-программ сетью часто
// занимается дочерний: у DeltaChat — deltachat-rpc-server), как в старом шелле
// an app from the open windows: the window's executable name and its child processes' (in Electron apps a child often does
// the networking: deltachat-rpc-server for DeltaChat), as in the old shell
fn pick_window_app() {
    let clients: Vec<(String, i64)> = crate::mango::Mango::read().clients.iter().filter(|c| c.pid > 0)
        .map(|c| (if c.title.is_empty() { c.appid.clone() } else { format!("{} · {}", c.appid, c.title.chars().take(40).collect::<String>()) }, c.pid))
        .collect();
    if clients.is_empty() {
        return;
    }
    let items: Vec<crate::menu::Item> = clients.into_iter().map(|(name, pid)| crate::menu::item("apps", name, move || {
        let o = crate::sys::sh(r#"kids() { for c in $(pgrep -P "$1"); do echo "$c"; kids "$c"; done; }
            { echo "$1"; kids "$1"; } | while read -r q; do readlink "/proc/$q/exe" 2>/dev/null; done | sed "s|.*/||; s| (deleted)||" | sort -u"#,
            &[&pid.to_string()]);
        let mut have: Vec<String> = TextInput::text(R_PROC).split(['\n', ',']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        for n in o.out.lines().map(str::trim).filter(|x| !x.is_empty()) {
            if !have.iter().any(|h| h == n) {
                have.push(n.to_string());
            }
        }
        TextInput::set_text(R_PROC, &have.join(", "));
        crate::theme::touch();
    })).collect();
    crate::menu::open(items, crate::barpop::pointer_anchor());
}

fn vpn_section(r: &mut Rows) {
    vpn_section_part(r, None);
}

// страница окна VPN из тех же строк, что в настройках: part — "connect", "routes", "dns" или "tune" (vpnwin.rs)
// a VPN window page made of the same rows as the settings: part is "connect", "routes", "dns" or "tune" (vpnwin.rs)
pub fn vpn_page(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, part: &str) -> Vec<Box<dyn Widget>> {
    SCALE.with(|c| c.set(sz.s));
    DENSE.with(|d| d.set(CONTENT_K));
    let mut rows = Rows::blank(th, hov, w, None);
    rows.glyph = "vpn";
    vpn_section_part(&mut rows, Some(part));
    rows.flush();
    DENSE.with(|d| d.set(1.0));
    rows.out
}

fn vpn_section_part(r: &mut Rows, part: Option<&str>) {
    use crate::vpn::{self, flag};
    let th = r.th;
    let want = |p: &str| part.is_none_or(|x| x == p);
    let st = vpn::Vpn::read().st.clone();
    if part.is_none() {
        let on = th.b("vpnEnabled", true);
        r.head(t("главное"), "vpn");
        r.switch_fn(t("VPN в шелле"), t("значок на панели, плитка в быстрых настройках и окно VPN; выключи, если VPN не нужен"), on,
            move || vpn::set_enabled(!on));
        if !on {
            return;
        }
        let restore = flag(&st, "restore");
        r.switch_fn(t("Восстанавливать после перезагрузки"), t("был включён при выключении или перезапуске шелла — включится снова при входе"),
            restore, move || vpn::set_flag("restore", !restore));
        r.button(t("Серверы и подписки"), t("в окне VPN: «+» — добавить, «⋮» — для группы, ПКМ по серверу — его меню"),
            "set-vpn-open", "vpn", t("открыть"), || crate::apps::open(crate::apps::App::Vpn));
    }
    if want("connect") { vpn_connect(r, &st, part.is_some()); }
    // в окне VPN у страницы и так заголовок «Маршруты»/«DNS» — подпись группы его не повторяет / in the VPN window the page
    // already has the "Routes"/"DNS" heading, so the group caption doesn't repeat it
    if want("routes") { vpn_routes(r, &st, part.is_none()); }
    if want("dns") { vpn_dns(r, &st, part.is_none()); }
    if want("subs") { vpn_subs(r, &st, part.is_none()); }
    if want("tune") { vpn_tune(r, &st); }
}

// строки без пробелов по краям и без пустых / lines without edge spaces and without empty ones
fn tidy_lines(s: &str) -> String {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

// подписки: ссылка, свой User-Agent, заголовки и интервал обновления у каждой (раньше — только из старого шелла)
// subscriptions: the link, a custom User-Agent, headers and the update interval for each (before: only from the old shell)
fn vpn_subs(r: &mut Rows, st: &Value, caption: bool) {
    use crate::vpn;
    let subs: Vec<Value> = vpn::groups(st).into_iter().filter(|g| g.get("type").and_then(Value::as_str) == Some("sub")).collect();
    if subs.is_empty() {
        if caption {
            r.head(t("подписки"), "refresh");
        }
        r.note(t("Подписок нет"), t("добавь ссылку: окно VPN → «+» → «из буфера обмена»"));
        return;
    }
    for g in subs {
        let gid = g.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let name = g.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let gs = |k: &str| g.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let _ = caption;
        r.head(&name, "refresh");
        let (g1, g2, g3, g4) = (gid.clone(), gid.clone(), gid.clone(), gid.clone());
        r.input_fn(t("Ссылка"), t("адрес подписки; Enter — сохранить"), crate::ui::id(format!("vpn-sub-url-{gid}")), &gs("url"), "https://…",
            move |v| vpn::set_group_field(&g1, "url", json!(v)));
        r.input_fn("User-Agent", t("пусто — как в старом шелле; некоторые подписки отдают узлы только «своим» клиентам (Happ, v2rayNG…)"),
            crate::ui::id(format!("vpn-sub-ua-{gid}")), &gs("ua"), t("по умолчанию"), move |v| vpn::set_group_field(&g2, "ua", json!(v)));
        // заголовки хранятся строками «Имя: значение» — так же они и в поле, по одной на строку / headers are stored as
        // "Name: value" lines, and the field shows them the same way, one per line
        let heads = tidy_lines(&gs("headers"));
        r.textarea_fn(t("Заголовки"), t("по строке: «X-Hwid: …», «Accept-Language: ru»; Enter — новая строка, Ctrl+Enter — сохранить"),
            crate::ui::id(format!("vpn-sub-h-{gid}")), &heads, t("нет"),
            move |v| vpn::set_group_field(&g3, "headers", json!(tidy_lines(&v))));
        let iv = g.get("interval").and_then(Value::as_i64).unwrap_or(12).to_string();
        r.chips_fn(t("Обновлять"), t("сама, в фоне; неудача — в журнал"), &format!("vpn-sub-iv-{gid}"), &iv,
            &[("0".into(), t("вручную").into()), ("6".into(), t("раз в 6 ч").into()), ("12".into(), t("раз в 12 ч").into()), ("24".into(), t("раз в сутки").into())],
            move |v| vpn::set_group_field(&g4, "interval", json!(v.parse::<i64>().unwrap_or(12))));
    }
}

// настройки одной группы — для панели «⋮ → настроить группу» в окне VPN (неко, 15.12, по образцу Exclave): имя, порядок, а у
// подписки — ссылка, User-Agent, заголовки и как часто обновлять
// one group's settings, for the "⋮ → configure group" panel in the VPN window (neko, 15 Dec, after Exclave): the name, the
// order, and for a subscription the link, User-Agent, headers and how often to update
pub fn vpn_group(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, gid: &str) -> Vec<Box<dyn Widget>> {
    use crate::vpn;
    SCALE.with(|c| c.set(sz.s));
    DENSE.with(|d| d.set(CONTENT_K));
    let mut r = Rows::blank(th, hov, w, None);
    r.glyph = "vpn";
    let st = vpn::Vpn::read().st.clone();
    if let Some(g) = vpn::groups(&st).into_iter().find(|g| g.get("id").and_then(Value::as_str) == Some(gid)) {
        let gs = |k: &str| g.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (g0, g1, g2, g3, g4, g5) = (gid.to_string(), gid.to_string(), gid.to_string(), gid.to_string(), gid.to_string(), gid.to_string());
        r.head(t("группа"), "folder");
        r.input_fn(t("Название"), t("Enter — сохранить"), crate::ui::id(format!("vpn-g-name-{gid}")), &gs("name"), t("без имени"),
            move |v| if !v.trim().is_empty() { vpn::rename_group(&g0, v.trim()) });
        let sort = gs("sort");
        r.chips_fn(t("Порядок"), t("как идут серверы в списке"), &format!("vpn-g-sort-{gid}"), &sort,
            &[("".into(), t("как есть").into()), ("name".into(), t("по имени").into()), ("ping".into(), t("по задержке").into())],
            move |v| vpn::set_sort(&g1, &v));
        if gs("type") == "sub" {
            r.head(t("подписка"), "refresh");
            r.input_fn(t("Ссылка"), t("адрес подписки; Enter — сохранить"), crate::ui::id(format!("vpn-sub-url-{gid}")), &gs("url"), "https://…",
                move |v| vpn::set_group_field(&g2, "url", json!(v)));
            r.input_fn("User-Agent", t("пусто — как в старом шелле; некоторые подписки отдают узлы только «своим» клиентам (Happ, v2rayNG…)"),
                crate::ui::id(format!("vpn-sub-ua-{gid}")), &gs("ua"), t("по умолчанию"), move |v| vpn::set_group_field(&g3, "ua", json!(v)));
            let heads = tidy_lines(&gs("headers"));
            r.textarea_fn(t("Заголовки"), t("по строке: «X-Hwid: …», «Accept-Language: ru»; Enter — новая строка, Ctrl+Enter — сохранить"),
                crate::ui::id(format!("vpn-sub-h-{gid}")), &heads, t("нет"),
                move |v| vpn::set_group_field(&g4, "headers", json!(tidy_lines(&v))));
            let iv = g.get("interval").and_then(Value::as_i64).unwrap_or(12).to_string();
            r.chips_fn(t("Обновлять"), t("сама, в фоне; неудача — в журнал"), &format!("vpn-sub-iv-{gid}"), &iv,
                &[("0".into(), t("вручную").into()), ("6".into(), t("раз в 6 ч").into()), ("12".into(), t("раз в 12 ч").into()), ("24".into(), t("раз в сутки").into())],
                move |v| vpn::set_group_field(&g5, "interval", json!(v.parse::<i64>().unwrap_or(12))));
        }
    }
    r.flush();
    DENSE.with(|d| d.set(1.0));
    r.out
}

fn vpn_connect(r: &mut Rows, st: &Value, in_window: bool) {
    use crate::vpn::{self, flag};
    if in_window {
        r.head(t("после перезагрузки"), "restart");
        let restore = flag(st, "restore");
        r.switch_fn(t("Восстанавливать после перезагрузки"), t("был включён при выключении или перезапуске шелла — включится снова при входе"),
            restore, move || vpn::set_flag("restore", !restore));
    }
    r.head(t("подключение"), "vpn");
    let tun = flag(st, "tun");
    r.switch_fn(t("Весь трафик (TUN)"), t("выключи — через VPN пойдут только программы, настроенные на прокси 127.0.0.1"), tun,
        move || vpn::set_flag("tun", !tun));
    let sp = flag(st, "sysProxy");
    r.switch_fn(t("Системный прокси"), t("пока VPN включён, GNOME, KDE и браузеры с «системным прокси» идут через порт прокси"), sp,
        move || vpn::set_flag("sysProxy", !sp));
    let port = st.get("port").and_then(|v| v.as_u64()).unwrap_or(2080).to_string();
    r.input_fn(t("Порт прокси"), t("HTTP и SOCKS5 на 127.0.0.1; Enter — применить"), "set-vpn-port", &port, "2080",
        |v| if let Ok(p) = v.parse::<u16>() { vpn::set_port(p) });
}

fn vpn_routes(r: &mut Rows, st: &Value, caption: bool) {
    use crate::vpn;
    let th = r.th;
    // ── маршруты / routes ──
    if caption {
        r.head(t("маршруты"), "list");
    }
    let mode = vpn::opt(st, "mode").as_str().unwrap_or("rule").to_string();
    r.chips_fn(t("Режим"), t("«по маршрутам» — список ниже сверху вниз, всё остальное через прокси"), "vpn-mode", &mode,
        &[("rule".into(), t("по маршрутам").into()), ("global".into(), t("всё через прокси").into()), ("direct".into(), t("всё напрямую").into())],
        |v| vpn::set_opt("mode", json!(v)));
    let rules = vpn::rules(st);
    let editing = RULE_EDIT.with(|e| e.borrow().clone());
    if rules.is_empty() && editing.is_none() {
        r.note(t("Маршрутов нет"), t("всё идёт по режиму. Маршрут — это сайты, адреса или приложения, которые идут мимо VPN, через него или никуда"));
    }
    let n = rules.len();
    for (i, rule) in rules.iter().enumerate() {
        let id = rule.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if editing.as_ref().is_some_and(|(e, _)| *e == id) {
            rule_editor(r);
            continue;
        }
        let name = rule.get("name").and_then(|v| v.as_str()).filter(|x| !x.is_empty()).map(String::from)
            .unwrap_or_else(|| format!("{} {}", t("Маршрут"), i + 1));
        let sp = |k: &str| rule.get(k).and_then(|v| v.as_str()).unwrap_or("").split(['\n', ',']).map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
        let (d, a, p) = (sp("domains"), sp("ips"), sp("processes"));
        let mut parts: Vec<String> = Vec::new();
        if !d.is_empty() {
            parts.push(if d.len() == 1 { d[0].clone() } else { format!("{} +{}", d[0], d.len() - 1) });
        }
        if !a.is_empty() {
            parts.push(format!("{}{}", a.len(), t(" адр.")));
        }
        if !p.is_empty() {
            parts.push(if p.len() == 1 { p[0].clone() } else { format!("{}{}", p.len(), t(" прил.")) });
        }
        let summary = if parts.is_empty() { t("пусто").to_string() } else { parts.join(" · ") };
        let on = rule.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
        let out = rule.get("outbound").and_then(|v| v.as_str()).unwrap_or("direct").to_string();
        // куда: щелчок — следующее (обход → прокси → блок), как в старом шелле / where to: a click moves on, as in the old shell
        let oid = crate::ui::id(format!("set-vpn-r-out-{id}"));
        let ow = text_width(out_name(&out), 11.0) + 22.0;
        let (fill, fg) = match out.as_str() {
            "proxy" => (th.accent.c(), th.on_accent.c()),
            "block" => (th.danger.c(), th.on_accent.c()),
            _ => (if r.hov.is(oid) { th.tonal_hi() } else { th.surface_hi.c() }, th.text.c()),
        };
        let (id1, id2, id3) = (id.clone(), id.clone(), id.clone());
        let next = match out.as_str() { "direct" => "proxy", "proxy" => "block", _ => "direct" };
        let out_chip = Rectangle::new().width(ow).height(28.0).radius(Full).fill(fill).cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(oid, inside))
            .on_click(move |_| vpn::set_rule(&id1, json!({ "outbound": next })))
            .child(label(out_name(&out).to_string(), 11.0, fg));
        let sw = crate::parts::switch(th, sz(), crate::ui::id(format!("set-vpn-sw-{id}")), on).cursor(Pointer).on_click(move |_| vpn::set_rule(&id2, json!({ "on": !on })));
        let mid = crate::ui::id(format!("set-vpn-r-more-{id}"));
        let rule_c = rule.clone();
        let more = crate::kit::icon_btn(th, r.hov, mid, "more_vert", false, move || {
            let (a, b, c, d) = (rule_c.clone(), id3.clone(), id3.clone(), id3.clone());
            crate::menu::open(vec![
                crate::menu::item("edit", t("изменить"), move || rule_edit_start(Some(&a))),
                crate::menu::item("chevron_up", t("выше"), move || vpn::move_rule(&b, -1)).enabled(i > 0),
                crate::menu::item("chevron_down", t("ниже"), move || vpn::move_rule(&c, 1)).enabled(i + 1 < n),
                crate::menu::sep(),
                crate::menu::item("bin", t("удалить"), move || vpn::remove_rule(&d)).danger(),
            ], crate::barpop::pointer_anchor());
        });
        let cw = ow + 8.0 + 38.0 + 8.0 + 32.0;
        // выключенный маршрут — приглушённый, как в старом шелле / a turned-off route is dimmed, as in the old shell
        let (row, rh) = r.row(&name, &summary, Box::new(Row::new(children![out_chip, sw, more]).gap(8.0).align(Center)), cw);
        r.push((row.opacity(if on { 1.0 } else { 0.55 }), rh));
    }
    if editing.as_ref().is_some_and(|(e, _)| e.is_empty()) {
        rule_editor(r);
    } else if editing.is_none() {
        r.button(t("Новый маршрут"), t("сайты, адреса или приложения — и куда их: мимо VPN, через него или никуда"),
            "set-vpn-r-add", "plus", t("добавить"), || rule_edit_start(None));
    }
}

fn vpn_dns(r: &mut Rows, st: &Value, caption: bool) {
    use crate::vpn;
    // ── DNS ──
    if caption {
        r.head("DNS", "public");
    }
    let s = |k: &str| vpn::opt(st, k).as_str().unwrap_or("").to_string();
    r.input_fn(t("Удалённый DNS"), t("через прокси; Enter — применить"), "set-vpn-rdns", &s("remoteDns"), "tcp://1.1.1.1",
        |v| vpn::set_opt("remoteDns", json!(if v.is_empty() { String::from("tcp://1.1.1.1") } else { v })));
    r.input_fn(t("Прямой DNS"), t("для того, что идёт мимо VPN; local — системный"), "set-vpn-ddns", &s("directDns"), "local",
        |v| vpn::set_opt("directDns", json!(if v.is_empty() { String::from("local") } else { v })));
    r.chips_fn(t("Адреса"), t("какие адреса спрашивать у DNS"), "vpn-strategy", &s("strategy"),
        &[("prefer_ipv4".into(), t("сначала IPv4").into()), ("prefer_ipv6".into(), t("сначала IPv6").into()), ("ipv4_only".into(), t("только IPv4").into())],
        |v| vpn::set_opt("strategy", json!(v)));
    let b = |k: &str| vpn::opt(st, k).as_bool().unwrap_or(false);
    let fake = b("fakeDns");
    r.switch_fn("FakeDNS", t("быстрее в режиме TUN; после выключения VPN программы иногда приходится перезапускать"), fake,
        move || vpn::set_opt("fakeDns", json!(!fake)));
}

fn vpn_tune(r: &mut Rows, st: &Value) {
    use crate::vpn;
    let s = |k: &str| vpn::opt(st, k).as_str().unwrap_or("").to_string();
    let b = |k: &str| vpn::opt(st, k).as_bool().unwrap_or(false);

    // ── тонкая настройка / fine-tuning ──
    r.head(t("тонкая настройка"), "sliders");
    let lan = b("bypassLan");
    r.switch_fn(t("Обход локальной сети"), t("роутер, принтер и NAS — мимо VPN"), lan, move || vpn::set_opt("bypassLan", json!(!lan)));
    let v6 = b("ipv6");
    r.switch_fn(t("IPv6 через TUN"), t("включи, если у провайдера есть IPv6 и он должен идти через VPN"), v6, move || vpn::set_opt("ipv6", json!(!v6)));
    let frag = b("fragment");
    r.switch_fn(t("Фрагментация TLS Client Hello"), t("иногда помогает обойти блокировку по SNI (экспериментально)"), frag,
        move || vpn::set_opt("fragment", json!(!frag)));
    r.chips_fn(t("Стек TUN"), t("mixed — обычно лучший; gVisor — если system не работает"), "vpn-stack", &s("stack"),
        &[("mixed".into(), "mixed".into()), ("system".into(), "system".into()), ("gvisor".into(), "gVisor".into())],
        |v| vpn::set_opt("stack", json!(v)));
    let mtu = vpn::opt(st, "mtu").as_u64().unwrap_or(9000).to_string();
    r.input_fn("MTU", t("размер пакета в туннеле; 9000 — обычно, 1400 — если сайты зависают на загрузке"), "set-vpn-mtu", &mtu, "9000",
        |v| if let Ok(m) = v.parse::<u32>() { if (576..=65535).contains(&m) { vpn::set_opt("mtu", json!(m)) } });
    r.chips_fn(t("Журнал ядра"), t("«всё» — каждое соединение и запрос DNS: для поиска проблем, ядро чуть медленнее"), "vpn-log", &s("logLevel"),
        &[("error".into(), t("ошибки").into()), ("warn".into(), t("предупреждения").into()), ("info".into(), t("события").into()),
          ("debug".into(), t("подробно").into()), ("trace".into(), t("всё").into())],
        |v| vpn::set_opt("logLevel", json!(v)));
}

// правка маршрута: поля в строку через запятую, куда — чипами, «сохранить» / «отмена»
// editing a route: fields in one line with commas, where to as chips, "save" / "cancel"
fn rule_editor(r: &mut Rows) {
    let Some((id, out)) = RULE_EDIT.with(|e| e.borrow().clone()) else { return };
    let th = r.th;
    let field = |r: &mut Rows, title: &str, hint: &str, fid: &'static str, ph: &str, extra: Option<Box<dyn Widget>>, ew: f32| {
        let fw = 300.0_f32.min(r.w * 0.5);
        let input = Rectangle::new().width(fw).height(30.0).radius(10.0).fill(th.surface_hi.c())
            .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).align_child(amane::Start, Center)
            .child(TextInput::new(fid).size(crate::ui::fs(11.0)).color(th.text.c()).placeholder(ph.to_string()).on_submit(|_| rule_edit_save()));
        let (control, cw): (Box<dyn Widget>, f32) = match extra {
            Some(e) => (Box::new(Row::new(vec![e, Box::new(input) as Box<dyn Widget>]).gap(6.0).align(Center)), fw + ew + 6.0),
            None => (Box::new(input), fw),
        };
        let row = r.row(title, hint, control, cw);
        r.push(row);
    };
    field(r, t("Название"), t("необязательно"), R_NAME, t("например, Steam мимо VPN"), None, 0.0);
    field(r, t("Сайты"), t("example.com — с поддоменами; full:точный.домен, keyword:слово, geosite:category-ru"), R_DOM, "claude.ai, geosite:youtube", None, 0.0);
    field(r, t("Адреса"), "1.2.3.4, 10.0.0.0/8, geoip:ru", R_IP, "geoip:ru", None, 0.0);
    let pick_t = t("из окон…");
    let pw = text_width(pick_t, 11.0) + 22.0;
    let pick = crate::kit::chip(th, r.hov, "set-vpn-r-pick", "", pick_t, false, pick_window_app);
    field(r, t("Приложения"), t("имя процесса (Telegram, steam) или путь (/usr/bin/firefox)"), R_PROC, "Telegram, steamwebhelper", Some(Box::new(pick)), pw);
    let opts: Vec<(String, String)> = ["direct", "proxy", "block"].iter().map(|o| (o.to_string(), out_name(o).to_string())).collect();
    r.chips_fn(t("Куда"), t("обход — мимо VPN, прокси — через VPN, блок — никуда"), "vpn-r-out", &out, &opts,
        |v| RULE_EDIT.with(|e| if let Some(x) = e.borrow_mut().as_mut() { x.1 = v }));
    let ok_t = if id.is_empty() { t("добавить") } else { t("сохранить") };
    let ok = crate::kit::text_btn(th, r.hov, "set-vpn-r-ok", "check", ok_t, true, rule_edit_save);
    let no = crate::kit::text_btn(th, r.hov, "set-vpn-r-no", "", t("отмена"), false, rule_edit_close);
    let cw = text_width(ok_t, 11.0) + text_width(t("отмена"), 11.0) + 110.0;
    let row = r.row("", "", Box::new(Row::new(children![no, ok]).gap(8.0)), cw);
    r.push(row);
}

// акцент из обоев: «авто» и главные цвета обоев кружками / the accent from the wallpaper: "auto" and the wallpaper's main colours as dots
fn seed_row(r: &mut Rows) {
    let th = r.th;
    let cur = th.n("seedHue", -1.0) as i64;
    let seeds = crate::palette::seeds();
    let mut items: Vec<Box<dyn Widget>> = Vec::new();
    let auto_on = cur < 0;
    let c = ctl();
    let aw = text_width(t("авто"), 13.0) + 32.0;
    items.push(Box::new(Rectangle::new().width(aw).height(c).radius((c * 0.32).round())
        .fill(if auto_on { th.accent.c() } else if r.hov.is("set-seed-auto") { th.tonal_hi() } else { th.surface_hi.c() })
        .cursor(Pointer).align_child(Center, Center)
        .on_hover(|inside| Hover::set("set-seed-auto", inside))
        .on_click(|_| set_setting("seedHue", json!(-1)))
        .child(label(t("авто"), 13.0, if auto_on { th.on_accent.c() } else { th.text.c() }))));
    for (hue, col) in &seeds {
        let on = cur == *hue as i64;
        let h = *hue;
        let dot = crate::theme::Rgba::parse(col, false).map(|x| x.c()).unwrap_or(th.accent.c());
        items.push(Box::new(Rectangle::new().width(c).height(c).radius(amane::Round).border(if on { 2.0 } else { 0.0 }, th.text.c())
            .padding(if on { 4.0 } else { 0.0 }).cursor(Pointer)
            .on_click(move |_| set_setting("seedHue", json!(h)))
            .child(Rectangle::new().width(Parent).height(Parent).radius(amane::Round).fill(dot))));
    }
    let cw = aw + seeds.len() as f32 * (c + 8.0);
    let row = r.row(t("Акцент из обоев"), t("какой из главных цветов обоев взять"), Box::new(Row::new(items).gap(8.0).align(Center)), cw);
    r.push(row);
}

// строка «Клавиш»: сочетания — кнопками (нажал — записываешь новое), «+» — ещё одно, «↺» — как по умолчанию; во время записи
// под названием — что делать, а занятое сочетание спрашивает «заменить?» / a "Keys" row: the shortcuts as buttons (press one to
// record a new one), "+" adds another, "↺" goes back to the default; while recording, what to do shows under the name, and a
// taken shortcut asks "replace?"
fn key_row(r: &mut Rows, e: &crate::keys::Entry, capture: Option<&Capture>) {
    let (th, hov) = (r.th, r.hov);
    let c = (ctl() * 0.86).round();
    let fs = 12.0;
    let here = capture.filter(|x| x.label == e.label);
    let action = e.binds.first().map(|b| b.action.clone())
        .or_else(|| e.row.and_then(crate::keys::default_parts).map(|d| d.3))
        .unwrap_or_default();
    let kind_of = |b: Option<&crate::keys::Bind>| b.map(|b| b.kind.clone()).unwrap_or_else(|| String::from("bind"));
    let mut parts: Vec<Box<dyn Widget>> = Vec::new();
    let mut cw = 0.0;
    let hint: String;
    if let Some(cap) = here.filter(|x| x.clash.is_some()) {
        // занято — заменить или нет / taken: replace or not
        let (mods, key, owner, who) = cap.clash.clone().unwrap_or_default();
        hint = format!("{} {} — {}«{who}». {}", t("сочетание"), crate::keys::pretty(&mods, &key), t("уже у "), t("Enter — заменить, Esc — отмена"));
        let cap2 = cap.clone();
        let (yes, yw) = crate::parts::tonal_btn(th, hov, sz(), "set-key-replace", "check", t("заменить"), move || {
            crate::keys::replace(&owner, None);
            apply_capture(&cap2, &mods, &key);
            stop_capture();
        });
        let (no, nw) = crate::parts::tonal_btn(th, hov, sz(), "set-key-cancel", "close", t("отмена"), stop_capture);
        parts.push(Box::new(yes));
        parts.push(Box::new(no));
        cw = yw + nw + 8.0;
    } else {
        hint = if here.is_some() { t("нажми новое сочетание · Esc — отмена · Backspace — убрать").to_string() } else { String::new() };
        for (i, (combo, b)) in e.combos.iter().zip(&e.binds).enumerate() {
            let id = crate::ui::id(format!("set-key-{}-{i}", e.label));
            // мышь и колесо с клавиатуры не запишешь — их сочетания просто показаны / the mouse and the wheel can't be recorded
            // from the keyboard: their shortcuts are just shown
            let editable = b.kind.starts_with("bind");
            let recording = here.is_some_and(|x| x.line == b.line);
            let text = if recording { t("нажми…").to_string() } else { combo.clone() };
            // одна ширина у коротких сочетаний — столбик ровный, а не вразнобой (неко, 15.12) / short shortcuts share one width,
            // so the column is even instead of ragged (neko, 15 Dec)
            let w = (text_width(&text, fs) + 26.0).max((c * 3.6).round());
            cw += w + 6.0;
            let fill = if recording { th.accent.c() } else if editable && hov.is(id) { th.accent.a(0.34) } else { th.tonal_hi() };
            let mut chip = Rectangle::new().width(w).height(c).radius((c * 0.3).round()).fill(fill).align_child(Center, Center)
                .child(label(text, fs, if recording { th.on_accent.c() } else { th.text.c() }));
            if editable {
                let cap = Capture { line: b.line.clone(), after: None, kind: b.kind.clone(), action: b.action.clone(), label: e.label.clone(), clash: None };
                chip = chip.cursor(Pointer).on_hover(move |inside| Hover::set(id, inside)).on_click(move |_| start_capture(cap.clone()));
            }
            parts.push(Box::new(chip));
        }
        let adding = here.is_some_and(|x| x.line.is_empty());
        if adding {
            let w = text_width(t("нажми…"), fs) + 26.0;
            cw += w + 6.0;
            parts.push(Box::new(Rectangle::new().width(w).height(c).radius((c * 0.3).round()).fill(th.accent.c()).align_child(Center, Center)
                .child(label(t("нажми…"), fs, th.on_accent.c()))));
        }
        // ещё одно сочетание для того же действия (если действие у строки одно: у «перейти на страницу N» их девять)
        // another shortcut for the same action (if the row has one action: "go to page N" has nine)
        let one_action = e.binds.iter().all(|b| b.action == action);
        if !action.is_empty() && !adding && one_action {
            let id = crate::ui::id(format!("set-key-{}-add", e.label));
            let cap = Capture { line: String::new(), after: e.binds.last().map(|b| b.line.clone()), kind: kind_of(e.binds.first()),
                                action: action.clone(), label: e.label.clone(), clash: None };
            cw += c + 6.0;
            parts.push(Box::new(crate::motion::pressable(Rectangle::new().width(c).height(c).radius(c / 2.0)
                .fill(if hov.is(id) { th.accent.a(0.34) } else { th.tonal() }).cursor(Pointer).align_child(Center, Center)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |_| start_capture(cap.clone()))
                .child(icon("plus", c * 0.36, th.accent.c())), id)));
        }
        // как по умолчанию — если сейчас иначе / back to the default, if it's different now
        if let Some((pretty, line)) = e.row.and_then(crate::keys::default_for)
            && let Some((kind, mods, key, act)) = e.row.and_then(crate::keys::default_parts)
            && e.combos != [pretty.clone()] && here.is_none() {
            let id = crate::ui::id(format!("set-key-{}-reset", e.label));
            let lines: Vec<String> = e.binds.iter().map(|b| b.line.clone()).collect();
            let label = e.label.clone();
            cw += c + 6.0;
            parts.push(Box::new(crate::motion::pressable(Rectangle::new().width(c).height(c).radius(c / 2.0)
                .fill(if hov.is(id) { th.accent.a(0.34) } else { th.tonal() }).cursor(Pointer).align_child(Center, Center)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |_| {
                    // сочетание по умолчанию занято другим — спросить, как при записи / the default is taken by something else:
                    // ask, as when recording
                    let mine = lines.first().cloned().unwrap_or_default();
                    if let Some((owner, who)) = crate::keys::taken(&mods, &key, &mine).filter(|(o, _)| o.action != act) {
                        start_capture(Capture { line: mine, after: None, kind: kind.clone(), action: act.clone(), label: label.clone(),
                                                clash: Some((mods.clone(), key.clone(), owner.line, who)) });
                        return;
                    }
                    for l in &lines {
                        crate::keys::replace(l, None);
                    }
                    crate::keys::add(None, line.clone());
                })
                .child(icon("restart", c * 0.36, th.accent.c())), id)));
        }
    }
    let row = r.row(&e.label, &hint, Box::new(Row::new(parts).gap(6.0).align(Center)), cw.max(1.0));
    // искать можно и по самому сочетанию («super+s») / the shortcut itself is searchable too ("super+s")
    r.last.push(' ');
    r.last.push_str(&e.combos.join(" ").to_lowercase());
    r.push(row);
}

// ─── то, что требует системы / what needs the system ───

// установленные темы курсора: папки с подпапкой cursors / installed cursor themes: folders with a cursors subfolder
fn cursor_themes() -> Vec<String> {
    let out = crate::sys::sh(r#"for d in "${XDG_DATA_HOME:-$HOME/.local/share}/icons" "$HOME/.icons" /usr/share/icons; do
        for t in "$d"/*/; do [ -d "$t/cursors" ] && basename "$t"; done; done | grep -vx default | sort -u"#, &[]).out;
    let mut list: Vec<String> = out.lines().filter(|l| !l.is_empty()).map(String::from).collect();
    // своя тема — первой / our own theme first
    list.sort_by_key(|x| x != crate::cursor::THEME);
    list
}

// часовой пояс и NTP: timedatectl, а без systemd — /etc/localtime / the timezone and NTP: timedatectl, or /etc/localtime without systemd
fn read_time() -> (String, bool) {
    let o = crate::sys::sh(r#"if command -v timedatectl >/dev/null && [ -d /run/systemd/system ]; then timedatectl show -p Timezone -p NTP --value;
        else readlink -f /etc/localtime | sed "s#.*/zoneinfo/##"; pgrep -x "chronyd|ntpd|openntpd" >/dev/null && echo yes || echo no; fi"#, &[]).out;
    let mut l = o.lines();
    (l.next().unwrap_or("").trim().to_string(), l.next().map(|x| x.trim() == "yes").unwrap_or(true))
}

fn set_timezone(tz: String) {
    if tz.is_empty() || !tz.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c)) {
        return;
    }
    crate::sys::bg(move || {
        crate::sys::sh(r#"[ -f "/usr/share/zoneinfo/$1" ] || exit 1;
            if command -v timedatectl >/dev/null && [ -d /run/systemd/system ]; then timedatectl set-timezone "$1"; else pkexec ln -sf "/usr/share/zoneinfo/$1" /etc/localtime; fi"#, &[&tz]);
        TIME.with(|c| *c.borrow_mut() = None);
        crate::theme::touch();
    });
}

fn set_ntp(on: bool) {
    crate::sys::bg(move || {
        crate::sys::run(&["timedatectl", "set-ntp", if on { "true" } else { "false" }]);
        crate::theme::touch();
    });
    TIME.with(|c| *c.borrow_mut() = None);
}

// действие на крышку из настроек logind: последняя строка HandleLidSwitch в основном файле и в logind.conf.d (по порядку)
// the lid action from logind's settings: the last HandleLidSwitch line in the main file and in logind.conf.d (in order)
fn system_lid() -> Option<String> {
    let mut found = None;
    for base in ["/etc/systemd", "/etc/elogind"] {
        let mut files = vec![std::path::PathBuf::from(format!("{base}/logind.conf"))];
        if let Ok(rd) = std::fs::read_dir(format!("{base}/logind.conf.d")) {
            let mut d: Vec<_> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "conf")).collect();
            d.sort();
            files.extend(d);
        }
        for f in files {
            for line in std::fs::read_to_string(&f).unwrap_or_default().lines() {
                if let Some(v) = line.trim().strip_prefix("HandleLidSwitch=") {
                    found = Some(v.trim().to_string());
                }
            }
        }
    }
    found
}

// крышка ноутбука — настройка logind (systemd-logind или elogind), пароль спросит polkit
// the laptop lid: a logind setting (systemd-logind or elogind), polkit asks for the password
fn set_lid(action: &str) {
    if !["suspend", "lock", "ignore", "poweroff"].contains(&action) {
        return;
    }
    set_setting("lidAction", json!(action));
    let a = action.to_string();
    crate::sys::bg(move || {
        crate::sys::sh(r#"printf "[Login]\nHandleLidSwitch=%s\nHandleLidSwitchExternalPower=%s\n" "$1" "$1" > /tmp/nyash-lid.conf &&
            pkexec sh -c "if [ -d /run/systemd/system ]; then d=/etc/systemd/logind.conf.d; else d=/etc/elogind/logind.conf.d; fi;
              mkdir -p \$d && cp /tmp/nyash-lid.conf \$d/50-nyash-lid.conf &&
              { systemctl kill -s HUP systemd-logind 2>/dev/null || pkill -HUP -x elogind-daemon 2>/dev/null || pkill -HUP -x elogind; true; }" &&
            notify-send -a prismshell "$2""#, &[&a, t("действие при закрытии крышки сохранено")]);
    });
}

// ─── борд / the dashboard ───

const DASH_DEFAULT: [&str; 6] = ["home", "player", "music", "eq", "weather", "browser"];

fn dash_list(th: &Theme) -> Vec<String> {
    match th.settings.get("dashTabs").and_then(|v| v.as_array()) {
        Some(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        None => DASH_DEFAULT.iter().map(|s| s.to_string()).collect(),
    }
}

fn dash_tab_on(th: &Theme, key: &str) -> bool {
    dash_list(th).iter().any(|k| k == key)
}

// список вкладок общий со старым шеллом: чужие ключи (плеер, музыка…) не трогаем / the tab list is shared with the old shell: other keys stay
fn toggle_dash_tab(key: &'static str) {
    let mut list = dash_list(&Theme::read());
    if let Some(i) = list.iter().position(|k| k == key) {
        // хотя бы одна наша вкладка остаётся / at least one of our tabs stays
        if list.iter().filter(|k| *k == "home" || *k == "player" || *k == "weather").count() > 1 {
            list.remove(i);
        }
    } else {
        list.push(key.to_string());
    }
    set_setting("dashTabs", json!(list));
}

// ─── порядок и видимость (меню питания, значки панели) / order and visibility (the power menu, bar icons) ───

const POWER_KEYS: [&str; 5] = ["lock", "sleep", "logout", "reboot", "poweroff"];
const TRAY_KEYS: [&str; 9] = ["tray", "kb", "battery", "audio", "bt", "wifi", "vpn", "clock", "notifs"];

fn power_name(k: &str) -> &'static str {
    match k {
        "lock" => t("блокировка"),
        "sleep" => t("сон"),
        "logout" => t("выход"),
        "reboot" => t("ребут"),
        _ => t("выкл"),
    }
}

fn tray_name(k: &str) -> &'static str {
    match k {
        "tray" => t("трей"),
        "kb" => t("раскладка"),
        "battery" => t("батарея"),
        "audio" => t("звук"),
        "bt" => "Bluetooth",
        "wifi" => t("сеть"),
        "vpn" => "VPN",
        "clock" => t("часы"),
        _ => t("уведомления"),
    }
}

// порядок — ключ order (массив); спрятанные — либо отдельный ключ hidden, либо «нет в order» (меню питания)
// the order is the order key (an array); hidden ones are either a separate hidden key or "not in order" (the power menu)
fn order_editor(r: &mut Rows, title: &str, hint: &str, order_key: &'static str, hidden_key: Option<&'static str>,
                keys: &[&'static str], name: fn(&str) -> &'static str) {
    order_editor_d(r, title, hint, order_key, hidden_key, keys, name, &[]);
}

// то же, но с тем, что спрятано, пока ключа ещё нет (плитки быстрых настроек) / the same, with what's hidden while the key
// doesn't exist yet (the quick settings tiles)
#[allow(clippy::too_many_arguments)]
fn order_editor_d(r: &mut Rows, title: &str, hint: &str, order_key: &'static str, hidden_key: Option<&'static str>,
                  keys: &[&'static str], name: fn(&str) -> &'static str, default_hidden: &[&str]) {
    let th = r.th;
    let read = |k: &str| -> Option<Vec<String>> {
        th.settings.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
    };
    let order = read(order_key).filter(|l| !l.is_empty()).unwrap_or_else(|| keys.iter().map(|s| s.to_string()).collect());
    let mut all = order.clone();
    for k in keys {
        if !all.iter().any(|x| x == k) {
            all.push(k.to_string());
        }
    }
    let hidden: Vec<String> = match hidden_key {
        Some(h) => read(h).unwrap_or_else(|| default_hidden.iter().map(|s| s.to_string()).collect()),
        None => all.iter().filter(|k| !order.contains(k)).cloned().collect(),
    };
    r.note(title, hint);
    // prismshell: порядок — перетаскиванием за строку (неко, 19.11: «стрелки заменить на перетаскивание»). Пока тянут, список
    // сразу показан в будущем порядке, а тянущаяся строка подсвечена; места (строки-слоты) не двигаются, поэтому перетаскивание
    // держится за своё место, а не за уезжающий виджет / the order by dragging a row (neko, 19 Nov: "replace the arrows with
    // drag-and-drop"). While dragging, the list shows the future order right away and the dragged row is lit; the slots don't
    // move, so the drag holds on to its slot, not to a widget that moves away
    let drag = ORDER_DRAG.with(|d| d.get()).filter(|(key, _, _)| *key == order_key);
    let shown_order: Vec<String> = match drag {
        Some((_, from, to)) if from < all.len() && to < all.len() => {
            let mut l = all.clone();
            crate::favs::reorder(&mut l, from, to);
            l
        }
        _ => all.clone(),
    };
    let n = all.len();
    for (i, k) in shown_order.iter().enumerate() {
        let on = !hidden.contains(k);
        let bs = (ctl() * 0.86).round();
        let small = |id: &'static str, glyph: &'static str, enabled: bool, f: Box<dyn Fn()>, hov: &Hover, th: &Theme| -> Box<dyn Widget> {
            Box::new(crate::motion::pressable(Rectangle::new().width(bs).height(bs).radius(bs / 2.0)
                .fill(if hov.is(id) && enabled { th.accent.a(0.34) } else { th.tonal_hi() })
                .opacity(if enabled { 1.0 } else { 0.35 })
                .cursor(Pointer).align_child(Center, Center)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |_| if enabled { f() })
                .child(icon(glyph, bs * 0.38, th.accent.c())), id))
        };
        // записать новый порядок и спрятанные / write the new order and the hidden ones
        let save = move |all: Vec<String>, hidden: Vec<String>| {
            match hidden_key {
                Some(h) => {
                    set_setting(order_key, json!(all));
                    set_setting(h, json!(hidden));
                }
                None => {
                    let shown: Vec<String> = all.into_iter().filter(|x| !hidden.contains(x)).collect();
                    set_setting(order_key, json!(shown));
                }
            }
        };
        let toggle: Box<dyn Fn()> = {
            let (all, hidden, k) = (all.clone(), hidden.clone(), k.clone());
            Box::new(move || {
                let mut h = hidden.clone();
                if let Some(p) = h.iter().position(|x| *x == k) {
                    h.remove(p);
                } else {
                    h.push(k.clone());
                }
                save(all.clone(), h);
            })
        };
        let visible = all.len() - hidden.len();
        let can_hide = !on || visible > 1;
        let lit = drag.is_some_and(|(_, _, to)| to == i);
        // ручка: шесть точек / the handle: six dots
        let dot = (bs * 0.09).max(2.0).round();
        let grip_col = if lit { r.th.accent.c() } else { r.th.text_dim.c() };
        let dots: Vec<Box<dyn Widget>> = (0..3).map(|_| Box::new(Row::new(vec![
            Box::new(Rectangle::new().width(dot).height(dot).radius(dot / 2.0).fill(grip_col)) as Box<dyn Widget>,
            Box::new(Rectangle::new().width(dot).height(dot).radius(dot / 2.0).fill(grip_col)),
        ]).gap(dot)) as Box<dyn Widget>).collect();
        let grip = Rectangle::new().width(bs).height(bs).align_child(Center, Center).child(Column::new(dots).gap(dot));
        let controls = Row::new(vec![
            small(crate::ui::id(format!("set-{order_key}-eye-{k}")), if on { "eye" } else { "eye_off" }, can_hide, toggle, r.hov, r.th),
            Box::new(grip),
        ]).gap(10.0).align(Center);
        let title_text = if on { format!("{}. {}", i + 1, name(k)) } else { format!("{}. {} · {}", i + 1, name(k), t("спрятано")) };
        let (row, rh) = r.row(&title_text, "", Box::new(controls), bs * 2.0 + 10.0);
        let pitch = rh + crate::parts::TILE_GAP;
        let (all2, hidden2) = (all.clone(), hidden.clone());
        let slot = i;
        let row = row
            .fill(if lit { r.th.accent.a(0.16) } else { Color::TRANSPARENT })
            .radius(if lit { 14.0 } else { 0.0 })
            .border(if lit { 1.5 } else { 0.0 }, r.th.accent.a(0.6))
            .cursor(amane::Cursor::Grab)
            .on_drag(move |p| {
                let to = (slot as f32 + ((p.y - rh / 2.0) / pitch).round()).clamp(0.0, (n - 1) as f32) as usize;
                let cur = ORDER_DRAG.with(|d| d.get());
                let next = match cur {
                    Some((key, from, _)) if key == order_key => (key, from, to),
                    _ => (order_key, slot, to),
                };
                if cur != Some(next) {
                    ORDER_DRAG.with(|d| d.set(Some(next)));
                    amane::request_frame();
                }
            })
            .on_release(move || {
                let cur = ORDER_DRAG.with(|d| d.take());
                if let Some((key, from, to)) = cur {
                    if key == order_key && from != to {
                        let mut l = all2.clone();
                        crate::favs::reorder(&mut l, from, to);
                        save(l, hidden2.clone());
                    }
                }
                amane::request_frame();
            });
        r.push((row, rh));
    }
}

thread_local! {
    // перетаскивание в списке порядка: ключ списка, откуда, куда / a drag in an order list: the list's key, from, to
    static ORDER_DRAG: Cell<Option<(&'static str, usize, usize)>> = const { Cell::new(None) };
}

// ─── окно / the window ───

// запись сочетания: окно забирает все клавиши (даже сочетания mango), ждёт настоящую клавишу с модификаторами; Esc — отмена,
// Backspace — убрать это сочетание; занятое — спросить, заменить ли / recording a shortcut: the window takes every key (even
// mango's shortcuts) and waits for a real key with modifiers; Esc cancels, Backspace removes this shortcut; a taken one asks
// whether to replace
fn start_capture(c: Capture) {
    amane::unfocus_text();
    CAPTURE.with(|x| *x.borrow_mut() = Some(c));
    amane::grab_keys(ID, true);
    amane::request_frame();
}

fn stop_capture() {
    CAPTURE.with(|x| *x.borrow_mut() = None);
    amane::grab_keys(ID, false);
    amane::request_frame();
}

// записать сочетание в конфиг / write the shortcut into the config
fn apply_capture(c: &Capture, mods: &str, key: &str) {
    // «отпустить» (bindr) — только для одного модификатора; обычная клавиша — обычный бинд / "release" (bindr) is only for a lone
    // modifier; an ordinary key gets an ordinary bind
    let lone = amane::Chord { key: key.to_string(), ..Default::default() }.is_modifier();
    let kind = if c.kind == "bindr" && !lone { "bind" } else { c.kind.as_str() };
    let line = crate::keys::line_of(kind, mods, key, &c.action);
    if c.line.is_empty() {
        crate::keys::add(c.after.as_deref(), line);
    } else {
        crate::keys::replace(&c.line, Some(line));
    }
}

fn capture_key(k: Key) {
    let Some(c) = CAPTURE.with(|x| x.borrow().clone()) else { return };
    let Some(chord) = amane::last_chord() else { return };
    if std::env::var_os("PRISMSHELL_DEBUG_KEYS").is_some() {
        eprintln!("prismshell: запись сочетания / recording: {k:?} {chord:?}");
    }
    let bare = !chord.ctrl && !chord.alt && !chord.shift && !chord.logo;
    // занято и ждём ответа: Enter — заменить, Esc — отмена / taken and waiting: Enter replaces, Esc cancels
    if let Some((mods, key, owner, _)) = &c.clash {
        match k {
            Key::Enter => {
                crate::keys::replace(owner, None);
                apply_capture(&c, mods, key);
                stop_capture();
            }
            Key::Escape => stop_capture(),
            _ => {}
        }
        return;
    }
    if bare && k == Key::Escape {
        stop_capture();
        return;
    }
    // одних модификаторов мало — ждём клавишу / modifiers alone aren't enough: wait for the key
    if chord.is_modifier() {
        return;
    }
    if bare && k == Key::Backspace && !c.line.is_empty() {
        crate::keys::replace(&c.line, None);
        stop_capture();
        return;
    }
    let mods = crate::keys::mods_of(&chord);
    match crate::keys::taken(&mods, &chord.key, &c.line) {
        // то же действие уже на этом сочетании — менять нечего / the same action is already on it: nothing to change
        Some((owner, _)) if owner.action == c.action => stop_capture(),
        Some((owner, who)) => {
            CAPTURE.with(|x| if let Some(x) = x.borrow_mut().as_mut() {
                x.clash = Some((mods, chord.key.clone(), owner.line.clone(), who));
            });
            amane::request_frame();
        }
        None => {
            apply_capture(&c, &mods, &chord.key);
            stop_capture();
        }
    }
}

fn on_key(k: Key) {
    if CAPTURE.with(|c| c.borrow().is_some()) {
        capture_key(k);
        return;
    }
    let cur = Ui::read().settings_tab;
    let chord = amane::last_chord();
    let (ctrl, alt) = chord.as_ref().map_or((false, false), |c| (c.ctrl, c.alt));
    match k {
        Key::Escape => {
            // настройки — обычное окно, Esc его не закрывает (неко, 19.11): список, поиск, потом «назад» к главной
            // the settings are an ordinary window, Esc doesn't close it (neko, 19 Nov): a dropdown, the search, then "back" to the home
            if DROP.with(|d| d.borrow().is_some()) {
                close_drop();
            } else if !TextInput::text(SEARCH).is_empty() {
                TextInput::set_text(SEARCH, "");
                amane::request_frame();
            } else {
                go_back();
            }
        }
        // Alt+← — назад, как в браузере / Alt+← goes back, as in a browser
        Key::Left if alt => {
            go_back();
        }
        // Enter в поиске — первая страница, где что-то нашлось / Enter in the search opens the first page with a hit
        Key::Enter if !TextInput::text(SEARCH).trim().is_empty() => {
            if let Some(i) = FIRST_HIT.with(Cell::get) {
                open_section(i);
                // большой раздел откроется на подстранице с найденным, маленький — целиком (view решит)
                // a big section opens on the sub-page with the hit, a small one whole (the view decides)
                if let Some(g) = FIRST_GROUP.with(|f| f.borrow().clone()) {
                    SUB.with(|s| *s.borrow_mut() = Some(g));
                    INDEX_AT.with(|a| a.set(0.0));
                }
                if let Some(t) = FIRST_TITLE.with(|f| f.borrow().clone()) {
                    FLASH.with(|f| *f.borrow_mut() = Some((t, Instant::now())));
                    FLASH_SCROLL.with(|f| f.set(true));
                }
            }
        }
        Key::Up if !ctrl => set_tab(cur.saturating_sub(1)),
        Key::Down if !ctrl => set_tab(cur + 1),
        // Ctrl+PageUp / Ctrl+PageDown — соседний раздел / the neighbouring section
        Key::Other if ctrl => match chord.as_ref().map(|c| c.key.as_str()) {
            Some("Prior" | "Page_Up") => set_tab(cur.saturating_sub(1)),
            Some("Next" | "Page_Down") => set_tab(cur + 1),
            _ => {}
        },
        // набор сразу ищет, как в меню приложений: буква уходит в поиск, и поле забирает клавиатуру (неко, 15.11)
        // typing searches right away, like the app menu: the letter goes into the search and the field takes the keyboard
        // (neko, 15 Nov)
        Key::Character(ch) if !ch.is_control() && !ctrl && !alt => {
            let mut q = TextInput::text(SEARCH);
            q.push(ch);
            TextInput::set_text(SEARCH, &q);
            SEARCH_FOCUS.store(true, std::sync::atomic::Ordering::Relaxed);
            amane::request_frame();
        }
        _ => {}
    }
}

static SEARCH_FOCUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const CONTENT_MAX: f32 = 960.0;

// ─── раскладка в духе Android-настроек (Project-InfinityX-Desktop, неко, 10.12) / the layout after Android's settings ───
// Главная — приветствие, поиск с круглой картинкой (аватар → «Пользователь») и разделы строками: цветной круглый значок, название,
// подпись серым; строки сгруппированы карточками. Окно от TWO_PANE шириной — два столбца: главная слева, открытая страница справа.
// Уже — одна панель за раз: главная, а по щелчку — страница с кнопкой «назад» в заголовке; Esc или Alt+← — назад. Поиск
// показывает найденное с подписью «Страница › Группа», Enter открывает первую найденную страницу.
// The home is a greeting, a search with a round picture (the avatar → "User") and the sections as rows: a coloured round icon, the
// name, a grey caption; rows grouped in cards. A window at least TWO_PANE wide has two columns: the home on the left, the open
// page on the right. Narrower, one pane at a time: the home, and after a click the page with a back button in its header; Esc or
// Alt+← goes back. The search shows what it found captioned "Page › Group", Enter opens the first page it found.
const TWO_PANE: f32 = 900.0;

thread_local! {
    // в узком окне открыта страница (а не главная) / in a narrow window a page is open (not the home)
    static PAGE_OPEN: Cell<bool> = const { Cell::new(false) };
    // первая страница, где поиск что-то нашёл (для Enter) / the first page where the search found something (for Enter)
    static FIRST_HIT: Cell<Option<usize>> = const { Cell::new(None) };
    // и группа, где нашлось первое: Enter открывает сразу её подстраницу / and the group of the first hit: Enter opens its sub-page
    static FIRST_GROUP: RefCell<Option<String>> = const { RefCell::new(None) };
    static FIRST_TITLE: RefCell<Option<String>> = const { RefCell::new(None) };
    // строка, которую подсветить, и когда начали / the row to flash and when it began
    static FLASH: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
    static FLASH_SCROLL: Cell<bool> = const { Cell::new(false) };
    // открытая подстраница (подпись группы) и где стояло оглавление / the open sub-page (a group caption) and where the index stood
    static SUB: RefCell<Option<String>> = const { RefCell::new(None) };
    static INDEX_AT: Cell<f32> = const { Cell::new(0.0) };
}

// группы главной; пустое название — карточка без подписи / the home's groups; an empty name is a card with no caption
fn home_groups() -> [(&'static str, &'static [Section]); 6] {
    [
        ("", &[Section::User]),
        (t("Внешний вид"), &[Section::Showcase, Section::Look, Section::Text, Section::Bar, Section::Menu]),
        (t("Окна и ввод"), &[Section::Windows, Section::Input]),
        (t("Устройство"), &[Section::Screen, Section::Power, Section::Lock, Section::Music, Section::Notifs]),
        (t("Сеть и программы"), &[Section::Vpn, Section::Apps]),
        ("", &[Section::System, Section::About]),
    ]
}

impl Section {
    // свой оттенок у каждого раздела, насыщенность и светлота — от акцента палитры: в монохроме значки серые, как и всё
    // each section its own hue, the saturation and lightness from the palette's accent: in monochrome the icons are grey like
    // everything else
    fn hue(self) -> f32 {
        match self {
            Section::User => 0.0,
            Section::Showcase => 300.0,
            Section::Look => 330.0,
            Section::Text => 200.0,
            Section::Bar => 265.0,
            Section::Menu => 35.0,
            Section::Windows => 175.0,
            Section::Input => 220.0,
            Section::Keys => 290.0,
            Section::Screen => 48.0,
            Section::Power => 130.0,
            Section::Lock => 355.0,
            Section::Music => 310.0,
            Section::Notifs => 20.0,
            Section::Vpn => 155.0,
            Section::Apps => 235.0,
            Section::System => 250.0,
            Section::About => 280.0,
        }
    }

    fn tint(self, th: &Theme) -> (Color, Color) {
        let (_, s, l) = crate::theme::to_hsl(th.accent);
        let fill = crate::theme::from_hsl(self.hue(), s.min(0.75), l.clamp(0.42, 0.72));
        // значок — тёмным на светлом круге и наоборот / the glyph dark on a light circle and the other way round
        let ink = if l > 0.55 { crate::theme::from_hsl(self.hue(), s.min(0.6), 0.16) } else { crate::theme::from_hsl(self.hue(), 0.25, 0.97) };
        (fill.c(), ink.c())
    }
}

fn open_section(i: usize) {
    TextInput::set_text(SEARCH, "");
    close_drop();
    set_tab(i);
    PAGE_OPEN.with(|p| p.set(true));
    amane::request_frame();
}

// подстраница: открывается сверху; оглавление помнит, где было / a sub-page opens at the top; the index remembers where it was
fn open_sub(caption: &str) {
    INDEX_AT.with(|a| a.set(amane::ScrollArea::offset("settings-list")));
    SUB.with(|s| *s.borrow_mut() = Some(caption.to_string()));
    amane::ScrollArea::set_offset("settings-list", 0.0);
    close_drop();
    amane::request_frame();
}

fn leave_sub() -> bool {
    if SUB.with(|s| s.borrow_mut().take()).is_none() {
        return false;
    }
    amane::ScrollArea::set_offset("settings-list", INDEX_AT.with(Cell::get));
    close_drop();
    amane::request_frame();
    true
}

fn go_back() -> bool {
    // с подстраницы — в оглавление раздела / from a sub-page back to the section's index
    if leave_sub() {
        return true;
    }
    let was = PAGE_OPEN.with(|p| p.replace(false));
    if was {
        close_drop();
        amane::request_frame();
    }
    was
}

// приветствие по времени суток / a greeting by the time of day
fn greeting() -> String {
    use chrono::Timelike;
    let hour = chrono::Local::now().hour();
    let hi = match hour {
        5..=11 => t("Доброе утро"),
        12..=16 => t("Добрый день"),
        17..=22 => t("Добрый вечер"),
        _ => t("Доброй ночи"),
    };
    format!("{hi}, {}", crate::user::display_name())
}

// строка раздела на главной: цветной круг со значком, название и подпись / a section row on the home: a coloured circle with an
// icon, the name and a caption
#[allow(clippy::too_many_arguments)]
fn home_row(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, i: usize, sec: Section, on: bool, chevron: bool, base: Color,
            corners: (f32, f32)) -> Rectangle {
    let id = crate::ui::id(format!("set-home-{i}"));
    let h = (sz.item() * 1.18).round();
    let d = (h * 0.62).round();
    let fill = if on { th.accent.c() } else if hov.is(id) { th.card_hi.c() } else { base };
    let (ink, dim) = if on { (th.on_accent.c(), th.on_accent.a(0.78)) } else { (th.text.c(), th.text_dim.c()) };
    let pic: Box<dyn Widget> = if sec == Section::User {
        Box::new(crate::user::widget(th, d))
    } else {
        let (circle, glyph) = sec.tint(th);
        Box::new(Rectangle::new().width(d).height(d).radius(amane::Round).fill(circle).align_child(Center, Center).child(icon(sec.glyph(), d * 0.52, glyph)))
    };
    let (title, sub) = if sec == Section::User {
        let (name, login) = (crate::user::display_name(), crate::user::login());
        (name.clone(), if name != login { format!("@{login} · {}", sec.sub()) } else { sec.sub().to_string() })
    } else {
        (sec.title().to_string(), sec.sub().to_string())
    };
    let side = (h * 0.24).round();
    let text_w = (w - side * 2.0 - d - 14.0 - if chevron { 26.0 } else { 0.0 }).max(60.0);
    let mut row: Vec<Box<dyn Widget>> = vec![
        pic,
        Box::new(gap(14.0, 1.0)),
        Box::new(Rectangle::new().width(text_w).height(h).align_child(amane::Start, Center).child(Column::new(children![
            label(title, (14.5 * sz.s).clamp(14.0, 17.0), ink).weight(amane::Weight::Bold).elide(),
            label(sub, (12.0 * sz.s).clamp(11.5, 14.0), dim).elide(),
        ]).gap(3.0).width(Parent))),
    ];
    if chevron {
        row.push(Box::new(gap(Parent, 1.0)));
        row.push(Box::new(icon("chevron_right", 16.0, dim)));
    }
    crate::parts::tile(Rectangle::new().width(w).height(h).fill(fill).cursor(Pointer)
        .padding(Padding { top: 0.0, right: side, bottom: 0.0, left: side }).align_child(amane::Start, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| open_section(i)), corners)
        .child(Row::new(row).align(Center).width(Parent))
}

// группы главной карточками / the home's groups as cards
#[allow(clippy::too_many_arguments)]
fn home_cards(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, tab: usize, show_on: bool, chevron: bool, base: Color) -> Vec<Box<dyn Widget>> {
    let mut out: Vec<Box<dyn Widget>> = Vec::new();
    for (name, secs) in home_groups() {
        if !out.is_empty() {
            out.push(Box::new(gap(1.0, if name.is_empty() { 14.0 } else { 18.0 })));
        }
        if !name.is_empty() {
            out.push(Box::new(Rectangle::new().width(w).height(22.0).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 6.0 })
                .align_child(amane::Start, amane::End)
                .child(label(name, (12.5 * sz.s).clamp(12.0, 15.0), th.text_dim.c()).weight(amane::Weight::Bold))));
            out.push(Box::new(gap(1.0, 8.0)));
        }
        let n = secs.len();
        let rows: Vec<Box<dyn Widget>> = secs.iter().enumerate().map(|(k, sec)| {
            let i = ALL.iter().position(|x| x == sec).unwrap_or(0);
            Box::new(home_row(th, hov, sz, w, i, *sec, show_on && i == tab, chevron, base,
                crate::parts::tile_corners(k, n, sz.tile_r() + 4.0))) as Box<dyn Widget>
        }).collect();
        out.push(Box::new(Column::new(rows).gap(crate::parts::TILE_GAP)));
    }
    out
}

// шапка главной: приветствие, поиск и круглая картинка / the home's header: the greeting, the search and the round picture
fn home_header(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, take: bool) -> (Column, f32) {
    let c = sz.ctl();
    let gs = (21.0 * sz.s).clamp(19.0, 28.0).round();
    let pic_d = (c + 6.0).round();
    let user_i = ALL.iter().position(|x| *x == Section::User).unwrap_or(0);
    let pic_id = crate::ui::id("set-home-avatar");
    let pic = Rectangle::new().width(pic_d).height(pic_d).radius(amane::Round).cursor(Pointer)
        .on_hover(move |inside| Hover::set(pic_id, inside))
        .on_click(move |_| open_section(user_i))
        .align_child(Center, Center)
        .child(crate::user::widget(th, if hov.is(pic_id) { pic_d } else { pic_d - 4.0 }));
    let search = Rectangle::new().width(w - pic_d - 10.0).height(pic_d).align_child(amane::Start, Center)
        .child(crate::parts::search_ex(th, sz, SEARCH, t("найти настройку…"), None, take));
    let h = gs * 1.4 + 10.0 + pic_d;
    (Column::new(children![
        Rectangle::new().width(w).height(gs * 1.4).align_child(amane::Start, Center)
            .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 4.0 })
            .child(crate::ui::heading(greeting(), gs, th.text.c()).elide()),
        gap(1.0, 10.0),
        Row::new(children![search, gap(10.0, 1.0), pic]).align(Center),
    ]).width(Parent), h)
}

// заголовок страницы: крупный, но не во весь экран, как было (неко, 10.12: «настройки выглядят херово») / the page's heading:
// big, but not screen-filling as it was (neko, 10 Dec: "the settings look like crap")
fn page_title(th: &Theme, sz: crate::parts::Sz, title: &str, sub: &str) -> (Column, f32) {
    let (hs, ss) = ((32.0 * sz.s).clamp(26.0, 42.0).round(), sz.sub());
    let h = hs * 1.3 + ss * 1.4 + 6.0 + 18.0;
    (Column::new(children![
        crate::ui::heading(title, hs, th.text.c()),
        gap(1.0, 6.0),
        label(sub.to_string(), ss, th.text_dim.c()),
        gap(1.0, 12.0),
    ]), h)
}

// кнопка «назад» в заголовке страницы (узкое окно) / the back button in the page's header (a narrow window)
fn back_button(th: &Theme, hov: &Hover, sz: crate::parts::Sz, f: impl Fn() + 'static) -> Rectangle {
    let d = sz.ctl();
    let id = crate::ui::id("set-back");
    Rectangle::new().width(d).height(d).radius(amane::Round).fill(if hov.is(id) { th.card_hi.c() } else { th.frame_hi.c() }).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .align_child(Center, Center).child(icon("chevron_left", d * 0.42, th.text.c()))
}

fn view() -> Window {
    // размер интерфейса: строим в логическом размере, рисуем увеличенным (ui::zoomed) / the interface size: lay out at the logical
    // size, draw enlarged (ui::zoomed)
    let zk = crate::ui::zoom_k();
    let (ww, wh) = crate::ui::window_size_or((900.0, 640.0));
    let (w, h) = (ww / zk, wh / zk);
    SCALE.with(|c| c.set(crate::parts::Sz::of(h).s));
    let s = sc();
    let th = Theme::read();
    let hov = Hover::read();
    // настройки говорят на «квадратном» диалекте — своё скругление, не равное окнам / the settings speak the "square" dialect: their
    // own rounding, not the windows' equal one
    amane::set_radius_family(Some(crate::parts::family_radius(sz())));
    let tab = Ui::read().settings_tab.min(ALL.len() - 1);
    let sz = sz();
    let pad = sz.pad();
    let two = w >= TWO_PANE;
    let query = TextInput::text(SEARCH).trim().to_lowercase();
    let searching = !query.is_empty();
    let take = SEARCH_FOCUS.swap(false, std::sync::atomic::Ordering::Relaxed);
    let page_open = !two && !searching && PAGE_OPEN.with(Cell::get);

    // страница (или найденное) — строками настроек шириной cw / the page (or the search results) as settings rows cw wide
    let (cl, cr) = sz.margins();
    let home_w = if two { (w * 0.36).clamp(300.0, 400.0).round() } else { w };
    let page_w = if two { w - home_w } else { w };
    // в узком окне с поиском найденное идёт под шапкой главной, той же ширины / in a narrow window the search results go under the
    // home's header, at the same width
    let narrow_inner = (w - 2.0 * pad).min(720.0);
    let cw = if !two && searching { narrow_inner + 12.0 } else { (page_w - cl - cr).min(CONTENT_MAX * s.clamp(1.0, 1.35)) };
    let page = |heading: bool| -> Vec<Box<dyn Widget>> {
        DENSE.with(|d| d.set(CONTENT_K));
        let mut rows = Rows::blank(&th, &hov, cw - 12.0, if searching { Some(query.clone()) } else { None });
        let mut head: Vec<Box<dyn Widget>> = Vec::new();
        if searching {
            let mut first = None;
            let mut first_group = None;
            let mut first_title = None;
            for (i, sec) in ALL.iter().enumerate() {
                // витрина — картинки, а не строки: в поиске её нечего искать, а строить её дорого / the showcase is pictures,
                // not rows: nothing to find there, and it's costly to build
                if *sec == Section::Showcase {
                    continue;
                }
                rows.pending_section = Some(sec.title().to_string());
                rows.pending_group = None;
                rows.cur_caption.clear();
                rows.first_group = None;
                rows.first_title = None;
                let before = rows.found;
                section(&mut rows, *sec);
                if first.is_none() && rows.found > before {
                    first = Some(i);
                    first_group = rows.first_group.clone();
                    first_title = rows.first_title.clone();
                }
            }
            FIRST_HIT.with(|f| f.set(first));
            FIRST_GROUP.with(|f| *f.borrow_mut() = first_group);
            FIRST_TITLE.with(|f| *f.borrow_mut() = first_title);
        } else {
            let sec = ALL[tab];
            // сначала оглавление: большой раздел делится на подстраницы / the index first: a big section splits into sub-pages
            let mut ix = Rows::blank(&th, &hov, cw - 12.0, None);
            ix.index = Some(Vec::new());
            section(&mut ix, sec);
            let groups = ix.index.take().unwrap_or_default();
            let big = groups.len() >= SUB_GROUPS && groups.iter().map(|g| g.rows).sum::<usize>() >= SUB_ROWS;
            let sub = SUB.with(|s| s.borrow().clone()).filter(|c| big && groups.iter().any(|g| &g.caption == c && (g.rows > 1 || g.grows)));
            let (title, subtitle) = match &sub {
                Some(c) => (capital(c), sec.title().to_string()),
                None => (sec.title().to_string(), sec.sub().to_string()),
            };
            if heading {
                let (hd, hh) = page_title(&th, sz, &title, &subtitle);
                if two && sub.is_none() {
                    head.push(Box::new(hd));
                } else {
                    head.push(Box::new(Rectangle::new().width(cw - 12.0).height(hh).child(Row::new(children![
                        back_button(&th, &hov, sz, || { go_back(); }),
                        gap(14.0, 1.0),
                        hd,
                    ]).align(Center))));
                }
            }
            if let Some(c) = sub {
                rows.only = Some(vec![c]);
                section(&mut rows, sec);
            } else if big {
                // строки вне групп и группы из одной строки — прямо тут, сверху; остальные группы — ссылками (как на Android:
                // ради одного пункта на страницу не ходят) / rows outside the groups and one-row groups stay right here on top;
                // the other groups become links (as on Android: nobody goes to a page for one item)
                SUB.with(|s| *s.borrow_mut() = None);
                let (inline, linked): (Vec<SubGroup>, Vec<SubGroup>) = groups.into_iter().partition(|g| g.rows <= 1 && !g.grows);
                if inline.is_empty() {
                    rows = ix;
                } else {
                    rows.only = Some(inline.iter().map(|g| g.caption.clone()).collect());
                    rows.keep_loose = true;
                    section(&mut rows, sec);
                    rows.only = None;
                }
                rows.links(sec, &linked);
            } else {
                SUB.with(|s| *s.borrow_mut() = None);
                section(&mut rows, sec);
            }
        }
        rows.flush();
        // найденное по Enter — в поле зрения, один раз: строка встаёт на треть высоты от верха
        // what Enter found comes into view, once: the row lands a third of the way down
        if let Some(y) = rows.flash_y
            && FLASH_SCROLL.with(|f| f.replace(false))
        {
            let head_h = if heading { page_title(&th, sz, "", "").1 } else { 0.0 };
            amane::ScrollArea::set_offset("settings-list", (head_h + y - h / 3.0).max(0.0));
            amane::request_frame();
        }
        let found = rows.found;
        let mut list = head;
        list.append(&mut rows.out);
        DENSE.with(|d| d.set(1.0));
        if searching && found == 0 {
            list.push(Box::new(Rectangle::new().width(Parent).height(120.0).align_child(Center, Center)
                .child(label(crate::l10n::vs(format!("{}«{query}»", t("ничего не нашлось по запросу ")),
                    format!("{}«{query}». {}", t("ничего не найдено: "), t("ты уверен{а}, что оно было?"))), 13.0, th.text_dim.c()))));
        }
        list.push(Box::new(gap(1.0, 24.0)));
        list
    };
    let top = sz.top();

    let body: Box<dyn Widget> = if two {
        // ── два столбца: главная своей зоной слева, страница справа / two columns: the home as its own zone, the page on the right ──
        let inner = home_w - 2.0 * pad;
        let (header, hh) = home_header(&th, &hov, sz, inner, take);
        let cards = home_cards(&th, &hov, sz, inner, tab, !searching, false, th.frame_hi.c());
        let list = ScrollArea::new("set-home", Column::new(cards).width(Parent)).width(Parent).height(h - 2.0 * pad - hh - pad);
        let home = crate::parts::zone(&th, sz, home_w, h, false, Column::new(children![header, gap(1.0, pad), list]).width(Parent));
        let mut right = page(true);
        if searching {
            right.insert(0, Box::new(page_title(&th, sz, t("Поиск"), &format!("«{query}» · {}", t("Enter — открыть первое"))).0));
        }
        let content = Rectangle::new().width(page_w).height(h).padding(Padding { top, right: cr, bottom: 0.0, left: cl })
            .child(ScrollArea::new("settings-list", Column::new(right).width(Parent)).width(Parent).height(h - top));
        Box::new(Row::new(children![home, content]))
    } else if page_open {
        // ── узко: только страница, с «назад» / narrow: just the page, with "back" ──
        Box::new(Rectangle::new().width(w).height(h).padding(Padding { top, right: cr, bottom: 0.0, left: cl })
            .child(ScrollArea::new("settings-list", Column::new(page(true)).width(Parent)).width(Parent).height(h - top)))
    } else {
        // ── узко: главная; при поиске под шапкой — найденное / narrow: the home; while searching, the results under the header ──
        let inner = narrow_inner;
        let (header, hh) = home_header(&th, &hov, sz, inner, take);
        let below: Vec<Box<dyn Widget>> = if searching { page(false) } else { home_cards(&th, &hov, sz, inner, tab, false, true, th.surface.c()) };
        let list = ScrollArea::new("set-home", Column::new(below).width(Parent)).width(Parent).height(h - top - hh - pad);
        Box::new(Rectangle::new().width(w).height(h).padding(Padding { top, right: pad, bottom: 0.0, left: pad }).align_child(Center, amane::Start)
            .child(Rectangle::new().width(inner).height(h - top).child(Column::new(children![header, gap(1.0, pad), list]).width(Parent))))
    };

    drop(hov);
    Window::new()
        .title(t("Настройки PrismShell"))
        .app_id(ID)
        .size(900.0, 640.0)
        .on_key(on_key)
        .child(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c())
            .on_move(|p| crate::barpop::track_window_pointer(ID, p.x, p.y))
            .child(crate::ui::zoomed(w, h, zk, body)))
}

// ─── поиск по настройкам / searching the settings ───

// синонимы: начало слова запроса → что ещё искать (неко: «не все помнят точные названия»: «громкость» найдёт звук, «тёмная
// тема» — цвета, «гасить» — простой) / synonyms: a query word's start → what else to look for (neko: "not everyone remembers the
// exact names": "volume" finds sound, "dark theme" finds colours, "screen off" finds idle)
const SYNONYMS: &[(&str, &[&str])] = &[
    ("громк", &["звук", "sound"]), ("volum", &["звук", "sound"]), ("тих", &["звук", "sound"]),
    ("тёмн", &["цвет", "colour", "color"]), ("темн", &["цвет", "colour", "color"]), ("dark", &["цвет", "colour", "color"]),
    ("светл", &["цвет", "colour", "color"]), ("тем", &["цвет", "colour", "набор"]), ("theme", &["цвет", "colour", "preset"]),
    ("гас", &["простой", "idle", "экран"]), ("выключ экран", &["простой", "idle"]), ("screen off", &["idle", "простой"]),
    ("яркост", &["экран", "screen", "brightness"]), ("bright", &["экран", "screen"]),
    ("вайф", &["сеть", "wi-fi", "network"]), ("wifi", &["wi-fi", "сеть", "network"]), ("интернет", &["сеть", "network", "vpn"]),
    ("блют", &["bluetooth"]), ("наушн", &["bluetooth", "звук", "вывод"]),
    ("раскладк", &["клавиатур", "keyboard", "язык ввода"]), ("layout", &["keyboard", "клавиатур"]),
    ("пароль", &["блокировк", "lock"]), ("сон", &["питание", "простой", "sleep"]), ("спящ", &["сон", "питание", "sleep"]),
    ("батаре", &["питание", "power", "заряд"]), ("заряд", &["питание", "power"]),
    ("прозрачн", &["непрозрачн", "opacity"]), ("размыт", &["blur", "размыт"]), ("blur", &["размыт"]),
    ("угл", &["скругл", "radius", "corner"]), ("radius", &["скругл"]), ("скругл", &["radius", "corner"]),
    ("анимац", &["движен", "motion", "скорость анимаций"]), ("animat", &["motion", "движен"]),
    ("мыш", &["курсор", "cursor", "указател"]), ("курсор", &["cursor", "мыш"]),
    ("таскбар", &["панел", "bar"]), ("панел", &["bar"]), ("dock", &["панел", "bar"]),
    ("шрифт", &["font", "текст"]), ("font", &["шрифт"]),
    ("уведомл", &["notification", "не беспокоить"]), ("notif", &["уведомл"]),
    ("горяч", &["сочетан", "клавиш", "keybind"]), ("хоткей", &["сочетан", "клавиш"]), ("bind", &["сочетан", "shortcut"]),
    ("музык", &["mpd", "плеер", "player"]), ("music", &["mpd", "player", "плеер"]), ("эквал", &["eq", "звук"]),
    ("обо", &["wallpaper", "фон"]), ("wallpaper", &["обои"]), ("фон", &["обои", "wallpaper"]),
    ("подтвержд", &["спрашива", "confirm"]), ("confirm", &["спрашива", "ask", "подтвержд"]), ("спрашива", &["подтвержд", "confirm"]),
    ("ребут", &["перезагруз", "restart", "reboot"]), ("reboot", &["перезагруз", "restart"]), ("выход из сеанс", &["выход", "log out"]),
    ("впн", &["vpn"]), ("язык", &["language", "lang"]), ("language", &["язык"]),
];

// подходит ли строка настройки (название + пояснение, в нижнем регистре) под запрос: каждое слово запроса — подстрокой, началом
// слова, с одной-двумя опечатками или через синоним / whether a setting's text (name + hint, lower-case) fits the query: every
// query word as a substring, a word start, with one or two typos, or through a synonym
pub(crate) fn search_match(text: &str, query: &str) -> bool {
    // набрано не в той раскладке — пробуем и те же клавиши в другой / typed in the wrong layout: try the same keys in the other
    search_match_as_is(text, query) || crate::l10n::other_layout(query.trim()).is_some_and(|q| search_match_as_is(text, &q))
}

fn search_match_as_is(text: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase().replace('ё', "е");
    let text = text.replace('ё', "е");
    if q.is_empty() || text.contains(q.as_str()) {
        return true;
    }
    // синоним на весь запрос (например «screen off») / a synonym for the whole query (say "screen off")
    let syn_hit = |w: &str| SYNONYMS.iter().any(|(k, alts)| {
        let k = k.replace('ё', "е");
        (w.starts_with(&k) || (w.len() >= 3 && k.starts_with(w))) && alts.iter().any(|a| text.contains(&a.replace('ё', "е")))
    });
    if syn_hit(&q) {
        return true;
    }
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    q.split_whitespace().all(|w| {
        if text.contains(w) || syn_hit(w) {
            return true;
        }
        let qc: Vec<char> = w.chars().collect();
        if qc.len() < 4 {
            return false;
        }
        let tol = if qc.len() >= 7 { 2 } else { 1 };
        words.iter().any(|t| {
            let tc: Vec<char> = t.chars().take(qc.len()).collect();
            tc.len() + 1 >= qc.len() && crate::launcher::edit_dist(&qc, &tc) <= tol
        })
    })
}

#[cfg(test)]
mod search_tests {
    use super::search_match;

    #[test]
    fn synonyms_typos_and_words() {
        assert!(search_match("громкость звука по умолчанию", "громкость"));
        assert!(search_match("вывод звука", "громкость"));
        assert!(search_match("цвета от обоев", "тёмная тема"));
        assert!(search_match("гасить экран через простой", "гасить"));
        assert!(search_match("скругление окон", "скруглние"));
        assert!(search_match("высота панели", "панель высота"));
        assert!(!search_match("высота панели", "bluetooth"));
        assert!(search_match("спрашивать перед выходом, перезагрузкой и выключением", "подтвержд"));
        assert!(search_match("спрашивать перед выходом, перезагрузкой и выключением", "ребут"));
        assert!(search_match("спрашивать перед выходом, перезагрузкой и выключением", "gjlndth;l"));
    }
}


// ─── пользователь / the user ───

thread_local! {
    // пароль не показан / the password isn't shown
    static PW_SHOW: Cell<bool> = const { Cell::new(false) };
}

const PW_OLD: &str = "user-pw-old";
const PW_NEW: &str = "user-pw-new";
const PW_AGAIN: &str = "user-pw-again";

fn user_section(r: &mut Rows) {
    let th = r.th;
    r.head(t("профиль"), "pets");
    let login = crate::user::login();
    let name = crate::user::display_name();
    let has_face = crate::user::face().exists();
    // аватар крупно и кнопки рядом / the avatar large with the buttons beside it
    let (pick, pw) = crate::parts::tonal_btn(th, r.hov, sz(), "user-pick", "image", t("выбрать картинку…"), pick_avatar);
    let mut ctl_w = 72.0 + 12.0 + pw;
    let mut kids: Vec<Box<dyn Widget>> = vec![Box::new(crate::user::widget(th, 72.0)), Box::new(gap(12.0, 1.0)), Box::new(pick)];
    if has_face {
        let (rm, rw) = crate::parts::tonal_btn(th, r.hov, sz(), "user-unpick", "close", t("убрать"), crate::user::clear_avatar);
        kids.push(Box::new(gap(8.0, 1.0)));
        kids.push(Box::new(rm));
        ctl_w += 8.0 + rw;
    }
    let hint = if name == login { format!("@{login} · {}", t("картинка — в ~/.face: её видят и блокировка, и экраны входа")) }
               else { format!("@{login} · {}", t("картинка — в ~/.face: её видят и блокировка, и экраны входа")) };
    let row = r.row(&name, &hint, Box::new(Row::new(kids).align(Center)), ctl_w);
    r.push(row);
    // имя в системе: то, что видят блокировка, вход и программы / the name in the system: what the lock, login and apps see
    r.input_fn(t("Имя в системе"), t("полное имя в passwd — его видят блокировка, экран входа и программы; логин не меняется; спросит пароль"),
        "user-realname", &crate::user::real_name(), &login, crate::user::set_real_name);
    let cur = crate::user::shape_key(th);
    let opts: Vec<(&str, &str)> = crate::user::SHAPES.iter().map(|(k, v)| (*k, t(v))).collect();
    r.chips(t("Форма аватара"), t("на карточке в настройках и на блокировке"), "avatarShape", &cur, &opts);

    r.head(t("пароль"), "key");
    let st = crate::user::pw_state();
    let show = PW_SHOW.with(|s| s.get());
    pw_field(r, t("Текущий пароль"), "", PW_OLD, show);
    pw_field(r, t("Новый пароль"), t("проверяет сама система (PAM): слишком простой она может не принять"), PW_NEW, show);
    pw_field(r, t("Ещё раз"), "", PW_AGAIN, show);
    let (new, again) = (TextInput::text(PW_NEW), TextInput::text(PW_AGAIN));
    let (status, ok) = match &st {
        crate::user::PwState::Busy => (t("меняю…").to_string(), true),
        crate::user::PwState::Done => (t("пароль сменён — для блокировки и входа теперь новый").to_string(), true),
        crate::user::PwState::Failed(e) => (e.clone(), false),
        crate::user::PwState::Idle if !again.is_empty() && new != again => (t("пароли не совпадают").to_string(), false),
        crate::user::PwState::Idle => (String::new(), true),
    };
    let ready = !TextInput::text(PW_OLD).is_empty() && !new.is_empty() && new == again && st != crate::user::PwState::Busy;
    let (eye, ew) = crate::parts::tonal_btn(th, r.hov, sz(), "user-pw-eye", if show { "eye_off" } else { "eye" },
        if show { t("скрыть") } else { t("показать") }, || PW_SHOW.with(|s| s.set(!s.get())));
    let (go, gw) = crate::parts::tonal_btn(th, r.hov, sz(), "user-pw-go", "key", t("сменить"), move || {
        if ready {
            crate::user::change_password(TextInput::text(PW_OLD), TextInput::text(PW_NEW));
            for id in [PW_OLD, PW_NEW, PW_AGAIN] {
                TextInput::set_text(id, "");
            }
        }
    });
    let go = go.opacity(if ready { 1.0 } else { 0.5 });
    let title = if ok { status.clone() } else { String::new() };
    let hint = if ok { String::new() } else { status };
    let row = r.row(if title.is_empty() && hint.is_empty() { t("Сменить пароль") } else if title.is_empty() { t("Не вышло") } else { &title },
        &hint, Box::new(Row::new(children![eye, gap(8.0, 1.0), go]).align(Center)), ew + 8.0 + gw);
    r.push(row);
}

fn pick_avatar() {
    crate::sys::bg(|| {
        let o = crate::sys::sh(r#"if command -v zenity >/dev/null; then zenity --file-selection --title="$1" --file-filter="*.png *.jpg *.jpeg *.webp *.gif *.bmp";
            elif command -v kdialog >/dev/null; then kdialog --title "$1" --getopenfilename "$HOME" "image/png image/jpeg image/webp image/gif"; else exit 3; fi"#,
            &[t("Картинка для аватара")]);
        let path = o.out.trim().to_string();
        if o.ok && !path.is_empty() {
            crate::user::pw_reset();
            crate::user::set_avatar(path);
        } else if !o.ok && o.out.is_empty() && !std::path::Path::new("/usr/bin/zenity").exists() && !std::path::Path::new("/usr/bin/kdialog").exists() {
            crate::toast::show("image", t("выбрать файл нечем — поставь zenity или kdialog"), std::time::Duration::from_secs(4));
        }
    });
}

// поле пароля: точки (или текст, если «показать»), Enter — к следующему полю / a password field: dots (or the text when "show"),
// Enter moves to the next field
fn pw_field(r: &mut Rows, title: &str, hint: &str, id: &'static str, show: bool) {
    let c = ctl();
    let fw = (240.0 * sc()).clamp(220.0, 320.0);
    let filled = !TextInput::text(id).is_empty();
    let mut inp = TextInput::new(id).size(crate::ui::fs(13.0)).color(r.th.text.c());
    if !show {
        inp = inp.password();
    }
    let field = Rectangle::new().width(fw).height(c).radius((c * 0.32).round()).fill(r.th.card_hi.c())
        .border(1.0, if filled { r.th.accent.a(0.6) } else { Color::TRANSPARENT })
        .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).align_child(amane::Start, Center)
        .child(inp);
    let row = r.row(title, hint, Box::new(field), fw);
    r.push(row);
}

// ─── экраны и ночной свет / displays and night light ───

fn displays_rows(r: &mut Rows) {
    let outs = crate::display::outputs();
    if outs.is_empty() {
        r.head(t("экраны"), "tv");
        if crate::display::has_randr() {
            r.note(t("спрашиваю мониторы…"), "");
        } else {
            r.note(t("Разрешение, частота и масштаб"), t("чтобы выбирать их здесь, нужен wlr-randr: sudo pacman -S wlr-randr"));
        }
        return;
    }
    // проба: оставить или вернуть / the trial: keep or revert
    if let Some((name, left)) = crate::display::trial() {
        r.head(t("оставить так?"), "tv");
        let (keep, kw) = crate::parts::tonal_btn(r.th, r.hov, sz(), "disp-keep", "check", t("оставить"), crate::display::keep);
        let (back, bw) = crate::parts::tonal_btn(r.th, r.hov, sz(), "disp-revert", "refresh", t("вернуть"), crate::display::revert);
        let row = r.row(&format!("{name}: {}", t("новый режим")), &format!("{}{left}{}", t("вернётся сам через "), t(" с, если не подтвердить")),
            Box::new(Row::new(children![keep, gap(8.0, 1.0), back]).align(Center)), kw + 8.0 + bw);
        r.push(row);
    }
    let many = outs.len() > 1;
    for (oi, o) in outs.iter().enumerate() {
        let head = if o.label.is_empty() { o.name.clone() } else { format!("{} · {}", o.name, o.label) };
        r.head(&head, "tv");
        let want = crate::display::Want::of(o);
        let name = o.name.clone();
        let idp = |k: &str| format!("disp-{oi}-{k}");
        if many {
            let (n2, w2) = (name.clone(), want.clone());
            r.switch_fn(t("Включён"), t("выключенный монитор mango не трогает, пока не включишь снова"), o.enabled, move || {
                let mut w = w2.clone();
                w.enabled = !w.enabled;
                crate::display::apply(&n2, &w, true);
            });
            if !o.enabled {
                continue;
            }
        }
        // разрешение / the resolution
        let sizes = o.sizes();
        let pref = o.modes.iter().find(|m| m.preferred).map(|m| (m.w, m.h));
        let opts: Vec<(String, String)> = sizes.iter().map(|&(w, h)| {
            let mark = if Some((w, h)) == pref { format!(" · {}", t("родное")) } else { String::new() };
            (format!("{w}x{h}"), format!("{w}×{h}{mark}"))
        }).collect();
        let (n2, w2, o2) = (name.clone(), want.clone(), o.clone());
        r.dropdown(t("Разрешение"), "", &idp("res"), &format!("{}x{}", want.w, want.h), &opts, move |v| {
            let Some((w, h)) = v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) else { return };
            let mut nw = w2.clone();
            nw.w = w;
            nw.h = h;
            nw.hz = o2.rates(w, h).first().copied().unwrap_or(60.0);
            crate::display::apply(&n2, &nw, true);
        });
        // частота / the refresh rate
        let rates = o.rates(want.w, want.h);
        if rates.len() > 1 {
            let opts: Vec<(String, String)> = rates.iter().map(|hz| (format!("{hz:.3}"), format!("{} {}", hz.round() as i64, t("Гц")))).collect();
            let (n2, w2) = (name.clone(), want.clone());
            r.dropdown(t("Частота"), t("чем выше, тем плавнее"), &idp("hz"), &format!("{:.3}", want.hz), &opts, move |v| {
                let mut nw = w2.clone();
                nw.hz = v.parse().unwrap_or(nw.hz);
                crate::display::apply(&n2, &nw, true);
            });
        }
        // масштаб / the scale
        let scales = [("1", "100%"), ("1.25", "125%"), ("1.5", "150%"), ("1.75", "175%"), ("2", "200%")];
        let cur = scales.iter().find(|(k, _)| (k.parse::<f32>().unwrap_or(1.0) - want.scale).abs() < 0.01).map(|(k, _)| k.to_string())
            .unwrap_or_else(|| format!("{}", want.scale));
        let opts: Vec<(String, String)> = scales.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let (n2, w2) = (name.clone(), want.clone());
        r.chips_fn(t("Масштаб"), t("крупнее всё: окна, текст, панель"), &idp("scale"), &cur, &opts, move |v| {
            let mut nw = w2.clone();
            nw.scale = v.parse().unwrap_or(1.0);
            crate::display::apply(&n2, &nw, true);
        });
        // поворот / rotation
        let opts: Vec<(String, String)> = [("normal", t("обычно")), ("90", "90°"), ("180", "180°"), ("270", "270°")]
            .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let (n2, w2) = (name.clone(), want.clone());
        r.chips_fn(t("Поворот"), "", &idp("rot"), &want.transform, &opts, move |v| {
            let mut nw = w2.clone();
            nw.transform = v;
            crate::display::apply(&n2, &nw, true);
        });
        let (n2, w2) = (name.clone(), want.clone());
        r.switch_fn(t("Переменная частота (VRR)"), t("FreeSync / G-Sync: меньше разрывов в играх, если монитор умеет"), want.vrr, move || {
            let mut nw = w2.clone();
            nw.vrr = !nw.vrr;
            crate::display::apply(&n2, &nw, false);
        });
        // где стоит относительно другого / where it stands relative to another
        if many {
            if let Some(other) = outs.iter().find(|x| x.name != o.name && x.enabled) {
                let opts: Vec<(String, String)> = [("left", t("слева")), ("right", t("справа")), ("above", t("сверху")), ("below", t("снизу"))]
                    .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
                let cur = ["left", "right", "above", "below"].into_iter()
                    .find(|s| crate::display::place_next(o, other, s) == (o.x, o.y)).unwrap_or("").to_string();
                let (n2, w2, o2, other2) = (name.clone(), want.clone(), o.clone(), other.clone());
                r.chips_fn(&format!("{} {}", t("Расположение относительно"), other.name), "", &idp("place"), &cur, &opts, move |v| {
                    let mut nw = w2.clone();
                    (nw.x, nw.y) = crate::display::place_next(&o2, &other2, &v);
                    crate::display::apply(&n2, &nw, false);
                });
            }
        }
    }
}

fn night_rows(r: &mut Rows) {
    r.head(t("ночной свет"), "moon");
    let tool = crate::nightlight::tool();
    if tool.is_none() {
        r.note(t("Ночной свет"), t("тёплый экран вечером делает wlsunset или gammastep: sudo pacman -S wlsunset"));
        return;
    }
    r.switch(t("Ночной свет"), t("экран теплеет вечером — меньше синего, легче глазам"), "nightLight", false);
    if !r.th.b("nightLight", false) {
        return;
    }
    let mode = { let m = r.th.s("nightMode"); if m.is_empty() { String::from("sun") } else { m } };
    r.chips(t("Когда"), t("по закату — по месту из погоды"), "nightMode", &mode,
        &[("sun", t("от заката до рассвета")), ("time", t("по расписанию")), ("always", t("всё время"))]);
    r.stepper(t("Теплота"), t("меньше — теплее и желтее"), "nightTemp", 4000.0, 1500.0, 6000.0, 100.0, "", " K");
    if mode == "time" {
        r.input(t("С"), t("часы:минуты"), "nightFrom", "night-from", "21:00");
        r.input(t("До"), t("часы:минуты"), "nightTo", "night-to", "07:00");
    }
}

// ─── приложения: по умолчанию и автозапуск / apps: defaults and autostart ───

fn apps_section(r: &mut Rows) {
    r.head(t("по умолчанию"), "star");
    // свой файловый менеджер или Nemo — для Super+D и «открыть папку» из шелла / our own file manager or Nemo, for Super+D
    // and "open the folder" from the shell
    let fmk = if r.th.s("fileManager") == "nemo" { String::from("nemo") } else { String::from("prism") };
    r.chips(t("Файловый менеджер"), t("свой — Prism; Nemo — если привык к нему"), "fileManager", &fmk,
        &[("prism", t("свой")), ("nemo", "Nemo")]);
    // ширина — по самому длинному выбранному названию, одна на все списки, подписи по центру (неко, 15.12)
    // the width comes from the longest chosen name, one for every list, captions centred (neko, 15 Dec)
    let shown_w = crate::defapps::KINDS.iter().map(|(kind, _, _)| {
        let cur = crate::defapps::current(kind);
        let name = crate::defapps::candidates(kind).into_iter().find(|(id, _)| *id == cur).map(|(_, n)| n)
            .unwrap_or_else(|| if cur.is_empty() { t("не выбрано").to_string() } else { cur.trim_end_matches(".desktop").to_string() });
        text_width(&name, 13.0)
    }).fold(0.0f32, f32::max);
    let c = ctl();
    r.drop_w = Some((shown_w * 1.08 + 80.0).clamp(c * 4.5, (r.w * 0.45).max(c * 4.5)).round());
    for (kind, label, _) in crate::defapps::KINDS {
        let list = crate::defapps::candidates(kind);
        if list.is_empty() {
            continue;
        }
        let cur = crate::defapps::current(kind);
        let mut opts: Vec<(String, String)> = list.clone();
        if !cur.is_empty() && !opts.iter().any(|(id, _)| *id == cur) {
            opts.insert(0, (cur.clone(), cur.trim_end_matches(".desktop").to_string()));
        }
        if cur.is_empty() {
            opts.insert(0, (String::new(), t("не выбрано").to_string()));
        }
        let k = kind.to_string();
        r.dropdown(t(label), "", &format!("defapp-{kind}"), &cur, &opts, move |id| {
            if !id.is_empty() {
                crate::defapps::set(&k, &id);
            }
        });
    }
    r.drop_w = None;
    r.head(t("съёмные носители"), "usb");
    r.switch(t("Сообщать о флешках"), t("подключил — уведомление с «Открыть» и «Извлечь»"), "removableNotify", true);
    r.switch(t("Подключать сразу"), t("флешка подключается сама, «Открыть» просто откроет папку"), "automount", false);
    r.head(t("автозапуск"), "start_gear");
    r.switch(t("Запускать при входе"), t("программы из ~/.config/autostart — один раз за сеанс, уже открытые не дублируются"), "autostart", true);
    let list = crate::defapps::entries();
    let mine: Vec<_> = list.iter().filter(|e| !e.system).cloned().collect();
    if mine.is_empty() {
        r.note(t("Пока пусто"), t("добавь программу ниже или включи её «запуск при входе» в ней самой"));
    }
    for e in mine {
        let (e1, e2) = (e.clone(), e.clone());
        let id: &'static str = crate::ui::id(format!("auto-rm-{}", e.id));
        let (rm, rw) = crate::parts::tonal_btn(r.th, r.hov, sz(), id, "bin", t("убрать"), move || crate::defapps::remove(&e2));
        let sw_id: &'static str = crate::ui::id(format!("auto-sw-{}", e.id));
        let k = crate::parts::switch_k(sz());
        let sw = Rectangle::new().width(52.0 * k).height(32.0 * k).cursor(Pointer).on_click(move |_| crate::defapps::toggle(&e1))
            .child(crate::parts::switch(r.th, sz(), sw_id, e.on));
        let row = r.row(&e.name, &crate::defapps::clean_exec(&e.exec), Box::new(Row::new(children![rm, gap(10.0, 1.0), sw]).align(Center)), rw + 10.0 + 52.0 * k);
        r.push(row);
    }
    // добавить программу / add a program
    let apps = <amane::Apps as amane::Service>::read();
    let mut opts: Vec<(String, String)> = vec![(String::new(), t("выбрать…").to_string())];
    let mut all: Vec<(String, String)> = apps.list().iter().map(|a| (a.id().to_string(), a.name().to_string())).collect();
    drop(apps);
    all.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    all.dedup_by(|a, b| a.0 == b.0);
    opts.extend(all);
    r.dropdown(t("Добавить программу"), t("её .desktop копируется в ~/.config/autostart"), "auto-add", "", &opts, |id| {
        let apps = <amane::Apps as amane::Service>::read();
        if let Some(a) = apps.list().iter().find(|a| a.id() == id) {
            crate::defapps::add(a);
        }
    });
    let system: Vec<_> = list.iter().filter(|e| e.system).cloned().collect();
    if !system.is_empty() {
        r.head(t("системный автозапуск"), "memory");
        r.note(t("Из /etc/xdg/autostart"), t("ставят пакеты; шелл их сам не запускает — включи нужное, и копия ляжет в твою папку"));
        for e in system {
            let e1 = e.clone();
            r.switch_fn(&e.name, &crate::defapps::clean_exec(&e.exec), false, move || crate::defapps::toggle(&e1));
        }
    }
}

// запомненное для программ из меню окна — списком: посмотреть и забыть / what the window menu remembered for programs, as a list:
// to look at and forget
fn window_rules(r: &mut Rows) {
    let list = crate::mangocfg::remembered();
    r.head(t("запомнено для программ"), "pushpin");
    if list.is_empty() {
        r.note(t("Пока ничего"), t("меню окна → «запомнить для программы»: плавающее, своя страница, без прозрачности"));
        return;
    }
    for (appid, rules) in list {
        let words: Vec<String> = rules.iter().map(|(k, v)| match k.as_str() {
            "isfloating" if v == "1" => t("плавающее").to_string(),
            "isfloating" => t("не плавающее").to_string(),
            "tags" => format!("{} {}", t("страница"), tag_page(v)),
            "focused_opacity" => t("без прозрачности").to_string(),
            other => format!("{other}: {v}"),
        }).collect();
        let a = appid.clone();
        let id: &'static str = crate::ui::id(format!("rule-forget-{appid}"));
        let (b, bw) = crate::parts::tonal_btn(r.th, r.hov, sz(), id, "bin", t("забыть"), move || crate::mangocfg::forget_app(&a));
        let row = r.row(&appid, &words.join(" · "), Box::new(b), bw);
        r.push(row);
    }
}

// маска страниц mango → номер первой страницы / mango's tag mask → the first page's number
fn tag_page(mask: &str) -> String {
    match mask.parse::<u32>() {
        Ok(m) if m > 0 => (m.trailing_zeros() + 1).to_string(),
        _ => mask.to_string(),
    }
}
