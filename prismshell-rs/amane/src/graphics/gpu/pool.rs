use vello::wgpu::{
    Color, LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor, StoreOp, Texture,
    TextureUsages,
};

use super::{Gpu, texture};

/*
 * textures the size of the window are needed several times a frame,
 * so finished ones are kept and handed out again instead of allocated
 */
impl Gpu {
    // prismshell (patch 71): a canvas as it comes, not cleared: a partial frame makes only its boxes transparent
    pub(super) fn take_canvas_dirty(&mut self, width: u32, height: u32) -> Texture {
        match self.take(width, height, texture::CANVAS) {
            Some(canvas) => canvas,
            None => texture::canvas(&self.device, width, height),
        }
    }

    // a reused canvas still holds the last drawing, so it's cleared first
    pub(super) fn take_canvas(&mut self, width: u32, height: u32) -> Texture {
        let Some(canvas) = self.take(width, height, texture::CANVAS) else {
            return texture::canvas(&self.device, width, height);
        };

        self.clear(&canvas);

        canvas
    }

    // vello overwrites every pixel of it, so no clearing needed
    pub(super) fn take_scratch(&mut self, width: u32, height: u32) -> Texture {
        match self.take(width, height, texture::SCRATCH) {
            Some(scratch) => scratch,
            None => texture::scratch(&self.device, width, height),
        }
    }

    pub(super) fn give_back(&mut self, texture: Texture) {
        self.spare.push(texture);

        /*
         * prismshell: small results come in many sizes, so the oldest spares go instead of piling up. Bounded by bytes too
         * (patch 57): 24 spares of a full-screen window were ~190 MB, and a busy full-screen window (the wallpaper with a
         * spinning cassette widget) grew the shell by ~230 MB in a minute (neko's profile, 19 Nov)
         */
        const SPARE_BUDGET: u64 = 40 * 1024 * 1024;
        let bytes = |t: &Texture| u64::from(t.width()) * u64::from(t.height()) * 4;
        let mut total: u64 = self.spare.iter().map(bytes).sum();
        while self.spare.len() > 24 || (total > SPARE_BUDGET && self.spare.len() > 1) {
            let old = self.spare.remove(0);
            total -= bytes(&old);
            old.destroy();
        }
    }

    fn take(&mut self, width: u32, height: u32, usage: TextureUsages) -> Option<Texture> {
        let fits = |texture: &Texture| {
            texture.width() == width && texture.height() == height && texture.usage() == usage
        };

        let index = self.spare.iter().position(fits)?;

        Some(self.spare.swap_remove(index))
    }

    fn clear(&self, canvas: &Texture) {
        let view = texture::view(canvas);

        let attachment = RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        };

        let mut encoder = self.take_encoder();

        encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(attachment)],
            ..Default::default()
        });

        self.keep_encoder(encoder);
    }
}
