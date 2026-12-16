mod canvas;
mod column;
mod layout;
mod rectangle;
mod row;
mod scroll_area;
mod shape;
mod stack;
mod svg_icon;
mod text;
mod text_input;

use crate::Size;
use crate::graphics::{Area, Renderer};
use crate::input::Target;

pub use canvas::Canvas;
pub use column::Column;
pub use layout::{Direction, Layout};
pub use rectangle::Rectangle;
pub use row::Row;
pub use scroll_area::ScrollArea;
pub use shape::{Arc, Circle, Line, Path, Shape};
pub use stack::Stack;
pub use svg_icon::SvgIcon;
pub use text::Text;
pub use text_input::{KeyFilter, TextInput, set_default_font as set_input_font};

pub trait Widget {
    fn width(&self) -> Size;

    fn height(&self) -> Size;

    fn draw(&self, renderer: &mut Renderer, area: Area);

    fn draw_and_collect_targets(
        &self,
        renderer: &mut Renderer,
        area: Area,
        targets: &mut Vec<Target>,
    ) {
        self.draw(renderer, area);

        self.collect_targets(area, targets);

    }

    // widgets that react to the pointer add their area, containers pass theirs on to children
    fn collect_targets(&self, _: Area, _: &mut Vec<Target>) {}
}

// prismshell (patch 25): a boxed widget is a widget too, so a wrapper (a staggered list item) can take what a list holds
impl Widget for Box<dyn Widget> {
    fn width(&self) -> Size {
        self.as_ref().width()
    }

    fn height(&self) -> Size {
        self.as_ref().height()
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        self.as_ref().draw(renderer, area);
    }

    fn draw_and_collect_targets(&self, renderer: &mut Renderer, area: Area, targets: &mut Vec<Target>) {
        self.as_ref().draw_and_collect_targets(renderer, area, targets);
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        self.as_ref().collect_targets(area, targets);
    }
}
