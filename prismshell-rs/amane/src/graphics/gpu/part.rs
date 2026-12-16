// prismshell (patch 34): a group drawn on a canvas just its size. A faded or tilted group used to take a canvas the size of the
// window every frame, however small it was; now its box is measured, its commands are moved so the box starts at 0, 0, and the
// result is laid back at its place. A group whose box can't be measured (a blur or a shader inside) keeps the old way
// prismshell (patch 34): a group on a canvas its own size: measured, moved to 0, 0, drawn, laid back at its place; unmeasurable
// groups keep the whole canvas

use vello::kurbo::Rect;

use crate::graphics::Transform;
use crate::graphics::renderer::Command;

use super::bounds::command_bounds;
use super::quads::{Clip, Clips};

// what a group draws: nothing, a box, or something that can't be measured / nothing, a box, or unmeasurable
pub(super) enum Extent {
    Nothing,
    Box(Rect),
    Unknown,
}

fn join(a: Extent, b: Extent) -> Extent {
    match (a, b) {
        (Extent::Unknown, _) | (_, Extent::Unknown) => Extent::Unknown,
        (Extent::Nothing, x) | (x, Extent::Nothing) => x,
        (Extent::Box(a), Extent::Box(b)) => Extent::Box(a.union(b)),
    }
}

pub(super) fn extent(commands: &[Command]) -> Extent {
    commands.iter().fold(Extent::Nothing, |seen, command| join(seen, one(command)))
}

fn one(command: &Command) -> Extent {
    match command {
        // they read or rewrite the canvas around them / they read or rewrite the canvas around them
        Command::Blur { .. } | Command::Shader { .. } => Extent::Unknown,
        // erases inside the group, draws nothing new / erases, draws nothing new
        Command::Cut { .. } => Extent::Nothing,
        // a letter's box, roomy: its exact shape isn't known here / a roomy letter box
        Command::Glyph { size, x, y, .. } => {
            let (s, x, y) = (f64::from(*size), f64::from(*x), f64::from(*y));
            Extent::Box(Rect::new(x - s * 0.6, y - s * 1.4, x + s * 1.8, y + s * 0.6))
        }
        Command::Icon { side, x, y, .. } => {
            let (x, y) = (f64::from(*x), f64::from(*y));
            Extent::Box(Rect::new(x, y, x + f64::from(*side), y + f64::from(*side)))
        }
        Command::Group { commands, warp, .. } => match warp {
            // a tilted group inside lands somewhere else; measured as unknown to stay safe / a nested tilt: unknown
            Some(_) => Extent::Unknown,
            None => extent(commands),
        },
        // a clip shows no more than its own box / a clip shows no more than its box
        Command::Clip { commands, .. } => match (extent(commands), command_bounds(command)) {
            (Extent::Box(inner), Some(clip)) => {
                let both = inner.intersect(clip);
                if both.width() <= 0.0 || both.height() <= 0.0 { Extent::Nothing } else { Extent::Box(both) }
            }
            (inner, _) => inner,
        },
        other => match command_bounds(other) {
            Some(rect) => Extent::Box(rect),
            None => Extent::Unknown,
        },
    }
}

/*
 * the box in whole pixels inside a canvas width × height, with room for soft edges; sides rounded up to 32 so a moving group
 * keeps reusing the same canvas. None when nothing of it is on the canvas
 */
pub(super) fn snap(rect: Rect, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let left = (rect.x0.floor() - 2.0).max(0.0);
    let top = (rect.y0.floor() - 2.0).max(0.0);
    let right = (rect.x1.ceil() + 2.0).min(f64::from(width));
    let bottom = (rect.y1.ceil() + 2.0).min(f64::from(height));
    if right <= left || bottom <= top {
        return None;
    }
    let (x, y) = (left as u32, top as u32);
    let up = |v: u32| v.div_ceil(32) * 32;
    let w = up((right - left) as u32).min(width - x);
    let h = up((bottom - top) as u32).min(height - y);
    Some((x, y, w, h))
}

fn moved(t: Transform, dx: f32, dy: f32) -> Transform {
    t.post_concat(Transform::from_translate(dx, dy))
}

// the command drawn dx, dy further on the canvas / the command moved by dx, dy on the canvas
pub(super) fn shift(command: Command, dx: f32, dy: f32) -> Command {
    match command {
        Command::Icon { icon, side, color, x, y } => Command::Icon { icon, side, color, x: x + dx, y: y + dy },
        Command::Glyph { font, id, size, color, x, y } => Command::Glyph { font, id, size, color, x: x + dx, y: y + dy },
        Command::Rectangle { area, radius, transform, color } => Command::Rectangle { area, radius, transform: moved(transform, dx, dy), color },
        Command::Border { area, radius, thickness, transform, color } => {
            Command::Border { area, radius, thickness, transform: moved(transform, dx, dy), color }
        }
        Command::Fill { path, transform, color } => Command::Fill { path, transform: moved(transform, dx, dy), color },
        Command::Gradient { path, area, transform, gradient } => Command::Gradient { path, area, transform: moved(transform, dx, dy), gradient },
        Command::Stroke { path, transform, thickness, color, cap } => {
            Command::Stroke { path, transform: moved(transform, dx, dy), thickness, color, cap }
        }
        Command::Image { image, transform, area, radius, clip_transform, hole } => Command::Image {
            image,
            transform: moved(transform, dx, dy),
            area,
            radius,
            clip_transform: moved(clip_transform, dx, dy),
            hole,
        },
        Command::Shadow { area, radius, transform, color, blur } => Command::Shadow { area, radius, transform: moved(transform, dx, dy), color, blur },
        Command::InnerShadow { clip, hole, radius, transform, color, blur } => {
            Command::InnerShadow { clip, hole, radius, transform: moved(transform, dx, dy), color, blur }
        }
        Command::Shader { shader, values, area, path, transform } => Command::Shader { shader, values, area, path, transform: moved(transform, dx, dy) },
        Command::Blur { path, transform, amount } => Command::Blur { path, transform: moved(transform, dx, dy), amount },
        Command::Cut { area, radius, transform, strength } => Command::Cut { area, radius, transform: moved(transform, dx, dy), strength },
        Command::Group { commands, opacity, warp } => Command::Group {
            commands: commands.into_iter().map(|c| shift(c, dx, dy)).collect(),
            opacity,
            warp: warp.map(|m| crate::graphics::perspective::moved(m, dx, dy)),
        },
        Command::Clip { area, radius, transform, commands } => Command::Clip {
            area,
            radius,
            transform: moved(transform, dx, dy),
            commands: commands.into_iter().map(|c| shift(c, dx, dy)).collect(),
        },
    }
}

pub(super) fn shift_clips(clips: Clips, dx: f32, dy: f32) -> Clips {
    let one = |c: Option<Clip>| {
        c.map(|mut c| {
            c.area.x += dx;
            c.area.y += dy;
            c
        })
    };
    Clips { outer: one(clips.outer), inner: one(clips.inner) }
}
