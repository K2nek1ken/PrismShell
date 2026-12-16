// музыка — отдельное приложение (окно prismshell-music) и вкладка «Плеер» в дашборде, один и тот же код страниц:
// «Сейчас играет» (кассета или обложка, перемотка, кнопки, перемешивание и повтор), «Очередь», «Библиотека» (папки MPD,
// поиск), «Плейлисты». У каждого трека, папки и плейлиста — меню по ПКМ по договору. Состояния объяснены: MPD не запущен —
// кнопка «запустить», очередь пуста — «играть всю библиотеку». Если MPD нет, а играет что-то другое (браузер, mpv) —
// показываем его через MPRIS.
// music: a separate app (the prismshell-music window) and the "Player" tab on the dashboard, the same page code:
// "Now playing" (a cassette or the cover, seeking, buttons, shuffle and repeat), "Queue", "Library" (MPD folders, search),
// "Playlists". Every track, folder and playlist has a right-click menu per the contract. States are explained: MPD isn't running —
// a "start" button, the queue is empty — "play the whole library". With no MPD but something else playing (a browser, mpv),
// we show that via MPRIS.

use std::cell::Cell;

use amane::{
    Center, Color, Column, Full, Gradient, Image, Key, Media, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, TextInput,
    Widget, Window, children, close_window, open_window,
};

use crate::l10n::t;
use crate::mpd::{self, Mpd, Repeat};
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label, text_width};

pub const ID: &str = "prismshell-music";
const LIB_SEARCH: &str = "music-search";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Now,
    Queue,
    Library,
    Lists,
    Sound,
}

const PAGES: [Page; 5] = [Page::Now, Page::Queue, Page::Library, Page::Lists, Page::Sound];

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Now => t("Сейчас играет"),
            Page::Queue => t("Очередь"),
            Page::Library => t("Библиотека"),
            Page::Lists => t("Плейлисты"),
            Page::Sound => t("Звук"),
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Page::Now => "music",
            Page::Queue => "list",
            Page::Library => "folder",
            Page::Lists => "star",
            Page::Sound => "sliders",
        }
    }
}

thread_local! {
    // где курсор в окне — для меню по ПКМ (обычное окно: координаты окна) / where the cursor is, for right-click menus
    static PTR: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    // размер окна с прошлой отрисовки: в обработчике клика window_size() уже не про это окно / the window size from the last draw
    static WIN: Cell<(f32, f32)> = const { Cell::new((900.0, 600.0)) };
    // страницы рисуются в окне «Музыка» (размеры по макету: огромный заголовок, строки плитками) или на борде (как были,
    // там тесно) / the pages are drawn in the "Music" window (sizes after the mockup: a huge heading, rows as tiles) or on the
    // dashboard (as they were: it's cramped there)
    static IN_WINDOW: Cell<Option<crate::parts::Sz>> = const { Cell::new(None) };
    // плеер посередине трёх колонок — всегда столбиком / the player in the middle of three columns: always stacked
    static FORCE_TALL: Cell<bool> = const { Cell::new(false) };
}

fn in_window() -> Option<crate::parts::Sz> {
    IN_WINDOW.with(|c| c.get())
}

// высота строки трека / a track row's height
fn row_h() -> f32 {
    in_window().map(|sz| (52.0 * sz.s).clamp(48.0, 64.0).round()).unwrap_or(44.0)
}
fn row_gap() -> f32 {
    if in_window().is_some() { crate::parts::TILE_GAP } else { 2.0 }
}

pub fn open(page: Option<Page>) {
    if let Some(p) = page {
        crate::state::Ui::write().music_page = PAGES.iter().position(|x| *x == p).unwrap_or(0);
    }
    crate::barpop::close();
    crate::launcher::close();
    mpd::load_lists();
    if Mpd::read().entries.is_empty() {
        mpd::browse("");
    }
    open_window(ID, view);
}

fn set_page(i: usize) {
    crate::state::Ui::write().music_page = i.min(PAGES.len() - 1);
}

// меню по ПКМ встаёт у курсора: в обычном окне якоря нет, поэтому — у центра экрана со сдвигом на курсор
// a right-click menu lands at the cursor: a normal window has no anchor, so we use the screen centre shifted by the cursor
fn anchor() -> crate::menu::Anchor {
    let (px, py) = PTR.with(|c| c.get());
    let (sw, sh) = crate::ui::screen();
    let (w, h) = WIN.with(|c| c.get());
    let (x0, y0) = ((sw - w) / 2.0, (sh - h) / 2.0);
    crate::menu::Anchor::BottomLeft { left: x0 + px, bottom: sh - (y0 + py), screen_w: sw }
}

// для дашборда: якорь меню у курсора там / for the dashboard: the menu anchor at the cursor there
thread_local! {
    static ANCHOR_FN: Cell<fn() -> crate::menu::Anchor> = const { Cell::new(anchor) };
}
pub fn set_anchor(f: fn() -> crate::menu::Anchor) {
    ANCHOR_FN.with(|c| c.set(f));
}
pub(crate) fn here() -> crate::menu::Anchor {
    ANCHOR_FN.with(|c| c.get())()
}

// ─── детали / parts ───

fn round(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, size: f32, main: bool, on: bool, f: fn()) -> Rectangle {
    let bg = if main { th.accent.c() } else if on { th.tonal_hi() } else if hov.is(id) { th.surface_hi.c() } else { th.surface.c() };
    let fg = if main { th.on_accent.c() } else if on { th.accent.c() } else { th.text.c() };
    Rectangle::new().width(size).height(size).radius(if main { size * 0.32 } else { size / 2.0 }).fill(bg)
        .cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(icon(glyph, size * 0.34, fg))
}

static SEEK_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

// полоса перемотки — волной, как в Material 3 Expressive (deco::wave): течёт, пока играет, выпрямляется на паузе
// the seek bar as a wave, as in Material 3 Expressive (deco::wave): it flows while playing and straightens on pause
// высота места под перемотку: в полноэкранном плеере полоса толще (неко: «раз у нас ориентир на полный экран»)
// the room for the seek bar: in the full-window player the bar is thicker (neko: "since we're aiming at full screen")
fn seek_h() -> f32 {
    if FORCE_TALL.with(Cell::get) { 50.0 } else { 34.0 }
}

fn seek_bar(th: &Theme, w: f32, frac: f32, playing: bool) -> Rectangle {
    let f = frac.clamp(0.0, 1.0);
    let bh = if FORCE_TALL.with(Cell::get) { 30.0 } else { 18.0 };
    // полоски занимают всё место полосы прокрутки, волна — свою высоту / the bars take the seek bar's whole room, the wave its own height
    let bars = crate::theme::setting_bool("playerBars", false);
    let bh = if bars { seek_h() - 4.0 } else { bh };
    Rectangle::new().width(w).height(bh).cursor(Pointer).align_child(amane::Start, Center)
        .on_drag(move |p| {
            // не чаще 12 раз в секунду, чтобы не заваливать mpc / no more than 12 times a second, not to flood mpc
            let mut at = SEEK_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if at.is_none_or(|a| a.elapsed().as_millis() > 80) {
                *at = Some(std::time::Instant::now());
                mpd::seek_frac(p.x / w);
            }
        })
        .on_scroll(|s| { let n = crate::ui::steps("music-seek", s.y); if n != 0 { mpd::seek_rel(-5 * n) } })
        .child(if bars { crate::deco::bars(w, bh, f, playing, th.accent.c(), th.surface_hi.c()) } else { crate::deco::wave(w, bh, f, playing, th.accent.c(), th.surface_hi.c()) })
}

fn sized(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(amane::Start, Center).child(child)
}

fn centered(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(child)
}

// пустое состояние с объяснением и кнопкой, которая чинит / an empty state with an explanation and a fixing button
fn empty(th: &Theme, hov: &Hover, w: f32, h: f32, glyph: &str, text: &str, sub: &str, btn: Option<(&'static str, &str, fn())>) -> Rectangle {
    let mut col: Vec<Box<dyn Widget>> = vec![
        Box::new(centered(w, 48.0, icon(glyph, 32.0, th.text_dim.c()))),
        Box::new(centered(w, crate::ui::para_h(text, 15.0, (w - 32.0).max(60.0), 2), crate::ui::para_cb(text.to_string(), 15.0, th.text.c(), (w - 32.0).max(60.0), 2))),
        Box::new(gap(1.0, 4.0)),
        Box::new(centered(w, crate::ui::para_h(sub, 12.0, (w - 32.0).max(60.0), 0), crate::ui::para_c(sub.to_string(), 12.0, th.text_dim.c(), (w - 32.0).max(60.0), 0))),
    ];
    if let Some((id, txt, f)) = btn {
        col.push(Box::new(gap(1.0, 8.0)));
        col.push(Box::new(centered(w, 36.0, crate::kit::text_btn(th, hov, id, "play_arrow", txt, true, f))));
    }
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(Column::new(col).gap(4.0))
}

// в окне страница с огромным заголовком сверху, на борде — как есть / in the window a page with the huge heading on top, on the
// dashboard as it is
fn headed(th: &Theme, w: f32, h: f32, title: &str, body: impl FnOnce(f32) -> Rectangle) -> Rectangle {
    match in_window() {
        Some(sz) => {
            let (heading, hh) = crate::parts::page_heading(th, sz, w, title, "", None);
            Rectangle::new().width(w).height(h).child(Column::new(children![heading, body((h - hh).max(80.0))]))
        }
        None => body(h),
    }
}

// MPD молчит: если он не запущен — кнопка запуска / MPD is silent: if it isn't running, a start button
fn mpd_down(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    use crate::l10n::v;
    empty(th, hov, w, h, "music", v("MPD не запущен", "MPD не отвечает. разбуди его."),
        v("музыкальный проигрыватель работает фоном; без него тут пусто", "это фоновый проигрыватель: очередь, библиотека и плейлисты живут в нём."),
        Some(("mus-start", v("запустить MPD", "разбудить MPD"), mpd::start_mpd)))
}

// ─── сейчас играет / now playing ───

pub fn now_playing(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let m = Mpd::read();
    if !m.alive {
        drop(m);
        return mpris_or_down(th, hov, w, h);
    }
    if m.queue.is_empty() {
        drop(m);
        return empty(th, hov, w, h, "music", crate::l10n::v("Очередь пуста", "очередь пуста. играть нечего."),
            crate::l10n::v("выбери папку или плейлист — или включи всё подряд", "выбери папку или плейлист. не можешь выбрать — играй всё подряд."),
            Some(("mus-all", t("играть всю библиотеку"), mpd::play_all)));
    }
    let (title, artist, album, art, playing) = (m.cur.title.clone(), m.cur.artist.clone(), m.cur.album.clone(), m.art.clone(), m.playing);
    let (el, du, rep) = (m.elapsed, m.duration, m.repeat);
    let (skip_dir, skip_at) = (m.skip_dir, m.skip_at);
    let stopped = !m.playing && !m.paused;
    // что дальше: следующие треки очереди / what's next: the following tracks of the queue
    let next: Vec<(usize, mpd::Track)> = m.pos.map(|p| m.queue.iter().cloned().enumerate().skip(p + 1).take(6).collect()).unwrap_or_default();
    drop(m);
    let shuffle = mpd::shuffle_on();
    let title = if stopped { t("остановлено").to_string() } else { title };
    let frac = if du > 0.0 { el / du } else { 0.0 };
    let player = Player { title, artist, album, art, playing, el, du, frac, rep, shuffle, skip_dir, skip_at };
    // в окне «Музыка» — две раскладки с перетеканием между ними, на борде — как было / in the "Music" window two layouts that
    // flow into each other, on the dashboard as before
    if let Some(sz) = in_window() {
        // на широком окне справа — карточка «Звук»: пустое место занято делом (неко, 13.11) / on a wide window the "Sound" card
        // sits on the right: the empty room does something useful (neko, 13 Nov)
        // большое окно — три колонки (неко, 13.11, по образцу Amberol): слева разделы, посередине носитель, плеер и полоса
        // «Звук», справа — очередь целиком / a big window: three columns (neko, 13 Nov, after Amberol): the sections on the
        // left, the carrier, the player and the "Sound" strip in the middle, the whole queue on the right
        // половина экрана (неко: «у музыки нет раскладки на ½ экрана») — та же середина (плеер, полоса, текст), только без
        // колонки очереди: очередь — своей вкладкой. Колонка не пропадает рывком, а уезжает вправо и сжимается, середина
        // растёт за ней (и обратно) / half the screen (neko: "music has no ½-screen layout"): the same middle (player, strip,
        // lyrics), just without the queue column: the queue is its own tab. The column doesn't vanish with a jerk, it slides
        // right and shrinks while the middle grows after it (and back)
        if w >= 560.0 && h >= 480.0 {
            let kq = crate::motion::morph_soft("mus-qcol", w >= 900.0).clamp(0.0, 1.0);
            let q_full = (w * 0.32).clamp(320.0, 440.0);
            let qw = (q_full * kq).round();
            let q_gap = 24.0 * kq;
            let cw = w - qw - q_gap;
            let pw = cw.min(600.0);
            let cur = Mpd::read().cur.clone();
            // текст трека ищется сам при смене трека (lyrics.rs) / the lyrics are looked up by themselves on a track change
            if !stopped {
                crate::lyrics::want(&cur, du);
            }
            let (strip, sh) = crate::musicfx::strip(th, hov, sz, pw, &cur.file);
            // плеер — верхняя часть (носитель, название, толстая перемотка, кнопки), под ним тихая полоса инструментов, а всё,
            // что ниже, — текст трека (неко: «полоса звука выглядит так, будто это основная функция приложения МУЗЫКА»)
            // the player is the top part (the carrier, the title, a thick seek bar, the buttons), a quiet tools strip under it, and
            // everything below is the lyrics (neko: "the sound strip looks like it's the main function of an app called MUSIC")
            let ph = (h * 0.64).max(260.0);
            FORCE_TALL.with(|c| c.set(true));
            let used = { let p = player.plan_tall(th, pw, ph, 0); (p.controls.1 + p.controls.3 + 16.0).min(ph) };
            let pl = Rectangle::new().width(pw).height(used).child(player.window(th, hov, pw, ph, &[]));
            FORCE_TALL.with(|c| c.set(false));
            let lyr_h = (h - used - 18.0 - sh - 22.0).max(80.0);
            // остановлено — текста не ищем и не показываем / stopped: no lyrics looked up or shown
            let lyr = if stopped { Rectangle::new().width(cw).height(lyr_h) } else { crate::lyrics::view(th, pw.max(cw * 0.7).min(cw), lyr_h, el, du) };
            let column = Column::new(children![
                Rectangle::new().width(cw).height(used).align_child(Center, amane::Align::Start).child(pl),
                gap(1.0, 18.0),
                Rectangle::new().width(cw).height(sh).align_child(Center, amane::Align::Start).child(strip),
                gap(1.0, 22.0),
                Rectangle::new().width(cw).height(lyr_h).align_child(Center, amane::Align::Start).child(lyr),
            ]).width(cw);
            // развёрнутая таблетка — панелью поверх текста, от своего места в ряду / an unfolded pill: a panel over the lyrics,
            // from its own spot in the row
            // за плеером — размытая обложка, гаснущая к тексту (свет от обложки, как в Infinity X) / behind the player: the
            // blurred cover fading out towards the lyrics (light from the cover, as in Infinity X)
            let mut layers: Vec<Box<dyn Widget>> = Vec::new();
            if !player.art.is_empty() && Image::loaded(&player.art) {
                // края гаснут во все стороны — не коробка, а свечение / the edges fade every way: a glow, not a box
                let glow_h = (used + 60.0).min(h);
                let f = th.frame;
                layers.push(Box::new(Rectangle::new().width(cw).height(glow_h).clip()
                    .fill(Image::cover(player.art.clone()).thumbnail(64, 64).blurred(24)).opacity(0.5)
                    .child(amane::Stack::new(vec![
                        Box::new(Rectangle::new().width(cw).height(glow_h)
                            .fill(Gradient::linear(180.0, [(0.0, f.a(0.9)), (0.22, f.a(0.5)), (0.6, f.a(0.72)), (1.0, f.c())]))) as Box<dyn Widget>,
                        Box::new(Rectangle::new().width(cw).height(glow_h)
                            .fill(Gradient::linear(90.0, [(0.0, f.c()), (0.3, f.a(0.0)), (0.7, f.a(0.0)), (1.0, f.c())]))),
                    ]))));
            }
            layers.push(Box::new(column));
            for (i, pan, pan_w) in crate::musicfx::panels(th, hov, sz, pw, &cur.file, || set_page(4)) {
                let pill_w = crate::musicfx::pill_w(pw);
                let row_w = pill_w * 3.0 + 16.0;
                let pill_x = (cw - pw) / 2.0 + (pw - row_w) / 2.0 + i as f32 * (pill_w + 8.0);
                let x = (pill_x + pill_w / 2.0 - pan_w / 2.0).clamp(0.0, (cw - pan_w).max(0.0));
                layers.push(Box::new(Rectangle::new().width(pan_w).height(h - used - 18.0).translate(x.round(), used + 18.0)
                    .align_child(amane::Align::Start, amane::Align::Start).child(pan)));
            }
            let center = Rectangle::new().width(cw).height(h).child(amane::Stack::new(layers));
            let mut row: Vec<Box<dyn Widget>> = vec![Box::new(center)];
            if qw >= 1.0 {
                // панель — своей полной ширины, видна её левая часть: уезжает за правый край окна / the panel at its full width,
                // its left part showing: it slides off past the window's right edge
                row.push(Box::new(gap(q_gap, 1.0)));
                row.push(Box::new(Rectangle::new().width(qw).height(h).clip().opacity(kq.powf(0.6))
                    .child(Rectangle::new().width(q_full).height(h).child(queue_panel(th, hov, sz, q_full, h)))));
            }
            return Rectangle::new().width(w).height(h).child(Row::new(row));
        }
        return player.window(th, hov, w, h, &next);
    }
    if w < 560.0 { player.compact(th, hov, w, h, &next) } else { player.wide(th, hov, w, h, &next) }
}

// раскладки окна «Музыка» и переход между ними. Части одни и те же — носитель, название с автором, кнопки, перемотка, плитки
// очереди; переход разыгран по рисунку неко: носитель уезжает за край (из широкой — влево, из узкой — вверх) с наклоном в
// перспективе, очередь гаснет, название и кнопки подстраиваются под новое место, носитель въезжает с другой стороны (в узкую —
// сверху, в широкую — слева), и очередь появляется на новом месте по одному треку
// the "Music" window's layouts and the change between them. The parts are the same: the carrier, the title with the artist,
// the buttons, the seek bar, the queue tiles; the change follows neko's script: the carrier leaves past an edge (left out of
// the wide one, up out of the narrow one) tilting in perspective, the queue fades, the title and buttons settle into their new
// place, the carrier comes in from the other side (from the top into the narrow one, from the left into the wide one), and
// the queue appears in its new place one track at a time
type Spot = (f32, f32, f32, f32);

// где что стоит в одной раскладке / where everything stands in one layout
#[derive(Clone, Copy)]
struct Plan {
    carrier: Spot,
    // название с автором: середина, верх, ширина; размер названия / the title with the artist: centre, top, width; title size
    words: (f32, f32, f32),
    title: f32,
    // кнопки: середина, верх, ширина ряда, высота «пуска» / the buttons: centre, top, row width, the play height
    controls: (f32, f32, f32, f32),
    // перемотка: середина, верх, ширина / the seek bar: centre, top, width
    seek: (f32, f32, f32),
    queue: [Spot; QUEUE_MAX],
    n: usize,
    // носитель на месте; его нет, пока он за краем / the carrier is in place; it isn't while it's past an edge
    shown: bool,
    // насколько видна очередь / how visible the queue is
    queue_a: f32,
}

const QUEUE_MAX: usize = 5;
// весь переход, мс (делится на скорость анимаций) / the whole change, ms (divided by the animation speed)
const CHANGE_MS: f32 = 1150.0;

impl Plan {
    fn empty() -> Plan {
        Plan { carrier: (0.0, 0.0, 0.0, 0.0), words: (0.0, 0.0, 0.0), title: 0.0, controls: (0.0, 0.0, 0.0, 0.0), seek: (0.0, 0.0, 0.0),
               queue: [(0.0, 0.0, 0.0, 0.0); QUEUE_MAX], n: 0, shown: false, queue_a: 0.0 }
    }
}

struct Morph {
    tall: Option<bool>,
    // откуда начался переход и когда / where the change started and when
    from: Plan,
    started: Option<std::time::Instant>,
    last: Plan,
}

thread_local! {
    // поля вокруг страницы в окне (слева, сверху, справа, снизу): носитель уезжает за край колонки разделов, а не за невидимый
    // край страницы / the margins around the page in the window: the carrier leaves past the sections column's edge, not the
    // page's invisible one
    static PAGE_ROOM: std::cell::Cell<(f32, f32, f32, f32)> = const { std::cell::Cell::new((0.0, 0.0, 0.0, 0.0)) };
    static MORPH: std::cell::RefCell<Morph> = std::cell::RefCell::new(Morph { tall: None, from: Plan::empty(), started: None, last: Plan::empty() });
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

// доля пути на отрезке [a, b] всего перехода / the share of the way within the stretch [a, b] of the whole change
fn stretch(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn fixed_h(w: &dyn Widget) -> f32 {
    match w.height() { amane::Size::Fixed(v) => v, amane::Size::Parent => 0.0 }
}

// самый крупный «пуск», при котором ряд с переключателями влезает в ширину / the biggest play button for which the row with the
// toggles fits the width
fn fit_big(want: f32, row_w: f32) -> f32 {
    let mut big = want.round();
    while big > 30.0 && crate::deco::media_group_t_width(big) + 12.0 > row_w {
        big -= 1.0;
    }
    big
}

// всё про играющий трек, из чего собираются обе раскладки / everything about the playing track, both layouts are built from it
// смена трека для кассеты / the track change for the cassette
struct Swap {
    key: String,
    last: (String, String, String, f32),
    prev: Option<(String, String, String, f32)>,
    k: amane::Animation,
    dir: f32,
}

thread_local! {
    static SWAP: std::cell::RefCell<Swap> = std::cell::RefCell::new(Swap {
        key: String::new(), last: (String::new(), String::new(), String::new(), 0.0), prev: None,
        k: amane::Animation::new(1.0), dir: 1.0,
    });
}

struct Player {
    title: String,
    artist: String,
    album: String,
    art: String,
    playing: bool,
    el: f32,
    du: f32,
    frac: f32,
    rep: Repeat,
    shuffle: bool,
    // куда переключили руками и когда / which way it was skipped by hand, and when
    skip_dir: i8,
    skip_at: Option<std::time::Instant>,
}

impl Player {
    // управление значками: режимы по краям (подсвечены, когда включены; повтор трека — свой значок), посередине пуск
    // icon controls: the modes at the edges (lit when on; repeat-one has its own icon), play in the middle
    fn controls(&self, th: &Theme, hov: &Hover, big: f32) -> Row {
        // общая группа кнопок с переключателями по краям (deco::media_group_t) — как на столе / the shared button group with the
        // toggles at the edges (deco::media_group_t), as on the desktop
        let toggles = crate::deco::Toggles { ids: ["mus-shuffle", "mus-repeat"], shuffle: self.shuffle, repeat: self.rep,
                                             actions: [mpd::toggle_shuffle, mpd::cycle_repeat] };
        crate::deco::media_group_t(th, hov, ["mus-prev", "mus-play", "mus-next"], (big * 0.78).round(), self.playing, true,
            [mpd::prev, mpd::toggle, mpd::next], &toggles)
    }

    fn seek(&self, th: &Theme, w: f32) -> Column {
        let big = FORCE_TALL.with(Cell::get);
        let fs = if big { 12.5 } else { 10.0 };
        Column::new(children![
            seek_bar(th, w, self.frac, self.playing),
            Row::new(children![
                label(mpd::fmt_time(self.el), fs, th.text_dim.c()),
                gap(Parent, 1.0),
                label(mpd::fmt_time(self.du), fs, th.text_dim.c()),
            ]).width(w),
        ])
    }

    // плоская обложка (объёмные носители выключены) / a flat cover (volumetric carriers are off)
    fn cover(&self, th: &Theme, d: f32) -> Rectangle {
        Rectangle::new().width(d).height(d)
            .on_click(|b| if matches!(b, amane::Button::Right) { crate::objects::now_playing(here()) })
            .child(crate::music::sliding_cover(th, d, &self.art, &seed(&self.artist, &self.title), self.playing, "board", None))
    }

    // кассета шириной w; при смене трека старая уезжает, новая въезжает — в сторону переключения (руками назад — вправо)
    // a cassette w wide; on a track change the old one slides away and the new one in, the way it was skipped (back by hand
    // goes right)
    fn tape(&self, th: &Theme, kind: crate::carrier::Kind, w: f32) -> Rectangle {
        let h = crate::carrier::height_for(kind, w);
        let (k, dir, prev) = self.swap();
        let menu = |b: amane::Button| if matches!(b, amane::Button::Right) { crate::objects::now_playing(here()) };
        if k >= 0.999 || crate::motion::reduced() {
            let now = crate::carrier::draw(th, kind, w, &crate::carrier::Tape {
                art: &self.art, title: &self.title, artist: &self.artist, playing: self.playing,
            });
            return Rectangle::new().width(w).height(h).on_click(menu).child(now);
        }
        // смена трека: старая кассета уезжает в сторону, новая въезжает с другой, обе чуть наклонены. Без прозрачности:
        // полупрозрачная группа у видеокарты — отдельный холст на каждый кадр (с правкой Аманэ 34 — размером с саму группу, но
        // всё равно лишний), раньше из-за него смена дёргалась.
        // Вместо растворения — рамка, за которую кассеты уезжают (с запасом сверху и снизу под тень), а сами кассеты в
        // полёте облегчённые (cassette::cassette_moving)
        // a track change: the old cassette slides off to one side, the new one comes in from the other, both slightly tilted.
        // No transparency: a translucent group costs the GPU a whole-window canvas every frame, which is what made the change
        // stutter. Instead of fading, a frame the cassettes slide out of (with room above and below for the shadow), and the
        // cassettes are lightened while in flight (cassette::cassette_moving)
        let now = crate::carrier::draw_moving(th, kind, w, &crate::carrier::Tape {
            art: &self.art, title: &self.title, artist: &self.artist, playing: self.playing,
        });
        let m = (w * 0.08).round();
        let kk = k.clamp(0.0, 1.0);
        let mut layers: Vec<Box<dyn Widget>> = Vec::new();
        if let Some((t, a, art, _)) = prev {
            let old = crate::carrier::draw_moving(th, kind, w, &crate::carrier::Tape { art: &art, title: &t, artist: &a, playing: false });
            layers.push(Box::new(Rectangle::new().width(w).height(h + 2.0 * m).padding(Padding { top: m, right: 0.0, bottom: m, left: 0.0 })
                .child(old.translate(-dir * w * 1.08 * kk, 0.0).rotate(-dir * 7.0 * kk))));
        }
        layers.push(Box::new(Rectangle::new().width(w).height(h + 2.0 * m).padding(Padding { top: m, right: 0.0, bottom: m, left: 0.0 })
            .child(now.translate(dir * w * 1.08 * (1.0 - k), 0.0).rotate(dir * 7.0 * (1.0 - k)))));
        Rectangle::new().width(w).height(h).on_click(menu)
            .child(Rectangle::new().width(w).height(h + 2.0 * m).translate(0.0, -m).clip().child(amane::Stack::new(layers)))
    }

    // смена трека: как далеко она прошла, в какую сторону и что было до неё / the track change: how far along, which way and
    // what came before
    fn swap(&self) -> (f32, f32, Option<(String, String, String, f32)>) {
        let key = format!("{}\u{0}{}", self.title, self.artist);
        let (skip_dir, skip_at) = (self.skip_dir, self.skip_at);
        SWAP.with(|s| {
            let mut s = s.borrow_mut();
            let changed = s.key != key;
            if changed && !s.key.is_empty() {
                let manual = skip_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3));
                s.dir = if manual && skip_dir < 0 { -1.0 } else { 1.0 };
                s.prev = Some(s.last.clone());
                let mut a = crate::motion::enter(0.0);
                a.to(1.0);
                s.k = a;
            }
            if changed {
                s.key = key;
            }
            s.last = (self.title.clone(), self.artist.clone(), self.art.clone(), self.frac);
            (s.k.value(), s.dir, s.prev.clone())
        })
    }

    // для борда и узкого окна: кассета (или обложка с текстом) сверху, ниже что дальше, прогресс и управление
    // for the dashboard and a narrow window: the cassette (or the cover with the text) on top, then what's next, the progress
    // and the controls
    fn compact(&self, th: &Theme, hov: &Hover, w: f32, h: f32, next: &[(usize, mpd::Track)]) -> Rectangle {
        let pad = 14.0;
        let inner = w - 2.0 * pad;
        // прогресс и кнопки внизу / the progress and the buttons at the bottom
        let bottom_h = 8.0 + 34.0 + 8.0 + 54.0;
        // верх: обложка с названием сбоку / the top: the cover with the name beside it
        // носитель всегда плоская обложка (кассеты и пластинки убраны, 15.12) / the carrier is always the flat cover
        let (top, top_h): (Box<dyn Widget>, f32) = {
            let disc = (h * 0.36).clamp(84.0, 120.0);
            // справа сверху — место под кнопку очереди / room at the top right for the queue button
            let tw = inner - disc - 14.0 - 30.0;
            let mut info: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para_b(self.title.clone(), 14.0, th.text.c(), tw, 3))];
            if !self.artist.is_empty() {
                info.push(Box::new(crate::ui::para(self.artist.clone(), 11.0, th.accent.c(), tw, 2)));
            }
            if !self.album.is_empty() {
                info.push(Box::new(crate::ui::para(self.album.clone(), 10.0, th.text_dim.c(), tw, 2)));
            }
            (Box::new(Row::new(children![
                self.cover(th, disc),
                gap(14.0, 1.0),
                Rectangle::new().width(tw).height(disc).align_child(amane::Start, Center).child(Column::new(info).gap(4.0)),
            ]).align(Center)), disc)
        };
        // между верхом и прогрессом — что дальше, сколько влезет / between the top and the progress: what's next, as much as fits
        let room = h - 2.0 * pad - top_h - 8.0 - bottom_h - 12.0;
        let fit = ((room - 14.0) / 28.0).floor().max(0.0) as usize;
        let mut upcoming: Vec<Box<dyn Widget>> = Vec::new();
        if fit > 0 && !next.is_empty() {
            upcoming.push(Box::new(label(t("дальше"), 9.0, th.text_dim.c()).weight(amane::Weight::Bold)));
            // колонка номера — по самому длинному номеру: «263» налезал на название (неко, 15.11)
            // the number column fits the longest number: "263" ran into the title (neko, 15 Nov)
            let num_w = next.iter().take(fit).map(|(i, _)| crate::ui::text_width(&(i + 1).to_string(), 9.0)).fold(12.0, f32::max) + 8.0;
            for (i, tr) in next.iter().take(fit) {
                let i = *i;
                let id = crate::ui::id(format!("mus-cnext-{i}"));
                upcoming.push(Box::new(Rectangle::new().width(inner).height(26.0).radius(8.0)
                    .fill(if hov.is(id) { th.hover() } else { Color::TRANSPARENT }).cursor(Pointer)
                    .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 6.0 })
                    .on_hover(move |inside| Hover::set(id, inside))
                    .on_click(move |_| mpd::play(i))
                    .child(Row::new(children![
                        Rectangle::new().width(num_w).height(26.0).align_child(amane::Start, Center).child(label((i + 1).to_string(), 9.0, th.text_dim.c())),
                        Rectangle::new().width(inner - 12.0 - num_w - 40.0).height(26.0).align_child(amane::Start, Center)
                            .child(crate::ui::para(tr.title.clone(), 11.0, th.text.c(), inner - 12.0 - num_w - 40.0, 1)),
                        Rectangle::new().width(40.0).height(26.0).align_child(amane::End, Center).child(label(tr.time.clone(), 9.0, th.text_dim.c())),
                    ]).align(Center))));
            }
        }
        // нечем заполнить середину — всё держится вместе по центру, а не разбегается к краям
        // nothing to fill the middle: everything stays together in the centre instead of running off to the edges
        let together = upcoming.is_empty();
        let mut col: Vec<Box<dyn Widget>> = Vec::new();
        if together {
            col.push(Box::new(Rectangle::new().width(1.0).height(Parent)));
        }
        col.push(top);
        col.push(Box::new(gap(1.0, 8.0)));
        if !together {
            col.push(Box::new(Column::new(upcoming).gap(2.0)));
        }
        col.push(Box::new(Rectangle::new().width(1.0).height(if together { 4.0 } else { 0.0 })));
        if !together {
            col.push(Box::new(Rectangle::new().width(1.0).height(Parent)));
        }
        col.push(Box::new(self.seek(th, inner)));
        col.push(Box::new(gap(1.0, 8.0)));
        col.push(Box::new(Rectangle::new().width(inner).height(54.0).align_child(Center, Center).child(self.controls(th, hov, 52.0))));
        if together {
            col.push(Box::new(Rectangle::new().width(1.0).height(Parent)));
        }
        Rectangle::new().width(w).height(h).padding(pad).child(Column::new(col).height(h - 2.0 * pad))
    }

    // название и автор по центру / the title and artist centred
    fn words(&self, th: &Theme, w: f32, size: f32) -> Column {
        let size = size.round();
        let mut words: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para_cb(self.title.clone(), size, th.accent.c(), w, 3))];
        if !self.artist.is_empty() {
            words.push(Box::new(gap(1.0, (size * 0.2).round())));
            words.push(Box::new(crate::ui::para_c(self.artist.clone(), (size * 0.42).clamp(12.0, 22.0).round(), th.text_dim.c(), w, 1)));
        }
        Column::new(words).width(w)
    }

    fn spread(&self, th: &Theme, hov: &Hover, w: f32, big: f32) -> Row {
        let toggles = crate::deco::Toggles { ids: ["mus-shuffle", "mus-repeat"], shuffle: self.shuffle, repeat: self.rep,
                                             actions: [mpd::toggle_shuffle, mpd::cycle_repeat] };
        crate::deco::media_spread(th, hov, ["mus-prev", "mus-play", "mus-next"], big.round(), w, self.playing, true,
            [mpd::prev, mpd::toggle, mpd::next], &toggles)
    }

    // широкая раскладка по рисунку неко: носитель слева, посередине название, автор, кнопки и перемотка, справа очередь
    // крупными плитками во всю высоту носителя; тесно — очередь уходит
    // the wide layout after neko's drawing: the carrier on the left, the title, artist, buttons and seek bar in the middle, the
    // queue on the right as big tiles the carrier's height; when cramped the queue goes
    fn plan_wide(&self, th: &Theme, w: f32, h: f32, n_next: usize) -> Plan {
        let kind = crate::carrier::kind(th);
        let three_d = crate::carrier::volumetric(kind);
        let pad = (w * 0.04).clamp(20.0, 64.0);
        let gap_x = (w * 0.03).clamp(22.0, 52.0);
        let carrier_w = |max_w: f32| if three_d { crate::carrier::fit_width(kind, max_w, h * 0.64) } else { max_w.min(h * 0.58) };
        let mut aw = carrier_w(w * 0.36);
        let mut qw = if n_next > 0 { (w * 0.22).clamp(200.0, 420.0) } else { 0.0 };
        let middle = |aw: f32, qw: f32| w - 2.0 * pad - aw - qw - gap_x * if qw > 0.0 { 2.0 } else { 1.0 };
        // тесно: сначала мельчает носитель, потом уходит очередь / cramped: first the carrier shrinks, then the queue goes
        if middle(aw, qw) < 320.0 {
            aw = carrier_w(w * 0.3);
        }
        if middle(aw, qw) < 290.0 {
            qw = 0.0;
            aw = carrier_w(w * 0.36);
        }
        if middle(aw, qw) < 290.0 {
            aw = carrier_w((w - 2.0 * pad - gap_x - 290.0).max(120.0));
        }
        let mw = middle(aw, qw);
        let ah = if three_d { crate::carrier::height_for(kind, aw) } else { aw };
        let cy = h / 2.0;
        // середина: высоту названия меряем, остальное известно / the middle: the title's height is measured, the rest is known
        // длинное название сначала мельчает (до ~3/4), чтобы влезть в две строки, потом многоточие
        // a long title first shrinks (down to ~3/4) to fit two lines, then gets an ellipsis
        let want = (mw * 0.1).clamp(22.0, 60.0).round();
        let lines = |size: f32| {
            let one = fixed_h(&crate::ui::para_cb("Й", size, th.accent.c(), mw, 1)).max(1.0);
            (fixed_h(&crate::ui::para_cb(self.title.clone(), size, th.accent.c(), mw, 4)) / one).round()
        };
        let title = [1.0, 0.9, 0.82, 0.75].iter().map(|k| (want * k).round()).find(|s| lines(*s) <= 2.0).unwrap_or((want * 0.75).round());
        let words_h = fixed_h(&self.words(th, mw, title));
        let big = fit_big((mw * 0.14).clamp(44.0, 78.0), mw);
        let ctl_h = big + 12.0;
        let seek_h = 34.0;
        let (g1, g2) = ((title * 0.55).clamp(18.0, 36.0), 14.0);
        let total = words_h + g1 + ctl_h + g2 + seek_h;
        let top = (cy - total / 2.0).max(pad * 0.5);
        let mx = pad + aw + gap_x + mw / 2.0;
        // очередь: до трёх плиток, вместе — во всю высоту носителя / the queue: up to three tiles, together the carrier's height
        let mut queue = [(0.0, 0.0, 0.0, 0.0); QUEUE_MAX];
        let n = if qw > 0.0 { n_next.min(3) } else { 0 };
        let tgap = 10.0;
        let th_ = ((ah - 2.0 * tgap) / 3.0).clamp(56.0, 132.0);
        let qh = n as f32 * th_ + n.saturating_sub(1) as f32 * tgap;
        let qx = w - pad - qw;
        for (i, q) in queue.iter_mut().enumerate().take(n) {
            *q = (qx, cy - qh / 2.0 + i as f32 * (th_ + tgap), qw, th_);
        }
        Plan {
            carrier: (pad, cy - ah / 2.0, aw, ah),
            words: (mx, top, mw),
            title,
            controls: (mx, top + words_h + g1, mw, big),
            seek: (mx, top + words_h + g1 + ctl_h + g2, mw),
            queue,
            n,
            shown: true,
            queue_a: 1.0,
        }
    }

    // узкая раскладка по рисунку неко: носитель сверху, под ним название и автор, перемотка, кнопки и очередь плитками
    // the narrow layout after neko's drawing: the carrier on top, the title and artist under it, the seek bar, the buttons and
    // the queue as tiles
    fn plan_tall(&self, th: &Theme, w: f32, h: f32, n_next: usize) -> Plan {
        let kind = crate::carrier::kind(th);
        let three_d = crate::carrier::volumetric(kind);
        // обложка крупнее: в окне она — главное (неко, 15.12: плеер под новое направление) / a bigger cover: in the window it's
        // the main thing (neko, 15 Dec: the player for the new direction)
        let aw = if three_d { crate::carrier::fit(kind, w * 1.02, h * 0.42) } else { (w * 0.64).min(h * 0.46).round() };
        let ah = if three_d { crate::carrier::height_for(kind, aw) } else { aw };
        let title = (w * 0.07).clamp(18.0, 38.0).round();
        let words_h = fixed_h(&self.words(th, w, title));
        let big = fit_big(56.0, w);
        let top = 8.0;
        let y_words = top + ah + 24.0;
        let y_seek = y_words + words_h + 18.0;
        let y_ctl = y_seek + seek_h() + 10.0;
        let y_queue = y_ctl + big + 12.0 + 20.0;
        let tile = (h * 0.075).clamp(56.0, 80.0);
        let tgap = 8.0;
        let n = (((h - y_queue - 8.0 + tgap) / (tile + tgap)).max(0.0) as usize).min(n_next).min(QUEUE_MAX);
        let mut queue = [(0.0, 0.0, 0.0, 0.0); QUEUE_MAX];
        for (i, q) in queue.iter_mut().enumerate().take(n) {
            *q = (0.0, y_queue + i as f32 * (tile + tgap), w, tile);
        }
        Plan {
            carrier: ((w - aw) / 2.0, top, aw, ah),
            words: (w / 2.0, y_words, w),
            title,
            controls: (w / 2.0, y_ctl, w, big),
            seek: (w / 2.0, y_seek, w),
            queue,
            n,
            shown: true,
            queue_a: 1.0,
        }
    }

    // плитка очереди: крупная, номер, название, исполнитель и длина / a queue tile: big, the number, title, artist and length
    #[allow(clippy::too_many_arguments)]
    fn queue_tile(&self, th: &Theme, hov: &Hover, s: Spot, place: (usize, usize), i: usize, tr: &mpd::Track) -> Rectangle {
        let id = format!("mus-next-{i}");
        let id2 = id.clone();
        let (w, h) = (s.2.max(1.0), s.3.max(1.0));
        let ft = (h * 0.2).clamp(14.0, 19.0).round();
        let fs = (ft * 0.78).round();
        let r = in_window().map(|sz| sz.tile_r()).unwrap_or(18.0);
        let tr2 = tr.clone();
        let tw = (w - 44.0 - 64.0 - 28.0).max(20.0);
        crate::parts::tile(Rectangle::new().width(w).height(h), crate::parts::tile_corners(place.0, place.1, r))
            .fill(if hov.is(&id) { th.card_hi.c() } else { th.surface.c() })
            .padding(Padding { top: 0.0, right: 18.0, bottom: 0.0, left: 14.0 }).cursor(Pointer)
            .on_hover(move |inside| Hover::set(&id2, inside))
            .on_click(move |b| match b {
                amane::Button::Right => crate::objects::queue_track(&tr2, i, here()),
                _ => mpd::play(i),
            })
            .child(Row::new(children![
                Rectangle::new().width(30.0).height(h).align_child(Center, Center).child(label((i + 1).to_string(), fs, th.text_dim.c())),
                gap(12.0, 1.0),
                Column::new(children![
                    sized(tw, ft * 1.45, label(tr.title.clone(), ft, th.text.c()).elide()),
                    sized(tw, fs * 1.5, label(tr.artist.clone(), fs, th.text_dim.c()).elide()),
                ]),
                gap(Parent, 1.0),
                Rectangle::new().width(56.0).height(h).align_child(amane::End, Center).child(label(tr.time.clone(), fs, th.text_dim.c())),
            ]).align(Center))
    }

    fn window(&self, th: &Theme, hov: &Hover, w: f32, h: f32, next: &[(usize, mpd::Track)]) -> Rectangle {
        let kind = crate::carrier::kind(th);
        let three_d = crate::carrier::volumetric(kind);
        let wide = self.plan_wide(th, w, h, next.len());
        // узкая — когда окно выше, чем шире, или середине широкой совсем тесно / narrow when the window is taller than wide or
        // the wide one's middle is squeezed
        let tall = FORCE_TALL.with(Cell::get) || w < 640.0 || w < h * 1.0 || wide.words.2 < 280.0;
        let plan = if tall { self.plan_tall(th, w, h, next.len()) } else { wide };
        let dur = if crate::motion::reduced() { 0.0 } else { CHANGE_MS / crate::motion::speed() };
        // где мы на переходе (1 — его нет) и откуда он начался / where we are in the change (1 is none) and where it started
        let (t, from) = MORPH.with(|m| {
            let mut m = m.borrow_mut();
            if m.tall.is_some_and(|was| was != tall) && dur > 0.0 {
                m.from = m.last;
                m.started = Some(std::time::Instant::now());
            }
            m.tall = Some(tall);
            let t = m.started.map(|s| (s.elapsed().as_secs_f32() * 1000.0 / dur).min(1.0)).unwrap_or(1.0);
            if t >= 1.0 {
                m.started = None;
            }
            (t, m.from)
        });
        if t < 1.0 {
            amane::request_frame();
        }
        let mut now = plan;
        let mut layers: Vec<Box<dyn Widget>> = Vec::new();
        let place = |s: Spot, wd: Box<dyn Widget>| -> Box<dyn Widget> {
            Box::new(Rectangle::new().width(s.2.max(1.0)).height(s.3.max(1.0)).translate(s.0.round(), s.1.round()).child(wd))
        };
        let carrier = |aw: f32| -> Box<dyn Widget> {
            if three_d { Box::new(self.tape(th, kind, aw)) } else { Box::new(self.cover(th, aw)) }
        };
        // носитель / the carrier
        let (out_a, out_b, in_a, in_b) = (0.0, 0.34, 0.46, 0.84);
        if t < 1.0 {
            // уезжает: из широкой — влево, из узкой — вверх; передний край уходит вглубь, к краю всё быстрее
            // leaving: left out of the wide one, up out of the narrow one; the leading edge goes away, faster towards the edge
            if t < out_b && from.shown {
                let e = amane::Easing::Bezier(0.4, 0.0, 0.9, 0.25).apply(stretch(t, out_a, out_b));
                let c = from.carrier;
                let (x, y, pitch, yaw) = if tall {
                    (mix(c.0, -c.2 - 60.0, e), c.1, 0.0, -42.0 * e)
                } else {
                    (c.0, mix(c.1, -c.3 - 60.0, e), 42.0 * e, 0.0)
                };
                layers.push(Box::new(Rectangle::new().width(c.2).height(c.3).translate(x.round(), y.round()).tilt(pitch, yaw).child(carrier(c.2))));
                now.shown = false;
            } else if t >= in_a {
                // въезжает: в узкую — сверху, в широкую — слева; садится с лёгким перелётом
                // coming in: from the top into the narrow one, from the left into the wide one; lands with a slight overshoot
                let k = stretch(t, in_a, in_b);
                let e = amane::Easing::Bezier(0.3, 1.25, 0.5, 1.0).apply(k);
                let c = plan.carrier;
                let (x, y, pitch, yaw) = if tall {
                    (c.0, mix(-c.3 - 60.0, c.1, e), -42.0 * (1.0 - e), 0.0)
                } else {
                    (mix(-c.2 - 60.0, c.0, e), c.1, 0.0, 42.0 * (1.0 - e))
                };
                layers.push(Box::new(Rectangle::new().width(c.2).height(c.3).translate(x.round(), y.round()).tilt(pitch, yaw).child(carrier(c.2))));
                now.shown = k >= 1.0;
            } else {
                now.shown = false;
            }
        } else {
            layers.push(place(plan.carrier, carrier(plan.carrier.2)));
        }
        // название, кнопки, перемотка — перетекают на новое место и под новую ширину / the title, buttons, seek bar flow to
        // their new place and width
        let r = if t < 1.0 { amane::Easing::Bezier(0.2, 0.0, 0.0, 1.0).apply(stretch(t, 0.14, 0.66)) } else { 1.0 };
        let lerp3 = |a: (f32, f32, f32), b: (f32, f32, f32)| (mix(a.0, b.0, r), mix(a.1, b.1, r), mix(a.2, b.2, r));
        let (words, title, controls, seek) = if t < 1.0 && from.words.2 > 0.0 {
            let c = (mix(from.controls.0, plan.controls.0, r), mix(from.controls.1, plan.controls.1, r),
                     mix(from.controls.2, plan.controls.2, r), mix(from.controls.3, plan.controls.3, r));
            (lerp3(from.words, plan.words), mix(from.title, plan.title, r), c, lerp3(from.seek, plan.seek))
        } else {
            (plan.words, plan.title, plan.controls, plan.seek)
        };
        now.words = words;
        now.title = title;
        now.controls = controls;
        now.seek = seek;
        let ww = words.2.round().max(40.0);
        let wd = self.words(th, ww, title);
        let wh = fixed_h(&wd);
        layers.push(place((words.0 - ww / 2.0, words.1, ww, wh), Box::new(wd)));
        let cw = controls.2.round().max(40.0);
        let big = fit_big(controls.3, cw);
        layers.push(place((controls.0 - cw / 2.0, controls.1, cw, big + 12.0),
            Box::new(Rectangle::new().width(cw).height(big + 12.0).align_child(Center, Center).child(self.spread(th, hov, cw, big)))));
        let sw = seek.2.round().max(40.0);
        layers.push(place((seek.0 - sw / 2.0, seek.1, sw, seek_h()), Box::new(self.seek(th, sw))));
        // очередь: старая гаснет на своём месте, новая появляется по одному треку / the queue: the old one fades where it was,
        // the new one appears a track at a time
        let shown = plan.n.min(next.len());
        if t < 1.0 {
            let fade = 1.0 - stretch(t, 0.0, 0.24);
            if fade > 0.0 && from.queue_a > 0.0 && from.n > 0 {
                let n = from.n.min(next.len());
                let mut old: Vec<Box<dyn Widget>> = Vec::new();
                for (k, (i, tr)) in next.iter().take(n).enumerate() {
                    old.push(place(from.queue[k], Box::new(self.queue_tile(th, hov, from.queue[k], (k, n), *i, tr))));
                }
                layers.push(Box::new(Rectangle::new().width(w).height(h).opacity(fade * from.queue_a).translate(0.0, (12.0 * (1.0 - fade)).round())
                    .child(amane::Stack::new(old))));
            }
            let step = if shown > 1 { (0.16 / (shown - 1) as f32).min(0.08) } else { 0.0 };
            for (k, (i, tr)) in next.iter().take(shown).enumerate() {
                let start = 0.62 + k as f32 * step;
                let p = stretch(t, start, start + 0.22);
                if p <= 0.0 {
                    continue;
                }
                let s = plan.queue[k];
                let rise = 22.0 * (1.0 - amane::Easing::Bezier(0.3, 1.3, 0.5, 1.0).apply(p));
                layers.push(Box::new(Rectangle::new().width(s.2.max(1.0)).height(s.3.max(1.0)).translate(s.0.round(), (s.1 + rise).round())
                    .opacity(amane::Easing::Out.apply(p)).scale(0.94 + 0.06 * p).child(self.queue_tile(th, hov, s, (k, shown), *i, tr))));
            }
            now.queue_a = if t < 0.62 { 0.0 } else { 1.0 };
        } else {
            for (k, (i, tr)) in next.iter().take(shown).enumerate() {
                layers.push(place(plan.queue[k], Box::new(self.queue_tile(th, hov, plan.queue[k], (k, shown), *i, tr))));
            }
        }
        MORPH.with(|m| m.borrow_mut().last = now);
        // режется по краю области окна, где стоит страница (до колонки разделов), — за него носитель и уезжает
        // cut at the edge of the window area holding the page (up to the sections column): the carrier leaves past it
        let (ml, mt, mr, mb) = PAGE_ROOM.with(|c| c.get());
        Rectangle::new().width(w).height(h).child(
            Rectangle::new().width(w + ml + mr).height(h + mt + mb).translate(-ml, -mt).clip()
                .padding(Padding { top: mt, right: mr, bottom: mb, left: ml })
                .child(Rectangle::new().width(w).height(h).child(amane::Stack::new(layers))))
    }

    // для приложения: большая кассета (или обложка) слева, справа трек, прогресс, управление и что дальше в очереди
    // for the app: a big cassette (or cover) on the left, the track, progress, controls and what's next in the queue on the right
    fn wide(&self, th: &Theme, hov: &Hover, w: f32, h: f32, next: &[(usize, mpd::Track)]) -> Rectangle {
        let pad = 28.0;
        let kind = crate::carrier::kind(th);
        let three_d = crate::carrier::volumetric(kind);
        // кассета и проигрыватель шире квадрата обложки: берём их ширину, по высоте они ниже / a cassette and a turntable are
        // wider than a square cover: take their width, they're lower in height
        let disc = if three_d { crate::carrier::fit(kind, (w * 0.5).min(600.0), h - 2.0 * pad) } else { (h - 2.0 * pad).min(w * 0.42).min(380.0) };
        let rw = (w - 2.0 * pad - disc - 32.0).min(520.0);
        let mut col: Vec<Box<dyn Widget>> = vec![
            Box::new(crate::ui::para_b(self.title.clone(), 22.0, th.text.c(), rw, 3)),
            Box::new(gap(1.0, 4.0)),
        ];
        if !self.artist.is_empty() {
            col.push(Box::new(crate::ui::para(self.artist.clone(), 14.0, th.accent.c(), rw, 2)));
        }
        if !self.album.is_empty() {
            col.push(Box::new(crate::ui::para(self.album.clone(), 12.0, th.text_dim.c(), rw, 2)));
        }
        col.push(Box::new(gap(1.0, 18.0)));
        col.push(Box::new(self.seek(th, rw)));
        col.push(Box::new(gap(1.0, 10.0)));
        col.push(Box::new(Rectangle::new().width(rw).height(66.0).align_child(amane::Start, Center).child(self.controls(th, hov, 62.0))));
        // «дальше» — только если влезает хоть один трек / "next" only if at least one track fits
        let fit = ((h - 2.0 * pad - 330.0) / (row_h() + row_gap())).max(0.0) as usize;
        if !next.is_empty() && fit > 0 {
            col.push(Box::new(gap(1.0, 18.0)));
            col.push(Box::new(label(t("дальше"), 11.0, th.text_dim.c()).weight(amane::Weight::Bold)));
            col.push(Box::new(gap(1.0, 6.0)));
            let shown = fit.min(next.len());
            let mut rows: Vec<Box<dyn Widget>> = Vec::new();
            for (k, (i, tr)) in next.iter().take(shown).enumerate() {
                let (i, tr2) = (*i, tr.clone());
                rows.push(Box::new(track_row(th, hov, format!("mus-next-{i}"), rw, (k, shown), &(i + 1).to_string(), &tr.title, &tr.artist, &tr.time,
                    false, move || mpd::play(i), move || crate::objects::queue_track(&tr2, i, here()))));
            }
            col.push(Box::new(Column::new(rows).gap(row_gap())));
        }
        let art: Box<dyn Widget> = if three_d { Box::new(self.tape(th, kind, disc)) } else { Box::new(self.cover(th, disc)) };
        Rectangle::new().width(w).height(h).padding(pad).align_child(Center, Center).child(Row::new(vec![
            art,
            Box::new(gap(32.0, 1.0)),
            Box::new(Rectangle::new().width(rw).height(disc.max(h - 2.0 * pad)).align_child(amane::Start, Center).child(Column::new(col).width(rw))),
        ]).align(Center))
    }
}

// плоская обложка: картинка или значок ноты / a flat cover: the picture or a note icon
// семя своей обложки: исполнитель и название / the seed of our own cover: the artist and the title
pub(crate) fn seed(artist: &str, title: &str) -> String {
    if title.trim().is_empty() { String::new() } else { format!("{}\n{}", artist.trim(), title.trim()) }
}

// обложка; без картинки — своя, сгенерированная (gencover.rs). shine — блик, который раз в несколько секунд проходит по
// большой обложке, пока играет (неко, 15.12: «блики обложки»)
// the cover; without a picture, our own generated one (gencover.rs). shine: a glint that crosses a big cover every few
// seconds while it plays (neko, 15 Dec: "cover glints")
// обложка, которая при смене трека смахивается: старая уезжает влево, новая выезжает справа (неко, 16.12, по рисункам).
// key — своё место (борд, виджет), у каждого своя анимация
// a cover that swipes on a track change: the old one leaves to the left, the new one comes in from the right (neko, 16 Dec,
// after his drawings). key is the place (the board, a widget), each has its own animation
pub(crate) fn sliding_cover(th: &Theme, d: f32, art: &str, seed: &str, shine: bool, key: &str, radius: Option<f32>) -> Rectangle {
    const MS: f32 = 420.0;
    thread_local! {
        // место → (нынешний трек, прежний (обложка, семя), когда сменился) / a place → (the current track, the previous
        // (art, seed), when it changed)
        static SWIPE: std::cell::RefCell<std::collections::HashMap<String, (String, Option<(String, String)>, Option<std::time::Instant>)>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    let (prev, k) = SWIPE.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(key.to_string()).or_insert_with(|| (format!("{seed}\u{1}{art}"), None, None));
        let now = format!("{seed}\u{1}{art}");
        if e.0 != now {
            let (old_seed, old_art) = e.0.split_once('\u{1}').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
            *e = (now, Some((old_art, old_seed)), Some(std::time::Instant::now()));
        }
        match (&e.1, e.2) {
            (Some(p), Some(at)) if !crate::motion::reduced() => {
                let k = at.elapsed().as_secs_f32() * 1000.0 * crate::motion::speed() / MS;
                if k >= 1.0 {
                    e.1 = None;
                    e.2 = None;
                    (None, 1.0)
                } else {
                    (Some(p.clone()), k)
                }
            }
            _ => (None, 1.0),
        }
    });
    let face = |a: &str, s: &str, glint: bool| -> Rectangle {
        let c = flat_cover(th, d, a, s, glint);
        match radius { Some(r) => c.radius(amane::Own(r)), None => c }
    };
    let Some((pa, ps)) = prev else {
        return face(art, seed, shine);
    };
    amane::request_frame();
    let e = 1.0 - (1.0 - k).powi(3);
    let gap = d * 0.08;
    // старая уезжает и чуть гаснет, новая въезжает следом с зазором / the old one leaves and fades a little, the new one
    // follows with a gap
    Rectangle::new().width(d).height(d).clip().align_child(amane::Start, amane::Start).child(amane::Stack::new(vec![
        Box::new(Rectangle::new().width(d).height(d).translate(-(d + gap) * e, 0.0).opacity(1.0 - 0.5 * e).child(face(&pa, &ps, false)))
            as Box<dyn Widget>,
        Box::new(Rectangle::new().width(d).height(d).translate((d + gap) * (1.0 - e), 0.0).child(face(art, seed, shine))),
    ]))
}

pub(crate) fn flat_cover(th: &Theme, d: f32, art: &str, seed: &str, shine: bool) -> Rectangle {
    let p = art.strip_prefix("file://").unwrap_or(art).to_string();
    let r = Rectangle::new().width(d).height(d).radius(crate::parts::own((d * 0.07).clamp(10.0, 28.0).round())).clip();
    let pic = if !p.is_empty() && !p.starts_with("http") { Some(p) } else { crate::gencover::get(seed) };
    let Some(pic) = pic else {
        return r.fill(th.tonal()).align_child(Center, Center).child(icon("music", d * 0.3, th.accent.c()));
    };
    let r = r.fill(crate::ui::small_cover(pic, d, d));
    match glint(d) {
        Some(g) if shine => r.child(g),
        _ => r,
    }
}

// блик: широкая светлая полоса с мягкими краями проходит наискосок из угла в угол, раз в 9 с, за 1,6 с (по рисункам неко,
// 15.12); в остальное время кадров не просит
// the glint: a wide light band with soft edges crosses the cover corner to corner, every 9 s, in 1.6 s (after neko's drawings,
// 15 Dec); the rest of the time it asks for no frames
fn glint(d: f32) -> Option<Rectangle> {
    if crate::motion::reduced() || d < 160.0 {
        return None;
    }
    const PERIOD: u128 = 9000;
    const PASS: f32 = 1600.0;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() % PERIOD;
    let t = ms as f32 / PASS;
    if t >= 1.0 {
        return None;
    }
    crate::carrier::tick();
    let e = t * t * (3.0 - 2.0 * t);
    // середина полосы идёт от -0.35 до 1.35 по диагонали; полоса — 0.22, края — 0.06 / the band's middle runs from -0.35 to
    // 1.35 along the diagonal; the band is 0.22 wide with 0.06 edges
    let at = -0.35 + 1.7 * e;
    let (half, edge) = (0.11, 0.06);
    let white = |a: f32| Color::rgba(255, 255, 255, (a * 255.0) as u8);
    let peak = 0.28;
    let mut stops: Vec<(f32, Color)> = Vec::new();
    let marks = [(at - half - edge, 0.0), (at - half, peak), (at + half, peak), (at + half + edge, 0.0)];
    // значение полосы в точке x — чтобы поставить края градиента 0 и 1 точно / the band's value at x, to set the gradient's
    // ends 0 and 1 exactly
    let value = |x: f32| -> f32 {
        if x <= marks[0].0 || x >= marks[3].0 { 0.0 }
        else if x < marks[1].0 { peak * (x - marks[0].0) / edge }
        else if x <= marks[2].0 { peak }
        else { peak * (marks[3].0 - x) / edge }
    };
    let any = [0.0f32, 1.0].iter().any(|x| value(*x) > 0.0) || marks.iter().any(|(x, _)| *x > 0.0 && *x < 1.0);
    if !any {
        return None;
    }
    stops.push((0.0, white(value(0.0))));
    for (x, a) in marks {
        if x > 0.0 && x < 1.0 {
            stops.push((x, white(a)));
        }
    }
    stops.push((1.0, white(value(1.0))));
    Some(Rectangle::new().width(d).height(d).fill(Gradient::linear(135.0, stops)))
}

// MPD нет — но что-то играет через MPRIS / no MPD, but something is playing via MPRIS
fn mpris_or_down(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let media = Media::read();
    let Some(p) = media.active() else {
        drop(media);
        return mpd_down(th, hov, w, h);
    };
    let (title, artist, art, playing) = (p.title().to_string(), p.artist().to_string(), p.art_url().to_string(), p.playing());
    drop(media);
    let disc = (h - 150.0).clamp(80.0, 240.0);
    let kind = crate::carrier::kind(th);
    let face: Box<dyn Widget> = if crate::carrier::volumetric(kind) {
        let cw = crate::carrier::fit(kind, w - 64.0, disc);
        Box::new(centered(w, crate::carrier::height_for(kind, cw), crate::carrier::draw(th, kind, cw, &crate::carrier::Tape {
            art: &art, title: &title, artist: &artist, playing })))
    } else {
        Box::new(centered(w, disc, sliding_cover(th, disc, &art, &seed(&artist, &title), playing, "small", None)))
    };
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(Column::new(vec![
        face,
        Box::new(gap(1.0, 14.0)),
        Box::new(crate::ui::para_cb(if title.is_empty() { t("тишина").to_string() } else { title }, 17.0, th.text.c(), w - 32.0, 2)),
        Box::new(crate::ui::para_c(artist, 12.0, th.text_dim.c(), w - 32.0, 2)),
        Box::new(gap(1.0, 10.0)),
        Box::new(centered(w, 50.0, crate::dash::controls(th, hov, true, playing, 46.0))),
        Box::new(crate::ui::para_c(t("играет не через MPD — очередь и библиотека только у MPD"), 10.0, th.text_dim.c(), w - 32.0, 0)),
    ]))
}

// очередь колонкой справа от плеера: короткая шапка (счёт, сколько осталось, действия) и все треки плитками
// the queue as a column to the right of the player: a short header (the count, the time left, actions) and every track as tiles
fn queue_panel(th: &Theme, hov: &Hover, sz: crate::parts::Sz, w: f32, h: f32) -> Rectangle {
    let m = Mpd::read();
    let q = &m.queue;
    let pos = m.pos;
    let left: f32 = pos.map(|p| q.iter().skip(p).map(|t| parse_time(&t.time)).sum::<f32>() - m.elapsed).unwrap_or(0.0).max(0.0);
    let sub = format!("{} · {} {}", crate::l10n::count(q.len(), t("трек"), t("трека"), t("треков")), t("осталось"), mpd::fmt_time(left));
    let c = sz.ctl();
    let head = Rectangle::new().width(w).height(c + 24.0).child(Row::new(children![
        Column::new(children![
            crate::ui::heading(t("Очередь"), 24.0, th.text.c()),
            label(sub, 12.5, th.text_dim.c()),
        ]).gap(4.0),
        gap(Parent, 1.0),
        round_tonal(th, hov, "mus-save-q", "playlist_add", c, || crate::objects::save_queue(here())),
        gap(8.0, 1.0),
        round_tonal(th, hov, "mus-clear-q", "bin", c, mpd::clear_queue),
    ]).width(Parent).height(c + 24.0).align(Center));
    let n = q.len();
    let list = crate::kit::virtual_list("music-queue-side", n, row_h(), row_gap(), w, (h - c - 32.0).max(60.0), |i| {
        let tr = &q[i];
        let tr2 = tr.clone();
        Box::new(track_row(th, hov, format!("mus-qs-{i}"), w - 8.0, (i, n), &(i + 1).to_string(), &tr.title, &tr.artist, &tr.time,
            Some(i) == pos, move || mpd::play(i), move || crate::objects::queue_track(&tr2, i, here())))
    });
    drop(m);
    Rectangle::new().width(w).height(h).child(Column::new(children![head, gap(1.0, 8.0), list]).width(Parent))
}

// круглая тональная кнопка шапки (как значки разделов в настройках) / a round tonal header button (like the section icons
// in the settings)
fn round_tonal(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, d: f32, f: fn()) -> Rectangle {
    let lit = crate::motion::morph_soft(crate::ui::id(format!("{id}-lit")), hov.is(id)).clamp(0.0, 1.0);
    crate::motion::pressable(Rectangle::new().width(d).height(d).radius(Full)
        .fill(crate::parts::mix_color(th.tonal(), th.text.c(), 0.08 * lit)).cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(icon(glyph, (d * 0.42).round(), th.text.c())), id)
}

// ─── очередь / the queue ───

// place — какая по счёту из скольких (в окне строки — плитками, крайние скруглены сильнее) / place: which one of how many (in
// the window rows are tiles, the outer ones rounded more)
#[allow(clippy::too_many_arguments)]
fn track_row(th: &Theme, hov: &Hover, id: String, w: f32, place: (usize, usize), num: &str, title: &str, sub: &str, time: &str, hot: bool,
             on_click: impl Fn() + 'static, on_menu: impl Fn() + 'static) -> Rectangle {
    let id2 = id.clone();
    let h = row_h();
    let win = in_window();
    let (ft, fs) = if win.is_some() { (14.0, 11.0) } else { (13.0, 10.0) };
    let base = Rectangle::new().width(w).height(h);
    let shaped = match win {
        Some(sz) => crate::parts::tile(base, crate::parts::tile_corners(place.0, place.1, sz.tile_r()))
            // играющий — тональной подсветкой M3 (неко, 15.12: так больше нравится, чем акцентом) / the playing one with M3's
            // tonal highlight (neko, 15 Dec: likes it better than the accent)
            .fill(if hot { th.quiet() } else if hov.is(&id) { th.card_hi.c() } else { th.surface.c() }),
        None => base.radius(12.0).fill(if hot { th.tonal() } else if hov.is(&id) { th.hover() } else { Color::TRANSPARENT }),
    };
    let (title_c, num_c) = match (win, hot) {
        (Some(_), true) => (th.on_quiet(), th.on_quiet()),
        (None, true) => (th.accent.c(), th.accent.c()),
        _ => (th.text.c(), th.text_dim.c()),
    };
    let tw = w - 30.0 - 8.0 - 60.0 - 30.0;
    shaped.padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 12.0 }).cursor(Pointer)
        .on_hover(move |inside| Hover::set(&id2, inside))
        .on_click(move |b| match b {
            amane::Button::Right => on_menu(),
            _ => on_click(),
        })
        .child(Row::new(children![
            Rectangle::new().width(30.0).height(h).align_child(Center, Center)
                .child(amane::Row::new(vec![if hot { Box::new(icon("play_arrow", 11.0, num_c)) as Box<dyn Widget> } else { Box::new(label(num.to_string(), fs, num_c)) }])),
            gap(8.0, 1.0),
            Column::new(children![
                sized(tw, ft * 1.4, label(title.to_string(), ft, title_c).weight(if hot && win.is_some() { amane::Weight::Bold } else { crate::theme::base_weight() }).elide()),
                sized(tw, fs * 1.5, label(sub.to_string(), fs, if hot && win.is_some() { th.on_quiet() } else { th.text_dim.c() }).elide()),
            ]),
            gap(Parent, 1.0),
            Rectangle::new().width(52.0).height(h).align_child(amane::End, Center)
                .child(label(time.to_string(), fs, th.text_dim.c())),
        ]).align(Center))
}

thread_local! {
    // кнопка «открыть приложение» в шапке очереди — только на борде / the "open the app" button in the queue header: on the dashboard only
    static QUEUE_OPEN: std::cell::Cell<Option<fn()>> = const { std::cell::Cell::new(None) };
}

// очередь с кнопкой «открыть «Музыку»» в шапке / the queue with an "open Music" button in its header
pub fn queue_with_open(th: &Theme, hov: &Hover, w: f32, h: f32, open: fn()) -> Rectangle {
    QUEUE_OPEN.with(|o| o.set(Some(open)));
    let r = queue(th, hov, w, h);
    QUEUE_OPEN.with(|o| o.set(None));
    r
}

pub fn queue(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let m = Mpd::read();
    if !m.alive {
        drop(m);
        return mpd_down(th, hov, w, h);
    }
    // очередь не копируем: строки строятся прямо из неё и только видимые / the queue isn't copied: rows are built straight from
    // it, and only the visible ones
    let (pos, undo, empty_q) = (m.pos, m.undo.clone(), m.queue.is_empty());
    if empty_q && undo.is_none() {
        drop(m);
        return headed(th, w, h, t("Очередь"), |h| empty(th, hov, w, h, "list", crate::l10n::v("Очередь пуста", "очередь пуста. играть нечего."), t("ПКМ по папке или плейлисту → «в конец очереди»"),
            Some(("mus-all-q", t("играть всю библиотеку"), mpd::play_all))));
    }
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0.0;
    // только что убранный трек можно вернуть / a just-removed track can be brought back
    if let Some((tr, _, _)) = undo {
        col.push(Box::new(Rectangle::new().width(w).height(40.0).radius(12.0).fill(th.surface.c())
            .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 14.0 })
            .child(Row::new(children![
                sized(w - 70.0, 40.0, crate::ui::para(format!("{}«{}»", t("убран "), tr.title), 12.0, th.text_dim.c(), w - 70.0, 2)),
                gap(Parent, 1.0),
                crate::kit::icon_btn(th, hov, "mus-undo", "restart", false, mpd::undo_remove),
            ]).align(Center))));
        col.push(Box::new(gap(1.0, 8.0)));
        used += 48.0;
    }
    let q = &m.queue;
    let total: f32 = q.iter().map(|t| parse_time(&t.time)).sum();
    // шапка: название и счётчик, справа — действия значками / the header: the name and the count, actions as icons on the right
    let mut head: Vec<Box<dyn Widget>> = vec![
        Box::new(Column::new(children![
            label(t("Очередь"), 14.0, th.text.c()).weight(amane::Weight::Bold),
            label(format!("{} · {}", crate::l10n::count(q.len(), t("трек"), t("трека"), t("треков")), mpd::fmt_time(total)), 10.0, th.text_dim.c()),
        ]).gap(2.0)),
        Box::new(gap(Parent, 1.0)),
        Box::new(crate::kit::icon_btn(th, hov, "mus-save-q", "playlist_add", false, || crate::objects::save_queue(here()))),
        Box::new(gap(6.0, 1.0)),
        Box::new(crate::kit::icon_btn(th, hov, "mus-clear-q", "bin", false, mpd::clear_queue)),
    ];
    if let Some(open) = QUEUE_OPEN.with(|o| o.get()) {
        head.push(Box::new(gap(6.0, 1.0)));
        head.push(Box::new(crate::kit::icon_btn(th, hov, "mus-open-app", "open_in_full", false, open)));
    }
    if let Some(sz) = in_window() {
        // в окне — огромный заголовок страницы, счётчик под ним, действия справа / in the window: the page's huge heading, the
        // count under it, the actions on the right
        let count = format!("{} · {}", crate::l10n::count(q.len(), t("трек"), t("трека"), t("треков")), mpd::fmt_time(total));
        // действия — таблетками с подписью, а не крошечными значками в углу / the actions as captioned pills, not tiny icons in
        // a corner
        let (save, _) = crate::parts::tonal_btn(th, hov, sz, "mus-save-q", "playlist_add", t("в плейлист…"), || crate::objects::save_queue(here()));
        let (clear, _) = crate::parts::tonal_btn(th, hov, sz, "mus-clear-q", "bin", t("очистить"), mpd::clear_queue);
        let acts = Row::new(children![save, clear]).gap(8.0).align(Center);
        let (heading, hh) = crate::parts::page_heading(th, sz, w - 8.0, t("Очередь"), &count, Some(Box::new(acts)));
        col.push(Box::new(heading));
        used += hh;
    } else {
        col.push(Box::new(Row::new(head).width(w).height(36.0).align(Center)));
        used += 44.0;
    }
    col.push(Box::new(gap(1.0, 8.0)));
    let n = q.len();
    let list = crate::kit::virtual_list("music-queue", n, row_h(), row_gap(), w, (h - used).max(60.0), |i| {
        let tr = &q[i];
        let tr2 = tr.clone();
        Box::new(track_row(th, hov, format!("mus-q-{i}"), w - 8.0, (i, n), &(i + 1).to_string(), &tr.title, &tr.artist, &tr.time,
            Some(i) == pos, move || mpd::play(i), move || crate::objects::queue_track(&tr2, i, here())))
    });
    drop(m);
    col.push(Box::new(list));
    Rectangle::new().width(w).height(h).child(Column::new(col))
}

fn parse_time(s: &str) -> f32 {
    s.split(':').fold(0.0, |a, p| a * 60.0 + p.parse::<f32>().unwrap_or(0.0))
}

// ─── библиотека / the library ───

pub fn library(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let m = Mpd::read();
    if !m.alive {
        drop(m);
        return mpd_down(th, hov, w, h);
    }
    let path = m.path.clone();
    let q = TextInput::text(LIB_SEARCH);
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0.0;
    if let Some(sz) = in_window() {
        let (heading, hh) = crate::parts::page_heading(th, sz, w, t("Библиотека"), "", None);
        col.push(Box::new(heading));
        used += hh;
    }
    let field = if let Some(sz) = in_window() {
        Rectangle::new().width(w - 8.0).height(sz.ctl()).child(crate::parts::search(th, sz, LIB_SEARCH, t("найти трек, исполнителя, альбом…"), Some(|s| mpd::search(&s))))
    } else { Rectangle::new().width(w).height(40.0).radius(Full).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            icon("search", 12.0, th.text_dim.c()),
            gap(10.0, 1.0),
            TextInput::new(LIB_SEARCH).size(crate::ui::fs(13.0)).color(th.text.c()).placeholder(t("найти трек, исполнителя, альбом…"))
                .on_change(|s| mpd::search(&s)),
        ]).align(Center).width(Parent)) };
    let field_h = in_window().map(|sz| sz.ctl()).unwrap_or(40.0);
    col.push(Box::new(field));
    col.push(Box::new(gap(1.0, 10.0)));
    used += field_h + 10.0;
    if !q.trim().is_empty() {
        let found = &m.found;
        if found.is_empty() {
            col.push(Box::new(centered(w, 60.0, crate::ui::para_c(crate::l10n::v("ничего не нашлось", "ничего не найдено. ты уверен{а}, что оно было?"), 12.0, th.text_dim.c(), w - 32.0, 0))));
        } else {
            let n = found.len();
            col.push(Box::new(crate::kit::virtual_list("music-found", n, row_h(), row_gap(), w, (h - used).max(60.0), |i| {
                let tr = &found[i];
                let f1 = tr.file.clone();
                let tr2 = tr.clone();
                Box::new(track_row(th, hov, format!("mus-f-{i}"), w - 8.0, (i, n), "♪", &tr.title, &tr.artist, &tr.time, false,
                    move || mpd::play_in_folder(&f1), move || crate::objects::library_file(&tr2.file, &tr2.title, here())))
            })));
        }
        drop(m);
        return Rectangle::new().width(w).height(h).child(Column::new(col));
    }
    // хлебные крошки: Музыка › папка › папка / breadcrumbs: Music › folder › folder
    let mut crumbs: Vec<Box<dyn Widget>> = Vec::new();
    let mut acc = String::new();
    let parts: Vec<String> = std::iter::once(String::new()).chain(path.split('/').filter(|s| !s.is_empty()).map(String::from)).collect();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            acc = if acc.is_empty() { p.clone() } else { format!("{acc}/{p}") };
            crumbs.push(Box::new(icon("chevron_right", 9.0, th.text_dim.c())));
        }
        let target = acc.clone();
        let id = crate::ui::id(format!("mus-crumb-{i}"));
        let text = if i == 0 { t("Музыка").to_string() } else { p.clone() };
        let last = i + 1 == parts.len();
        crumbs.push(Box::new(Rectangle::new().width(text_width(&text, 12.0) + 16.0).height(28.0).radius(8.0)
            .fill(if hov.is(id) { th.hover() } else { Color::TRANSPARENT })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| mpd::browse(&target))
            .child(label(text, 12.0, if last { th.text.c() } else { th.accent.c() }))));
    }
    col.push(Box::new(Row::new(crumbs).gap(4.0).align(Center).height(30.0)));
    col.push(Box::new(gap(1.0, 6.0)));
    used += 36.0;
    let entries = &m.entries;
    if entries.is_empty() {
        col.push(Box::new(centered(w, 80.0, crate::ui::para_c(crate::l10n::v("пусто — проверь папку музыки в mpd.conf или обнови библиотеку (ПКМ по папке)", "тут ничего нет. проверь music_directory в mpd.conf или обнови библиотеку (ПКМ по папке)."), 12.0, th.text_dim.c(), w - 32.0, 0))));
    } else {
        let n = entries.len();
        let eh = if in_window().is_some() { row_h() } else { 40.0 };
        col.push(Box::new(crate::kit::virtual_list("music-lib", n, eh, row_gap(), w, (h - used).max(60.0), |i| -> Box<dyn Widget> {
            let e = &entries[i];
            let id = format!("mus-e-{i}");
            let id2 = id.clone();
            let e2 = e.clone();
            let e3 = e.clone();
            let base = Rectangle::new().width(w - 8.0).height(eh);
            let shaped = match in_window() {
                Some(sz) => crate::parts::tile(base, crate::parts::tile_corners(i, n, sz.tile_r()))
                    .fill(if hov.is(&id) { th.card_hi.c() } else { th.surface.c() }),
                None => base.radius(12.0).fill(if hov.is(&id) { th.hover() } else { Color::TRANSPARENT }),
            };
            Box::new(shaped
                .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).cursor(Pointer)
                .on_hover(move |inside| Hover::set(&id2, inside))
                .on_click(move |b| match b {
                    amane::Button::Right => if e2.dir { crate::objects::library_dir(&e2.file, here()) } else { crate::objects::library_file(&e2.file, &e2.name, here()) },
                    _ => if e3.dir { mpd::browse(&e3.file) } else { mpd::play_in_folder(&e3.file) },
                })
                .child(Row::new(children![
                    Rectangle::new().width(22.0).height(eh).align_child(Center, Center).child(icon(if e.dir { "folder" } else { "music" }, 12.0, th.accent.c())),
                    gap(10.0, 1.0),
                    sized(w - 80.0, eh, label(e.name.clone(), if in_window().is_some() { 14.0 } else { 13.0 }, th.text.c()).elide()),
                ]).align(Center)))
        })));
    }
    drop(m);
    Rectangle::new().width(w).height(h).child(Column::new(col))
}

// ─── плейлисты / playlists ───

pub fn lists(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let m = Mpd::read();
    if !m.alive {
        drop(m);
        return mpd_down(th, hov, w, h);
    }
    let (lists, open, tracks) = (m.playlists.clone(), m.open_list.clone(), m.list_tracks.clone());
    drop(m);
    if !open.is_empty() {
        // открытый плейлист: шапка и треки / an open playlist: a header and the tracks
        let pl = lists.iter().find(|p| p.name == open).cloned().unwrap_or_default();
        let (n1, n2, n3) = (open.clone(), open.clone(), open.clone());
        let head = Row::new(children![
            crate::kit::round_btn(th, hov, "mus-pl-back", "chevron_left", false, || mpd::show_list("")),
            gap(12.0, 1.0),
            Rectangle::new().width(56.0).height(56.0).radius(14.0).clip().fill(th.surface.c()).align_child(Center, Center)
                .child(Row::new(vec![if pl.cover.is_empty() { Box::new(icon("star", 18.0, th.accent.c())) as Box<dyn Widget> } else { Box::new(Rectangle::new().width(56.0).height(56.0).fill(crate::ui::small_cover(pl.cover.clone(), 56.0, 56.0))) }])),
            gap(12.0, 1.0),
            Column::new(children![
                sized(w - 360.0, 22.0, label(open.clone(), 16.0, th.text.c()).weight(amane::Weight::Bold).elide()),
                sized(w - 360.0, 16.0, label(if pl.desc.is_empty() { crate::l10n::count(tracks.len(), t("трек"), t("трека"), t("треков")) } else { pl.desc.clone() }, 11.0, th.text_dim.c()).elide()),
            ]),
            gap(Parent, 1.0),
            crate::kit::text_btn(th, hov, "mus-pl-play", "play_arrow", t("играть"), true, move || mpd::play_list(&n1)),
            gap(6.0, 1.0),
            crate::kit::text_btn(th, hov, "mus-pl-shuf", "shuffle", t("вперемешку"), false, move || mpd::shuffle_list(&n2)),
        ]).width(w).height(60.0).align(Center);
        let n = tracks.len();
        let rows: Vec<Box<dyn Widget>> = tracks.iter().enumerate().map(|(i, f)| -> Box<dyn Widget> {
            let name = f.rsplit('/').next().unwrap_or(f).to_string();
            let dir = f.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
            let (f1, f2, nm, list) = (f.clone(), f.clone(), name.clone(), n3.clone());
            Box::new(track_row(th, hov, format!("mus-plt-{i}"), w - 8.0, (i, n), &(i + 1).to_string(), &name, &dir, "", false,
                move || mpd::play_now(&f1), move || crate::objects::list_track(&list, i, &f2, &nm, here())))
        }).collect();
        return Rectangle::new().width(w).height(h).child(Column::new(children![
            head,
            gap(1.0, 10.0),
            ScrollArea::new("music-pl", Column::new(rows).gap(row_gap()).width(Parent)).width(w).height(h - 70.0),
        ]));
    }
    if lists.is_empty() {
        return headed(th, w, h, t("Плейлисты"), |h| empty(th, hov, w, h, "star", crate::l10n::v("Плейлистов нет", "плейлистов нет. собери первый."), t("«Очередь» → «в плейлист…» или ПКМ по треку → «в плейлист ▸»"), None));
    }
    // сетка карточек; в окне — огромный заголовок над ней / a grid of cards; in the window a huge heading above it
    let mut top: Vec<Box<dyn Widget>> = Vec::new();
    let mut top_h = 0.0;
    if let Some(sz) = in_window() {
        let (heading, hh) = crate::parts::page_heading(th, sz, w, t("Плейлисты"), &crate::l10n::count(lists.len(), t("плейлист"), t("плейлиста"), t("плейлистов")), None);
        top.push(Box::new(heading));
        top_h = hh;
    }
    let cw = 150.0;
    let per = ((w + 12.0) / (cw + 12.0)).floor().max(1.0) as usize;
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    for chunk in lists.chunks(per) {
        let cards: Vec<Box<dyn Widget>> = chunk.iter().map(|p| -> Box<dyn Widget> {
            let id = crate::ui::id(format!("mus-pl-{}", p.name));
            let (n1, p2) = (p.name.clone(), p.clone());
            let cover: Box<dyn Widget> = if p.cover.is_empty() {
                Box::new(Rectangle::new().width(cw).height(cw).radius(18.0).fill(th.tonal()).align_child(Center, Center).child(icon("star", 30.0, th.accent.c())))
            } else {
                Box::new(Rectangle::new().width(cw).height(cw).radius(18.0).clip().fill(crate::ui::small_cover(p.cover.clone(), cw, cw)))
            };
            Box::new(Rectangle::new().width(cw).height(cw + 46.0).radius(18.0)
                .fill(if hov.is(id) { th.hover() } else { Color::TRANSPARENT }).cursor(Pointer)
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |b| match b {
                    amane::Button::Right => crate::objects::playlist(&p2.name, here()),
                    _ => mpd::show_list(&n1),
                })
                .child(Column::new(vec![
                    cover,
                    Box::new(gap(1.0, 6.0)),
                    Box::new(sized(cw, 18.0, label(p.name.clone(), 13.0, th.text.c()).elide())),
                    Box::new(sized(cw, 16.0, label(crate::l10n::count(p.count, t("трек"), t("трека"), t("треков")), 10.0, th.text_dim.c()))),
                ])))
        }).collect();
        rows.push(Box::new(Row::new(cards).gap(12.0)));
    }
    top.push(Box::new(ScrollArea::new("music-lists", Column::new(rows).gap(12.0).width(Parent)).width(w).height(h - top_h)));
    Rectangle::new().width(w).height(h).child(Column::new(top))
}

pub fn page(th: &Theme, hov: &Hover, p: Page, w: f32, h: f32) -> Rectangle {
    // ушли со страницы плеера — забываем раскладку: вернёмся после ресайза, и части встанут сразу, без полёта из старых мест
    // left the player page: forget the layout, so after a resize the parts settle at once instead of flying from stale spots
    if p != Page::Now {
        MORPH.with(|m| {
            let mut m = m.borrow_mut();
            m.tall = None;
            m.started = None;
        });
    }
    match p {
        Page::Now => now_playing(th, hov, w, h),
        Page::Queue => queue(th, hov, w, h),
        Page::Library => library(th, hov, w, h),
        Page::Lists => lists(th, hov, w, h),
        Page::Sound => {
            let file = Mpd::read().cur.file.clone();
            crate::musicfx::page(th, hov, in_window().unwrap_or(crate::parts::Sz::of(h)), w, h, &file)
        }
    }
}

// ─── окно / the window ───

fn on_key(k: Key) {
    let cur = crate::state::Ui::read().music_page;
    match k {
        Key::Escape => close_window(ID),
        Key::Up => set_page(cur.saturating_sub(1)),
        Key::Down => set_page(cur + 1),
        Key::Space => mpd::toggle(),
        Key::Left => mpd::seek_rel(-5),
        Key::Right => mpd::seek_rel(5),
        Key::Character(c) => match c {
            '1'..='4' => set_page(c as usize - '1' as usize),
            'a' | 'ф' => mpd::prev(),
            'd' | 'в' => mpd::next(),
            _ => {}
        },
        _ => {}
    }
}

fn view() -> Window {
    // размер интерфейса — как в настройках: строим в логическом размере, рисуем увеличенным (неко, 15.11: музыка его не
    // слушалась) / the interface size as in the settings: lay out at the logical size, draw enlarged (neko, 15 Nov: the music
    // ignored it)
    let zk = crate::ui::zoom_k();
    let (ww, wh) = crate::ui::window_size_or((900.0, 600.0));
    let (w, h) = (ww / zk, wh / zk);
    WIN.with(|c| c.set((w, h)));
    // полноценный менеджер — «квадратное» семейство, как настройки / a full manager: the "square" family, like the settings
    amane::set_radius_family(Some(crate::parts::family_radius(crate::parts::Sz::of(h))));
    let th = Theme::read();
    let hov = Hover::read();
    let cur = crate::state::Ui::read().music_page.min(PAGES.len() - 1);
    // по тому же макету, что и настройки (parts): колонка своей зоной, заголовок плашкой, крупные плитки страниц, внизу —
    // что играет; узкое окно — плитки значками / after the same mockup as the settings (parts): the column as its own zone, the
    // heading as a pill, big page tiles, what's playing at the bottom; a narrow window: tiles as icons
    let sz = crate::parts::Sz::of(h);
    let rail = w < 640.0;
    let side_w = if rail { 76.0 } else { sz.side_w(w).min(300.0) };
    let pad = sz.pad();
    let inner_w = side_w - 2.0 * if rail { 12.0 } else { pad };

    let mut top: Vec<Box<dyn Widget>> = Vec::new();
    if !rail {
        top.push(Box::new(crate::parts::heading_pill(&th, sz, t("Музыка"))));
        top.push(Box::new(gap(1.0, pad * 1.5)));
    }
    let navs: Vec<Box<dyn Widget>> = PAGES.iter().enumerate().map(|(i, p)| {
        let id = crate::ui::id(format!("mus-tab-{i}"));
        Box::new(crate::parts::nav(&th, &hov, sz, id, p.glyph(), p.title(), i == cur, rail, move || set_page(i))) as Box<dyn Widget>
    }).collect();
    top.push(Box::new(Column::new(navs).gap(sz.item_gap()).width(Parent)));
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Column::new(top).width(Parent))];
    // низ колонки: подсказка клавиш (плавает, закрывается крестиком), над ней — что играет сейчас
    // the column's bottom: the key hint (floating, closed with the cross), above it what's playing now
    let inner_h = h - 2.0 * if rail { 12.0 } else { pad };
    let mut bottom = inner_h;
    const KEYS_HINT: &str = "music-keys";
    let hint_text = t("Пробел — пауза · A/D — трек · ←/→ — перемотка");
    if !rail && crate::parts::hint_shown(KEYS_HINT) {
        let hh = crate::parts::hint_height(hint_text, inner_w);
        bottom -= hh;
        layers.push(Box::new(Rectangle::new().width(inner_w).height(hh).translate(0.0, bottom)
            .child(crate::parts::floating_hint(&th, &hov, KEYS_HINT, hint_text, inner_w))));
        bottom -= sz.item_gap();
    }
    let m = Mpd::read();
    let (title, artist, playing, alive, art) = (m.cur.title.clone(), m.cur.artist.clone(), m.playing, m.alive && !rail, m.art.clone());
    drop(m);
    if alive && !title.is_empty() && cur != 0 {
        let mh = (sz.item() * 1.3).round();
        bottom -= mh;
        // обложка слева, щелчок по карточке — на «Сейчас играет» / the cover on the left, a click on the card goes to "Now playing"
        let cd = (mh - 16.0).round();
        let art = if art.is_empty() { crate::gencover::get(&seed(&artist, &title)).unwrap_or_default() } else { art };
        let cover: Box<dyn Widget> = if !art.is_empty() && Image::loaded(&art) {
            Box::new(Rectangle::new().width(cd).height(cd).radius(crate::parts::own((cd * 0.28).round())).fill(Image::cover(art).thumbnail(96, 96)))
        } else {
            Box::new(Rectangle::new().width(cd).height(cd).radius(Full).fill(th.tonal()).align_child(Center, Center).child(icon("music", cd * 0.42, th.text_dim.c())))
        };
        let tw = inner_w - 8.0 - cd - 10.0 - mh * 0.7 - 8.0 - (mh * 0.15).round();
        layers.push(Box::new(Rectangle::new().width(inner_w).height(mh).translate(0.0, bottom)
            .radius(sz.tile_r()).fill(th.frame_hi.c()).cursor(Pointer).on_click(|_| set_page(0))
            .padding(Padding { top: 0.0, right: (mh * 0.15).round(), bottom: 0.0, left: 8.0 })
            .child(Row::new(children![
                cover,
                gap(10.0, 1.0),
                Column::new(children![
                    sized(tw, 20.0, label(title, 13.0, th.text.c()).elide()),
                    sized(tw, 16.0, label(artist, 11.0, th.text_dim.c()).elide()),
                ]),
                gap(Parent, 1.0),
                round(&th, &hov, "mus-mini-play", if playing { "pause" } else { "play_arrow" }, (mh * 0.7).round(), true, false, mpd::toggle),
            ]).align(Center).width(Parent))));
    }
    let sidebar = crate::parts::zone(&th, sz, side_w, h, rail, amane::Stack::new(layers));

    let (cl, cr) = sz.margins();
    let top_pad = sz.top();
    let cw = w - side_w - cl - cr;
    let ch = h - top_pad - pad;
    IN_WINDOW.with(|c| c.set(Some(sz)));
    PAGE_ROOM.with(|c| c.set((cl, top_pad, cr, pad)));
    let body = page(&th, &hov, PAGES[cur], cw, ch);
    IN_WINDOW.with(|c| c.set(None));
    let content = Rectangle::new().width(w - side_w).height(h).padding(Padding { top: top_pad, right: cr, bottom: pad, left: cl })
        .on_move(move |p| {
            PTR.with(|c| c.set((p.x + side_w, p.y)));
            set_anchor(anchor);
        })
        .child(body);
    drop(hov);
    Window::new()
        .title(t("Музыка"))
        .app_id(ID)
        .size(900.0, 600.0)
        .on_key(on_key)
        .child(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c())
            .child(crate::ui::zoomed(w, h, zk, Row::new(children![sidebar, content]))))
}
