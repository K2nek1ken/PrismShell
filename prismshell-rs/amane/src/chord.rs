// prismshell (patch 32): сочетания клавиш для настроек — что нажали (клавиша на первой раскладке без учёта Shift, как её
// пишет конфиг композитора, и модификаторы) и «перехват»: названное окно получает все клавиши, даже сочетания самого
// композитора (протокол keyboard-shortcuts-inhibit), чтобы можно было нажать уже занятое сочетание и переназначить его
// prismshell (patch 32): key chords for the settings: what was pressed (the key on the first layout without Shift, as the
// compositor's config writes it, and the modifiers) and a "grab": the named window gets every key, even the compositor's own
// shortcuts (the keyboard-shortcuts-inhibit protocol), so an already taken shortcut can be pressed and reassigned

use std::sync::{Mutex, PoisonError};

use crate::changes;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
    // имя клавиши xkb: «a», «space», «Print», «XF86AudioPlay», «Super_L» / the xkb key name
    pub key: String,
}

impl Chord {
    // одна клавиша-модификатор сама по себе / a modifier key on its own
    pub fn is_modifier(&self) -> bool {
        matches!(self.key.as_str(), "Shift_L" | "Shift_R" | "Control_L" | "Control_R" | "Alt_L" | "Alt_R" | "Super_L"
            | "Super_R" | "Meta_L" | "Meta_R" | "Hyper_L" | "Hyper_R" | "ISO_Level3_Shift" | "Caps_Lock" | "Num_Lock")
    }
}

static LAST: Mutex<Option<Chord>> = Mutex::new(None);

// последнее нажатое сочетание: обработчик on_key окна может спросить, что именно нажали / the last pressed chord: a window's
// on_key handler can ask what exactly was pressed
// prismshell (patch 76): модификаторы, зажатые сейчас (по последнему сообщению композитора окну с фокусом)
// prismshell (patch 76): the modifiers held right now (from the compositor's last word to the focused window)
static HELD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(crate) fn set_held(ctrl: bool, shift: bool, alt: bool) {
    HELD.store(u8::from(ctrl) | u8::from(shift) << 1 | u8::from(alt) << 2, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

pub fn held() -> Held {
    let v = HELD.load(std::sync::atomic::Ordering::Relaxed);
    Held { ctrl: v & 1 != 0, shift: v & 2 != 0, alt: v & 4 != 0 }
}

pub fn last_chord() -> Option<Chord> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub(crate) fn set_last(chord: Chord) {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some(chord);
}

// просьбы перехватить клавиши (окно, вкл/выкл), выполняет цикл событий / grab requests (window, on/off), done by the event loop
pub(crate) static GRABS: Mutex<Vec<(&'static str, bool)>> = Mutex::new(Vec::new());

// окно с этим именем получает все клавиши, пока перехват включён (и пока оно в фокусе); закрытое окно перехват снимает само
// the window with this name gets every key while the grab is on (and while it's focused); a closed window drops it by itself
// снять фокус с поля ввода: иначе клавиши уйдут в него, а не окну / unfocus the text input: otherwise keys go to it, not the window
pub fn unfocus_text() {
    crate::input::focus::clear();
}

// prismshell (patch 41): the namespace of our layer window that has the keyboard now (None: another program's window, or none);
// the notepad stops editing when the keyboard leaves the desktop's window
static KEYBOARD_WINDOW: Mutex<Option<&'static str>> = Mutex::new(None);

pub(crate) fn set_keyboard_window(name: Option<&'static str>) {
    *KEYBOARD_WINDOW.lock().unwrap_or_else(PoisonError::into_inner) = name;
}

pub fn keyboard_window() -> Option<&'static str> {
    *KEYBOARD_WINDOW.lock().unwrap_or_else(PoisonError::into_inner)
}

// prismshell (patch 39): whether this text input has the keyboard now (the notepad edits a line only while its input is focused)
pub fn text_focused(id: &'static str) -> bool {
    crate::input::focus::has(id)
}

pub fn grab_keys(name: &'static str, on: bool) {
    GRABS.lock().unwrap_or_else(PoisonError::into_inner).push((name, on));
    changes::mark_all();
}
