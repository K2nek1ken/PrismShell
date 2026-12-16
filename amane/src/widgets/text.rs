mod lines;

use swash::FontRef;

use crate::graphics::{Area, Renderer, font};
use crate::{Color, Size, Weight};

use super::Widget;

use lines::Rules;

pub struct Text {
    content: String,
    size: f32,
    color: Color,
    font: Option<String>,
    weight: Weight,
    // prismshell (patch 39): the italic face of the family, when it has one
    italic: bool,
    rules: Rules,

    // sized by the letters' own shapes instead of their advance, so an icon centers exactly
    tight: bool,
}

impl Text {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            size: 16.0,
            color: Color::BLACK,
            font: None,
            weight: Weight::Regular,
            italic: false,
            rules: Rules::default(),
            tight: false,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;

        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;

        self
    }

    pub fn font(mut self, family: &str) -> Self {
        self.font = Some(String::from(family));

        self
    }

    pub fn weight(mut self, weight: impl Into<Weight>) -> Self {
        self.weight = weight.into();

        self
    }

    // prismshell (patch 39): the family's italic face; a family without one stays upright
    pub fn italic(mut self) -> Self {
        self.italic = true;

        self
    }

    pub fn wrap(mut self) -> Self {
        self.rules.wrap = true;

        self
    }

    pub fn elide(mut self) -> Self {
        self.rules.elide = true;

        self
    }

    pub fn max_lines(mut self, count: usize) -> Self {
        self.rules.max_lines = Some(count);

        self
    }

    // prismshell (patch 12): every line centred in the text's area
    pub fn center(mut self) -> Self {
        self.rules.center = true;

        self
    }

    pub fn tight(mut self) -> Self {
        self.tight = true;

        self
    }

    // how tall it is once laid out in this width, for wrapped text whose height depends on it
    pub fn height_in(&self, width: f32) -> f32 {
        let font = self.face();

        let arranged = lines::arrange(&self.content, font, self.size, width, self.rules);

        lines::stack_height(font, self.size, arranged.len())
    }

    fn face(&self) -> FontRef<'static> {
        font::load_styled(self.font.as_deref(), self.weight, self.italic)
    }
}

impl Widget for Text {
    fn width(&self) -> Size {
        // wrapped or elided text takes the width it is given and fits itself into it
        if self.rules.wrap || self.rules.elide || self.rules.center {
            return Size::Parent;
        }

        if self.tight {
            let (left, right) = lines::ink(&self.content, self.face(), self.size);

            return Size::Fixed(right - left);
        }

        Size::Fixed(lines::measure(&self.content, self.face(), self.size))
    }

    fn height(&self) -> Size {
        /*
         * the width is only known when drawing,
         * so wrapped text without a line limit cannot know its height yet
         */
        let count = match (self.rules.wrap, self.rules.max_lines) {
            (false, _) => 1,
            (true, Some(count)) => count,
            (true, None) => return Size::Parent,
        };

        Size::Fixed(lines::stack_height(self.face(), self.size, count))
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let font = self.face();

        // the ink starts at the area's left edge, not the pen
        let area = if self.tight {
            let (left, _) = lines::ink(&self.content, font, self.size);

            Area::new(area.x - left, area.y, area.width, area.height)
        } else {
            area
        };

        let arranged = lines::arrange(&self.content, font, self.size, area.width, self.rules);

        let line_height = lines::height(font, self.size);
        let spacing = lines::spacing(font, self.size);

        let mut top = area.y;

        for line in arranged {
            let left = if self.rules.center {
                area.x + ((area.width - lines::measure(&line, font, self.size)) / 2.0).max(0.0)
            } else {
                area.x
            };

            let line_area = Area::new(left, top, area.width, line_height);

            renderer.text(&line, font, self.size, self.color, line_area);

            top += spacing;
        }
    }
}
