use vello::Scene;
use vello::kurbo::Affine;
use vello::peniko::{Fill, ImageData, Mix};
use vello::wgpu::Texture;

use crate::graphics::renderer::Command;
use crate::graphics::{Area, Corners, Transform};

use super::Gpu;
use super::convert::bezier;
use super::quads::{Clip, Clips};

/*
 * rectangles, borders and letters go to the quads, anything else to vello;
 * whichever was gathering is drawn first when the other takes over, so
 * everything still lands on the canvas in order
 */
impl Gpu {
    // draws each command over what the commands before it left on the canvas
    pub(super) fn run(&mut self, commands: Vec<Command>, canvas: &Texture) {
        self.run_clipped(commands, canvas, Clips::default());
    }

    fn run_clipped(&mut self, commands: Vec<Command>, canvas: &Texture, clips: Clips) {
        let mut scene = Scene::new();

        // blurred copies vello reads from, dropped once the scene using them is drawn
        let mut borrowed = Vec::new();

        self.gather(commands, canvas, clips, &mut scene, &mut borrowed);

        self.flush(&mut scene, canvas, &mut borrowed);
    }

    fn gather(
        &mut self,
        commands: Vec<Command>,
        canvas: &Texture,
        clips: Clips,
        scene: &mut Scene,
        borrowed: &mut Vec<ImageData>,
    ) {
        for command in commands {
            // prismshell (patch 52): what lies wholly outside the clips isn't drawn at all. A long list in a scroll area used
            // to draw every row, hidden ones too, and each row's shape split the drawing into another vello scene: the VPN
            // with a big subscription went through ~44 scenes a frame (neko, 15 Nov: "it's something inside the manager")
            if hidden_by(clips, &command) {
                continue;
            }
            match route(&command) {
                Route::Canvas => {
                    self.flush(scene, canvas, borrowed);

                    self.change_canvas(command, canvas, scene, borrowed);
                }

                Route::OwnCanvas => {
                    self.flush(scene, canvas, borrowed);

                    self.draw_on_own_canvas(command, canvas, clips);
                }

                Route::QuadClip(clip) => {
                    let Command::Clip { commands, .. } = command else {
                        unreachable!("only clips are routed as quad clips");
                    };

                    self.gather(commands, canvas, clips.within(clip), scene, borrowed);
                }

                Route::Quads => {
                    self.paint_pending_vello(scene, canvas, borrowed);

                    self.add_to_quads(command, clips);
                }

                Route::Vello => self.add_to_vello(scene, command, canvas, clips),
            }
        }
    }

    // runs a blur, cut or shader on what the canvas holds so far
    fn change_canvas(
        &mut self,
        command: Command,
        canvas: &Texture,
        scene: &mut Scene,
        borrowed: &mut Vec<ImageData>,
    ) {
        match command {
            Command::Blur {
                path,
                transform,
                amount,
            } => {
                // the blurred copy lands in the scene unmeasured / prismshell: so the scene uses the whole canvas
                self.note_unbounded();

                let blurred = self.blur(canvas, scene, &path, transform, amount);

                borrowed.extend(blurred);
            }

            Command::Cut {
                area,
                radius,
                transform,
                strength,
            } => {
                if let Some(shape) = device_mask(area, radius, transform) {
                    let mut encoder = self.take_encoder();

                    self.quads
                        .erase(&self.device, &mut encoder, canvas, shape, strength);

                    self.keep_encoder(encoder);
                } else if let Some(path) = area.trace(radius) {
                    self.cut(canvas, &path, transform, strength);
                }
            }

            Command::Shader {
                shader,
                values,
                area,
                path,
                transform,
            } => self.shade(canvas, &shader, &values, area, path.as_ref(), transform),

            _ => unreachable!("only blurs, cuts and shaders change the canvas"),
        }
    }

    /*
     * a faded group is drawn on its own canvas and laid down faded as one, so
     * where its parts overlap they don't show through each other; a clip holding
     * a blur, cut or shader is drawn apart too, so those only see the clip's drawing
     */
    fn draw_on_own_canvas(&mut self, command: Command, canvas: &Texture, clips: Clips) {
        // prismshell (patch 34): a group goes on a canvas its own size when it can be measured / a measurable group: own size
        let command = match command {
            Command::Group { commands, opacity, warp } => match super::part::extent(&commands) {
                super::part::Extent::Nothing => return,
                super::part::Extent::Box(rect) => {
                    if let Some(part) = super::part::snap(rect, canvas.width(), canvas.height()) {
                        self.draw_group(commands, opacity, warp, part, canvas, clips);
                    }
                    return;
                }
                super::part::Extent::Unknown => Command::Group { commands, opacity, warp },
            },
            other => other,
        };

        let (commands, opacity, clipped_to, warp) = match command {
            Command::Group { commands, opacity, warp } => (commands, opacity, None, warp),

            Command::Clip {
                area,
                radius,
                transform,
                commands,
            } => (commands, 1.0, Some((area, radius, transform)), None),

            _ => unreachable!("only groups and clips are drawn on their own canvas"),
        };

        let own = self.take_canvas(canvas.width(), canvas.height());

        // prismshell (patch 33): a group in perspective is drawn flat and whole, then turned; the clips around it only keep the
        // turned picture inside their box (their rounding is skipped)
        // prismshell (patch 33): drawn flat and whole, then turned; the clips around keep it inside their box
        if let Some(back) = warp {
            self.run_clipped(commands, &own, Clips::default());
            self.lay_warped(&own, canvas, opacity, back, (0, 0), clip_box(clips, canvas));
            self.give_back(own);
            return;
        }

        self.run_clipped(commands, &own, clips);

        if let Some((area, radius, transform)) = clipped_to
            && let Some(path) = area.trace(radius)
        {
            self.trim(&own, &path, transform);
        }

        self.lay(&own, canvas, opacity, false);

        self.give_back(own);
    }

    /*
     * prismshell (patch 34): the group on a canvas the size of its box (x, y, w, h): its commands are moved so the box starts at
     * 0, 0, and the result goes back to its place, faded or tilted; a tilted one only touches where it lands
     */
    fn draw_group(
        &mut self,
        commands: Vec<Command>,
        opacity: f32,
        warp: Option<[f32; 9]>,
        (x, y, w, h): (u32, u32, u32, u32),
        canvas: &Texture,
        clips: Clips,
    ) {
        let own = self.take_canvas(w, h);
        let (dx, dy) = (-(x as f32), -(y as f32));
        let commands: Vec<Command> = commands.into_iter().map(|c| super::part::shift(c, dx, dy)).collect();

        match warp {
            Some(back) => {
                self.run_clipped(commands, &own, Clips::default());
                let land = crate::graphics::perspective::landing(back, x as f32, y as f32, w as f32, h as f32)
                    .map(|(lx, ly, lw, lh)| vello::kurbo::Rect::new(f64::from(lx), f64::from(ly), f64::from(lx + lw), f64::from(ly + lh)))
                    .and_then(|r| super::part::snap(r, canvas.width(), canvas.height()))
                    .map(|(lx, ly, lw, lh)| [lx, ly, lw, lh]);
                let rect = match (land, clip_box(clips, canvas)) {
                    (Some(a), Some(b)) => Some(overlap(a, b)),
                    (a, b) => a.or(b),
                };
                self.lay_warped(&own, canvas, opacity, back, (x, y), rect);
            }
            None => {
                self.run_clipped(commands, &own, super::part::shift_clips(clips, dx, dy));
                self.lay_part(&own, canvas, opacity, x, y);
            }
        }

        self.give_back(own);
    }

    // route only sends commands here that move and scale without turning
    fn add_to_quads(&mut self, command: Command, clips: Clips) {
        match command {
            Command::Rectangle {
                area,
                radius,
                transform,
                color,
            } => {
                let scale = transform.even_scale().unwrap_or(1.0);

                let area = device_area(area, transform);

                self.quads
                    .rectangle(area, radius.map(|corner| corner * scale), color, clips);
            }

            Command::Border {
                area,
                radius,
                thickness,
                transform,
                color,
            } => {
                let scale = transform.even_scale().unwrap_or(1.0);

                let area = device_area(area, transform);

                self.quads.border(
                    area,
                    radius.map(|corner| corner * scale),
                    thickness * scale,
                    color,
                    clips,
                );
            }

            Command::Glyph {
                font,
                id,
                size,
                color,
                x,
                y,
            } => {
                // prismshell (patch 29): цветная буква (эмодзи) — картинкой, со своими цветами / a colour letter (an emoji) as a
                // picture, in its own colours
                if crate::graphics::font::is_color(font) {
                    self.color_letter(font, id, size, x, y, clips);
                } else {
                    self.quads.letter(&self.queue, font, id, size, color, x, y, clips);
                }
            }

            Command::Image {
                image,
                transform,
                area,
                radius,
                clip_transform,
                ..
            } => {
                self.note_shown(&image);

                // the image's own pixels, stretched by its transform onto the canvas
                let size = Area::new(0.0, 0.0, image.width() as f32, image.height() as f32);

                let placement = device_area(size, transform);

                let shape = device_clip(area, radius, clip_transform);

                let clips = match shape {
                    Some(shape) => clips.within(shape),
                    None => clips,
                };

                self.quads
                    .picture(&self.device, &self.queue, &image, placement, clips);
            }

            Command::Icon {
                icon,
                side,
                color,
                x,
                y,
            } => self.quads.icon(&self.queue, &icon, side, color, x, y, clips),

            _ => unreachable!("only rectangles, borders, letters and images go to the quads"),
        }
    }

    // vello's drawing so far goes down first, so the quads land on top of it
    fn paint_pending_vello(
        &mut self,
        scene: &mut Scene,
        canvas: &Texture,
        borrowed: &mut Vec<ImageData>,
    ) {
        if !scene.encoding().is_empty() {
            self.paint(scene, canvas, borrowed);
        }
    }

    // and the other way round, with the quads' clip handed to vello
    fn add_to_vello(
        &mut self,
        scene: &mut Scene,
        command: Command,
        canvas: &Texture,
        clips: Clips,
    ) {
        self.draw_quads(canvas);

        let mut paths = Vec::new();

        for clip in [clips.outer, clips.inner].into_iter().flatten() {
            // an empty clip shows nothing of what is inside it
            let Some(path) = clip.area.trace(clip.radius) else {
                return;
            };

            paths.push(path);
        }

        for path in &paths {
            scene.push_layer(
                Fill::NonZero,
                Mix::Normal,
                1.0,
                Affine::IDENTITY,
                &bezier(path),
            );
        }

        self.note_bounds(&command);

        self.add(scene, command, canvas);

        for _ in &paths {
            scene.pop_layer();
        }
    }

    fn flush(&mut self, scene: &mut Scene, canvas: &Texture, borrowed: &mut Vec<ImageData>) {
        self.draw_quads(canvas);

        self.paint(scene, canvas, borrowed);
    }

    // the quads gathered so far, written onto the frame's encoder
    fn draw_quads(&mut self, canvas: &Texture) {
        let mut encoder = self.take_encoder();

        self.quads.draw(&self.device, &mut encoder, canvas);

        self.keep_encoder(encoder);
    }
}

// where a command is drawn, decided before anything is drawn
enum Route {
    // blurs, cuts and shaders work on what the canvas already holds
    Canvas,

    // a faded group, or a clip holding a blur, cut or shader
    OwnCanvas,

    // a clip the quads apply themselves, its commands routed like any others
    QuadClip(Clip),

    // rectangles, borders, letters and images that move and scale without turning
    Quads,

    // paths, gradients, shadows, and anything turned or stretched
    Vello,
}

fn route(command: &Command) -> Route {
    match command {
        Command::Blur { .. } | Command::Cut { .. } | Command::Shader { .. } => Route::Canvas,

        Command::Group { .. } => Route::OwnCanvas,

        Command::Clip { commands, .. } if needs_own_canvas(commands) => Route::OwnCanvas,

        Command::Clip {
            area,
            radius,
            transform,
            ..
        } => match device_clip(*area, *radius, *transform) {
            Some(clip) => Route::QuadClip(clip),

            // a rotated clip is left to vello, with everything inside it
            None => Route::Vello,
        },

        Command::Rectangle { transform, .. } | Command::Border { transform, .. } => {
            if transform.even_scale().is_some() {
                Route::Quads
            } else {
                Route::Vello
            }
        }

        Command::Glyph { .. } | Command::Icon { .. } => Route::Quads,

        Command::Image {
            transform,
            clip_transform,
            hole,
            ..
        } => {
            // prismshell (patch 31): the quads clip only to a rounded rectangle, a hole needs vello / the quads clip only to a
            // rounded rectangle, a hole needs vello
            if *hole <= 0.0 && straight(*transform) && clip_transform.even_scale().is_some() {
                Route::Quads
            } else {
                Route::Vello
            }
        }

        Command::Fill { .. }
        | Command::Gradient { .. }
        | Command::Stroke { .. }
        | Command::Shadow { .. }
        | Command::InnerShadow { .. } => Route::Vello,
    }
}

// prismshell (patch 52): whether a command lies wholly outside the clips (in device pixels); unmeasured ones are kept
fn hidden_by(clips: Clips, command: &Command) -> bool {
    if clips.outer.is_none() && clips.inner.is_none() {
        return false;
    }
    let bounds = match command {
        // буква — с запасом: кегль влево-вправо и вверх, полкегля вниз / a letter, with room: a size each way, half below
        Command::Glyph { size, x, y, .. } => vello::kurbo::Rect::new(
            f64::from(x - size), f64::from(y - size * 1.5), f64::from(x + size * 2.0), f64::from(y + size * 0.6)),
        Command::Icon { side, x, y, .. } => vello::kurbo::Rect::new(
            f64::from(*x), f64::from(*y), f64::from(x + *side as f32), f64::from(y + *side as f32)),
        Command::Blur { .. } | Command::Cut { .. } | Command::Shader { .. } | Command::Group { .. } => return false,
        other => match super::bounds::command_bounds(other) {
            Some(rect) => rect,
            None => return false,
        },
    };
    [clips.outer, clips.inner].into_iter().flatten().any(|clip| {
        let a = clip.area;
        bounds.x1 <= f64::from(a.x) || bounds.y1 <= f64::from(a.y)
            || bounds.x0 >= f64::from(a.x + a.width) || bounds.y0 >= f64::from(a.y + a.height)
    })
}

// blurs, cuts and shaders work on the canvas itself, so a clip holding one draws on a canvas of its own
fn needs_own_canvas(commands: &[Command]) -> bool {
    commands.iter().any(|command| match command {
        Command::Blur { .. } | Command::Cut { .. } | Command::Shader { .. } => true,
        Command::Group { commands, .. } | Command::Clip { commands, .. } => {
            needs_own_canvas(commands)
        }
        _ => false,
    })
}

// prismshell (patch 34): where two pixel boxes overlap (x, y, width, height) / where two boxes overlap
fn overlap(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    let (x0, y0) = (a[0].max(b[0]), a[1].max(b[1]));
    let (x1, y1) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

// prismshell (patch 33): the box both clips leave open, in whole pixels (x, y, width, height); none without clips
fn clip_box(clips: Clips, canvas: &Texture) -> Option<[u32; 4]> {
    let mut b = (0.0f32, 0.0f32, canvas.width() as f32, canvas.height() as f32);
    let mut any = false;
    for clip in [clips.outer, clips.inner].into_iter().flatten() {
        any = true;
        let a = clip.area;
        b = (b.0.max(a.x), b.1.max(a.y), b.2.min(a.x + a.width), b.3.min(a.y + a.height));
    }
    if !any {
        return None;
    }
    let (x0, y0) = (b.0.max(0.0).floor() as u32, b.1.max(0.0).floor() as u32);
    let (x1, y1) = (b.2.max(0.0).ceil() as u32, b.3.max(0.0).ceil() as u32);
    Some([x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)])
}

// moves and scales without turning or flipping, each side may scale differently
fn straight(transform: Transform) -> bool {
    let turned = transform.kx != 0.0 || transform.ky != 0.0;
    let flipped = transform.sx <= 0.0 || transform.sy <= 0.0;

    !turned && !flipped
}

fn device_area(area: Area, transform: Transform) -> Area {
    Area::new(
        area.x * transform.sx + transform.tx,
        area.y * transform.sy + transform.ty,
        area.width * transform.sx,
        area.height * transform.sy,
    )
}

fn device_clip(area: Area, radius: Corners, transform: Transform) -> Option<Clip> {
    let scale = transform.even_scale()?;

    Some(Clip {
        area: device_area(area, transform),
        radius: radius.map(|corner| corner * scale),
    })
}

fn device_mask(area: Area, radius: Corners, transform: Transform) -> Option<Clip> {
    let shape = device_clip(area, radius, transform)?;

    // subpixel masks need area coverage; distance-based edges would erase too much
    if shape.area.width <= 1.0 || shape.area.height <= 1.0 {
        return None;
    }

    Some(shape)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_masks_in_device_pixels_and_keeps_subpixel_masks_in_vello() {
        let area = Area::new(10.0, 20.0, 80.0, 80.0);
        let radius = Corners::from(40.0);
        let mask = device_mask(area, radius, Transform::from_scale(1.25, 1.25)).unwrap();

        assert_eq!(mask.area, Area::new(12.5, 25.0, 100.0, 100.0));
        assert_eq!(mask.radius, Corners::from(50.0));
        assert!(device_mask(area, radius, Transform::from_scale(0.01, 0.01)).is_none());
        assert!(
            device_mask(
                Area::new(4.25, 4.25, 0.5, 0.5),
                Corners::from(0.25),
                Transform::IDENTITY,
            )
            .is_none()
        );
        assert!(device_mask(area, radius, Transform::from_rotate(45.0)).is_none());
        assert!(device_mask(area, radius, Transform::from_scale(1.0, 2.0)).is_none());
    }
}
