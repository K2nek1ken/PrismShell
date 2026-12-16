mod field;
mod fields;
mod targets;

use std::rc::Rc;

use crate::graphics::{Area, Renderer};
use crate::input::{Target, focus};
use crate::{Color, Size, Text};

use super::Widget;

use field::Field;

// shared, so the key handler kept after a redraw still reaches it
pub type TextHandler = Rc<dyn Fn(String)>;

const CURSOR_WIDTH: f32 = 1.5;

pub struct TextInput {
    // the view builds a fresh input on every redraw, so the text is kept under this name
    id: &'static str,

    placeholder: String,
    size: f32,
    color: Color,
    width: Size,

    // shows a dot in place of each letter
    password: bool,

    // prismshell (patch 61): several lines: Enter breaks the line, Ctrl+Enter submits; never shorter than `rows` lines
    multiline: bool,
    rows: usize,

    // takes the keyboard as soon as it is drawn, without a click
    focused: bool,

    on_change: Option<TextHandler>,
    on_submit: Option<TextHandler>,

    // prismshell (patch 40): a key that hit the edge (Backspace at the start, Delete at the end) and changed nothing
    on_bounce: Option<BounceHandler>,

    // prismshell (patch 70): sees every key first; true means it took the key and the input does nothing with it
    on_key: Option<KeyFilter>,

    // prismshell (patch 44): the input's own family and weight; without them the shell-wide default below
    font: Option<String>,
    weight: Option<crate::Weight>,
}

// prismshell (patch 44): the family and weight every input uses unless it sets its own, so typed text matches the rest of the UI
static DEFAULT_FONT: std::sync::Mutex<Option<(String, crate::Weight)>> = std::sync::Mutex::new(None);

pub fn set_default_font(family: &str, weight: crate::Weight) {
    *DEFAULT_FONT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((String::from(family), weight));
}

// prismshell (patch 40)
pub type BounceHandler = Rc<dyn Fn(crate::Key)>;

// prismshell (patch 70)
pub type KeyFilter = Rc<dyn Fn(crate::Key) -> bool>;

impl TextInput {
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            placeholder: String::new(),
            size: 16.0,
            color: Color::BLACK,
            width: Size::Parent,
            password: false,
            multiline: false,
            rows: 1,
            focused: false,
            on_change: None,
            on_submit: None,
            on_bounce: None,
            on_key: None,
            font: None,
            weight: None,
        }
    }

    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.width = width.into();

        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;

        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;

        self
    }

    // shown faded while the input is empty
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();

        self
    }

    // prismshell (patch 44)
    pub fn font(mut self, family: &str) -> Self {
        self.font = Some(String::from(family));

        self
    }

    // prismshell (patch 44)
    pub fn weight(mut self, weight: impl Into<crate::Weight>) -> Self {
        self.weight = Some(weight.into());

        self
    }

    // prismshell (patch 61)
    pub fn multiline(mut self) -> Self {
        self.multiline = true;

        self
    }

    // prismshell (patch 61): the fewest lines a multiline input shows
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);

        self
    }

    pub fn password(mut self) -> Self {
        self.password = true;

        self
    }

    pub fn focused(mut self) -> Self {
        self.focused = true;

        self
    }

    // replaces what the input holds, with the cursor at the end
    pub fn set_text(id: &'static str, text: &str) {
        let field = Field {
            text: String::from(text),
            cursor: text.chars().count(),
        };

        fields::set(id, field);
    }

    // prismshell (patch 40): replaces what the input holds and puts the cursor at a letter (counted in letters)
    pub fn set_text_at(id: &'static str, text: &str, cursor: usize) {
        let field = Field {
            text: String::from(text),
            cursor: cursor.min(text.chars().count()),
        };

        fields::set(id, field);
    }

    // prismshell (patch 40): where the cursor sits, in letters
    pub fn cursor(id: &'static str) -> usize {
        fields::get(id).cursor
    }

    // prismshell (patch 40): runs when Backspace at the start or Delete at the end changes nothing (a notepad joins lines then)
    pub fn on_bounce(mut self, handler: impl Fn(crate::Key) + 'static) -> Self {
        self.on_bounce = Some(Rc::new(handler));

        self
    }

    // prismshell (patch 70): a key filter in front of the input: history on the arrows, completion on Tab, Ctrl+C in a
    // console. It returns true for a key it handled; any other key goes on to the input as usual
    pub fn on_key(mut self, handler: impl Fn(crate::Key) -> bool + 'static) -> Self {
        self.on_key = Some(Rc::new(handler));

        self
    }

    // prismshell: what the input holds right now (for inputs that grow with their text)
    pub fn text(id: &'static str) -> String {
        fields::get(id).text
    }

    // runs after every change to the text, with the whole new text
    pub fn on_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));

        self
    }

    // runs when Enter is pressed
    pub fn on_submit(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));

        self
    }

    // the text as it is drawn, which hides a password
    fn shown(&self, text: &str) -> String {
        if !self.password {
            return String::from(text);
        }

        "•".repeat(text.chars().count())
    }

    fn label(&self, content: impl Into<String>, color: Color) -> Text {
        let mut text = Text::new(content).size(self.size).color(color);
        let default = DEFAULT_FONT.lock().map(|d| d.clone()).unwrap_or(None);
        if let Some(family) = self.font.as_deref().or(default.as_ref().map(|(f, _)| f.as_str())) {
            text = text.font(family);
        }
        if let Some(weight) = self.weight.or(default.map(|(_, w)| w)) {
            text = text.weight(weight);
        }
        text
    }

    // prismshell (patch 61): the height of one line in this input's font
    fn line_height(&self) -> f32 {
        match self.label("A", self.color).height() {
            Size::Fixed(height) => height,
            _ => self.size * 1.3,
        }
    }

    fn draw_cursor(&self, renderer: &mut Renderer, area: Area) {
        let field = fields::get(self.id);

        if self.multiline {
            // the cursor sits in its own line, after the letters of that line that come before it
            let (line, column) = field.line_col();

            let text = field.text.split('\n').nth(line).unwrap_or_default();
            let before = self.label(text.chars().take(column).collect::<String>(), self.color);
            let offset = before.width().resolve(area.width);

            let height = self.line_height();

            let cursor = Area::new(area.x + offset, area.y + height * line as f32, CURSOR_WIDTH, height);

            renderer.rectangle(cursor, self.color, 0.0.into());

            return;
        }

        let before = self.label(self.shown(&field.before_cursor()), self.color);
        let offset = before.width().resolve(area.width);

        let cursor = Area::new(area.x + offset, area.y, CURSOR_WIDTH, area.height);

        renderer.rectangle(cursor, self.color, 0.0.into());
    }
}

impl Widget for TextInput {
    fn width(&self) -> Size {
        self.width
    }

    fn height(&self) -> Size {
        if !self.multiline {
            return self.label("", self.color).height();
        }

        // prismshell (patch 61): as many lines as the text has, and never fewer than `rows`
        let lines = fields::get(self.id).line_lengths().len().max(self.rows);

        Size::Fixed(self.line_height() * lines as f32)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let text = fields::get(self.id).text;

        // the placeholder is the text color at half strength
        let faded = Color::rgba(self.color.r, self.color.g, self.color.b, self.color.a / 2);

        // text longer than the input is cut off at its edge
        let mut inside = renderer.group();

        if self.multiline && !text.is_empty() {
            // prismshell (patch 61): one line of text at a time, each in its own row of the input
            let height = self.line_height();

            for (index, line) in text.split('\n').enumerate() {
                let row = Area::new(area.x, area.y + height * index as f32, area.width, height);

                self.label(line, self.color).draw(&mut inside, row);
            }
        } else {
            let label = if text.is_empty() {
                self.label(self.placeholder.as_str(), faded)
            } else {
                self.label(self.shown(&text), self.color)
            };

            label.draw(&mut inside, area);
        }

        if focus::has(self.id) {
            self.draw_cursor(&mut inside, area);
        }

        renderer.clip(inside, area, 0.0.into());
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        targets::collect_targets(self, area, targets);
    }
}
