use std::path::PathBuf;
use std::rc::Rc;

use crate::graphics::{Area, Transform};
use crate::{Button, Cursor, Key, Point, Scroll};

/*
 * shared, so the hit areas kept after a redraw
 * still work once the widget tree they came from is dropped
 */
pub type ClickHandler = Rc<dyn Fn(Button)>;
pub type HoverHandler = Rc<dyn Fn(bool)>;
pub type ScrollHandler = Rc<dyn Fn(Scroll)>;
pub type KeyHandler = Rc<dyn Fn(Key)>;
pub type PointHandler = Rc<dyn Fn(Point)>;
pub type DropHandler = Rc<dyn Fn(Vec<PathBuf>)>;

#[derive(Clone, Default)]
pub struct Handlers {
    pub click: Option<ClickHandler>,
    pub hover: Option<HoverHandler>,
    pub scroll: Option<ScrollHandler>,
    pub drag: Option<PointHandler>,
    pub motion: Option<PointHandler>,
    pub drop: Option<DropHandler>,

    // prismshell (patch 14): the end of a drag that started on this spot, wherever the pointer is let go
    pub release: Option<Rc<dyn Fn()>>,

    // not a handler, but it belongs to the same spot the pointer is over
    pub cursor: Option<Cursor>,
}

// where a widget was drawn, and what it does when the pointer uses that spot
pub struct Target {
    pub area: Area,
    pub handlers: Handlers,

    // turns a window position into the area's own space, undoing rotated, scaled or moved parents
    pub inverse: Transform,
}

impl Target {
    pub fn new(area: Area, handlers: Handlers) -> Self {
        Self {
            area,
            handlers,
            inverse: Transform::IDENTITY,
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (local_x, local_y) = self.inverse.map(x, y);

        self.area.contains(local_x, local_y)
    }

    // the position measured from the area's top-left corner
    pub fn point(&self, x: f32, y: f32) -> Point {
        let (local_x, local_y) = self.inverse.map(x, y);

        Point {
            x: local_x - self.area.x,
            y: local_y - self.area.y,
        }
    }
}

/*
 * a target that is clipped only reacts where it still shows,
 * the ones fully clipped out stay in the list so positions don't shift
 */
pub fn clip(targets: &mut [Target], area: Area) {
    for target in targets {
        // prismshell (patch 16): the clip is in the clipping widget's space, the target's area in its own; a child moved
        // inside the clip (a strip of pages shifted to the current one) was cut by the unmoved clip and took no input.
        // The clip's corners go through the target's inverse first (its bounding box, so turned children stay usable)
        let corners = [
            target.inverse.map(area.x, area.y),
            target.inverse.map(area.x + area.width, area.y),
            target.inverse.map(area.x, area.y + area.height),
            target.inverse.map(area.x + area.width, area.y + area.height),
        ];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in corners {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        target.area = target.area.intersect(Area::new(x0, y0, x1 - x0, y1 - y0));
    }
}
