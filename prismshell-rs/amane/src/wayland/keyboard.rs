use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keymap, Keysym, Modifiers, RawModifiers,
};
use xkbcommon::xkb;
use wayland_client::{
    Connection, QueueHandle,
    protocol::{wl_keyboard::WlKeyboard, wl_surface::WlSurface},
};

use crate::Key;
use crate::input::focus;

use super::WaylandState;

impl WaylandState {
    // a press or a repeat: the focused text input first, then the window's on_key
    pub(super) fn key_event(&mut self, event: KeyEvent) {
        let Some(surface) = self.keyboard_focus.clone() else {
            return;
        };

        let key = to_key(&event);

        // prismshell (patch 32): what was pressed, for whoever asks (the settings reassigning shortcuts)
        crate::chord::set_last(self.chord(&event));

        // a focused text input takes the key before the window's on_key sees it
        // prismshell (patch 38): a key handler that panics loses that key, not the shell
        if crate::safe::guarded(|| focus::send(key)).unwrap_or(true) {
            self.request_frame_on(&surface);

            return;
        }

        let Some(window) = self.window(&surface) else {
            return;
        };

        let Some(on_key) = &window.on_key else {
            return;
        };

        let _ = crate::safe::guarded(|| on_key(key));

        // a service the handler changed wakes its own readers, this window redraws for the rest
        self.request_frame_on(&surface);
    }
}

impl KeyboardHandler for WaylandState {
    // keys only say which keyboard they came from, so the focused window is kept here
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.keyboard_focus = Some(surface.clone());

        // prismshell (patch 41): which of our windows has the keyboard, by its namespace
        let name = self.window(surface).and_then(|w| match &w.role {
            super::surface::Role::Layer { settings, .. } => Some(settings.namespace),
            _ => None,
        });
        crate::chord::set_keyboard_window(name);
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        self.keyboard_focus = None;
        crate::chord::set_keyboard_window(None);

        // keys stop arriving, so no text input can stay focused
        focus::clear();

        self.request_frame_on(surface);
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key_event(event);
    }

    // prismshell (patch 41): repeats come through the keyboard's repeat callback (seat.rs), which calls key_event too
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        // prismshell (patch 32)
        self.modifiers = modifiers;
        // prismshell (patch 76): что зажато сейчас — для щелчков с Ctrl/Shift (выделение в файлах) / what's held right now, for
        // clicks with Ctrl/Shift (selection in the file manager)
        crate::chord::set_held(modifiers.ctrl, modifiers.shift, modifiers.alt);
    }

    // prismshell (patch 32): an own copy of the keymap, to name keys by the first layout without Shift
    fn update_keymap(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, keymap: Keymap<'_>) {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        self.keymap = xkb::Keymap::new_from_string(&context, keymap.as_string(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS);
    }
}

impl WaylandState {
    // prismshell (patch 32): the key as the compositor's config names it: the first layout's first level (Super+Ы is Super+s)
    fn chord(&self, event: &KeyEvent) -> crate::Chord {
        let base = self.keymap.as_ref()
            .and_then(|k| k.key_get_syms_by_level(xkb::Keycode::new(event.raw_code + 8), 0, 0).first().copied())
            .unwrap_or(event.keysym);
        crate::Chord {
            ctrl: self.modifiers.ctrl,
            alt: self.modifiers.alt,
            shift: self.modifiers.shift,
            logo: self.modifiers.logo,
            key: xkb::keysym_get_name(base),
        }
    }
}

fn to_key(event: &KeyEvent) -> Key {
    match event.keysym {
        Keysym::Return | Keysym::KP_Enter => Key::Enter,
        Keysym::Escape => Key::Escape,
        Keysym::Tab => Key::Tab,
        Keysym::BackSpace => Key::Backspace,
        Keysym::space => Key::Space,
        Keysym::Up => Key::Up,
        Keysym::Down => Key::Down,
        Keysym::Left => Key::Left,
        Keysym::Right => Key::Right,
        Keysym::Home => Key::Home,
        Keysym::End => Key::End,
        Keysym::Delete | Keysym::KP_Delete => Key::Delete,
        _ => character(event),
    }
}

// the text a key types already has shift and the keyboard layout applied
fn character(event: &KeyEvent) -> Key {
    let Some(text) = &event.utf8 else {
        return Key::Other;
    };

    let mut letters = text.chars();

    // a key that types more than one character has no single letter to give
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return Key::Other;
    };

    // with ctrl held, keys type invisible control characters
    if letter.is_control() {
        return Key::Other;
    }

    Key::Character(letter)
}
