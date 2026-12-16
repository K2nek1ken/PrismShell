use std::cell::RefCell;
use std::collections::HashMap;

use swash::FontRef;

use crate::graphics::{Area, BezierPath, Color, Outline, Renderer, Transform, font};

use super::Command;

thread_local! {
    // each letter's outline, read from the font once; swash gives every font its own key
    static OUTLINES: RefCell<HashMap<(u64, u16), Option<BezierPath>>> =
        RefCell::new(HashMap::new());
}

impl Renderer {
    /*
     * letters are drawn as small cached pictures, which the gpu handles far
     * faster than outlines; only rotated or stretched text needs the outlines
     */
    pub fn text(
        &mut self,
        content: &str,
        font: FontRef<'static>,
        size: f32,
        color: Color,
        area: Area,
    ) {
        match self.transform.even_scale() {
            // prismshell (patch 50): кегль на экране — с шагом в четверть пикселя. Под анимацией масштаба («отклик» кнопок,
            // выезд всплывашек) он менялся каждый кадр, и каждая буква каждый кадр растрировалась заново под новый размер
            // и прыгала по пикселям; теперь соседние кадры попадают в тот же кегль и берут готовые картинки букв
            // prismshell (patch 50): the on-screen size in quarter-pixel steps. Under a scale animation (the buttons'
            // "feel", popups sliding in) it changed every frame, so every letter was rasterised anew for the new size each
            // frame and hopped between pixels; now neighbouring frames land on the same size and reuse the letters' pictures
            Some(scale) => self.text_pictures(content, font, (size * scale * 4.0).round() / 4.0, color, area),
            None => self.text_outlines(content, font, size, color, area),
        }
    }

    /*
     * the line starts on a whole pixel and every letter keeps its rounded
     * distance from that start, so a moving line never shimmers apart
     */
    fn text_pictures(
        &mut self,
        content: &str,
        font: FontRef<'static>,
        pixel_size: f32,
        color: Color,
        area: Area,
    ) {
        let ascent = font.metrics(font::coords(font)).scale(pixel_size).ascent;

        let start = self.transform.map(area.x, area.y);

        let line_x = start.0.round();
        let baseline = (start.1 + ascent).round();

        let mut pen = 0.0;

        // prismshell (patch 29): по кусочкам — эмодзи-последовательность приходит одной картинкой / in pieces: an emoji sequence
        // comes as one picture
        for measured in font::measure_text(font, content, pixel_size) {
            let letter_x = line_x + f32::round(pen);

            pen += measured.advance;

            self.commands.push(Command::Glyph {
                font: measured.font,
                id: measured.id,
                size: pixel_size,
                color,
                x: letter_x,
                y: baseline,
            });
        }
    }

    fn text_outlines(
        &mut self,
        content: &str,
        font: FontRef<'static>,
        size: f32,
        color: Color,
        area: Area,
    ) {
        let ascent = font.metrics(font::coords(font)).scale(size).ascent;

        let baseline = area.y + ascent;

        let mut pen_x = area.x;

        for measured in font::measure_text(font, content, size) {
            let letter_x = pen_x;

            pen_x += measured.advance;

            // a space has no outline but still moves the pen
            let Some(path) = outline(measured.font, measured.id) else {
                continue;
            };

            let face_units = measured.units;

            // fonts point y upward, the screen points it downward
            let letter_transform =
                Transform::from_row(face_units, 0.0, 0.0, -face_units, letter_x, baseline);
            let transform = letter_transform.post_concat(self.transform);

            self.commands.push(Command::Fill {
                path,
                transform,
                color,
            });
        }
    }
}

fn outline(font: FontRef<'static>, id: u16) -> Option<BezierPath> {
    let key = (font.key.value(), id);

    OUTLINES.with_borrow_mut(|outlines| {
        let path = outlines
            .entry(key)
            .or_insert_with(|| read_outline(font, id));

        path.clone()
    })
}

fn read_outline(font: FontRef<'static>, id: u16) -> Option<BezierPath> {
    font::with_context(|context| {
        // no size keeps the outline in the font's own units
        let mut scaler = context
            .builder(font)
            .normalized_coords(font::coords(font))
            .build();

        let shape = scaler.scale_outline(id)?;

        Outline::new().read(shape.path()).finish()
    })
}

// prismshell (patch 47): a line of text as SVG path data (letters' outlines), for files the shell draws without the gpu (the
// screenshot editor's export). x, y is the line's top left; returns the path data and the line's width
pub fn text_svg_path(content: &str, size: f32, family: Option<&str>, weight: crate::Weight, x: f32, y: f32) -> (String, f32) {
    use crate::graphics::Segment;
    let font = font::load_styled(family, weight, false);
    let ascent = font.metrics(font::coords(font)).scale(size).ascent;
    let baseline = y + ascent;
    let mut pen = x;
    let mut d = String::new();
    for measured in font::measure_text(font, content, size) {
        let lx = pen;
        pen += measured.advance;
        let Some(path) = outline(measured.font, measured.id) else { continue };
        let u = measured.units;
        let p = |px: f32, py: f32| format!("{:.2} {:.2}", lx + px * u, baseline - py * u);
        for s in &path.segments {
            match *s {
                Segment::MoveTo(a, b) => d.push_str(&format!("M{} ", p(a, b))),
                Segment::LineTo(a, b) => d.push_str(&format!("L{} ", p(a, b))),
                Segment::QuadTo(a, b, c, e) => d.push_str(&format!("Q{} {} ", p(a, b), p(c, e))),
                Segment::CubicTo(a, b, c, e, f, g) => d.push_str(&format!("C{} {} {} ", p(a, b), p(c, e), p(f, g))),
                Segment::Close => d.push_str("Z "),
            }
        }
    }
    (d, pen - x)
}
