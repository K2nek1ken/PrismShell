// части окон-приложений по макету неко (docs/dev/DESIGN.md, раздел 0): «приблизительный вид интерфейса, который я хочу видеть… речь
// про размеры и общий стиль», и «продолжаем делать весь шелл в этом стиле». Здесь — общее для настроек, «Музыки» и
// следующих окон: колонка разделов своей зоной, заголовок плашкой, крупные плитки разделов, огромный заголовок страницы,
// строки плитками (сгруппированные списки Material 3 Expressive), переключатель Material 3, связанные группы кнопок для
// одного действия («− число +», «выше/ниже» — как кнопки плеера) и плавающая подсказка с крестиком. Размеры — от высоты
// окна (Sz), скругления — обычные числа, поэтому слушаются «Равного скругления».
// parts of the app windows after neko's mockup (docs/dev/DESIGN.md, section 0): "a rough look of the interface I want to see… it's about
// the sizes and the general style", and "we keep making the whole shell in this style". Here is what the settings, "Music"
// and the next windows share: the sections column as its own zone, the heading as a pill, big section tiles, a huge page
// heading, rows as tiles (Material 3 Expressive grouped lists), the Material 3 switch, connected button groups for one action
// ("− number +", "up/down", like the player's buttons) and a floating hint with a close button. Sizes follow the window
// height (Sz); roundings are plain numbers, so they obey "equal rounding".

use amane::{Center, Color, Column, Padding, Parent, Pointer, Rectangle, Row, Shadow, TextInput, Widget, children};
use serde_json::json;

use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

// ─── размеры / sizes ───

// масштаб окна: 640 px высоты — 1 / the window's scale: 640 px of height is 1
#[derive(Clone, Copy)]
pub struct Sz {
    pub s: f32,
    // плотность содержимого: множитель для управления и текста строк (настройки справа — 0.86: неко: «выглядит слишком
    // массивно, будто поставил размер интерфейса на 150%»); у заголовков и боковой панели — 1
    // content density: a multiplier for controls and row text (the settings' right side is 0.86; neko: "looks too massive, as
    // if the interface size were set to 150%"); headings and the sidebar keep 1
    pub k: f32,
}

impl Sz {
    // масштаб — от экрана, а не от окна (неко: «для разных окон использовать одинаковый масштаб — на 1/2 и 1/4 текст, кнопки и
    // другие элементы одного масштаба»): раньше окно в четверть экрана получало всё мельче, чем окно в половину. Теперь размер
    // окна решает только раскладку, а крупность — высота экрана (за вычетом панели) и общий «Размер интерфейса» (ui::zoomed)
    // the scale comes from the screen, not the window (neko: "use the same scale for different windows: at 1/2 and 1/4 the
    // text, buttons and other elements at one scale"): a quarter-screen window used to get everything smaller than a half-screen
    // one. Now the window's size only decides the layout, and the size of things comes from the screen height (minus the bar)
    // and the overall "Interface size" (ui::zoomed)
    pub fn of(_h: f32) -> Sz {
        let sh = crate::ui::screen().1;
        Sz { s: (sh * 0.94 / 640.0).clamp(0.85, 1.6), k: 1.0 }
    }
    // высота элементов управления / the controls' height
    pub fn ctl(self) -> f32 {
        ((36.0 * self.s).clamp(34.0, 48.0) * self.k).round()
    }
    pub fn pad(self) -> f32 {
        (16.0 * self.s).clamp(14.0, 22.0).round()
    }
    pub fn pill(self) -> f32 {
        (52.0 * self.s).clamp(46.0, 64.0).round()
    }
    pub fn item(self) -> f32 {
        (46.0 * self.s).clamp(42.0, 60.0).round()
    }
    pub fn item_gap(self) -> f32 {
        (8.0 * self.s).clamp(6.0, 12.0).round()
    }
    pub fn zone_r(self) -> f32 {
        (36.0 * self.s).clamp(28.0, 52.0).round()
    }
    pub fn heading(self) -> f32 {
        (48.0 * self.s).clamp(30.0, 64.0).round()
    }
    pub fn sub(self) -> f32 {
        (13.0 * self.s).clamp(12.0, 16.0) * self.k
    }
    pub fn title(self) -> f32 {
        (15.0 * self.s).clamp(14.0, 18.0) * self.k
    }
    pub fn hint(self) -> f32 {
        ((12.0 * self.s).clamp(12.0, 14.0) * self.k).max(10.5)
    }
    pub fn tile_r(self) -> f32 {
        (18.0 * self.s).clamp(16.0, 24.0)
    }
    pub fn side_w(self, w: f32) -> f32 {
        (w * 0.27).clamp(230.0, 340.0).round()
    }
    // поля страницы слева и справа / the page's margins on the left and right
    pub fn margins(self) -> (f32, f32) {
        ((36.0 * self.s).clamp(28.0, 52.0).round(), (24.0 * self.s).clamp(18.0, 36.0).round())
    }
    pub fn top(self) -> f32 {
        (28.0 * self.s).clamp(22.0, 40.0).round()
    }
}

// плитки строк: внутреннее скругление и зазор / the row tiles: the inner rounding and the gap
pub const TILE_R_IN: f32 = 6.0;
pub const TILE_GAP: f32 = 3.0;

// скругления плитки i из n: крайние — сильнее (верх, низ) / the roundings of tile i of n: the outer ones more (top, bottom)
pub fn tile_corners(i: usize, n: usize, outer: f32) -> (f32, f32) {
    (if i == 0 { outer } else { TILE_R_IN }, if i + 1 == n { outer } else { TILE_R_IN })
}

pub fn tile(r: Rectangle, (top, bottom): (f32, f32)) -> Rectangle {
    let c = |v: f32| -> amane::Radius { if v <= TILE_R_IN { joint(v).into() } else { v.into() } };
    r.radius_top_left(c(top)).radius_top_right(c(top)).radius_bottom_left(c(bottom)).radius_bottom_right(c(bottom))
}

// стык внутри группы (между плитками, между кнопками одного действия): маленькое скругление — своё, его «равное скругление» не
// раздувает (иначе группа разваливается на отдельные кнопки), но и больше равного оно не бывает: при 0 все углы прямые
// a joint inside a group (between tiles, between the buttons of one action): a small rounding of its own, which "equal rounding"
// doesn't inflate (or the group falls apart into separate buttons), yet never bigger than the equal one: at 0 every corner is square
pub fn joint(px: f32) -> amane::Own {
    amane::Own(amane::radius_equal().map_or(px, |r| px.min(r)))
}

// группа строк плитками; плитка под курсором светлеет — плавно (неко, 14.12: «настройки почти не реагируют на курсор») / the same, but
// the tile under the cursor lightens, smoothly (neko, 14 Dec: "the settings barely react to the cursor")
pub fn tiles_lit(th: &Theme, hov: &Hover, sz: Sz, w: f32, rows: Vec<(Box<dyn Widget>, f32)>, ids: &[&'static str]) -> Column {
    let n = rows.len();
    let col: Vec<Box<dyn Widget>> = rows.into_iter().enumerate()
        .map(|(i, (wd, h))| {
            let id = ids.get(i).copied();
            let k = id.map_or(0.0, |id| crate::motion::morph_soft(crate::ui::id(format!("{id}-lit")), hov.is(id)).clamp(0.0, 1.0));
            let fill = if k > 0.001 { mix_color(th.surface.c(), th.text.c(), 0.08 * k) } else { th.surface.c() };
            let mut r = tile(Rectangle::new().width(w).height(h).fill(fill), tile_corners(i, n, sz.tile_r()));
            if let Some(id) = id {
                r = r.on_hover(move |inside| Hover::set(id, inside));
            }
            Box::new(r.child(wd)) as Box<dyn Widget>
        })
        .collect();
    Column::new(col).gap(TILE_GAP)
}

// ─── колонка разделов / the sections column ───

// своя зона, скруглённая справа / its own zone, rounded on the right
pub fn zone(th: &Theme, sz: Sz, w: f32, h: f32, rail: bool, child: impl Widget + 'static) -> Rectangle {
    let r = sz.zone_r();
    Rectangle::new().width(w).height(h).padding(if rail { 12.0 } else { sz.pad() }).fill(th.surface.c())
        .radius_top_right(r).radius_bottom_right(r)
        .child(child)
}

// заголовок окна плашкой — приглушённым тоном, не режет глаз / the window's heading as a pill, in a quiet tone that doesn't
// sting the eyes
// с 15.12 — просто крупный заголовок слева, как «Доброй ночи» в настройках: плашка была ещё одним языком (канон, docs/dev/DESIGN.md)
// since 15 Dec just a big heading on the left, like the settings' greeting: the pill was one more language (the canon)
pub fn heading_pill(th: &Theme, sz: Sz, text: &str) -> Rectangle {
    let h = sz.pill();
    let gs = (21.0 * sz.s).clamp(19.0, 28.0).round();
    Rectangle::new().width(Parent).height(h).align_child(amane::Start, Center)
        .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 4.0 })
        .child(crate::ui::heading(text, gs, th.text.c()).elide())
}

// поле поиска таблеткой / a search field as a pill
pub fn search(th: &Theme, sz: Sz, id: &'static str, placeholder: &str, on_change: Option<fn(String)>) -> Rectangle {
    search_ex(th, sz, id, placeholder, on_change, false)
}

// то же; take_focus — забрать ввод с клавиатуры в этом кадре (набор без клика по полю) / the same; take_focus takes the keyboard
// in this frame (typing without clicking the field)
pub fn search_ex(th: &Theme, sz: Sz, id: &'static str, placeholder: &str, on_change: Option<fn(String)>, take_focus: bool) -> Rectangle {
    let c = sz.ctl();
    let mut input = TextInput::new(id).size(crate::ui::fs(13.0)).color(th.text.c()).placeholder(placeholder.to_string());
    if take_focus {
        input = input.focused();
    }
    if let Some(f) = on_change {
        input = input.on_change(move |s| f(s));
    }
    Rectangle::new().width(Parent).height(c).radius(c / 2.0).fill(th.frame_hi.c())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            icon("search", c * 0.34, th.text_dim.c()),
            gap(10.0, 1.0),
            input,
        ]).align(Center).width(Parent))
}

// плитка раздела: выбранная — акцентом, остальные — темнее зоны; в узком окне — только значок
// a section tile: the chosen one in the accent, the rest darker than the zone; in a narrow window just the icon
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn nav(th: &Theme, hov: &Hover, sz: Sz, id: &'static str, glyph: &str, title: &str, on: bool, rail: bool, f: impl Fn() + 'static) -> Rectangle {
    let h = if rail { (sz.ctl() + 10.0).round() } else { sz.item() };
    nav_h(th, hov, sz, h, id, glyph, title, on, rail, None, f)
}

// то же, но значок выбранной плитки стоит на фигуре (своей у каждой области, forms.rs) и она крутится, как всё активное
// the same, but the chosen tile's icon sits on a shape (each area its own, forms.rs) that spins like everything active
#[allow(clippy::too_many_arguments)]
pub fn nav_shaped(th: &Theme, hov: &Hover, sz: Sz, id: &'static str, glyph: &str, title: &str, on: bool, rail: bool,
                  shape: crate::shapes::M3, f: impl Fn() + 'static) -> Rectangle {
    let h = if rail { (sz.ctl() + 10.0).round() } else { sz.item() };
    nav_h(th, hov, sz, h, id, glyph, title, on, rail, Some(shape), f)
}

// то же с заданной высотой — где плиток много, а места мало (категории меню приложений) / the same at a given height, where tiles
// are many and room is short (the app menu's categories)
#[allow(clippy::too_many_arguments)]
pub fn nav_h(th: &Theme, hov: &Hover, sz: Sz, h: f32, id: &'static str, glyph: &str, title: &str, on: bool, rail: bool,
             shape: Option<crate::shapes::M3>, f: impl Fn() + 'static) -> Rectangle {
    let fill = if on { th.accent.c() } else if hov.is(id) { th.card_hi.c() } else { th.frame_hi.c() };
    let (ink, glyph_ink) = if on { (th.on_accent.c(), th.on_accent.c()) } else { (th.text.c(), th.accent.c()) };
    let tile = Rectangle::new().width(Parent).height(h).radius(sz.tile_r().min((h * 0.36).round())).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f());
    // выбранная — значок светится на фигуре цвета текста акцента, сам значок — акцентом / the chosen one: the icon glows on a
    // shape in the accent's ink, the icon itself in the accent
    let pic = |gs: f32| -> Box<dyn Widget> {
        match shape.filter(|_| on) {
            Some(sh) => {
                let d = (gs * 1.9).round();
                Box::new(Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
                    Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
                        crate::shapes::path(sh, d / 2.0, d / 2.0, d / 2.0, crate::kit::spin(th)), th.on_accent.c())) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, gs, th.accent.c()))),
                ])))
            }
            // как плитки разделов настроек: значок в круге (канон, 15.12) / like the settings' section tiles: the icon in a
            // circle (the canon, 15 Dec)
            None if !rail => {
                let d = (gs * 1.9).round();
                Box::new(Rectangle::new().width(d).height(d).radius(amane::Round)
                    .fill(if on { th.on_accent.a(0.22) } else { th.tonal() }).align_child(Center, Center)
                    .child(icon(glyph, gs, glyph_ink)))
            }
            None => Box::new(icon(glyph, gs, glyph_ink)),
        }
    };
    if rail {
        return tile.align_child(Center, Center).child(Row::new(vec![pic(h * 0.36)]));
    }
    let gs = (h * 0.34).max(12.0);
    // с фигурой значок шире — отступ слева меньше, чтобы подписи не прыгали / with a shape the icon is wider, so the left inset
    // shrinks and the captions don't jump
    // значок теперь всегда в круге или фигуре одной ширины — отступы постоянные / the icon is always in a circle or a shape of one
    // width now, so the insets are constant
    let left = ((h - gs * 1.9) / 2.0).clamp(6.0, 14.0).round();
    let gapw = (h * 0.26).clamp(8.0, 12.0).round();
    tile.padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: left.max(2.0) }).align_child(amane::Start, Center)
        .child(Row::new(children![
            pic(gs),
            gap(gapw.max(2.0), 1.0),
            label(title.to_string(), (14.0 * sz.s).clamp(13.0, 17.0), ink).weight(amane::Weight::Bold).elide(),
        ]).align(Center))
}

// ─── страница / the page ───

// огромный заголовок страницы, под ним — тихая подпись; справа — свои действия / the page's huge heading with a quiet caption
// under it; its own actions on the right
pub fn page_heading(th: &Theme, sz: Sz, w: f32, title: &str, sub: &str, right: Option<Box<dyn Widget>>) -> (Rectangle, f32) {
    let (hs, ss) = (sz.heading(), sz.sub());
    let h = hs * 1.25 + if sub.is_empty() { 0.0 } else { ss * 1.4 + 6.0 } + 10.0;
    let mut words: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::heading(title, hs, th.text.c()))];
    if !sub.is_empty() {
        words.push(Box::new(label(sub.to_string(), ss, th.text_dim.c())));
    }
    let mut row: Vec<Box<dyn Widget>> = vec![Box::new(Column::new(words).gap(6.0)), Box::new(gap(Parent, 1.0))];
    if let Some(r) = right {
        row.push(r);
    }
    (Rectangle::new().width(w).height(h).child(Row::new(row).width(Parent).align(Center)), h)
}

// ─── элементы управления / controls ───

// масштаб переключателя-фигуры в настройках: 0.78 от 52×32 (неко: «слишком большие») / the settings shape switch's scale:
// 0.78 of 52×32 (neko: "too big")
pub fn switch_k(sz: Sz) -> f32 {
    sz.s.clamp(1.0, 1.25) * 0.78
}

pub fn switch(th: &Theme, sz: Sz, id: &'static str, on: bool) -> Rectangle {
    family_switch(th, id, on, switch_k(sz))
}

// радиус «квадратного» семейства — настройки и полноценные менеджеры (неко, 13.11: «это тоже визуальный язык, он говорит
// "это отдельная часть системы"»; мини-менеджеры, меню и борд — другая, круглая семья). Вид окна ставит его amane::set_radius_family
// the radius of the "square" family: the settings and the full managers (neko, 13 Nov: "that's visual language too, it says
// 'this is a separate part of the system'"; the mini-managers, the menu and the board are the other, round family). The window's
// view sets it with amane::set_radius_family
// «собственное» скругление (таблетки менеджеров, кнопка-FAB): в окне «квадратной» семьи оно ужимается до её радиуса, в
// остальных — как есть. Одно место, чтобы общие части мини-менеджеров в полноценном окне говорили на его диалекте
// an "own" rounding (the managers' pills, the FAB): in a "square" family window it shrinks to that family's radius, elsewhere it
// stays as is. One place, so the mini-managers' shared parts speak the full window's dialect when they're inside one
pub fn own(r: f32) -> amane::Own {
    amane::Own(amane::radius_family().map_or(r, |f| r.min(f)))
}

pub fn family_radius(sz: Sz) -> f32 {
    let own = (10.0 * sz.s.clamp(0.8, 1.4)).round();
    // prismshell (patch 63): со скруглением окон меньше семейного (набор «минимализм» — 6) семья не круглее окон
    // prismshell (patch 63): with the windows' rounding below the family's (the "minimalism" preset: 6) the family is no rounder than the windows
    amane::radius_equal().map_or(own, |equal| own.min(equal.max(0.0).round()))
}

// переключатель «квадратного» семейства (рисунок неко, 13.11): дорожка — скруглённый прямоугольник семьи, на ней печенька-4.
// Выключен — приглушённая, лепестками по углам, слева; включили — едет вправо, поворачивается на 45° и встаёт на угол
// четырёхконечной звездой, светлея акцентом и чуть подрастая. Пружина немного перекручивает поворот
// the "square" family's switch (neko's drawing, 13 Nov): the track is the family's rounded rectangle with a 4-cookie on it. Off,
// muted, lobes to the corners, on the left; switched on, it rides right, turns by 45° and stands on its corner as a four-pointed
// star, lighting up in the accent and growing a little. The spring overturns the turn a bit
pub fn family_switch(th: &Theme, id: &'static str, on: bool, m: f32) -> Rectangle {
    use crate::shapes::M3;
    static DEMO: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let k = DEMO.get_or_init(|| std::env::var("PRISM_DEMO_SWITCH").ok().and_then(|v| v.parse().ok()))
        .unwrap_or_else(|| crate::motion::morph(id, on));
    // пропорции с рисунка: дорожка 1.86 : 1, фигура до кончиков — 0.40…0.43 высоты, центры — на 0.24 и 0.71 ширины
    // the proportions from the drawing: the track 1.86 : 1, the shape to its tips 0.40…0.43 of the height, the centres at 0.24
    // and 0.71 of the width
    let (w, h) = (60.0 * m, 32.0 * m);
    let kc = k.clamp(0.0, 1.0);
    let r = h * (0.40 + 0.03 * kc);
    let cx = w * (0.24 + 0.47 * k);
    let knob = crate::shapes::path(M3::Cookie4, cx, h / 2.0, r, 45.0 * k);
    let ink = mix_color(th.text_dim.c(), th.accent.c(), kc);
    let track = mix_color(th.card_hi.c(), mix_color(th.card_hi.c(), th.accent.c(), 0.32), kc);
    Rectangle::new().width(w).height(h).radius(h * 0.22).fill(track)
        .child(amane::Canvas::new().width(w).height(h).shapes(vec![Box::new(amane::Shape::fill(knob, ink)) as Box<dyn amane::Shape>]))
}

// переключатель круглой семьи (мини-менеджеры, шапки уведомлений и быстрых настроек) в масштабе m (1 — 52×32, в шапках — 0.65)
// the round family's switch (the mini-managers, the notifications' and quick settings' headers) at scale m (1 is 52×32, 0.65 in
// the headers)
pub fn shape_switch(th: &Theme, id: &'static str, on: bool, m: f32) -> Rectangle {
    // переключатель-фигура (рисунок неко, 13.11): выключен — приглушённая печенька-4 слева на тёмной дорожке, включён — светлая
    // акцентная «солнечно» справа на подкрашенной. По дороге ручка катится (поворот на 90°: у обеих фигур он незаметен в покое)
    // и перетекает через круг — та же пара, что у галочек блокнота, так «отмечено» выглядит одинаково везде
    // the shape switch (neko's drawing, 13 Nov): off, a muted 4-cookie on the left of a dark track; on, a light accent "sunny"
    // on the right of a tinted one. On the way the knob rolls (a 90° turn, invisible at rest for both shapes) and flows through a
    // circle: the same pair as the notepad's checkboxes, so "checked" looks the same everywhere
    use crate::shapes::M3;
    // для снимков: PRISM_DEMO_SWITCH=0.4 замораживает все переключатели на этом ходе / for screenshots: PRISM_DEMO_SWITCH=0.4
    // freezes every switch at that progress
    static DEMO: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let k = DEMO.get_or_init(|| std::env::var("PRISM_DEMO_SWITCH").ok().and_then(|v| v.parse().ok()))
        .unwrap_or_else(|| crate::motion::morph(id, on));
    let (w, h) = (52.0 * m, 32.0 * m);
    let kc = k.clamp(0.0, 1.0);
    let r = (10.0 + 3.0 * kc) * m;
    let cx = (16.0 + 19.0 * k) * m;
    let cy = h / 2.0;
    let turn = 90.0 * k;
    let knob = if kc < 0.5 {
        crate::iconshape::toward_circle_turned(M3::Cookie4, cx, cy, r, kc * 2.0, turn)
    } else {
        crate::iconshape::toward_circle_turned(M3::Sunny, cx, cy, r, (1.0 - kc) * 2.0, turn)
    };
    let ink = mix_color(th.text_dim.c(), th.accent.c(), kc);
    let track = mix_color(th.card_hi.c(), mix_color(th.card_hi.c(), th.accent.c(), 0.32), kc);
    Rectangle::new().width(w).height(h).radius(h / 2.0).fill(track)
        .child(amane::Canvas::new().width(w).height(h).shapes(vec![Box::new(amane::Shape::fill(knob, ink)) as Box<dyn amane::Shape>]))
}

// смесь двух цветов на долю k (вместе с прозрачностью) / a mix of two colours by the share k (alpha included)
pub fn mix_color(a: Color, b: Color, k: f32) -> Color {
    let k = k.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * k).round() as u8;
    Color::rgba(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()), m(a.alpha(), b.alpha()))
}

// тональная кнопка-таблетка высотой элементов: значок и подпись / a tonal pill button at the controls' height: an icon and a caption
#[allow(clippy::too_many_arguments)]
pub fn tonal_btn(th: &Theme, hov: &Hover, sz: Sz, id: &'static str, glyph: &str, text: &str, f: impl Fn() + 'static) -> (Rectangle, f32) {
    let c = sz.ctl();
    let bw = crate::ui::text_width(text, 13.0) + if glyph.is_empty() { 36.0 } else { 56.0 };
    let mut inner: Vec<Box<dyn Widget>> = Vec::new();
    if !glyph.is_empty() {
        inner.push(Box::new(icon(glyph, c * 0.34, th.accent.c())));
    }
    inner.push(Box::new(label(text.to_string(), 13.0, th.text.c())));
    (crate::motion::pressable(Rectangle::new().width(bw).height(c).radius(c / 2.0)
        .fill(if hov.is(id) { th.accent.a(0.34) } else { th.tonal_hi() }).cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(Row::new(inner).gap(8.0).align(Center)), id), bw)
}

// кнопка связанной группы: внешняя сторона круглая, внутренняя почти прямая — как «назад» и «вперёд» у плеера
// a connected group button: the outer side round, the inner nearly square, like the player's previous and next
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

// зазор между кнопками группы: заметный, как у M3E (рисунки неко, 15.12), а не щель / the gap between a group's buttons:
// visible as in M3E (neko's drawings, 15 Dec), not a crack
pub fn seg_gap(h: f32) -> f32 {
    (h * 0.16).round().max(4.0)
}

pub fn joined(r: Rectangle, h: f32, side: Side) -> Rectangle {
    let round: amane::Radius = (h / 2.0).into();
    // стык — скруглён заметно (четверть высоты), снаружи — таблетка / the joint is rounded visibly (a quarter of the height),
    // the outside is a pill
    let square: amane::Radius = joint((h * 0.24).round()).into();
    let (l, rr) = match side {
        Side::Left => (round, square),
        Side::Middle => (square, square),
        Side::Right => (square, round),
    };
    r.radius_top_left(l).radius_bottom_left(l).radius_top_right(rr).radius_bottom_right(rr)
}

// одна кнопка группы / one button of a group
#[allow(clippy::too_many_arguments)]
fn group_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, w: f32, h: f32, side: Side, enabled: bool, f: Box<dyn Fn()>) -> Box<dyn Widget> {
    // «−» и «+» — залиты акцентом, как на рисунке неко (15.12) / "−" and "+" are filled with the accent, as in neko's drawing
    let fill = if hov.is(id) && enabled { mix_color(th.accent.c(), th.on_accent.c(), 0.12) } else { th.accent.c() };
    Box::new(crate::motion::pressable(joined(Rectangle::new().width(w).height(h), h, side)
        .fill(fill).opacity(if enabled { 1.0 } else { 0.4 })
        .cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| if enabled { f() })
        .child(icon(glyph, h * 0.36, th.on_accent.c())), id))
}

// кнопка связанной группы выбора «одно из нескольких» (набор Material, рисунки неко 14.12): крайние кнопки скруглены снаружи,
// стыки — маленьким скруглением. Выбрали — акцент проступает кругом из центра (с мягким ореолом), снятая — круг уходит
// обратно в точку. Пока круг растёт, подпись двух цветов: внутри круга — цветом на акценте, снаружи — обычным (вторая подпись
// обрезана кругом, так что годится любой шрифт). В покое — одна заливка и одна подпись, без слоёв
// a button of a connected "one of several" group (the Material preset, neko's drawings 14 Dec): the end buttons are rounded on
// the outside, the joints with a small rounding. Picked, the accent comes through as a circle from the centre (with a soft
// halo); unpicked, the circle shrinks back into a dot. While the circle grows the caption has two colours: inside the circle,
// the on-accent colour, outside the usual one (the second caption is clipped by the circle, so any font works). At rest, one
// fill and one caption, no layers
#[allow(clippy::too_many_arguments)]
pub fn seg_button(th: &Theme, hov: &Hover, id: &'static str, text: &str, fs: f32, w: f32, h: f32, side: Side, on: bool,
                  f: impl Fn() + 'static) -> Rectangle {
    let k = crate::motion::morph(crate::ui::id(format!("{id}-pick")), on).clamp(0.0, 1.0);
    let hot = hov.is(id);
    let base = if hot { th.tonal_hi() } else { th.tonal() };
    let accent = if hot && on { mix_color(th.accent.c(), th.on_accent.c(), 0.1) } else { th.accent.c() };
    let shell = joined(Rectangle::new().width(w).height(h), h, side).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f());
    let caption = |c: Color| label(text.to_string(), fs, c);
    let r = if k <= 0.002 {
        shell.fill(base).align_child(Center, Center).child(caption(th.text.c()))
    } else if k >= 0.998 {
        shell.fill(accent).align_child(Center, Center).child(caption(th.on_accent.c()))
    } else {
        // круг, накрывающий кнопку целиком при k=1, — диагональ / the circle covering the whole button at k=1: the diagonal
        let full = (w * w + h * h).sqrt() + 2.0;
        let d = full * k;
        let halo = (d * 1.22).min(full * 1.22);
        let centred = |size: f32| ((w - size) / 2.0, (h - size) / 2.0);
        let (hx, hy) = centred(halo);
        let (dx, dy) = centred(d);
        let layers: Vec<Box<dyn Widget>> = vec![
            Box::new(Rectangle::new().width(w).height(h).align_child(Center, Center).child(caption(th.text.c()))),
            Box::new(Rectangle::new().width(halo).height(halo).radius(amane::Own(halo / 2.0)).translate(hx, hy)
                .fill(th.accent.a(0.28 * (1.0 - k * 0.6)))),
            Box::new(Rectangle::new().width(d).height(d).radius(amane::Own(d / 2.0)).translate(dx, dy).fill(accent).clip()
                .child(Rectangle::new().width(w).height(h).translate(-dx, -dy).align_child(Center, Center).child(caption(th.on_accent.c())))),
        ];
        shell.fill(base).clip().child(amane::Stack::new(layers).width(w).height(h))
    };
    crate::motion::pressable(r, id)
}

// «− число +» одной связанной группой: это одно действие, поэтому кнопки и поле сросшиеся (неко: «закруглёнными, так как
// являются частью одного действия, как с кнопками плеера»); ids — «−» и «+», can — можно ли уменьшить и увеличить
// "− number +" as one connected group: it's one action, so the buttons and the field are grown together (neko: "rounded,
// since they're part of one action, like the player's buttons"); ids are "−" and "+", can is whether it can go down and up
pub fn stepper(th: &Theme, hov: &Hover, sz: Sz, ids: [&'static str; 2], show: String, can: [bool; 2], acts: [Box<dyn Fn()>; 2]) -> (Row, f32) {
    let c = sz.ctl();
    let (bw, vw) = ((c * 1.2).round(), (c * 2.2).round());
    let [down, up] = acts;
    let row = Row::new(vec![
        group_btn(th, hov, ids[0], "minus", bw, c, Side::Left, can[0], down),
        Box::new(joined(Rectangle::new().width(vw).height(c), c, Side::Middle).fill(th.tonal()).align_child(Center, Center)
            .child(label(show, 13.0, th.text.c()).weight(amane::Weight::Bold))),
        group_btn(th, hov, ids[1], "plus", bw, c, Side::Right, can[1], up),
    ]).gap(seg_gap(c)).align(Center);
    (row, 2.0 * bw + vw + 2.0 * seg_gap(c))
}

// ползунок значения высотой элементов, как ползунки Material 3 Expressive (рисунок и снимок неко, 13.11): заливка акцентом,
// тонкая ручка-черта с зазорами, справа — остаток дорожки тёмным оттенком акцента. Значение всегда слева внутри заливки цветом
// дорожки, и заливка не бывает уже подписи (на нуле остаётся плашка ровно под «0%»). Внешние углы — общие скругления (с
// «Равным скруглением» — как у окон, без него — таблетка), углы у ручки — маленькие. Тянется со снапом к шагу, set зовётся,
// только когда значение правда сменилось (опции mango перечитываются не на каждый пиксель). Колесо не ловит: страница
// настроек сама прокручивается, и ползунок не должен её перехватывать
// a value slider at the controls' height, like Material 3 Expressive sliders (neko's drawing and screenshot, 13 Nov): an accent
// fill, a thin handle line with gaps, the rest of the track on the right in a dark shade of the accent. The value always sits on
// the left inside the fill in the track's colour, and the fill is never narrower than its caption (at zero a plate just fits
// "0%"). The outer corners follow the shared rounding (with "equal rounding", the windows'; without it, a pill), the corners at
// the handle are small. It drags snapping to the step; set is called only when the value really changed (mango options aren't
// re-read on every pixel). It doesn't take the wheel: the settings page scrolls itself and the slider mustn't steal it
#[allow(clippy::too_many_arguments)]
pub fn value_slider(th: &Theme, sz: Sz, v: f64, min: f64, max: f64, step: f64, show: String, set: impl Fn(f64) + 'static) -> (Rectangle, f32) {
    value_slider_w(th, sz, (sz.ctl() * 6.2).round(), v, min, max, step, show, set)
}

// то же своей ширины (карточки, узкие колонки) / the same at a given width (cards, narrow columns)
#[allow(clippy::too_many_arguments)]
pub fn value_slider_w(th: &Theme, sz: Sz, w: f32, v: f64, min: f64, max: f64, step: f64, show: String, set: impl Fn(f64) + 'static) -> (Rectangle, f32) {
    let h = sz.ctl();
    let bh = (h * 0.82).round();
    let (hw, g) = (4.0, (h * 0.14).round());
    let span = (max - min).max(1e-9);
    let k = ((v - min) / span).clamp(0.0, 1.0) as f32;
    let fs = 13.0;
    let tw = crate::ui::text_width(&show, fs);
    let pad = (h * 0.36).round();
    let base = (tw + 2.0 * pad).max(h * 0.8);
    // ход заливки: от подписи до конца, за вычетом ручки с зазорами / the fill's travel: from the caption to the end, minus the
    // handle and its gaps
    let travel = (w - base - hw - 2.0 * g).max(1.0);
    let fw = base + travel * k;
    let hx = fw + g;
    let rest = w - hx - hw - g;
    let track_c = mix_color(th.card_hi.c(), th.accent.c(), 0.3);
    let last = std::rc::Rc::new(std::cell::Cell::new(v));
    let pick = move |x: f32| {
        let t = f64::from(((x - base - g) / travel).clamp(0.0, 1.0));
        let n = (min + ((t * span) / step).round() * step).clamp(min, max);
        if (n - last.get()).abs() > step * 0.01 {
            last.set(n);
            set(n);
        }
    };
    let inner = joint((bh * 0.2).round());
    let mut layers: Vec<Box<dyn Widget>> = vec![
        Box::new(Rectangle::new().width(fw).height(bh).translate(0.0, (h - bh) / 2.0).fill(th.accent.c())
            .radius_top_left(bh / 2.0).radius_bottom_left(bh / 2.0).radius_top_right(inner).radius_bottom_right(inner)),
        Box::new(Rectangle::new().width(hw).height(h).translate(hx, 0.0).radius(amane::Round).fill(th.accent.c())),
        Box::new(Rectangle::new().width(tw + 4.0).height(h).translate(pad, 0.0).align_child(amane::Start, Center)
            .child(label(show, fs, track_c).weight(amane::Weight::Bold))),
    ];
    if rest > 1.0 {
        layers.insert(0, Box::new(Rectangle::new().width(rest).height(bh).translate(hx + hw + g, (h - bh) / 2.0).fill(track_c)
            .radius_top_left(inner).radius_bottom_left(inner).radius_top_right(bh / 2.0).radius_bottom_right(bh / 2.0)));
    }
    let slider = Rectangle::new().width(w).height(h).cursor(Pointer).on_drag(move |p| pick(p.x)).child(amane::Stack::new(layers));
    (slider, w)
}

// ─── плавающая подсказка / the floating hint ───

// подсказка клавиш плавает над низом колонки, крестик прячет её (запоминается); включил «Подсказки клавиш» заново —
// закрытые возвращаются / the key hint floats over the bottom of the column, the cross hides it (remembered); switching
// "Key hints" on again brings the closed ones back
pub fn hint_shown(key: &str) -> bool {
    if !crate::theme::hints() {
        return false;
    }
    let th = <Theme as amane::Service>::read();
    !th.settings.get("hintsClosed").and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(key)))
}

pub fn close_hint(key: &str) {
    let mut list: Vec<String> = {
        let th = <Theme as amane::Service>::read();
        th.settings.get("hintsClosed").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
    };
    if !list.iter().any(|x| x == key) {
        list.push(key.to_string());
    }
    crate::theme::set_setting("hintsClosed", json!(list));
}

pub fn reopen_hints() {
    crate::theme::set_setting("hintsClosed", json!([]));
}

// высота плашки подсказки при ширине w / the hint pill's height at width w
pub fn hint_height(text: &str, w: f32) -> f32 {
    let tw = (w - 16.0 - 18.0 - 10.0 - 28.0).max(40.0);
    crate::ui::para_h(text, 12.0, tw, 3) + 20.0
}

pub fn floating_hint(th: &Theme, hov: &Hover, key: &'static str, text: &str, w: f32) -> Rectangle {
    let h = hint_height(text, w);
    let tw = (w - 16.0 - 18.0 - 10.0 - 28.0).max(40.0);
    let close_id = crate::ui::id(format!("hint-close-{key}"));
    Rectangle::new().width(w).height(h).radius(14.0).fill(th.card_hi.c())
        .shadow(Shadow::drop("#000000").opacity(0.3).blur(14.0).offset(0.0, 4.0))
        .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            icon("keyboard", 13.0, th.accent.c()),
            gap(10.0, 1.0),
            crate::ui::para(text.to_string(), 12.0, th.text_dim.c(), tw, 3),
            gap(Parent, 1.0),
            Rectangle::new().width(28.0).height(28.0).radius(14.0)
                .fill(if hov.is(close_id) { th.tonal_hi() } else { Color::TRANSPARENT }).cursor(Pointer).align_child(Center, Center)
                .on_hover(move |inside| Hover::set(close_id, inside))
                .on_click(move |_| close_hint(key))
                .child(icon("close", 11.0, th.text_dim.c())),
        ]).align(Center).width(Parent))
}

// ─── ползунок M3E — один на весь шелл (рисунок неко, 15.12) / the M3E slider, one for the whole shell (neko's drawing, 15 Dec) ───
// Заливка со значком, скруглённая снаружи; тонкая ручка выше заливки, с зазорами; дальше — дорожка, скруглённая к концу. Так —
// в быстрых настройках, мини-менеджерах, меню и экранной подсказке; в настройках — value_slider с числом вместо значка
// The fill with an icon, rounded on the outside; a thin handle taller than the fill, with gaps; then the track, rounded at the
// end. So in quick settings, the mini-managers, menus and the OSD; in settings value_slider with the number instead of an icon
#[allow(clippy::too_many_arguments)]
pub fn m3e_slider(th: &Theme, id: &'static str, glyph: &str, value: f32, w: f32, h: f32, muted: bool, set: impl Fn(u8) + Clone + 'static,
                  icon_click: Option<Box<dyn Fn()>>) -> Rectangle {
    let v = value.clamp(0.0, 1.0);
    let cur = (v * 100.0).round() as i32;
    let bh = (h * 0.82).round();
    let (hw, g) = (4.0, (h * 0.12).round().max(4.0));
    let base = (h * 1.05).round();
    let travel = (w - base - hw - 2.0 * g).max(1.0);
    let fw = base + travel * v;
    let hx = fw + g;
    let rest = w - hx - hw - g;
    let fill = if muted { th.text_dim.a(0.35) } else { th.accent.c() };
    let track = mix_color(th.card_hi.c(), th.accent.c(), 0.22);
    let inner = joint((bh * 0.2).round());
    let y = (h - bh) / 2.0;
    let has_icon_click = icon_click.is_some();
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    if rest > 1.0 {
        layers.push(Box::new(Rectangle::new().width(rest).height(bh).translate(hx + hw + g, y).fill(track)
            .radius_top_left(inner).radius_bottom_left(inner).radius_top_right(bh / 2.0).radius_bottom_right(bh / 2.0)));
    }
    layers.push(Box::new(Rectangle::new().width(fw).height(bh).translate(0.0, y).fill(fill)
        .radius_top_left(bh / 2.0).radius_bottom_left(bh / 2.0).radius_top_right(inner).radius_bottom_right(inner)));
    layers.push(Box::new(Rectangle::new().width(hw).height(h).translate(hx, 0.0).radius(amane::Round).fill(fill)));
    let ic = Rectangle::new().width(base).height(h).align_child(Center, Center)
        .child(crate::ui::icon(glyph, (h * 0.36).round(), if muted { th.text_dim.c() } else { th.on_accent.c() }));
    layers.push(Box::new(match icon_click {
        Some(f) => ic.cursor(Pointer).on_click(move |_| f()),
        None => ic,
    }));
    let set2 = set.clone();
    Rectangle::new().width(w).height(h).cursor(Pointer)
        .on_drag(move |p| {
            // по значку — это щелчок (без звука), а не перетаскивание в ноль / on the icon it's a click (mute), not a drag to zero
            if has_icon_click && p.x < base {
                return;
            }
            // то же значение — не зовём: каждый вызов — смена состояния и пересчёт / the same value isn't sent: every call is a
            // state change and a redraw
            let nv = (((p.x - base - g) / travel) * 100.0).clamp(0.0, 100.0).round() as u8;
            if nv as i32 != cur {
                set(nv)
            }
        })
        .on_scroll(move |s| { let n = crate::ui::steps(id, s.y); if n != 0 { set2((cur - 5 * n).clamp(0, 100) as u8) } })
        .child(amane::Stack::new(layers))
}

// он же стоя — для экранной подсказки громкости и яркости: заливка снизу, ручка поперёк, дорожка сверху
// the same standing up, for the volume and brightness OSD: the fill at the bottom, the handle across, the track on top
pub fn m3e_vslider(th: &Theme, value: f32, glyph: &str, w: f32, h: f32, set: impl Fn(u8) + 'static, icon_click: Option<Box<dyn Fn()>>,
                   scroll: impl Fn(i32) + 'static) -> Rectangle {
    let v = value.clamp(0.0, 1.0);
    let bw = (w * 0.82).round();
    let (hh, g) = (4.0, (w * 0.12).round().max(4.0));
    let base = (w * 1.05).round();
    let travel = (h - base - hh - 2.0 * g).max(1.0);
    let fh = base + travel * v;
    let hy = h - fh - g - hh;
    let rest = hy - g;
    let fill = th.accent.c();
    let track = mix_color(th.card_hi.c(), th.accent.c(), 0.22);
    let inner = joint((bw * 0.2).round());
    let x = (w - bw) / 2.0;
    let has_icon_click = icon_click.is_some();
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    if rest > 1.0 {
        layers.push(Box::new(Rectangle::new().width(bw).height(rest).translate(x, 0.0).fill(track)
            .radius_top_left(bw / 2.0).radius_top_right(bw / 2.0).radius_bottom_left(inner).radius_bottom_right(inner)
            .align_child(Center, amane::Start).padding(Padding { top: 10.0, right: 0.0, bottom: 0.0, left: 0.0 })
            .child(crate::ui::label(format!("{}", (v * 100.0).round() as i32), 11.0, th.text_dim.c()))));
    }
    layers.push(Box::new(Rectangle::new().width(bw).height(fh).translate(x, h - fh).fill(fill)
        .radius_bottom_left(bw / 2.0).radius_bottom_right(bw / 2.0).radius_top_left(inner).radius_top_right(inner)));
    layers.push(Box::new(Rectangle::new().width(w).height(hh).translate(0.0, hy).radius(amane::Round).fill(fill)));
    let ic = Rectangle::new().width(w).height(base).translate(0.0, h - base).align_child(Center, Center)
        .child(crate::ui::icon(glyph, (w * 0.36).round(), th.on_accent.c()));
    layers.push(Box::new(match icon_click {
        Some(f) => ic.cursor(Pointer).on_click(move |_| f()),
        None => ic,
    }));
    Rectangle::new().width(w).height(h).cursor(Pointer)
        .on_drag(move |p| {
            if has_icon_click && p.y > h - base {
                return;
            }
            let nv = (((h - base - g - p.y) / travel) * 100.0).clamp(0.0, 100.0).round() as u8;
            if nv != (v * 100.0).round() as u8 {
                set(nv)
            }
        })
        .on_scroll(move |s| { let n = crate::ui::steps("osd", s.y); if n != 0 { scroll(-5 * n) } })
        .child(amane::Stack::new(layers))
}
