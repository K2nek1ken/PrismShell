mod command;
mod effect;
pub mod fingerprint;
mod shape;
mod text;

use super::{Area, Corners, Transform};

pub use command::Command;
pub use effect::VALUE_ROWS;
pub use text::text_svg_path;

/*
 * collects what widgets draw as commands,
 * so no part of amane outside the gpu backend knows how drawing is done
 */
pub struct Renderer {
    commands: Vec<Command>,
    transform: Transform,
}

impl Renderer {
    pub fn new(scale: f32) -> Self {
        // widgets measure in logical pixels, the buffer in real ones
        let horizontal_scale = scale;
        let vertical_scale = scale;

        let transform = Transform::from_scale(horizontal_scale, vertical_scale);

        Self {
            commands: Vec::new(),
            transform,
        }
    }

    pub fn finish(self) -> Vec<Command> {
        self.commands
    }

    pub fn group(&self) -> Self {
        Self {
            commands: Vec::new(),
            transform: self.transform,
        }
    }

    pub fn blend(&mut self, group: Renderer, opacity: f32) {
        // rendering an invisible object is a waste of resource
        if opacity <= 0.0 {
            return;
        }

        let cuts = group
            .commands
            .iter()
            .any(|command| matches!(command, Command::Cut { .. }));

        // a plain group draws the same inline, and only a separate group costs the gpu extra
        if opacity == 1.0 && !cuts {
            self.commands.extend(group.commands);

            return;
        }

        self.commands.push(Command::Group {
            commands: group.commands,
            opacity,
            warp: None,
        });
    }

    // prismshell (patch 33): the group laid in perspective: what it drew inside `area` lands on the corners `to` (clockwise from
    // the top left, in the same space as the area). Flat or folded corners lay it as it is
    // prismshell (patch 33): the group laid in perspective, what it drew inside `area` landing on the corners `to`
    pub fn warp(&mut self, group: Renderer, area: Area, to: super::perspective::Quad, opacity: f32) {
        if opacity <= 0.0 {
            return;
        }
        let device = |q: super::perspective::Quad| q.map(|(x, y)| self.transform.map(x, y));
        let from = device(super::perspective::corners(area));
        match super::perspective::back(from, device(to)) {
            Some(back) => self.commands.push(Command::Group {
                commands: group.commands,
                opacity,
                warp: Some(back),
            }),
            None => self.blend(group, opacity),
        }
    }

    // what the group drew only shows inside the rounded rectangle
    pub fn clip(&mut self, group: Renderer, area: Area, radius: Corners) {
        // an empty rectangle shows none of the group
        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::Clip {
            area,
            radius,
            transform: self.transform,
            commands: group.commands,
        });
    }

    // everything drawn inside goes through the local transform before the renderer's own
    pub fn transformed(&mut self, local: Transform, draw: impl FnOnce(&mut Renderer)) {
        let outer = self.transform;

        self.transform = local.post_concat(outer);

        draw(self);

        self.transform = outer;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::ScaleFactor;
    use crate::{Color, Parent, Rectangle};

    #[test]
    fn frames_combine_global_and_output_scales_in_drawing() {
        let root = Rectangle::new()
            .width(Parent)
            .height(Parent)
            .fill(Color::BLUE);
        let frame = crate::frame::build(&root, 300, 150, 1.25, ScaleFactor::new(1.5));
        let commands = frame.renderer.finish();
        let Command::Rectangle {
            area, transform, ..
        } = commands[0]
        else {
            panic!("expected a rectangle");
        };

        assert_eq!(area, Area::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(transform.map(area.width, area.height), (375.0, 187.5));
    }
}
