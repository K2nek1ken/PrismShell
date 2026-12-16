// подсказка-«тост»: короткая таблетка у верхнего края экрана, поверх всего (и полноэкранных окон тоже).
// Для того, что надо сказать прямо сейчас и не засорять историю уведомлений: «нажми ещё раз, чтобы закрыть».
// a "toast": a short pill at the top edge of the screen, above everything (fullscreen windows too).
// For things that need saying right now without cluttering the notification history: "press again to close".

use std::time::{Duration, Instant};

use amane::{Center, Full, Layer, LayerWindow, Margin, Parent, Rectangle, Row, Service, Vertical, Zone, children};

use crate::theme::Theme;
use crate::ui::{icon, label, text_width};

#[derive(Default)]
pub struct Toast {
    glyph: String,
    text: String,
    until: Option<Instant>,
}

impl Service for Toast {
    fn new() -> Self {
        Toast::default()
    }

    fn interval() -> Duration {
        Duration::from_millis(200)
    }

    // время вышло — убрать / time's up: hide it
    fn update(&mut self) -> bool {
        match self.until {
            Some(t) if Instant::now() >= t => {
                self.until = None;
                true
            }
            _ => false,
        }
    }
}

pub fn show(glyph: &str, text: impl Into<String>, for_: Duration) {
    let mut t = Toast::write();
    t.glyph = glyph.to_string();
    t.text = text.into();
    t.until = Some(Instant::now() + for_);
}

// повторное нажатие, пока прошлое ещё выполняется (docs/dev/VOICE.md) / a repeat press while the last one is still running
pub fn already() {
    show("clock", crate::l10n::v("уже выполняется…", "ты уже нажал{а}. подожди."), Duration::from_millis(1600));
}

pub fn hide() {
    Toast::write().until = None;
}

thread_local! {
    // тост падает каплей с верхнего края и растекается в таблетку; уходит обратно вверх
    // the toast drops like a drop from the top edge and spreads into a pill; it leaves back up
    static K: std::cell::RefCell<(bool, String, String, amane::Animation)> =
        std::cell::RefCell::new((false, String::new(), String::new(), crate::motion::enter(0.0)));
}

const TOP: f32 = 24.0;

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let t = Toast::read();
    let shown = t.until.is_some();
    let (k, glyph, text) = K.with(|c| {
        let mut c = c.borrow_mut();
        if shown {
            c.1 = t.glyph.clone();
            c.2 = t.text.clone();
        }
        if c.0 != shown {
            c.0 = shown;
            crate::motion::go(&mut c.3, if shown { 1.0 } else { 0.0 });
        }
        (c.3.value(), c.1.clone(), c.2.clone())
    });
    drop(t);
    if !shown && k < 0.01 {
        return crate::popup::idle("prismshell-toast");
    }
    let w = text_width(&text, 13.0) + 70.0;
    // сначала капля (круг) падает, потом растекается вширь, текст — последним
    // first the drop (a circle) falls, then it spreads wide, the text last
    let spread = if crate::motion::reduced() { 1.0 } else { ((k - 0.25) / 0.75).clamp(0.0, 1.05) };
    let pw = 44.0 + (w - 44.0) * spread;
    let y = if crate::motion::reduced() { 0.0 } else { -(TOP + 48.0) * (1.0 - k.min(1.2)) };
    let pill = Rectangle::new().width(pw).height(44.0).radius(Full).fill(th.frame.c()).border(1.0, th.line.c())
        .translate(0.0, y).opacity(crate::motion::alpha(k)).clip()
        .align_child(Center, Center)
        .child(Rectangle::new().width(w).height(44.0).opacity(((k - 0.55) / 0.45).clamp(0.0, 1.0)).align_child(Center, Center)
            .child(Row::new(children![icon(&glyph, 15.0, th.accent.c()), label(text, 13.0, th.text.c())]).gap(10.0).align(Center)));
    LayerWindow::new()
        .width(w + 8.0)
        .height(44.0 + TOP + 8.0)
        .anchor_vertical(Vertical::Top)
        .margin(Margin { top: 0, right: 0, bottom: 0, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .click_through()
        .namespace("prismshell-toast")
        .child(Rectangle::new().width(Parent).height(Parent).padding(amane::Padding { top: TOP, right: 0.0, bottom: 0.0, left: 0.0 })
            .align_child(Center, amane::Start).child(pill))
}
