use std::cell::RefCell;

use crate::Key;

use super::KeyHandler;

// the text input that typed keys go to, and what it does with them
struct Focus {
    id: &'static str,
    on_key: KeyHandler,
    // prismshell (patch 61): a multiline input also takes Up and Down
    multiline: bool,
    // prismshell (patch 70): the input's key filter is asked even about the keys an input otherwise leaves to the window
    filter: Option<crate::widgets::KeyFilter>,
}

thread_local! {
    // only one text input takes keys at a time
    static FOCUS: RefCell<Option<Focus>> = const { RefCell::new(None) };
}

pub fn set(id: &'static str, on_key: KeyHandler, multiline: bool, filter: Option<crate::widgets::KeyFilter>) {
    FOCUS.set(Some(Focus { id, on_key, multiline, filter }));
}

// prismshell (patch 61): Ctrl+V (also with Shift, as terminals do) and Shift+Insert, the chord pressed last (it is set just before
// the key reaches the focused input)
pub fn paste_held() -> bool {
    crate::last_chord().is_some_and(|chord| (chord.ctrl && chord.key == "v") || (chord.shift && chord.key == "Insert"))
}

pub fn clear() {
    FOCUS.set(None);
}

pub fn has(id: &'static str) -> bool {
    FOCUS.with_borrow(|focus| matches!(focus, Some(focus) if focus.id == id))
}

// returns whether a text input took the key
pub fn send(key: Key) -> bool {
    /*
     * a text input has no use for these, so they go on to the window's on_key.
     * prismshell (patch 61): except a paste, which arrives as Key::Other (with Ctrl held a letter has no character), and Up and
     * Down in a multiline input, which move between its lines
     */
    let multiline = FOCUS.with_borrow(|focus| focus.as_ref().is_some_and(|focus| focus.multiline));

    let to_window = match key {
        Key::Tab => true,
        Key::Other if !paste_held() => true,
        Key::Up | Key::Down if !multiline => true,
        _ => false,
    };
    if to_window {
        // prismshell (patch 70): unless the input's filter takes it (a console: history on the arrows, Tab, Ctrl+C)
        let filter = FOCUS.with_borrow(|focus| focus.as_ref().and_then(|focus| focus.filter.clone()));
        return filter.is_some_and(|f| f(key));
    }

    // prismshell (patch 37): an empty input has nothing to move through, so the arrows sideways (and Home/End) go to the window:
    // in a search-as-you-type menu they walk the grid until something is typed
    let empty = FOCUS.with_borrow(|focus| focus.as_ref().is_some_and(|focus| crate::TextInput::text(focus.id).is_empty()));
    if empty && matches!(key, Key::Left | Key::Right | Key::Home | Key::End) {
        return false;
    }

    // copied out first, so the handler is free to change the focus itself
    let on_key = FOCUS.with_borrow(|focus| focus.as_ref().map(|focus| focus.on_key.clone()));

    let Some(on_key) = on_key else {
        return false;
    };

    on_key(key);

    // escape leaves the input and still reaches the window, which may want to close
    key != Key::Escape
}
