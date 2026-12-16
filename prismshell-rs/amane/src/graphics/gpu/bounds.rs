use vello::kurbo::{Rect, Shape};

use crate::graphics::renderer::Command;
use crate::graphics::{Area, Transform};

use super::Gpu;
use super::convert::{affine, bezier};

/*
 * prismshell (patch 10): where the scene vello is gathering actually draws. A small scene (a ring, an icon)
 * then renders into a texture just its size instead of the whole canvas, and is laid at its place. Because
 * that small scene is kept in its own coordinates, moving it by whole pixels (a page sliding by) still finds
 * last frame's result, so a moved ring is laid again instead of drawn again
 */
impl Gpu {
    pub(super) fn note_bounds(&mut self, command: &Command) {
        match command_bounds(command) {
            Some(rect) => {
                self.bounds = Some(match self.bounds {
                    Some(seen) => seen.union(rect),
                    None => rect,
                });
            }
            None => self.unbounded = true,
        }
    }

    // something drew where it couldn't be measured (a blurred copy, a turned letter): use the whole canvas
    pub(super) fn note_unbounded(&mut self) {
        self.unbounded = true;
    }

    /*
     * the gathered scene's box in whole device pixels inside the canvas, and starts over for the next
     * scene; none when it couldn't be measured or covers most of the canvas anyway
     */
    pub(super) fn take_bounds(&mut self, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
        let bounds = self.bounds.take();

        if std::mem::replace(&mut self.unbounded, false) {
            return None;
        }

        let bounds = bounds?;

        // a little room for antialiased edges
        let left = (bounds.x0.floor() - 2.0).max(0.0);
        let top = (bounds.y0.floor() - 2.0).max(0.0);
        let right = (bounds.x1.ceil() + 2.0).min(f64::from(width));
        let bottom = (bounds.y1.ceil() + 2.0).min(f64::from(height));

        if right <= left || bottom <= top {
            return None;
        }

        let (w, h) = ((right - left) as u32, (bottom - top) as u32);

        // past about half the canvas a box saves little, and the whole canvas keeps the old way
        if u64::from(w) * u64::from(h) * 2 > u64::from(width) * u64::from(height) {
            return None;
        }

        Some((left as u32, top as u32, w, h))
    }
}

fn rect(area: Area) -> Rect {
    Rect::new(
        f64::from(area.x),
        f64::from(area.y),
        f64::from(area.x + area.width),
        f64::from(area.y + area.height),
    )
}

fn placed(local: Rect, transform: Transform) -> Rect {
    affine(transform).transform_rect_bbox(local)
}

// prismshell (patch 34): also measures groups for their own canvas (part.rs) / also measures groups (part.rs)
pub(super) fn command_bounds(command: &Command) -> Option<Rect> {
    Some(match command {
        Command::Rectangle { area, transform, .. } | Command::Border { area, transform, .. } => {
            placed(rect(*area), *transform)
        }

        Command::Fill { path, transform, .. } | Command::Gradient { path, transform, .. } => {
            placed(bezier(path).bounding_box(), *transform)
        }

        Command::Stroke {
            path,
            transform,
            thickness,
            ..
        } => {
            // half the line sticks out on each side, a square or round cap as far again
            let out = f64::from(*thickness);

            placed(bezier(path).bounding_box().inflate(out, out), *transform)
        }

        // the image only shows inside its rounded rectangle
        Command::Image {
            area,
            clip_transform,
            ..
        } => placed(rect(*area), *clip_transform),

        Command::Shadow {
            area,
            transform,
            blur,
            ..
        } => {
            let out = f64::from(*blur) * 3.0;

            placed(rect(*area).inflate(out, out), *transform)
        }

        Command::InnerShadow {
            clip, transform, ..
        } => placed(bezier(clip).bounding_box(), *transform),

        // prismshell (patch 34): a clip's own box (what's inside is measured apart) / a clip's own box
        Command::Clip { area, transform, .. } => placed(rect(*area), *transform),

        _ => return None,
    })
}
