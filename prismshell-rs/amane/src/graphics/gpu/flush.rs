use vello::peniko::{self, ImageData};
use vello::wgpu::Texture;
use vello::kurbo::Affine;
use vello::{AaConfig, RenderParams, Scene};

use super::{Gpu, texture};

impl Gpu {
    // vello always clears what it draws into, so it draws apart and the result is laid on top
    pub(super) fn paint(
        &mut self,
        scene: &mut Scene,
        canvas: &Texture,
        borrowed: &mut Vec<ImageData>,
    ) {
        // prismshell: where this scene draws; asked even for an empty scene, so the next one starts afresh
        let bounds = self.take_bounds(canvas.width(), canvas.height());

        if scene.encoding().is_empty() {
            return;
        }

        // the same place in the frame usually gets the same scene as last frame
        let index = self.painting;

        self.painting += 1;

        match bounds {
            // prismshell: a small scene, drawn in its own coordinates into a texture just its size
            Some((x, y, width, height)) => {
                let mut local = Scene::new();

                local.append(scene, Some(Affine::translate((-f64::from(x), -f64::from(y)))));

                if let Some(kept) = self.unchanged(index, &local, width, height) {
                    crate::timing::note_vello(0, true);
                    self.lay_at(kept, canvas, x, y);
                } else {
                    crate::timing::note_vello(u64::from(width) * u64::from(height), false);
                    let scratch = self.render_sized(&local, width, height);

                    self.lay_at(&scratch, canvas, x, y);

                    self.keep(index, &local, scratch);
                }
            }

            None => {
                if let Some(kept) = self.unchanged(index, scene, canvas.width(), canvas.height()) {
                    crate::timing::note_vello(0, true);
                    self.lay(kept, canvas, 1.0, true);
                } else {
                    crate::timing::note_vello(u64::from(canvas.width()) * u64::from(canvas.height()), false);
                    let scratch = self.render(scene, canvas);

                    self.lay(&scratch, canvas, 1.0, true);

                    self.keep(index, scene, scratch);
                }
            }
        }

        scene.reset();

        for image in borrowed.drain(..) {
            self.vello.borrow_mut().unregister_texture(image);
        }
    }

    // the scene alone, on its own texture the size of the canvas, given back by the caller
    pub(super) fn render(&mut self, scene: &Scene, canvas: &Texture) -> Texture {
        self.render_sized(scene, canvas.width(), canvas.height())
    }

    // the scene on a texture of the given size / prismshell: smaller than the canvas for a small scene
    pub(super) fn render_sized(&mut self, scene: &Scene, width: u32, height: u32) -> Texture {
        self.keep_atlas(scene);

        let scratch = self.take_scratch(width, height);

        self.submit();

        let params = RenderParams {
            base_color: peniko::Color::TRANSPARENT,
            width,
            height,
            antialiasing_method: AaConfig::Area,
        };

        // prismshell (patch 38): a scene vello can't draw (too big, a lost device) leaves this piece empty for one frame
        if let Err(e) = self.vello.borrow_mut().render_to_texture(
            &self.device,
            &self.queue,
            scene,
            &texture::view(&scratch),
            &params,
        ) {
            eprintln!("amane: failed to draw scene: {e}");
        }

        scratch
    }

    // prismshell: a small result laid with its top-left corner at x, y, touching only its own box
    pub(super) fn lay_at(&self, source: &Texture, canvas: &Texture, x: u32, y: u32) {
        let mut encoder = self.take_encoder();

        let width = source.width().min(canvas.width().saturating_sub(x));
        let height = source.height().min(canvas.height().saturating_sub(y));

        if width > 0 && height > 0 {
            self.composite.run_in(
                &self.device,
                &mut encoder,
                &texture::view(source),
                &texture::view(canvas),
                [1.0, 1.0, x as f32, y as f32],
                [x, y, width, height],
            );
        }

        self.keep_encoder(encoder);
    }

    // prismshell (patch 33): the group's canvas laid in perspective (see warp.wgsl), only inside `rect` when given
    // prismshell (patch 34): the source starts at `at` on the window / where the source starts on the window
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lay_warped(&self, source: &Texture, canvas: &Texture, opacity: f32, back: [f32; 9], at: (u32, u32), rect: Option<[u32; 4]>) {
        if rect.is_some_and(|[_, _, w, h]| w == 0 || h == 0) {
            return;
        }
        let m = back;
        let settings = [m[0], m[1], m[2], opacity, m[3], m[4], m[5], at.0 as f32, m[6], m[7], m[8], at.1 as f32];

        let mut encoder = self.take_encoder();

        self.warp.run_with(&self.device, &mut encoder, &texture::view(source), &texture::view(canvas), &settings, rect);

        self.keep_encoder(encoder);
    }

    // prismshell (patch 34): a group's own small canvas laid faded with its corner at x, y, touching only its own box
    pub(super) fn lay_part(&self, source: &Texture, canvas: &Texture, opacity: f32, x: u32, y: u32) {
        let width = source.width().min(canvas.width().saturating_sub(x));
        let height = source.height().min(canvas.height().saturating_sub(y));

        if width == 0 || height == 0 {
            return;
        }

        let mut encoder = self.take_encoder();

        self.composite.run_in(
            &self.device,
            &mut encoder,
            &texture::view(source),
            &texture::view(canvas),
            [opacity, 0.0, x as f32, y as f32],
            [x, y, width, height],
        );

        self.keep_encoder(encoder);
    }

    pub(super) fn lay(&self, source: &Texture, canvas: &Texture, opacity: f32, premultiply: bool) {
        let premultiply = if premultiply { 1.0 } else { 0.0 };

        let mut encoder = self.take_encoder();

        self.composite.run(
            &self.device,
            &mut encoder,
            &texture::view(source),
            &texture::view(canvas),
            [opacity, premultiply, 0.0, 0.0],
        );

        self.keep_encoder(encoder);
    }
}
