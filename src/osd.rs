// OSD громкости и яркости — «ящик» из середины правой рамки с вертикальными ползунками (как в старом шелле).
// Показывается, когда громкость/яркость поменялась откуда угодно (клавиши, гарнитура, другая программа),
// кроме панели — там проценты и так видны. Пока курсор над ящиком, он не прячется; ползунки можно тянуть и крутить колесом
// the volume and brightness OSD: a "drawer" from the middle of the right frame with vertical sliders (as in the old shell).
// It shows when volume/brightness changed from anywhere (keys, a headset, another program),
// except the bar, which already shows the percent. While the cursor is over the drawer it stays; sliders can be dragged and scrolled

use std::time::{Duration, Instant};

use amane::{
    Animation, Audio, Brightness, Center, Color, Column, End, Horizontal, InputArea, Layer, LayerWindow,
    Margin, Parent, Rectangle, Row, Service, Zone, children,
};

use crate::theme::Theme;
use crate::ui::{Corner, ear, gap, volume_icon};

const H: f32 = 230.0; // высота ящика / the drawer's height
const BIG_R: f32 = 28.0; // скругление внешних углов ящика / the drawer's outer corner radius
const SLIDER_W: f32 = 44.0;
const SLIDER_H: f32 = H - 32.0;
const HOLD: Duration = Duration::from_millis(1600);

pub struct Osd {
    shown: bool,
    hovered: bool,
    until: Instant,
    quiet_until: Instant,
    // первые секунды после запуска молчим: сервисы только прочитали начальные значения
    // silent for the first seconds after start: the services have only just read their initial values
    ready_at: Instant,
    last: Option<(u8, bool, u8)>,
    pub width: Animation,
}

impl Service for Osd {
    fn new() -> Self {
        let now = Instant::now();
        Osd {
            shown: false,
            hovered: false,
            until: now,
            quiet_until: now,
            ready_at: now + Duration::from_millis(2500),
            last: None,
            width: crate::motion::enter(0.0),
        }
    }

    fn interval() -> Duration {
        Duration::from_millis(100)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        let cur = {
            let a = Audio::read();
            (a.volume(), a.muted())
        };
        let bright = Brightness::read().percent();
        let cur = (cur.0, cur.1, bright);
        let mut changed = false;
        if self.last != Some(cur) {
            if self.last.is_some() && now >= self.ready_at && now >= self.quiet_until {
                self.open(now);
                changed = true;
            }
            self.last = Some(cur);
        }
        if self.shown && now > self.until && !self.hovered {
            self.shown = false;
            crate::motion::follow(&mut self.width, 0.0);
            changed = true;
        }
        changed
    }
}

impl Osd {
    fn open(&mut self, now: Instant) {
        self.shown = true;
        self.until = now + HOLD;
        crate::motion::follow(&mut self.width, drawer_w(Brightness::read().present()));
    }
}

fn drawer_w(brightness: bool) -> f32 {
    if brightness { 124.0 } else { 70.0 }
}

// громкость поменяли на панели — OSD не нужен / the volume was changed on the bar, no OSD needed
pub fn quiet() {
    Osd::write().quiet_until = Instant::now() + Duration::from_millis(700);
}

// тянут ползунок — не прятать / a slider is being dragged, don't hide
fn poke() {
    let mut o = Osd::write();
    let now = Instant::now();
    o.open(now);
}

fn vslider(th: &Theme, value: f32, glyph: &'static str, set: fn(u8), icon_click: Option<fn()>, step: fn(i32)) -> Rectangle {
    // тот же ползунок M3E, только стоя (неко, 15.12) / the same M3E slider, standing (neko, 15 Dec)
    crate::parts::m3e_vslider(th, value, glyph, SLIDER_W, SLIDER_H, move |v| { set(v); poke(); },
        icon_click.map(|f| Box::new(move || f()) as Box<dyn Fn()>), move |d| { step(d); poke(); })
}

fn set_volume(v: u8) {
    if Audio::read().muted() {
        Audio::toggle_mute();
    }
    Audio::set_volume(v);
}

pub(crate) fn step_volume(d: i32) {
    let v = Audio::read().volume() as i32;
    set_volume((v + d).clamp(0, 100) as u8);
}

fn step_brightness(d: i32) {
    let v = Brightness::read().percent() as i32;
    Brightness::set((v + d).clamp(1, 100) as u8);
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let osd = Osd::read();
    let audio = Audio::read();
    let bright = Brightness::read();

    // перелёт пружины не шире окна / the spring's overshoot no wider than the window
    let ww = osd.width.value().min(drawer_w(bright.present()));
    if ww < 0.5 && !osd.shown {
        return crate::popup::idle("prismshell-osd");
    }
    let w = drawer_w(bright.present());
    let r = th.frame_r;
    let rr = r.min(ww / 2.0);
    let cur = BIG_R.min(ww / 2.0);

    let vol = if audio.muted() { 0.0 } else { audio.volume() as f32 / 100.0 };
    let mut sliders = vec![Box::new(vslider(&th, vol, volume_icon(audio.volume(), audio.muted()), set_volume,
                                            Some(|| Audio::toggle_mute()), step_volume)) as Box<dyn amane::Widget>];
    if bright.present() {
        sliders.push(Box::new(vslider(&th, bright.percent() as f32 / 100.0, "sun", Brightness::set, None, step_brightness)));
    }
    let k = (ww / w).clamp(0.0, 1.0);

    let body = Rectangle::new()
        .width(ww)
        .height(H)
        .fill(th.frame.c())
        .radius_top_left(cur)
        .radius_bottom_left(cur)
        .clip()
        .align_child(Center, Center)
        .on_hover(|inside| {
            let mut o = Osd::write();
            o.hovered = inside;
            if !inside {
                o.until = Instant::now() + HOLD;
            }
        })
        .child(Rectangle::new().width(w).height(H).opacity(k).align_child(Center, Center)
            .child(Row::new(sliders).gap(12.0).align(Center)));

    let drawer = Column::new(children![
        Row::new(children![gap(Parent, rr), ear(&th, rr, Corner::BottomRight)]).width(ww),
        body,
        Row::new(children![gap(Parent, rr), ear(&th, rr, Corner::TopRight)]).width(ww),
    ])
    .width(ww);

    LayerWindow::new()
        .width(w)
        .height(H + 2.0 * r)
        .anchor_horizontal(Horizontal::Right)
        .margin(Margin { top: 0, right: th.frame_t as i32, bottom: 0, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("prismshell-osd")
        // клики — только по самому ящику, мимо него — в окна под ним
        // clicks only on the drawer itself, everything else goes to the windows below
        .input_region(vec![InputArea { x: (w - ww) as i32, y: r as i32, width: ww.ceil() as i32, height: H as i32 }])
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill(Color::TRANSPARENT)
                .align_child(End, Center)
                .child(drawer),
        )
}
