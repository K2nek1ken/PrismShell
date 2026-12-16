// избранное в меню приложений: сетка значков и папок, которую можно переставлять руками. Значок тащится за курсором,
// остальные расступаются (каждый доезжает до нового места пружиной); бросишь на середину чужого значка и подержишь —
// получится папка, на папку — значок уйдёт в неё. Папка — как на андроиде: видно четыре первых значка, по нажатию остальная
// сетка гаснет, а из середины папки растёт круг и перетекает в скруглённый квадрат, внутри которого появляются значки; там
// тоже можно переставлять, а вытащенный за край значок выходит из папки. У папки есть имя и значок на выбор (наши, не
// пиксельные, как в Nothing OS)
// favourites in the app menu: a grid of icons and folders you can rearrange by hand. An icon follows the cursor, the others
// make way (each reaching its new place on a spring); drop it on the middle of another icon and hold, and a folder appears; on
// a folder, the icon goes in. A folder works like Android's: the first four icons show, a press fades the rest of the grid
// while a circle grows from the folder's middle and flows into a rounded square with the icons inside; they can be rearranged
// there too, and an icon dragged past the edge leaves the folder. A folder has a name and an icon of your choice (ours, not
// pixelated as in Nothing OS)

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use amane::{Animation, Button, Center, Color, Column, DesktopApp, Key, Padding, Point, Pointer, Rectangle, Row, Service, TextInput,
            Widget, children};

use crate::favs::{self, Fav, Folder};
use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, icon};

pub const COLS: usize = 4;
const ICON: f32 = 52.0;
// столько держать значок над другим, чтобы вышла папка / how long to hold an icon over another to make a folder
const MERGE_DWELL: Duration = Duration::from_millis(300);
// столько задержаться над местом, чтобы значки расступились: проскочить мимо — ничего не двигает (иначе по дороге к чужому
// значку свой встанет не туда)
// how long to linger over a place for the icons to make way: passing by moves nothing (otherwise on the way to another icon
// yours would land in the wrong spot)
const PLACE_DWELL: Duration = Duration::from_millis(200);
// сдвиг, после которого нажатие становится перетаскиванием / the move after which a press becomes a drag
const DRAG_START: f32 = 7.0;
const NAME_INPUT: &str = "fav-folder-name";

// значки для папок — наши, в общем стиле (Nothing OS даёт выбрать значок папки, но там он пиксельный)
// icons for folders, ours, in the common style (Nothing OS lets you pick a folder icon, but there it's pixelated)
pub const FOLDER_ICONS: [&str; 24] = [
    "folder", "sports_esports", "music", "headphones", "movie", "videocam", "tv", "image", "palette", "code", "build", "keyboard",
    "description", "chat", "public", "phone", "laptop", "sliders", "star", "sparkle", "pets", "eco", "moon", "snowflake",
];

// ─── состояние: служба, чтобы каждое движение перерисовывало / state: a service, so every move redraws ───

#[derive(Clone, Debug)]
struct Drag {
    // None — сетка избранного, Some(папка) — внутри открытой папки / None is the favourites grid, Some(folder) inside an open folder
    scope: Option<u64>,
    from: usize,
    // где курсор взялся за ячейку / where the cursor took hold of the cell
    grab: (f32, f32),
    start: (f32, f32),
    at: (f32, f32),
    active: bool,
    // свободное место, куда встанет значок, и место, к которому он примеряется / the free place the icon will take, and the place
    // it's trying on
    place: usize,
    pending: Option<(usize, Instant)>,
    // над серединой какого значка висит и с каких пор / over the middle of which icon it hangs, and since when
    merge: Option<(usize, Instant)>,
    // из папки вытащили за край / dragged past the folder's edge
    outside: bool,
    // держат над зоной разгрузки / held over the offload zone
    zone: bool,
}

#[derive(Default)]
pub struct FavUi {
    drag: Option<Drag>,
    open: Option<u64>,
    // откуда раскрылась папка (середина её значка в сетке) / where the folder opened from (its icon's middle in the grid)
    from: (f32, f32),
    chooser: bool,
    // только что бросили — «клик» того же отпускания не считается (только он: потом — снова клики)
    // just dropped: the "click" of that same release doesn't count (only it: clicks count again afterwards)
    dropped: Option<Instant>,
    sel: usize,
}

impl Service for FavUi {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

thread_local! {
    // где стоит каждый значок (по ключу) — доезжает до нового места пружиной / where each icon stands (by key), reaching a new
    // place on a spring
    static POS: RefCell<HashMap<String, (Animation, Animation)>> = RefCell::new(HashMap::new());
    static GROW: RefCell<HashMap<String, Animation>> = RefCell::new(HashMap::new());
    // раскрытие папки: 0 — значок, 1 — квадрат; какая папка рисуется (и при закрытии тоже) / the folder's opening: 0 the icon,
    // 1 the square; which folder is drawn (while closing too)
    static MORPH: RefCell<(Animation, Option<u64>, Option<u64>)> = RefCell::new((Animation::new(0.0), None, None));
    // примерка, которую вид уже нарисовал как свершившуюся / the try-on the view has already drawn as done
    static SHOWN_PLACE: std::cell::Cell<Option<(usize, Instant)>> = const { std::cell::Cell::new(None) };
}

pub fn folder_open() -> bool {
    FavUi::read().open.is_some()
}

pub fn reset() {
    let mut st = FavUi::write();
    st.drag = None;
    st.open = None;
    st.chooser = false;
    st.dropped = None;
}

fn take_dropped() -> bool {
    let was = FavUi::read().dropped.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if FavUi::read().dropped.is_some() {
        FavUi::write().dropped = None;
    }
    was
}

// ─── геометрия / geometry ───

#[derive(Clone, Copy)]
struct Geo {
    cw: f32,
    ch: f32,
    // первая видимая строка / the first visible row
    top: usize,
    cols: usize,
}

impl Geo {
    fn cell(&self, i: usize) -> (f32, f32) {
        let (r, c) = (i / self.cols, i % self.cols);
        (c as f32 * self.cw, (r as f32 - self.top as f32) * self.ch)
    }

    // середина значка в ячейке (значок 52 над подписью, вместе по центру ячейки) / the icon's middle in the cell
    fn centre(&self, i: usize) -> (f32, f32) {
        let (x, y) = self.cell(i);
        (x + self.cw / 2.0, y + 4.0 + ((self.ch - 8.0) - (ICON + 6.0 + 15.0)) / 2.0 + ICON / 2.0)
    }

    fn slot(&self, x: f32, y: f32, n: usize) -> usize {
        let c = ((x / self.cw).floor().max(0.0) as usize).min(self.cols - 1);
        let r = (y / self.ch).floor().max(0.0) as usize + self.top;
        (r * self.cols + c).min(n.saturating_sub(1))
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

// место k на экране → номер в списке без перетаскиваемого / screen place k → the index in the list without the dragged one
fn without(k: usize, place: usize) -> usize {
    if k < place { k } else { k - 1 }
}

fn pos(key: &str, x: f32, y: f32) -> (f32, f32) {
    POS.with(|p| {
        let mut p = p.borrow_mut();
        let e = p.entry(key.to_string()).or_insert_with(|| (crate::motion::spatial(x), crate::motion::spatial(y)));
        e.0.to(x);
        e.1.to(y);
        (e.0.value(), e.1.value())
    })
}

// бросили — значок едет в ячейку оттуда, где его отпустили / dropped: the icon travels into its cell from where it was let go
fn settle_from(key: &str, x: f32, y: f32) {
    POS.with(|p| {
        p.borrow_mut().insert(key.to_string(), (crate::motion::spatial(x), crate::motion::spatial(y)));
    });
}

fn grow(id: &str, on: bool) -> f32 {
    GROW.with(|g| {
        let mut g = g.borrow_mut();
        let a = g.entry(id.to_string()).or_insert_with(|| crate::motion::fast_spatial(0.0));
        a.to(if on { 1.0 } else { 0.0 });
        a.value()
    })
}

// ─── перетаскивание / dragging ───

// имя значка для «приседания» по нажатию / the icon's name for squatting on a press
fn press_id(scope: Option<u64>, i: usize) -> &'static str {
    crate::ui::id(if scope.is_some() { format!("lgf-{i}") } else { format!("lg-{i}") })
}

fn press_or_move(scope: Option<u64>, p: Point, g: Geo, n: usize, folders: &[bool], bounds: (f32, f32)) {
    let st = FavUi::read();
    // открытая папка замораживает сетку под собой / an open folder freezes the grid beneath it
    if scope.is_none() && st.open.is_some() {
        return;
    }
    let busy = st.drag.as_ref().is_some_and(|d| d.scope != scope);
    drop(st);
    if busy {
        return;
    }
    let mut st = FavUi::write();
    let Some(d) = st.drag.as_mut() else {
        let slot = g.slot(p.x, p.y, n);
        let (cx, cy) = g.cell(slot);
        // нажали мимо значков / pressed past the icons
        if n == 0 || p.x < cx || p.x > cx + g.cw || p.y < cy || p.y > cy + g.ch {
            return;
        }
        st.drag = Some(Drag { scope, from: slot, grab: (p.x - cx, p.y - cy), start: (p.x, p.y), at: (p.x, p.y), active: false,
                              place: slot, pending: None, merge: None, outside: false, zone: false });
        // значок приседает под пальцем / the icon squats under the finger
        crate::motion::press(press_id(scope, slot), true);
        return;
    };
    d.at = (p.x, p.y);
    if !d.active && dist(d.start, d.at) > DRAG_START {
        d.active = true;
        crate::motion::press(press_id(scope, d.from), false);
    }
    if !d.active {
        return;
    }
    // внутри папки: за краем — «вынуть» / inside a folder: past the edge means "take out"
    if scope.is_some() {
        d.outside = p.x < -14.0 || p.y < -14.0 || p.x > bounds.0 + 14.0 || p.y > bounds.1 + 14.0;
        // зона разгрузки — под панелью папки, во всю её ширину (координаты — от сетки папки) / the offload zone is under the
        // folder's panel, across its width (coordinates from the folder's grid)
        let zone_top = bounds.1 + PANEL_PAD + ZONE_GAP;
        d.zone = p.y > zone_top - 8.0 && p.y < zone_top + ZONE_H + 8.0 && p.x > -PANEL_PAD - 8.0 && p.x < bounds.0 + PANEL_PAD + 8.0;
        if d.outside {
            return;
        }
    }
    let s = g.slot(p.x, p.y, n);
    // примерка засчитывается, если курсор всё ещё там или её уже показали; иначе (курсор проскочил, а кадр просто долго
    // рисовался) — нет
    // a try-on counts if the cursor is still there or it has already been shown; otherwise (the cursor passed by and the frame just
    // took long to draw) it doesn't
    if let Some((k, since)) = d.pending {
        let shown = SHOWN_PLACE.with(|c| c.get()) == Some((k, since));
        if (k == s && since.elapsed() >= PLACE_DWELL) || shown {
            d.place = k;
            d.pending = None;
        }
    }
    if s == d.place {
        d.merge = None;
        d.pending = None;
        return;
    }
    let near = dist((p.x, p.y), g.centre(s)) < ICON * 0.55;
    let can_merge = scope.is_none() && !folders.get(d.from).copied().unwrap_or(true);
    if near && can_merge {
        d.pending = None;
        if d.merge.is_none_or(|(k, _)| k != s) {
            d.merge = Some((s, Instant::now()));
        }
    } else {
        d.merge = None;
        if d.pending.is_none_or(|(k, _)| k != s) {
            d.pending = Some((s, Instant::now()));
        }
    }
}

// где сейчас свободное место: примерка, на которой задержались, уже считается / where the free place is now: a try-on lingered
// over already counts
fn place_of(d: &Drag) -> usize {
    match d.pending {
        Some((k, since)) if since.elapsed() >= PLACE_DWELL => k,
        _ => d.place,
    }
}

// то же для вида: заодно запоминает, что примерку показали / the same for the view, remembering the try-on was shown
fn place_shown(d: &Drag) -> usize {
    let p = place_of(d);
    if p != d.place {
        SHOWN_PLACE.with(|c| c.set(d.pending));
    }
    p
}

fn merge_ready(d: &Drag) -> Option<usize> {
    d.merge.filter(|(_, since)| since.elapsed() >= MERGE_DWELL).map(|(k, _)| k)
}

fn release(scope: Option<u64>, keys: Vec<String>, g: Geo) {
    let mut st = FavUi::write();
    let Some(d) = st.drag.take_if(|d| d.scope == scope) else { return };
    crate::motion::press(press_id(scope, d.from), false);
    if !d.active {
        return;
    }
    st.dropped = Some(Instant::now());
    drop(st);
    let layout = crate::launcher::fav_layout();
    // значок поедет в ячейку оттуда, где его отпустили / the icon travels into its cell from where it was let go
    if let Some(key) = keys.get(d.from) {
        let (x, y) = (d.at.0 - d.grab.0, d.at.1 - d.grab.1);
        settle_from(key, x, y);
    }
    let _ = g;
    let place = place_of(&d);
    let new = match scope {
        None => match merge_ready(&d) {
            Some(k) => favs::merge(layout, d.from, without(k, place), folder_name),
            None => favs::move_top(layout, d.from, place),
        },
        // из папки значок уходит через зону разгрузки; отпустили за краем мимо неё — значок возвращается
        // an icon leaves a folder through the offload zone; let go past the edge but off the zone and it goes back
        Some(id) if d.zone => {
            FavUi::write().open = None;
            favs::take_out(layout, id, d.from)
        }
        Some(_) if d.outside => layout,
        Some(id) => favs::move_in(layout, id, d.from, place),
    };
    crate::launcher::set_layout(new);
}

// имя новой папки — общая категория её программ, иначе просто «Папка» / a new folder's name: its programs' shared category, else
// just "Folder"
fn folder_name(ids: &[String]) -> String {
    let apps = <amane::Apps as Service>::read();
    let found: Vec<&DesktopApp> = ids.iter().filter_map(|id| apps.list().iter().find(|a| a.id() == id)).collect();
    crate::launcher::shared_category(&found).map(str::to_string).unwrap_or_else(|| t("Папка").to_string())
}

// ─── значки / icons ───

fn folder_icon(th: &Theme, f: &Folder, apps: &[DesktopApp], size: f32) -> Rectangle {
    let r = (size * 0.3).round();
    let base = Rectangle::new().width(size).height(size).radius(r);
    // с формой значков папка — та же фигура (src/iconshape.rs) / with icon shapes the folder is the same shape (src/iconshape.rs)
    let shape = crate::iconshape::current(th);
    if !f.icon.is_empty() {
        let glyph = icon(&f.icon, (size * 0.46).round(), th.accent.c());
        return match shape {
            Some(sh) => crate::iconshape::on_plate(sh, size, th.tonal_hi(), glyph),
            None => base.fill(th.tonal_hi()).align_child(Center, Center).child(glyph),
        };
    }
    // четыре первых значка 2×2 — сами значки, без подложек; в фигуре — в её сплошной середине
    // the first four icons, 2×2: the icons themselves, without backings; in a shape, in its solid middle
    let (m, side) = match shape {
        Some(sh) => { let side = (crate::iconshape::inset(sh, size) * 1.04).round(); (((size - side) / 2.0).round(), side) }
        None => { let m = (size * 0.12).round(); (m, size - 2.0 * m) }
    };
    let g = (size * 0.06).round();
    let mini = ((side - g) / 2.0).floor();
    let mut cells: Vec<Box<dyn Widget>> = Vec::new();
    for id in f.apps.iter().take(4) {
        match apps.iter().find(|a| a.id() == id) {
            Some(a) => cells.push(Box::new(crate::launcher::bare_icon(th, a, mini))),
            None => cells.push(Box::new(Rectangle::new().width(mini).height(mini))),
        }
    }
    while cells.len() < 4 {
        cells.push(Box::new(Rectangle::new().width(mini).height(mini)));
    }
    let mut it = cells.into_iter();
    let row = |a: Box<dyn Widget>, b: Box<dyn Widget>| Row::new(vec![a, Box::new(gap(g, 1.0)), b]);
    let (a, b, c, d) = (it.next().unwrap_or_else(|| Box::new(gap(1.0, 1.0))), it.next().unwrap_or_else(|| Box::new(gap(1.0, 1.0))),
                        it.next().unwrap_or_else(|| Box::new(gap(1.0, 1.0))), it.next().unwrap_or_else(|| Box::new(gap(1.0, 1.0))));
    let grid = Column::new(vec![Box::new(row(a, b)), Box::new(gap(1.0, g)), Box::new(row(c, d))]);
    match shape {
        Some(sh) => crate::iconshape::on_plate(sh, size, th.tonal(), grid),
        None => base.fill(th.tonal()).padding(m).child(grid),
    }
}

fn name_of(f: &Fav, apps: &[DesktopApp]) -> String {
    match f {
        Fav::App(id) => apps.iter().find(|a| a.id() == id).map(|a| a.name().to_string()).unwrap_or_else(|| id.clone()),
        Fav::Folder(f) => if f.name.trim().is_empty() { t("Папка").to_string() } else { f.name.clone() },
    }
}

// одна ячейка: значок над подписью; hot — подсветка, ring — «сюда выйдет папка» / one cell: the icon over its name; hot is the
// highlight, ring is "a folder will appear here"
#[allow(clippy::too_many_arguments)]
fn cell(th: &Theme, g: Geo, f: &Fav, apps: &[DesktopApp], hot: bool, ring: f32, size: f32, lifted: bool, card: f32) -> Rectangle {
    let glyph: Box<dyn Widget> = match f {
        Fav::App(id) => match apps.iter().find(|a| a.id() == id) {
            Some(a) => Box::new(crate::launcher::app_icon(th, a, size)),
            None => Box::new(Rectangle::new().width(size).height(size)),
        },
        Fav::Folder(x) => Box::new(folder_icon(th, x, apps, size)),
    };
    // «папка будет тут»: под значком растёт скруглённая подложка / "a folder goes here": a rounded backing grows under the icon
    let holder = Rectangle::new().width(g.cw - 8.0).height(ICON).align_child(Center, Center);
    let holder = if ring > 0.01 {
        let s = ICON * (1.0 + 0.32 * ring);
        holder.child(amane::Stack::new(vec![
            Box::new(Rectangle::new().width(g.cw - 8.0).height(ICON).align_child(Center, Center)
                .child(Rectangle::new().width(s).height(s).radius((s * 0.3).round()).fill(th.accent.a(0.34)))),
            Box::new(Rectangle::new().width(g.cw - 8.0).height(ICON).align_child(Center, Center).child(glyph)),
        ]))
    } else {
        holder.child(glyph)
    };
    Rectangle::new().width(g.cw).height(g.ch).padding(4.0)
        .child(Rectangle::new().width(g.cw - 8.0).height(g.ch - 8.0).radius(16.0).scale(card)
            .fill(if lifted { th.surface_hi.c() } else if hot { th.surface.c() } else { Color::TRANSPARENT })
            .align_child(Center, Center)
            .child(if th.b("appLabels", true) {
                Column::new(children![
                    holder,
                    gap(1.0, 6.0),
                    crate::ui::para_c(name_of(f, apps), 11.0, th.text.c(), g.cw - 12.0, 2),
                ])
            } else {
                // без подписей — только значок посередине ячейки (неко, 13.11: «так тупо красивее»); переключается
                // настройкой и кейбиндом (ipc labels) / without names, just the icon in the middle of the cell (neko, 13 Nov:
                // "it's just prettier"); switched by the setting and a keybind (ipc labels)
                Column::new(children![holder])
            }))
}

// значок в руке — без подписи и подложки, как на телефоне: под ним видно, куда он ляжет (и подложку будущей папки)
// the icon in hand, without its name or backing, as on a phone: you can see where it'll land underneath (and a future folder's
// backing)
fn ghost(th: &Theme, g: Geo, f: &Fav, apps: &[DesktopApp]) -> Rectangle {
    let size = ICON * 1.08;
    let glyph: Box<dyn Widget> = match f {
        Fav::App(id) => match apps.iter().find(|a| a.id() == id) {
            Some(a) => Box::new(crate::launcher::app_icon(th, a, size)),
            None => Box::new(Rectangle::new().width(size).height(size)),
        },
        Fav::Folder(x) => Box::new(folder_icon(th, x, apps, size)),
    };
    let (_, cy) = g.centre(0);
    let top = cy - size / 2.0 + g.top as f32 * g.ch;
    Rectangle::new().width(g.cw).height(g.ch).padding(Padding { top, right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Center, amane::Start).child(glyph)
}

fn click_entry(f: Fav, centre: (f32, f32), b: Button) {
    if take_dropped() {
        return;
    }
    match (f, b) {
        (Fav::App(id), b) => {
            let app = <amane::Apps as Service>::read().list().iter().find(|a| a.id() == id).cloned();
            let Some(a) = app else { return };
            match b {
                Button::Right => crate::objects::app(&a, crate::launcher::anchor()),
                Button::Middle => crate::launcher::toggle_fav(a.id()),
                _ => {
                    // блеск из середины значка, потом меню закроется / a sparkle from the icon's middle, then the menu closes
                    crate::sparkle::start(&format!("a:{id}"), centre.0, centre.1, ICON * 0.4);
                    crate::launcher::launch(&a);
                }
            }
        }
        (Fav::Folder(f), Button::Right) => folder_menu(&f, centre),
        (Fav::Folder(f), _) => open(f.id, centre),
    }
}

fn open(id: u64, from: (f32, f32)) {
    let name = crate::launcher::fav_layout().iter().find_map(|x| match x {
        Fav::Folder(f) if f.id == id => Some(f.name.clone()),
        _ => None,
    }).unwrap_or_default();
    TextInput::set_text(NAME_INPUT, &name);
    let mut st = FavUi::write();
    st.open = Some(id);
    st.from = from;
    st.chooser = false;
    st.sel = 0;
}

fn close_folder() {
    amane::unfocus_text();
    let mut st = FavUi::write();
    st.open = None;
    st.chooser = false;
}

fn folder_menu(f: &Folder, centre: (f32, f32)) {
    use crate::menu::{header, item, sep};
    let (a, b, c) = (f.id, f.id, f.id);
    let n = f.apps.len();
    crate::menu::open(vec![
        header(if f.name.is_empty() { t("Папка").to_string() } else { f.name.clone() }, crate::l10n::count(n, "программа", "программы", "программ")),
        item("folder_open", t("открыть"), move || open(a, centre)),
        item("palette", t("значок папки…"), move || {
            open(b, centre);
            FavUi::write().chooser = true;
        }),
        sep(),
        item("apps", t("разобрать папку"), move || crate::launcher::set_layout(favs::dissolve(crate::launcher::fav_layout(), c))),
    ], crate::launcher::anchor());
}

// ─── вид / the view ───

/*
 * сетка избранного размером w × h (ячейка ch), первая видимая строка top, видно rows строк. stagger(i) — «лесенка» появления
 * the favourites grid w × h (cell height ch), the first visible row top, rows rows visible. stagger(i) is the entrance staircase
 */
#[allow(clippy::too_many_arguments)]
pub fn view(th: &Theme, hov: &Hover, apps: &[DesktopApp], w: f32, h: f32, ch: f32, top: usize, rows: usize, ui_sel: usize,
            stagger: fn(usize) -> (f32, f32)) -> Rectangle {
    let layout = crate::launcher::fav_layout();
    let st = FavUi::read();
    let g = Geo { cw: (w / COLS as f32).floor(), ch, top, cols: COLS };
    let n = layout.len();
    let keys: Vec<String> = layout.iter().map(Fav::key).collect();
    let folders: Vec<bool> = layout.iter().map(|f| matches!(f, Fav::Folder(_))).collect();

    // раскрытие папки / the folder's opening
    let (k, shown) = MORPH.with(|m| {
        let mut m = m.borrow_mut();
        if m.2 != st.open {
            let now = m.0.value();
            m.0 = if st.open.is_some() { crate::motion::spatial(now) } else { crate::motion::emphasized(now) };
            m.0.to(if st.open.is_some() { 1.0 } else { 0.0 });
            if st.open.is_some() {
                m.1 = st.open;
            }
            m.2 = st.open;
        }
        let k = m.0.value();
        if st.open.is_none() && k < 0.01 {
            m.1 = None;
        }
        (k, m.1)
    });
    let shown_folder = shown.and_then(|id| favs::folder(&layout, id).cloned());

    let drag_top = st.drag.clone().filter(|d| d.scope.is_none() && d.active).map(|mut d| {
        // примерка ещё идёт — дорисовать, когда истечёт / a try-on still running: draw again once it's due
        if d.pending.is_some_and(|(_, t)| t.elapsed() < PLACE_DWELL) {
            amane::request_frame();
        }
        d.place = place_shown(&d);
        d
    });
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    // ── сетка / the grid ──
    let mut tiles: Vec<Box<dyn Widget>> = Vec::new();
    let merge_k = drag_top.as_ref().and_then(merge_ready);
    if drag_top.as_ref().and_then(|d| d.merge).is_some() && merge_k.is_none() {
        amane::request_frame();
    }
    for k_disp in 0..n {
        // что стоит на этом месте / what stands at this place
        let idx = match &drag_top {
            Some(d) if k_disp == d.place => continue,
            Some(d) => {
                let w_i = without(k_disp, d.place);
                if w_i >= d.from { w_i + 1 } else { w_i }
            }
            None => k_disp,
        };
        let row = k_disp / COLS;
        if row < top || row >= top + rows {
            continue;
        }
        let f = &layout[idx];
        let (tx, ty) = g.cell(k_disp);
        let (x, y) = pos(&keys[idx], tx, ty);
        let id = crate::ui::id(format!("lg-{idx}"));
        let hot = drag_top.is_none() && (hov.is(id) || idx == ui_sel && hov_keynav());
        let ring = if merge_k == Some(k_disp) { 1.0 } else { 0.0 };
        let gr = grow(id, hov.is(id) && drag_top.is_none());
        let (o, dy) = stagger(k_disp.saturating_sub(top * COLS));
        // папка, которая сейчас раскрыта, в сетке не видна: из неё растёт квадрат / the folder being opened isn't seen in the
        // grid: the square grows out of it
        let hide = shown_folder.as_ref().is_some_and(|sf| matches!(f, Fav::Folder(x) if x.id == sf.id));
        let fade = if shown_folder.is_some() { (1.0 - k).clamp(0.0, 1.0) } else { 1.0 };
        let f2 = f.clone();
        let centre = g.centre(k_disp);
        CENTRES.with(|c| c.borrow_mut().insert(idx, centre));
        // значок исчезает под блеском, квадрат подсветки приседает / the icon vanishes under the sparkle, the highlight square squats
        let card = crate::motion::press_scale(id) * crate::sparkle::card_scale(&keys[idx]);
        let gone = crate::sparkle::icon_scale(&keys[idx]);
        tiles.push(Box::new(cell(th, g, f, apps, hot, ring, ICON * (1.0 + 0.1 * gr) * (1.0 + 0.12 * ring) * gone, false, card)
            .translate(x.round(), (y + dy).round())
            .opacity(if hide { 0.0 } else { o * fade })
            .cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |b| click_entry(f2.clone(), centre, b))));
    }
    let keys2 = keys.clone();
    let folders2 = folders.clone();
    let count = n;
    layers.push(Box::new(Rectangle::new().width(w).height(h).clip()
        .on_scroll(move |s| crate::launcher::scroll_rows(s.y, count, COLS, rows))
        .on_drag(move |p| press_or_move(None, p, g, count, &folders2, (w, h)))
        .on_release(move || release(None, keys2.clone(), g))
        .child(amane::Stack::new(tiles))));

    // ── папка / the folder ──
    if let Some(f) = shown_folder {
        layers.push(Box::new(Rectangle::new().width(w).height(h).on_click(|_| close_folder())));
        layers.push(Box::new(folder_panel(th, hov, &f, apps, &st, w, h, ch, k)));
        layers.push(Box::new(offload_zone(th, hov, &st, f.id, w, h, k)));
    }

    // ── значок в руке — поверх всего / the icon in hand, above everything ──
    if let Some(d) = st.drag.as_ref().filter(|d| d.active) {
        let item = match d.scope {
            None => layout.get(d.from).cloned(),
            Some(id) => favs::folder(&layout, id).and_then(|f| f.apps.get(d.from).cloned()).map(Fav::App),
        };
        if let Some(item) = item {
            let (ox, oy) = match d.scope {
                None => (0.0, 0.0),
                Some(_) => panel_grid_origin(w, h, ch),
            };
            let (x, y) = (ox + d.at.0 - d.grab.0, oy + d.at.1 - d.grab.1);
            layers.push(Box::new(ghost(th, g, &item, apps).translate(x.round(), y.round()).opacity(if d.outside { 0.8 } else { 0.94 })));
        }
    }
    drop(st);
    Rectangle::new().width(w).height(h).child(amane::Stack::new(layers))
}

fn hov_keynav() -> bool {
    crate::launcher::keynav()
}

// раскрытая папка по рисунку неко: панель во всю ширину области меню и почти во всю высоту, под ней — зона разгрузки во всю
// ширину (раньше был квадрат посередине) / the open folder after neko's drawing: a panel across the menu area's full width and
// nearly its full height, the offload zone under it across the width (it used to be a square in the middle)
const PANEL_M: f32 = 8.0;

thread_local! {
    // столбцов в раскрытой папке сейчас — для стрелок / columns in the open folder right now, for the arrow keys
    static FOLDER_COLS: std::cell::Cell<usize> = const { std::cell::Cell::new(4) };
}

// (ширина, высота) панели / the panel's (width, height)
fn panel_size(w: f32, h: f32) -> (f32, f32) {
    ((w - 2.0 * PANEL_M).max(200.0), (h - 2.0 * PANEL_M - ZONE_H - ZONE_GAP).max(160.0))
}
// зона разгрузки под панелью (неко): высота и зазор / the offload zone under the panel (neko): its height and the gap
const ZONE_H: f32 = 76.0;
const ZONE_GAP: f32 = 8.0;

// середина панели по высоте / the panel's vertical middle
fn panel_cy(w: f32, h: f32) -> f32 {
    PANEL_M + panel_size(w, h).1 / 2.0
}
const PANEL_PAD: f32 = 16.0;
const PANEL_HEAD: f32 = 52.0;

fn panel_grid_origin(w: f32, h: f32, _ch: f32) -> (f32, f32) {
    let pw = panel_size(w, h).0;
    ((w - pw) / 2.0 + PANEL_PAD, PANEL_M + PANEL_PAD + PANEL_HEAD)
}

// зона разгрузки (неко): плашка под раскрытой папкой. Перенёс в неё значок — он выходит из папки; нажал — папка закрылась.
// Пока значок несут над ней, она светлеет и говорит «Убрать из папки». Имя зоны — из настроек меню (`offloadName`)
// the offload zone (neko): a slab under the open folder. Drag an icon into it and it leaves the folder; click it and the folder
// closes. While an icon is carried over it, it lightens and says "Take out of the folder". Its name comes from the menu's
// settings (`offloadName`)
fn offload_zone(th: &Theme, hov: &Hover, st: &FavUi, folder: u64, w: f32, h: f32, k: f32) -> Rectangle {
    let (s, ph) = panel_size(w, h);
    let a = ((k - 0.5) / 0.5).clamp(0.0, 1.0);
    let over = st.drag.as_ref().is_some_and(|d| d.scope == Some(folder) && d.active && d.zone);
    let carrying = st.drag.as_ref().is_some_and(|d| d.scope == Some(folder) && d.active);
    let name = { let n = th.s("offloadName"); if n.trim().is_empty() { t("Разгрузка").to_string() } else { n } };
    let hid = "fav-offload";
    let big_r = (28.0 * th.n("uiRound", 100.0) as f32 / 100.0).round().min(ZONE_H / 2.0);
    let fill = if over { th.accent.c() } else if hov.is(hid) && !carrying { th.tonal_hi() } else { th.tonal() };
    let (ink, soft) = if over { (th.on_accent.c(), th.on_accent.a(0.7)) } else { (th.text.c(), th.text_dim.c()) };
    let lines: Vec<Box<dyn Widget>> = if over {
        vec![
            Box::new(crate::ui::label(t("Убрать из папки").to_string(), 15.0, ink).weight(amane::Weight::Bold)),
            Box::new(crate::ui::label(name, 10.0, soft)),
        ]
    } else {
        vec![
            Box::new(crate::ui::label(name, 15.0, ink).weight(amane::Weight::Bold)),
            Box::new(crate::ui::label(t("Перенеси сюда ярлык, чтобы убрать из папки").to_string(), 10.0, soft)),
            Box::new(crate::ui::label(t("Нажми, чтобы выйти из папки").to_string(), 10.0, soft)),
        ]
    };
    Rectangle::new().width(s).height(ZONE_H).translate(((w - s) / 2.0).round(), (PANEL_M + ph + ZONE_GAP + 10.0 * (1.0 - a)).round())
        .opacity(a).radius(amane::Own(big_r)).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(hid, inside))
        .on_click(|_| close_folder())
        .align_child(Center, Center)
        .child(Column::new(lines).gap(2.0).align(Center))
}

#[allow(clippy::too_many_arguments)]
fn folder_panel(th: &Theme, hov: &Hover, f: &Folder, apps: &[DesktopApp], st: &FavUi, w: f32, h: f32, ch: f32, k: f32) -> Rectangle {
    let (pw, ph) = panel_size(w, h);
    let big_r = (28.0 * th.n("uiRound", 100.0) as f32 / 100.0).round();
    // круг из середины значка папки перетекает в скруглённую панель / a circle from the folder icon's middle flows into the
    // rounded panel
    let (fx, fy) = st.from;
    let size = (ICON + (pw.min(ph) - ICON) * k).max(8.0);
    let (sw, sh) = ((ICON + (pw - ICON) * k).max(8.0), (ICON + (ph - ICON) * k).max(8.0));
    let (cx, cy) = (fx + (w / 2.0 - fx) * k, fy + (panel_cy(w, h) - fy) * k);
    // с формой значков сначала фигура папки растёт, превращаясь в круг (до SHAPE_TO_CIRCLE), и только потом круг перетекает
    // в скруглённый квадрат (неко) / with icon shapes the folder's shape first grows while turning into a circle (until
    // SHAPE_TO_CIRCLE), and only then the circle flows into a rounded square (neko)
    const SHAPE_TO_CIRCLE: f32 = 0.3;
    let shape = crate::iconshape::current(th).filter(|sh| *sh != crate::shapes::M3::Circle);
    if let Some(sh) = shape {
        if k < SHAPE_TO_CIRCLE {
            let b = amane::Easing::InOut.apply(k / SHAPE_TO_CIRCLE);
            let c = size / 2.0;
            let path = crate::iconshape::toward_circle(sh, c, c, c, b);
            return Rectangle::new().width(size).height(size).translate((cx - c).round(), (cy - c).round()).on_click(|_| {})
                .child(amane::Canvas::new().width(size).height(size).shapes(vec![Box::new(amane::Shape::fill(path, th.card_hi.c())) as Box<dyn amane::Shape>]));
        }
    }
    let kr = if shape.is_some() { ((k - SHAPE_TO_CIRCLE) / (1.0 - SHAPE_TO_CIRCLE)).clamp(0.0, 1.0) } else { k.clamp(0.0, 1.0) };
    // пока не раскрылась — круг (ширина и высота растут вместе), дальше вытягивается в панель
    // until it opens it's a circle (width and height grow together), then it stretches into the panel
    let (sw, sh) = if kr <= 0.0 { (size, size) } else { (size + (sw - size) * kr, size + (sh - size) * kr) };
    let radius = (size / 2.0 + (big_r - size / 2.0) * kr).clamp(0.0, sw.min(sh) / 2.0);
    let inner_k = ((k - 0.5) / 0.5).clamp(0.0, 1.0);
    let content = if st.chooser { chooser(th, hov, f, apps, pw, ph) } else { folder_content(th, hov, f, apps, st, pw, ph, ch, panel_grid_origin(w, h, ch)) };
    Rectangle::new().width(sw).height(sh).translate((cx - sw / 2.0).round(), (cy - sh / 2.0).round())
        // своё скругление: круг в начале не должен подчиняться «равному скруглению» / its own rounding: the circle at the start
        // mustn't obey "equal rounding"
        .radius(amane::Own(radius)).fill(th.card_hi.c()).clip()
        // внутри панели нажатие не закрывает папку / a press inside the panel doesn't close the folder
        .on_click(|_| {})
        .align_child(Center, Center)
        .child(Rectangle::new().width(pw).height(ph).opacity(inner_k).child(content))
}

#[allow(clippy::too_many_arguments)]
fn folder_content(th: &Theme, hov: &Hover, f: &Folder, apps: &[DesktopApp], st: &FavUi, pw: f32, ph: f32, ch: f32, origin: (f32, f32)) -> Rectangle {
    let inner = pw - 2.0 * PANEL_PAD;
    let area_h = ph - 2.0 * PANEL_PAD - PANEL_HEAD;
    let id = f.id;
    let cur_icon = if f.icon.is_empty() { "palette".to_string() } else { f.icon.clone() };
    let name = TextInput::new(NAME_INPUT).size(crate::ui::fs(16.0)).color(th.text.c()).placeholder(t("Папка"))
        .on_change(move |text| crate::launcher::set_layout(favs::edit_folder(crate::launcher::fav_layout(), id, |x| x.name = text)))
        .on_submit(|_| amane::unfocus_text());
    let icon_id = "fav-folder-icon";
    let head = Row::new(children![
        Rectangle::new().width(inner - 44.0).height(PANEL_HEAD - 8.0).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 12.0 })
            .align_child(amane::Start, Center).child(name),
        gap(8.0, 1.0),
        Rectangle::new().width(36.0).height(36.0).radius(18.0).cursor(Pointer)
            .fill(if hov.is(icon_id) { th.tonal_hi() } else { th.tonal() })
            .on_hover(move |inside| Hover::set(icon_id, inside))
            .on_click(|_| { let mut st = FavUi::write(); st.chooser = !st.chooser; })
            .align_child(Center, Center).child(icon(&cur_icon, 15.0, th.accent.c())),
    ]).align(Center);
    // сетка внутри / the grid inside
    // столбцов — сколько влезает ячеек шириной с высоту ячейки меню (панель теперь широкая) / columns: as many cells as fit at the
    // menu cell's height in width (the panel is wide now)
    let cols = ((inner / ch.max(80.0)).floor() as usize).clamp(4, 8);
    FOLDER_COLS.with(|c| c.set(cols));
    let gch = ch.min(area_h / 3.0).max(80.0);
    let g = Geo { cw: (inner / cols as f32).floor(), ch: gch, top: 0, cols };
    let n = f.apps.len();
    let keys: Vec<String> = f.apps.iter().map(|a| format!("a:{a}")).collect();
    let drag = st.drag.clone().filter(|d| d.scope == Some(id) && d.active).map(|mut d| {
        if d.pending.is_some_and(|(_, t)| t.elapsed() < PLACE_DWELL) {
            amane::request_frame();
        }
        d.place = place_shown(&d);
        d
    });
    let mut tiles: Vec<Box<dyn Widget>> = Vec::new();
    for k_disp in 0..n {
        let idx = match &drag {
            Some(d) if d.outside => k_disp,
            Some(d) if k_disp == d.place => continue,
            Some(d) => {
                let w_i = without(k_disp, d.place);
                if w_i >= d.from { w_i + 1 } else { w_i }
            }
            None => k_disp,
        };
        if drag.as_ref().is_some_and(|d| d.outside && idx == d.from) {
            continue;
        }
        let app_id = &f.apps[idx];
        let (tx, ty) = g.cell(k_disp);
        let (x, y) = pos(&format!("in:{}", keys[idx]), tx, ty);
        let hid = crate::ui::id(format!("lgf-{idx}"));
        let hot = drag.is_none() && (hov.is(hid) || idx == st.sel && crate::launcher::keynav());
        let gr = grow(hid, hov.is(hid) && drag.is_none());
        let fav = Fav::App(app_id.clone());
        let f2 = fav.clone();
        let card = crate::motion::press_scale(hid) * crate::sparkle::card_scale(&keys[idx]);
        let gone = crate::sparkle::icon_scale(&keys[idx]);
        // середина значка в координатах всей сетки избранного — там рисуется блеск / the icon's middle in the whole favourites
        // grid's coordinates, where the sparkle is drawn
        let (ox, oy) = (origin.0 + g.centre(k_disp).0, origin.1 + g.centre(k_disp).1);
        tiles.push(Box::new(cell(th, g, &fav, apps, hot, 0.0, ICON * (1.0 + 0.1 * gr) * gone, false, card)
            .translate(x.round(), y.round()).cursor(Pointer)
            .on_hover(move |inside| Hover::set(hid, inside))
            .on_click(move |b| click_entry(f2.clone(), (ox, oy), b))));
    }
    let rows = n.div_ceil(cols).max(1);
    let gh = (rows as f32 * gch).min(area_h);
    let keys2 = keys.clone();
    let grid = Rectangle::new().width(inner).height(area_h)
        .on_drag(move |p| press_or_move(Some(id), p, g, n, &[], (inner, area_h)))
        .on_release(move || release(Some(id), keys2.clone(), g))
        .child(Rectangle::new().width(inner).height(gh).child(amane::Stack::new(tiles)));
    // вытащили за край — поверх сетки подсказка / dragged past the edge: a hint over the grid
    let body: Box<dyn Widget> = Box::new(grid);
    Rectangle::new().width(pw).height(ph).padding(PANEL_PAD).child(Column::new(vec![
        Box::new(Rectangle::new().width(inner).height(PANEL_HEAD).align_child(Center, amane::Start).child(head)),
        body,
    ]))
}

// выбор значка папки: «без значка» (четыре значка программ) и наши значки / choosing the folder's icon: "none" (four program
// icons) and our icons
fn chooser(th: &Theme, hov: &Hover, f: &Folder, apps: &[DesktopApp], pw: f32, ph: f32) -> Rectangle {
    let inner = pw - 2.0 * PANEL_PAD;
    let id = f.id;
    let per = 6;
    let b = ((inner - (per - 1) as f32 * 8.0) / per as f32).floor().min(56.0);
    let mut cells: Vec<Box<dyn Widget>> = Vec::new();
    let choose = move |icon_name: &'static str| {
        move |_: Button| {
            crate::launcher::set_layout(favs::edit_folder(crate::launcher::fav_layout(), id, |x| x.icon = icon_name.to_string()));
            FavUi::write().chooser = false;
        }
    };
    let none_id = "fav-icon-none";
    let preview = Folder { icon: String::new(), ..f.clone() };
    cells.push(Box::new(Rectangle::new().width(b).height(b).radius((b * 0.3).round()).cursor(Pointer)
        .fill(if f.icon.is_empty() { th.tonal_hi() } else if hov.is(none_id) { th.surface.c() } else { Color::TRANSPARENT })
        .on_hover(move |inside| Hover::set(none_id, inside))
        .on_click(choose(""))
        .align_child(Center, Center).child(folder_icon(th, &preview, apps, (b * 0.72).round()))));
    for name in FOLDER_ICONS {
        let hid = crate::ui::id(format!("fav-icon-{name}"));
        let on = f.icon == name;
        cells.push(Box::new(Rectangle::new().width(b).height(b).radius((b * 0.3).round()).cursor(Pointer)
            .fill(if on { th.tonal_hi() } else if hov.is(hid) { th.surface.c() } else { Color::TRANSPARENT })
            .on_hover(move |inside| Hover::set(hid, inside))
            .on_click(choose(name))
            .align_child(Center, Center).child(icon(name, (b * 0.4).round(), th.accent.c()))));
    }
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut it = cells.into_iter().peekable();
    while it.peek().is_some() {
        let mut r: Vec<Box<dyn Widget>> = Vec::new();
        for i in 0..per {
            match it.next() {
                Some(c) => {
                    if i > 0 {
                        r.push(Box::new(gap(8.0, 1.0)));
                    }
                    r.push(c);
                }
                None => break,
            }
        }
        rows.push(Box::new(Row::new(r)));
        rows.push(Box::new(gap(1.0, 8.0)));
    }
    let back_id = "fav-icon-back";
    let head = Row::new(children![
        Rectangle::new().width(36.0).height(36.0).radius(18.0).cursor(Pointer)
            .fill(if hov.is(back_id) { th.tonal_hi() } else { th.tonal() })
            .on_hover(move |inside| Hover::set(back_id, inside))
            .on_click(|_| FavUi::write().chooser = false)
            .align_child(Center, Center).child(icon("chevron_left", 15.0, th.accent.c())),
        Rectangle::new().width(inner - 72.0).height(PANEL_HEAD).align_child(Center, Center)
            .child(crate::ui::para_c(t("значок папки"), 15.0, th.text.c(), inner - 72.0, 1)),
        gap(36.0, 1.0),
    ]).align(Center);
    Rectangle::new().width(pw).height(ph).padding(PANEL_PAD).child(Column::new(vec![Box::new(head), Box::new(Column::new(rows))]))
}

// ─── клавиши / keys ───

// стрелки, Enter и Esc для избранного; true — клавиша съедена / arrows, Enter and Esc for the favourites; true when the key is eaten
pub fn on_key(key: Key, rows: usize) -> bool {
    let layout = crate::launcher::fav_layout();
    let (open, chooser) = { let st = FavUi::read(); (st.open, st.chooser) };
    if chooser {
        if key == Key::Escape {
            FavUi::write().chooser = false;
        }
        return true;
    }
    if let Some(id) = open {
        let n = favs::folder(&layout, id).map(|f| f.apps.len()).unwrap_or(0);
        match key {
            Key::Escape => close_folder(),
            Key::Enter => {
                let sel = FavUi::read().sel;
                if let Some(app) = favs::folder(&layout, id).and_then(|f| f.apps.get(sel).cloned()) {
                    click_entry(Fav::App(app), (0.0, 0.0), Button::Left);
                }
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                crate::launcher::set_keynav();
                let mut st = FavUi::write();
                st.sel = step(st.sel, key, n, FOLDER_COLS.with(|c| c.get()));
            }
            _ => return false,
        }
        return true;
    }
    let n = layout.len();
    match key {
        Key::Enter => {
            let sel = Ui::read().launcher_sel;
            if let Some(f) = layout.get(sel).cloned() {
                click_entry(f, centre_of(sel), Button::Left);
            }
            true
        }
        Key::Left | Key::Right | Key::Up | Key::Down => {
            crate::launcher::set_keynav();
            let mut ui = Ui::write();
            let sel = step(ui.launcher_sel, key, n, COLS);
            ui.launcher_sel = sel;
            let row = sel / COLS;
            if row < ui.launcher_top {
                ui.launcher_top = row;
            } else if row >= ui.launcher_top + rows {
                ui.launcher_top = row + 1 - rows;
            }
            true
        }
        _ => false,
    }
}

// середина значка для раскрытия папки с клавиатуры — запомнена при последней отрисовке / the icon's middle for opening a folder from
// the keyboard, remembered at the last drawing
thread_local! {
    static CENTRES: RefCell<HashMap<usize, (f32, f32)>> = RefCell::new(HashMap::new());
}

fn centre_of(i: usize) -> (f32, f32) {
    CENTRES.with(|c| c.borrow().get(&i).copied()).unwrap_or((0.0, 0.0))
}

fn step(sel: usize, key: Key, n: usize, per: usize) -> usize {
    if n == 0 {
        return 0;
    }
    match key {
        Key::Left => sel.saturating_sub(1),
        Key::Right => (sel + 1).min(n - 1),
        Key::Up => sel.saturating_sub(per),
        Key::Down => (sel + per).min(n - 1),
        _ => sel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_slots_agree() {
        let g = Geo { cw: 120.0, ch: 104.0, top: 1, cols: 4 };
        // строка 1 видна первой / row 1 shows first
        assert_eq!(g.cell(5), (120.0, 0.0));
        assert_eq!(g.slot(130.0, 10.0, 20), 5);
        // за последним значком — последний / past the last icon: the last one
        assert_eq!(g.slot(470.0, 300.0, 7), 6);
    }

    #[test]
    fn places_skip_the_dragged_one() {
        // перетаскиваем 1 на место 3: на местах 0..4 стоят 0, 2, 3, (пусто), 4 / dragging 1 to place 3
        let (from, place) = (1usize, 3usize);
        let shown: Vec<Option<usize>> = (0..5).map(|k| {
            if k == place { return None; }
            let w = without(k, place);
            Some(if w >= from { w + 1 } else { w })
        }).collect();
        assert_eq!(shown, vec![Some(0), Some(2), Some(3), None, Some(4)]);
    }
}
