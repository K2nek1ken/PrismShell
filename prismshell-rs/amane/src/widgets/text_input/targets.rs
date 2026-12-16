use std::rc::Rc;

use crate::graphics::Area;
use crate::input::{Cursor, Handlers, KeyHandler, Target, focus};
use crate::{Button, Key};

use super::{BounceHandler, TextHandler, TextInput, fields};

pub fn collect_targets(text_input: &TextInput, area: Area, targets: &mut Vec<Target>) {
    let id = text_input.id;
    let on_key = key_handler(text_input);

    // the handler holds this redraw's on_change and on_submit, so a focused input takes the new one
    let multiline = text_input.multiline;
    let filter = text_input.on_key.clone();

    if focus::has(id) || text_input.focused {
        focus::set(id, on_key.clone(), multiline, filter.clone());
    }

    let on_click = move |_: Button| {
        focus::set(id, on_key.clone(), multiline, filter.clone());
    };

    let handlers = Handlers {
        click: Some(Rc::new(on_click)),
        cursor: Some(Cursor::Text),
        ..Handlers::default()
    };

    targets.push(Target::new(area, handlers));
}

fn key_handler(text_input: &TextInput) -> KeyHandler {
    let id = text_input.id;

    let on_change = text_input.on_change.clone();
    let on_submit = text_input.on_submit.clone();
    let on_bounce = text_input.on_bounce.clone();
    let filter = text_input.on_key.clone();
    let password = text_input.password;
    let multiline = text_input.multiline;

    let on_key = move |key: Key| match key {
        // prismshell (patch 70): the filter goes first
        _ if filter.as_ref().is_some_and(|f| f(key)) => {}
        // prismshell (patch 61): in a multiline input Enter breaks the line and Ctrl+Enter submits
        Key::Enter if multiline && !held(|chord| chord.ctrl) => {
            insert(id, multiline, "\n", on_change.as_ref());
        }
        Key::Enter => submit(id, on_submit.as_ref(), password),
        Key::Escape => focus::clear(),
        // prismshell (patch 61): with Ctrl held a letter arrives as no key at all, so a paste is told by the chord
        Key::Other if focus::paste_held() => {
            let text = clipboard_text();

            insert(id, multiline, &text, on_change.as_ref());
        }
        _ => edit(id, key, multiline, on_change.as_ref(), on_bounce.as_ref()),
    };

    Rc::new(on_key)
}

// prismshell (patch 61): asks about the chord that was pressed last (it is set just before the key reaches the input)
fn held(check: impl Fn(&crate::Chord) -> bool) -> bool {
    crate::last_chord().is_some_and(|chord| check(&chord))
}

// prismshell (patch 61): the clipboard's text; nothing when wl-paste is missing, the clipboard holds no text or it is slow
fn clipboard_text() -> String {
    let answer = std::process::Command::new("timeout")
        .args(["1", "wl-paste", "-n", "-t", "text/plain"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();

    let Ok(answer) = answer else {
        return String::new();
    };

    if !answer.status.success() {
        return String::new();
    }

    String::from_utf8_lossy(&answer.stdout).replace("\r\n", "\n").replace('\r', "\n")
}

// prismshell (patch 61): puts text at the cursor; one line takes a paste as one line (the line breaks of a copied link
// become spaces), several lines keep theirs
fn insert(id: &'static str, multiline: bool, text: &str, on_change: Option<&TextHandler>) {
    let text = if multiline {
        text.to_string()
    } else {
        text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
    };

    let mut field = fields::get(id);

    if !field.insert_text(&text) {
        return;
    }

    let whole = field.text.clone();

    fields::set(id, field);

    if let Some(on_change) = on_change {
        on_change(whole);
    }
}

fn submit(id: &'static str, on_submit: Option<&TextHandler>, password: bool) {
    let Some(on_submit) = on_submit else {
        return;
    };

    on_submit(fields::get(id).text);

    if password {
        TextInput::set_text(id, "")
    }
}

fn edit(id: &'static str, key: Key, multiline: bool, on_change: Option<&TextHandler>, on_bounce: Option<&BounceHandler>) {
    let mut field = fields::get(id);

    let changed = if multiline { field.apply_lines(key) } else { field.apply(key) };
    let text = field.text.clone();

    // stored before the handler runs, so it reads the new text
    fields::set(id, field);

    if !changed {
        // prismshell (patch 40): Backspace at the start or Delete at the end hit the edge
        if matches!(key, Key::Backspace | Key::Delete) {
            if let Some(on_bounce) = on_bounce {
                on_bounce(key);
            }
        }

        return;
    }

    let Some(on_change) = on_change else {
        return;
    };

    on_change(text);
}
