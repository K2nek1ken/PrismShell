// детали интерфейса быстрых настроек и менеджеров — те же, что в старом шелле: большой ползунок, тонкий ползунок,
// плитка, строка устройства, переключатель, заголовок раздела, круглая кнопка, кнопка-таблетка
// the building blocks of quick settings and the managers, the same as in the old shell: a big slider, a thin slider,
// a tile, a device row, a switch, a section heading, a round button, a pill button

use amane::{Center, Color, Full, Padding, Parent, Pointer, Rectangle, Row, Widget, children};

use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label, text_width};







// переключатель-строка: подпись слева, «тумблер» справа / a switch row: a label on the left, a toggle on the right
pub fn switch_row(th: &Theme, text: &str, on: bool, w: f32, toggled: impl Fn() + 'static) -> Rectangle {
    // переключатель своей семьи: в мини-менеджере — печенька → «солнечно», в полноценном окне — печенька, встающая на угол
    // the family's own switch: in a mini-manager a cookie → "sunny", in a full window a cookie standing on its corner
    let track = family_aware_switch(th, crate::ui::id(format!("swrow-{text}")), on, 0.75);
    Rectangle::new()
        .width(w)
        .height(36.0)
        .align_child(amane::Start, Center)
        .cursor(Pointer)
        .on_click(move |_| toggled())
        .child(Row::new(children![
            Rectangle::new().width(w - 48.0).height(36.0).align_child(amane::Start, Center).child(label(text.to_string(), 12.0, th.text.c()).elide()),
            gap(8.0, 1.0),
            track,
        ]).width(Parent).align(Center))
}

// круглая кнопка со значком / a round icon button
pub fn round_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, hot: bool, on: impl Fn() + 'static) -> Rectangle {
    crate::motion::pressable(Rectangle::new()
        .width(34.0)
        .height(34.0)
        .radius(Full)
        .fill(if hot { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.tonal() })
        .align_child(Center, Center)
        .cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| on())
        .child(icon(glyph, 13.0, if hot { th.on_accent.c() } else { th.accent.c() })), id)
}

// кнопка-таблетка с подписью / a pill button with a label
pub fn text_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, text: &str, strong: bool,
                on: impl Fn() + 'static) -> Rectangle {
    let w = text_width(text, 12.0) + if glyph.is_empty() { 32.0 } else { 52.0 };
    let (bg, fg) = if strong {
        (th.accent.c(), th.on_accent.c())
    } else if hov.is(id) {
        (th.tonal_hi(), th.accent.c())
    } else {
        (th.tonal(), th.accent.c())
    };
    let inner: Box<dyn Widget> = if glyph.is_empty() {
        Box::new(label(text.to_string(), 12.0, fg))
    } else {
        Box::new(Row::new(children![icon(glyph, 11.0, fg), label(text.to_string(), 12.0, fg)]).gap(6.0).align(Center))
    };
    crate::motion::pressable(Rectangle::new()
        .width(w)
        .height(34.0)
        .radius(Full)
        .fill(bg)
        .align_child(Center, Center)
        .cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| on())
        .child(Row::new(vec![inner]).align(Center)), id)
}

// строка «подпись — значение» в сведениях / a "label — value" line in details
pub fn kv(th: &Theme, k: &str, v: &str) -> Rectangle {
    Rectangle::new().width(Parent).height(20.0).align_child(amane::Start, Center)
        .child(Row::new(children![label(k.to_string(), 11.0, th.text_dim.c()), gap(8.0, 1.0),
                                  label(v.to_string(), 11.0, th.text.c()).elide()]).width(Parent).align(Center))
}

// подпись с переносом строк: высота считается заранее (текст с переносом сам займёт всё, что дадут)
// a wrapped label: its height is computed up front (wrapped text takes everything it's given)
pub fn wrap_label(text: &str, size: f32, color: Color, w: f32) -> Rectangle {
    let tx = amane::Text::new(text.to_string()).font(crate::theme::font()).size(crate::ui::fs(size)).weight(crate::theme::base_weight()).wrap();
    let h = tx.height_in(w);
    Rectangle::new().width(w).height(h).child(tx.color(color))
}

// ═══════════════════════════════════════════════════════════════════════════════════════════════════════════════════
// детали менеджеров: строка 40, значок в плашке 26, текст 12/10 (на экране — через ui::fs, то есть 14/12),
// группы — карточки со строками через тонкую линию; высота всего известна заранее, поэтому окошко подгоняется по
// содержимому, а не стоит пустой коробкой
// manager parts: a 40 row, a 26 icon chip, 12/10 text (on screen through ui::fs, that is 14/12),
// groups are cards with rows split by a thin line; every height is known up front, so the popup fits its content
// rather than standing as an empty box
// ═══════════════════════════════════════════════════════════════════════════════════════════════════════════════════

// строка списка менеджеров: 50 (было 40) — неко, 12.11: обычные плитки крупнее, чтобы крупная карточка подключения была ровно
// вдвое выше, а не огромной рядом с ними / a manager list row: 50 (was 40); neko, 12 Nov: ordinary tiles bigger so the big
// connection card is exactly twice as tall rather than huge beside them
pub const ROW: f32 = 50.0;
pub const DPAD: f32 = 14.0;
pub const DGAP: f32 = 8.0;

// страница: виджеты с известной высотой; в конце — без прокрутки, если влезло, иначе с ней
// a page: widgets of known height; at the end, no scrolling if it fits, otherwise with it
pub struct Page {
    items: Vec<Box<dyn Widget>>,
    pub h: f32,
    // плавающая кнопка в правом нижнем углу поверх содержимого (кнопка запуска VPN) / a floating button in the bottom right
    // corner over the content (the VPN launch button)
    fab: Option<(Box<dyn Widget>, f32)>,
}

impl Page {
    pub fn new() -> Page {
        Page { items: Vec::new(), h: 0.0, fab: None }
    }
    pub fn add(&mut self, w: impl Widget + 'static, h: f32) {
        self.add_box(Box::new(w), h);
    }
    pub fn add_box(&mut self, w: Box<dyn Widget>, h: f32) {
        // своя высота виджета важнее переданной: строки с переносами сами знают, сколько занимают
        // the widget's own height wins over the one passed: wrapped rows know how tall they are
        let h = match w.height() { amane::Size::Fixed(own) => own, amane::Size::Parent => h };
        if !self.items.is_empty() {
            self.h += DGAP;
            self.items.push(Box::new(gap(1.0, DGAP)));
        }
        self.items.push(w);
        self.h += h;
    }
    // плавающая кнопка size×size; под неё внизу оставляется место, чтобы последняя строка не пряталась
    // a size×size floating button; room is left under the content so the last row doesn't hide behind it
    pub fn fab(&mut self, w: impl Widget + 'static, size: f32) {
        self.fab = Some((Box::new(w), size));
    }
    // полная высота с отступами / the full height with padding
    // (место под плавающую кнопку внизу — тоже, иначе в окне по содержимому она ложится на последнюю строку)
    // (the room for the floating button at the bottom counts too, or in a content-sized window it lies on the last row)
    pub fn natural(&self) -> f32 {
        self.h + 2.0 * DPAD + self.fab.as_ref().map_or(0.0, |(_, s)| s + DGAP)
    }
    pub fn finish(mut self, id: &'static str, w: f32, h: f32) -> Rectangle {
        let inner_h = h - 2.0 * DPAD;
        let fab = self.fab.take();
        if let Some((_, size)) = &fab {
            self.items.push(Box::new(gap(1.0, size + DGAP)));
            self.h += size + DGAP;
        }
        let col = amane::Column::new(self.items).width(Parent);
        let body: Box<dyn Widget> = if self.h <= inner_h + 0.5 {
            Box::new(col)
        } else {
            Box::new(amane::ScrollArea::new(id, col).width(Parent).height(inner_h))
        };
        let page = Rectangle::new().width(w).height(h).padding(DPAD).child(Row::new(vec![body]).width(Parent));
        match fab {
            Some((b, size)) => Rectangle::new().width(w).height(h).child(amane::Stack::new(vec![
                Box::new(page) as Box<dyn Widget>,
                Box::new(Rectangle::new().width(size).height(size).translate(w - DPAD - size, h - DPAD - size).child(Row::new(vec![b]))),
            ])),
            None => page,
        }
    }
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

// включение модуля в менеджере — плавающей кнопкой, как у VPN (неко, 13.11: «тумблер далеко, тянуться муторно»; «делаем как
// у впна»): тот же круг, а рисунок на нём — своя фигура M3 модуля, для узнаваемости: Wi-Fi — веер дугой вверх, остриём вниз (как значок
// сети), Bluetooth — ромб (угловатая руна). Включено — фигура сплошная, выключено — контуром, как галочки. Сама кнопка круглая,
// как у VPN (неко: «не надо было форму менять… мы не для тупых систему делаем»)
// turning a module on in its manager: a floating button like the VPN's (neko, 13 Nov: "the toggle is far, reaching is a pain";
// "do it like the VPN"): the same circle with the module's own M3 shape drawn on it, for recognition: Wi-Fi a fan as a wedge
// pointing up (like the network icon), Bluetooth a diamond (an angular rune). On: the shape is solid; off: an outline, like the
// checkboxes. The button itself is round like the VPN's (neko: "no need to change the shape… we're not building it for dummies")
pub const FAB: f32 = 56.0;

// рисунок на плавающей кнопке: фигура M3 (с поворотом) или значок / the floating button's picture: an M3 shape (with a turn) or
// an icon
pub enum Pic {
    Shape(crate::shapes::M3, f32),
    Icon(&'static str),
}

pub fn module_fab(th: &Theme, hov: &Hover, pg: &mut Page, id: &'static str, pic: Pic, on: bool, on_click: impl Fn(amane::Button) + 'static) {
    let d = FAB;
    let hot = hov.is(id);
    // включено — акцент, выключено — серая (базовый язык: активное акцентом, неактивное серым) / on: the accent, off: grey (the
    // base language: active in the accent, inactive in grey)
    let face = match (on, hot) {
        (true, false) => th.accent.c(),
        (true, true) => crate::theme::tone_of(th.accent, 0.85, 0.5),
        (false, false) => th.surface_hi.c(),
        (false, true) => th.text.a(0.16),
    };
    let ink = if on { th.on_accent.c() } else { th.text_dim.c() };
    let child: Box<dyn Widget> = match pic {
        Pic::Shape(shape, turn) => {
            // рисунок — в зрительном центре: у клина масса выше острия, поэтому центр фигуры сдвигается к середине круга
            // the picture sits at the visual centre: the wedge's mass is above its tip, so the shape's centre is moved to the
            // circle's middle
            let r = d * 0.25;
            let pts = crate::shapes::points(shape, 0.0, 0.0, r, turn);
            let n = pts.len().max(1) as f32;
            let (gx, gy) = pts.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0 / n, y + p.1 / n));
            let (cx, cy) = (d / 2.0 - gx, d / 2.0 - gy);
            let pic: Box<dyn amane::Shape> = if on {
                Box::new(amane::Shape::fill(crate::shapes::path(shape, cx, cy, r, turn), ink))
            } else {
                Box::new(amane::Shape::stroke(crate::shapes::path(shape, cx, cy, r - 1.25, turn), 2.5, ink))
            };
            Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![pic]))
        }
        Pic::Icon(glyph) => Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, 22.0, ink))),
    };
    pg.fab(Rectangle::new().width(d).height(d).radius(crate::parts::own(d / 2.0)).fill(face).cursor(Pointer)
        .shadow(amane::Shadow::drop(amane::Color::rgba(0, 0, 0, 90)))
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(on_click)
        .child(Row::new(vec![child])), d);
}

// связанная группа кнопок M3E (выбор одного из нескольких): снаружи полукруги, внутри маленькие углы; выбранная — акцентом с
// каймой, неактивная группа (нечего выбирать) — тихая, без нажатий
// an M3E connected button group (one of several): half-rounds outside, small corners inside; the chosen one in the accent with
// an edge; a disabled group (nothing to choose) is quiet and doesn't react
pub struct Seg {
    pub id: &'static str,
    pub glyph: Option<&'static str>,
    pub text: String,
    pub on: bool,
    pub act: Box<dyn Fn()>,
}

pub fn seg_group(th: &Theme, hov: &Hover, w: f32, h: f32, items: Vec<Seg>, disabled: bool) -> Row {
    let n = items.len().max(1);
    let gap_w = 4.0;
    let sw = ((w - gap_w * (n as f32 - 1.0)) / n as f32).floor();
    let seg_c = if disabled { th.surface_hi.c() } else { crate::theme::tone_of(th.accent, 0.40, 0.3) };
    let edge_c = crate::theme::tone_of(th.accent, 0.55, 0.35);
    let ink_on = crate::theme::tone_of(th.accent, 0.32, 0.5);
    let btns: Vec<Box<dyn Widget>> = items.into_iter().enumerate().map(|(i, s)| {
        let round: amane::Radius = crate::parts::own(h / 2.0).into();
        let small = |inset: f32| -> amane::Radius { crate::parts::own(((h * 0.23).round() - inset).max(2.0)).into() };
        let corners = |inset: f32| if n == 1 { (round, round) } else if i == 0 { (round, small(inset)) } else if i == n - 1 { (small(inset), round) } else { (small(inset), small(inset)) };
        let shaped = |w: f32, hh: f32, inset: f32, fill: amane::Color| {
            let (l, r) = corners(inset);
            let rd: amane::Radius = crate::parts::own(hh / 2.0).into();
            let (l, r) = (if matches!(l, amane::Radius::Own(x) if (x - h / 2.0).abs() < 0.01) { rd } else { l },
                          if matches!(r, amane::Radius::Own(x) if (x - h / 2.0).abs() < 0.01) { rd } else { r });
            Rectangle::new().width(w).height(hh).radius_top_left(l).radius_bottom_left(l).radius_top_right(r).radius_bottom_right(r).fill(fill)
        };
        let id = s.id;
        let on = s.on && !disabled;
        let face = if on { th.accent.c() } else if !disabled && hov.is(id) { edge_c } else { seg_c };
        let ink = if on { ink_on } else if disabled { th.text_dim.c() } else { th.text.c() };
        let body: Box<dyn Widget> = if on {
            Box::new(shaped(sw, h, 0.0, edge_c).align_child(Center, Center).child(shaped(sw - 3.0, h - 3.0, 1.5, face)))
        } else {
            Box::new(shaped(sw, h, 0.0, face))
        };
        let mut content: Vec<Box<dyn Widget>> = Vec::new();
        if let Some(g) = s.glyph {
            content.push(Box::new(icon(g, 12.0, if on { ink_on } else if disabled { th.text_dim.c() } else { th.accent.c() })));
            content.push(Box::new(gap(5.0, 1.0)));
        }
        // надпись своей ширины (не шире кнопки), чтобы значок держался рядом с ней, а не у края / the label at its own width
        // (no wider than the button) so the icon stays next to it rather than at the edge
        let avail = sw - 12.0 - if s.glyph.is_some() { 17.0 } else { 0.0 };
        let tw = (text_width(&s.text, 11.0) + 2.0).min(avail);
        content.push(Box::new(crate::ui::para_c(s.text, 11.0, ink, tw, 1)));
        let mut r = Rectangle::new().width(sw).height(h).child(amane::Stack::new(vec![
            body,
            Box::new(Rectangle::new().width(sw).height(h).align_child(Center, Center).child(Row::new(content).align(Center))),
        ]));
        if !disabled {
            let act = s.act;
            r = r.cursor(Pointer).on_hover(move |inside| Hover::set(id, inside)).on_click(move |_| act());
        }
        Box::new(r) as Box<dyn Widget>
    }).collect();
    Row::new(btns).gap(gap_w).width(w).height(h).align(Center)
}

// вращение активных фигур (неко, 13.11: «у активных элементов фигуры должны крутиться, кроме кнопок-тумблеров»): та же
// скорость, что у фигуры заряда в «Питании» (8°/с), 10 кадров в секунду (cassette::pace_tick); «меньше движения» и выключенное
// вращение форм его останавливают. Угол в градусах / the turning of active shapes (neko, 13 Nov: "active elements' shapes
// should turn, except the toggle buttons"): the same speed as the charge shape in "Power" (8°/s), 10 frames a second
// (cassette::pace_tick); "reduce motion" and the forms' turning being off stop it. The angle in degrees
thread_local! {
    static SPIN0: std::cell::OnceCell<std::time::Instant> = const { std::cell::OnceCell::new() };
}

pub fn spin(th: &Theme) -> f32 {
    if !crate::motion::spins() || !th.b("flowerSpin", true) {
        return 0.0;
    }
    crate::carrier::pace_tick();
    SPIN0.with(|c| c.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() * 8.0) % 360.0
}

// маленький переключатель-фигура 34×21 (как в настройках, parts::shape_switch) / a small 34×21 shape switch (like the settings'
// one, parts::shape_switch)
pub fn mini_switch(th: &Theme, id: &'static str, on: bool, toggled: impl Fn() + 'static) -> Rectangle {
    family_aware_switch(th, id, on, 0.65).cursor(Pointer).on_click(move |_| toggled())
}

// переключатель семьи окна, которое строится: в полноценном — «квадратный», иначе — круглый / the switch of the family of the
// window being built: "square" in a full one, round otherwise
pub fn family_aware_switch(th: &Theme, id: &'static str, on: bool, m: f32) -> Rectangle {
    if amane::radius_family().is_some() { crate::parts::family_switch(th, id, on, m * 0.95) } else { crate::parts::shape_switch(th, id, on, m) }
}

// круглая кнопка 28 / a 28 round button
pub fn icon_btn(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, hot: bool, on: impl Fn() + 'static) -> Rectangle {
    crate::motion::pressable(Rectangle::new().width(28.0).height(28.0).radius(Full)
        .fill(if hot { th.accent.c() } else if hov.is(id) { th.tonal_hi() } else { th.tonal() })
        .align_child(Center, Center).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| on())
        .child(icon(glyph, 11.0, if hot { th.on_accent.c() } else { th.accent.c() })), id)
}

// заголовок менеджера: название, серая подпись, кнопки и тумблер справа; высота 32
// a manager heading: the title, a grey caption, buttons and a toggle on the right; 32 tall
pub fn page_head(th: &Theme, title: &str, sub: &str, buttons: Vec<Box<dyn Widget>>, switch: Option<Rectangle>) -> Row {
    let mut row: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::heading(title.to_string(), 18.0, th.text.c()))];
    if !sub.is_empty() {
        row.push(Box::new(gap(10.0, 1.0)));
        row.push(Box::new(label(sub.to_string(), 11.0, th.text_dim.c())));
    }
    row.push(Box::new(gap(Parent, 1.0)));
    for b in buttons {
        row.push(b);
        row.push(Box::new(gap(6.0, 1.0)));
    }
    if let Some(s) = switch {
        row.push(Box::new(gap(2.0, 1.0)));
        row.push(Box::new(s));
    }
    Row::new(row).width(Parent).height(32.0).align(Center)
}

// подпись группы (22) с необязательным действием справа / a group caption (22) with an optional action on the right
pub fn section(th: &Theme, text: &str, right: Option<Box<dyn Widget>>) -> Row {
    let mut row: Vec<Box<dyn Widget>> = vec![
        Box::new(label(text.to_string(), 10.0, th.text_dim.c()).weight(amane::Weight::Bold)),
        Box::new(gap(Parent, 1.0)),
    ];
    if let Some(r) = right {
        row.push(r);
    }
    Row::new(row).width(Parent).height(22.0).align(amane::End)
}

// карточка-группа: строки через тонкую линию / a group card: rows split by a thin line
pub fn card(th: &Theme, w: f32, rows: Vec<(Box<dyn Widget>, f32)>) -> (Rectangle, f32) {
    card_inset(th, w, rows, 48.0)
}

// то же, линия между строками начинается с отступа inset (у строк без значка — почти от края)
// the same, the line between rows starts at the inset (for rows without an icon, almost from the edge)
pub fn card_inset(th: &Theme, w: f32, rows: Vec<(Box<dyn Widget>, f32)>, inset: f32) -> (Rectangle, f32) {
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    let mut h = 0.0;
    let n = rows.len();
    for (i, (wd, rh)) in rows.into_iter().enumerate() {
        let rh = match wd.height() { amane::Size::Fixed(own) => own, amane::Size::Parent => rh };
        col.push(wd);
        h += rh;
        if i + 1 < n {
            col.push(Box::new(Rectangle::new().width(w).height(1.0).padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: inset })
                .child(Rectangle::new().width(Parent).height(1.0).fill(th.text.a(0.06)))));
            h += 1.0;
        }
    }
    (Rectangle::new().width(w).height(h).radius(14.0).fill(th.surface.c()).clip().child(amane::Column::new(col).width(w)), h)
}

// строка 40: значок в плашке 26, название 12 и подпись 10 (на экране 14/12), справа — своё (галочка, проценты, кнопка)
// a 40 row: an icon in a 26 chip, a 12 title and a 10 caption (14/12 on screen), something of its own on the right (a check, percent, a button)
// строка списка в мини-менеджерах. Ведущий знак — по важности (неко: «точки — для неактивных или неважных пунктов,
// печеньки — для важных, основную информацию — в фигуру с акцентным цветом»): главное (active) — печенька акцентом, обычное
// — тональная печенька, неважное (quiet) — точка
// a list row in the mini-managers. The leading mark follows importance (neko: "dots for inactive or unimportant items, cookies
// for important ones, the main information in a shape in the accent colour"): the main one (active) is an accent cookie, a
// normal one a tonal cookie, an unimportant one (quiet) a dot
pub struct Line {
    pub glyph: &'static str,
    pub quiet: bool,
    pub glyph_alpha: f32,
    pub title: String,
    pub sub: String,
    pub active: bool,
    pub right: Option<Box<dyn Widget>>,
    pub pic: Option<String>,
}

impl Line {
    pub fn new(glyph: &'static str, title: impl Into<String>) -> Line {
        Line { glyph, quiet: false, glyph_alpha: 1.0, title: title.into(), sub: String::new(), active: false, right: None, pic: None }
    }
    pub fn sub(mut self, s: impl Into<String>) -> Line {
        self.sub = s.into();
        self
    }
    pub fn active(mut self, on: bool) -> Line {
        self.active = on;
        self
    }
    // неважная строка — точка вместо значка / an unimportant row: a dot instead of the icon
    pub fn quiet(mut self, on: bool) -> Line {
        self.quiet = on;
        self
    }
    pub fn alpha(mut self, a: f32) -> Line {
        self.glyph_alpha = a;
        self
    }
    pub fn right(mut self, w: impl Widget + 'static) -> Line {
        self.right = Some(Box::new(w));
        self
    }
    #[allow(dead_code)] // своя картинка вместо значка (приложения) / a picture instead of the icon (apps)
    pub fn pic(mut self, p: Option<String>) -> Line {
        self.pic = p;
        self
    }
    pub fn build(self, th: &Theme, hov: &Hover, id: &'static str, w: f32, on_click: impl Fn(amane::Button) + 'static) -> Rectangle {
        let chip: Box<dyn Widget> = match &self.pic {
            Some(p) => Box::new(Rectangle::new().width(36.0).height(36.0).align_child(Center, Center)
                .child(Rectangle::new().width(24.0).height(24.0).fill(amane::Image::contain(p.clone())))),
            None if self.quiet && !self.active => Box::new(Rectangle::new().width(36.0).height(36.0).align_child(Center, Center)
                .child(Rectangle::new().width(8.0).height(8.0).radius(amane::Round).fill(th.text_dim.a(0.4 + 0.6 * self.glyph_alpha.clamp(0.0, 1.0))))),
            None => {
                let d = if self.active { 36.0 } else { 32.0 };
                let fill = if self.active { th.accent.c() } else { th.tonal() };
                Box::new(Rectangle::new().width(36.0).height(36.0).align_child(Center, Center).child(Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
                    Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
                        crate::shapes::path(crate::forms::of(crate::forms::Role::ManagerItem), d / 2.0, d / 2.0, d / 2.0, if self.active { spin(th) } else { 0.0 }), fill)) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center)
                        .child(icon(self.glyph, 13.0, if self.active { th.on_accent.c() } else { th.accent.a(self.glyph_alpha) }))),
                ]))))
            }
        };
        let right_w = 64.0;
        let tw = w - 12.0 - 36.0 - 12.0 - right_w - 12.0;
        // название — до двух строк, подпись — до трёх; строка растёт под текст (но не ниже 40)
        // the title up to two lines, the caption up to three; the row grows to fit the text (but no lower than 40)
        let title_c = if self.active { th.accent.c() } else { th.text.c() };
        let title = crate::ui::para(self.title, 13.0, title_c, tw, 2);
        let mut text_h = match title.height() { amane::Size::Fixed(h) => h, _ => 16.0 };
        let mut texts: Vec<Box<dyn Widget>> = vec![Box::new(title)];
        if !self.sub.is_empty() {
            let sub = crate::ui::para(self.sub, 10.5, th.text_dim.c(), tw, 3);
            text_h += 2.0 + match sub.height() { amane::Size::Fixed(h) => h, _ => 13.0 };
            texts.push(Box::new(sub));
        }
        let row_h = (text_h + 14.0).max(ROW).ceil();
        let right: Box<dyn Widget> = match self.right {
            Some(r) => r,
            None if self.active => Box::new(icon("check", 11.0, th.accent.c())),
            None => Box::new(gap(1.0, 1.0)),
        };
        let over = if hov.is(id) { th.text.a(0.05) } else { amane::Color::TRANSPARENT };
        Rectangle::new().width(w).height(row_h).fill(over).cursor(Pointer)
            .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 })
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(on_click)
            .child(Row::new(children![
                Row::new(vec![chip]),
                gap(12.0, 1.0),
                amane::Column::new(texts).width(tw).gap(2.0),
                Rectangle::new().width(right_w).height(row_h).align_child(amane::End, Center).child(Row::new(vec![right]).align(Center)),
            ]).width(Parent).height(row_h).align(Center))
    }
}

// крупная карточка текущего подключения (неко, 12.11: «показываем самое главное в первую очередь»): акцентная плашка, слева
// тёмная печенька со значком, имя крупно и жирно, подпись под ним (MAC, адрес), справа внизу — главное значение: число крупно,
// единица мелко (заряд, скорость). Высота — ровно две строки списка (неко: «не более чем в два раза больше одиночной»; строки
// для этого подняты до 50)
// a big card for the current connection (neko, 12 Nov: "we show the most important thing first"): an accent plate, a dark
// cookie with the icon on the left, the name big and bold, a caption under it (MAC, address), the main value bottom right: the
// number big, the unit small (charge, speed). Exactly two list rows tall (neko: "no more than twice a single one"; the rows were
// raised to 50 for it)
pub const HERO: f32 = 2.0 * ROW;

pub fn hero(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, title: String, sub: String, big: Option<(String, String)>, w: f32,
            on_click: impl Fn(amane::Button) + 'static) -> (Rectangle, f32) {
    hero_ex(th, hov, id, glyph, title, sub, big, w, false, false, on_click)
}

// то же с выбором: strong — подпись жирнее и крупнее (у VPN в ней скорость и пинг, это главное); quiet — тихая плашка (VPN
// выключен) / the same with options: strong makes the caption bolder and bigger (VPN puts the speed and ping there, the main
// thing); quiet gives a quiet plate (VPN off)
#[allow(clippy::too_many_arguments)]
pub fn hero_ex(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, title: String, sub: String, big: Option<(String, String)>, w: f32,
               strong: bool, quiet: bool, on_click: impl Fn(amane::Button) + 'static) -> (Rectangle, f32) {
    let d = HERO_SHAPE;
    let cookie_c = if quiet { crate::theme::tone_of(th.accent, 0.18, 0.3) } else { th.on_accent.c() };
    let cookie = Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
        Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
            crate::shapes::path(crate::forms::of(crate::forms::Role::ManagerHero), d / 2.0, d / 2.0, d / 2.0, if quiet { 0.0 } else { spin(th) }), cookie_c)) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, 26.0, th.accent.c()))),
    ]));
    hero_with(th, hov, id, Box::new(cookie), title, sub, big, w, strong, if quiet { Tone::Quiet } else { Tone::Accent }, on_click)
}

// тон карточки: акцентный (обычный), тихий (выключено) или свой — плашка, текст, подпись (у «Питания» — тревожный при низком
// заряде) / the card's tone: accent (usual), quiet (off) or one's own: plate, text, caption ("Power" uses an alarm one at a low
// charge)
#[derive(Clone, Copy)]
pub enum Tone {
    Accent,
    Quiet,
    Own(amane::Color, amane::Color, amane::Color),
}

// фигура слева в карточке подключения / the shape on the left of the connection card
pub const HERO_SHAPE: f32 = 68.0;

// то же со своей фигурой слева (у «Питания» — фигура заряда со своими переходами) / the same with one's own shape on the left
// ("Power" uses the charge shape with its own transitions)
#[allow(clippy::too_many_arguments)]
pub fn hero_with(th: &Theme, hov: &Hover, id: &'static str, cookie: Box<dyn Widget>, title: String, sub: String, big: Option<(String, String)>,
                 w: f32, strong: bool, tone: Tone, on_click: impl Fn(amane::Button) + 'static) -> (Rectangle, f32) {
    let h = HERO;
    let d = HERO_SHAPE;
    let pad = 16.0;
    let (ink, ink_soft) = match tone {
        Tone::Accent => (th.on_accent.c(), th.on_accent.a(0.7)),
        Tone::Quiet => (th.text.c(), th.text_dim.c()),
        Tone::Own(_, i, s) => (i, s),
    };
    let x_text = pad + d + 14.0;
    let tw = w - x_text - pad;
    // значение справа внизу: его ширина отнимается у подписи, имя идёт поверх во всю ширину / the value bottom right: its width
    // is taken from the caption, the name runs above it at full width
    let (big_w, big_box): (f32, Option<Box<dyn Widget>>) = match big {
        Some((num, unit)) => {
            let n = label(num, 26.0, ink).weight(amane::Weight::Bold);
            let u = label(unit, 12.0, ink).weight(amane::Weight::Bold);
            let wid = |x: &amane::Text| match x.width() { amane::Size::Fixed(v) => v, amane::Size::Parent => 0.0 };
            let bw = wid(&n) + 3.0 + wid(&u);
            (bw + 8.0, Some(Box::new(Row::new(children![n, gap(3.0, 1.0), u]).align(amane::End))))
        }
        None => (0.0, None),
    };
    let mut layers: Vec<Box<dyn Widget>> = vec![
        Box::new(Rectangle::new().width(d).height(h).translate(pad, 0.0).align_child(Center, Center).child(Row::new(vec![cookie]))),
        Box::new(Rectangle::new().width(tw).height(26.0).translate(x_text, 16.0).align_child(amane::Start, Center)
            .child(crate::ui::para_b(title, 18.0, ink, tw, 1))),
    ];
    if !sub.is_empty() {
        layers.push(Box::new(Rectangle::new().width(tw - big_w).height(18.0).translate(x_text, h - 16.0 - 18.0).align_child(amane::Start, Center)
            .child(if strong { crate::ui::para_b(sub, 12.5, ink, tw - big_w, 1) } else { crate::ui::para(sub, 11.0, ink_soft, tw - big_w, 1) })));
    }
    if let Some(bx) = big_box {
        layers.push(Box::new(Rectangle::new().width(big_w).height(32.0).translate(w - pad - big_w, h - 11.0 - 32.0)
            .align_child(amane::End, Center).child(bx)));
    }
    let fill = match (tone, hov.is(id)) {
        (Tone::Quiet, false) => crate::theme::tone_of(th.accent, 0.30, 0.3),
        (Tone::Quiet, true) => crate::theme::tone_of(th.accent, 0.36, 0.3),
        (Tone::Accent, true) => crate::theme::tone_of(th.accent, 0.78, 0.45),
        (Tone::Accent, false) => th.accent.c(),
        (Tone::Own(p, _, _), _) => p,
    };
    (Rectangle::new().width(w).height(h).radius(crate::parts::own(22.0)).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(on_click)
        .child(amane::Stack::new(layers)), h)
}

// большой ползунок (неко, 12.11: «основное действие мини-менеджера» — звук): печенька-кнопка и толстая таблетка-дорожка той же
// высоты, как яркость в «Питании»; число — внутри дорожки справа, светлое поверх заливки и обычное поверх пустой части
// a big slider (neko, 12 Nov: "the mini-manager's main action", sound): a cookie button and a thick pill track of the same height,
// like the brightness in "Power"; the number sits inside the track on the right, light over the fill and plain over the empty part
pub fn big_slider(th: &Theme, glyph: &str, value: f32, w: f32, h: f32, muted: bool, set: impl Fn(u8) + Clone + 'static,
                  icon_click: Option<Box<dyn Fn()>>) -> Rectangle {
    // тот же ползунок M3E, что везде (неко, 15.12) / the same M3E slider as everywhere (neko, 15 Dec)
    crate::parts::m3e_slider(th, "kit-big-slider", glyph, value, w, h, muted, set, icon_click)
}

// плашка-цифра 50: значение 14 жирным, подпись 10 серым, значок / a 50 stat box: a bold 14 value, a grey 10 caption, an icon
pub fn stat(th: &Theme, glyph: &str, value: &str, caption: &str, w: f32, warn: bool) -> Rectangle {
    Rectangle::new().width(w).height(50.0).radius(12.0).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 10.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![
            icon(glyph, 12.0, if warn { th.danger.c() } else { th.accent.c() }),
            gap(8.0, 1.0),
            amane::Column::new(children![
                label(value.to_string(), 13.0, if warn { th.danger.c() } else { th.text.c() }).weight(amane::Weight::Bold).elide(),
                label(caption.to_string(), 10.0, th.text_dim.c()).elide(),
            ]).width(w - 40.0),
        ]).align(Center))
}


// ряд плашек с весами: длинному значению (адрес) — шире / a row of weighted stat boxes: a long value (an address) gets more room
pub fn stats_weighted(th: &Theme, w: f32, items: Vec<(&str, String, &str, bool)>, weights: &[f32]) -> Row {
    let n = items.len().max(1) as f32;
    let total: f32 = weights.iter().sum::<f32>().max(0.001);
    let free = w - 6.0 * (n - 1.0);
    Row::new(items.into_iter().enumerate().map(|(i, (g, v, c, warn))| {
        let sw = (free * weights.get(i).copied().unwrap_or(1.0) / total).floor();
        Box::new(stat(th, g, &v, c, sw, warn)) as Box<dyn Widget>
    }).collect()).gap(6.0)
}

// уровень сигнала — четыре столбика / signal strength: four bars
pub fn signal_bars(th: &Theme, strength: u8, active: bool) -> Row {
    let lit = match strength { 0..=20 => 1, 21..=45 => 2, 46..=70 => 3, _ => 4 };
    let on = if active { th.accent.c() } else { th.text.c() };
    Row::new((0..4).map(|i| {
        let h = 4.0 + 3.0 * i as f32;
        Box::new(Rectangle::new().width(3.0).height(13.0).align_child(Center, amane::End)
            .child(Rectangle::new().width(3.0).height(h).radius(1.0).fill(if i < lit { on } else { th.text.a(0.15) }))) as Box<dyn Widget>
    }).collect()).gap(2.0).align(amane::End)
}

// чипс-переключатель 26 / a 26 toggle chip
pub fn chip(th: &Theme, hov: &Hover, id: &'static str, glyph: &str, text: &str, on: bool, f: impl Fn() + 'static) -> Rectangle {
    let w = text_width(text, 11.0) + if glyph.is_empty() { 22.0 } else { 38.0 };
    let (bg, fg) = if on { (th.accent.c(), th.on_accent.c()) } else if hov.is(id) { (th.tonal_hi(), th.text.c()) } else { (th.surface.c(), th.text.c()) };
    let inner: Box<dyn Widget> = if glyph.is_empty() {
        Box::new(label(text.to_string(), 11.0, fg))
    } else {
        Box::new(Row::new(children![icon(glyph, 10.0, if on { fg } else { th.accent.c() }), label(text.to_string(), 11.0, fg)]).gap(6.0).align(Center))
    };
    crate::motion::pressable(Rectangle::new().width(w).height(26.0).radius(Full).fill(bg).cursor(Pointer).align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(Row::new(vec![inner]).align(Center)), id)
}


// пустая карточка с подсказкой (а не голая надпись посреди пустоты) / an empty card with a hint (not a bare label in the void)
pub fn empty_card(th: &Theme, w: f32, glyph: &str, text: &str) -> Rectangle {
    // текст переносится (до двух строк), а не вылезает: реплики голоса бывают длинными
    // the text wraps (up to two lines) instead of running out: the voice's lines can be long
    let tw = crate::ui::text_width(text, 11.0).min((w - 48.0).max(40.0));
    Rectangle::new().width(w).height(56.0).radius(14.0).fill(th.surface.c()).align_child(Center, Center)
        .child(Row::new(children![icon(glyph, 12.0, th.text_dim.c()), crate::ui::para(text.to_string(), 11.0, th.text_dim.c(), tw, 2)]).gap(8.0).align(Center))
}

// длинный список, в котором строятся только видимые строки (и по четыре про запас сверху и снизу): очередь в 1600 треков
// не собирается целиком на каждом кадре, а пустое место над и под видимым — две распорки. Строки одной высоты; прокрутка
// запускает вид заново, и он берёт новые строки (патч Аманэ 22)
// a long list that builds only the rows that show (and four spare above and below): a 1600-track queue isn't assembled
// whole on every frame, the empty room above and below is two spacers. The rows are one height; scrolling runs the view
// again, and it takes the new rows (Amane patch 22)
pub fn virtual_list(id: &'static str, count: usize, row_h: f32, gap: f32, w: f32, h: f32,
                    row: impl Fn(usize) -> Box<dyn Widget>) -> amane::ScrollArea {
    let step = row_h + gap;
    let content = if count == 0 { 0.0 } else { count as f32 * step - gap };
    let off = amane::ScrollArea::offset(id).clamp(0.0, (content - h).max(0.0));
    const SPARE: usize = 4;
    let first = ((off / step).floor() as usize).saturating_sub(SPARE).min(count);
    let last = (((off + h) / step).ceil() as usize + SPARE).min(count);
    let mut col: Vec<Box<dyn Widget>> = Vec::with_capacity(last - first + 2);
    if first > 0 {
        col.push(Box::new(Rectangle::new().width(1.0).height(first as f32 * step - gap)));
    }
    for i in first..last {
        col.push(row(i));
    }
    if last < count {
        col.push(Box::new(Rectangle::new().width(1.0).height((count - last) as f32 * step - gap)));
    }
    amane::ScrollArea::new(id, amane::Column::new(col).gap(gap).width(Parent)).width(w).height(h)
}
