use vello::wgpu::{CurrentSurfaceTexture, ErrorFilter, Extent3d, Origin3d, SurfaceTexture, TexelCopyTextureInfo, TextureAspect};

use super::damage::{self, Damage};

use crate::graphics::renderer::Command;

use super::{Gpu, texture, wait::wait};

impl Gpu {
    // prismshell (patch 51): the window was unmapped, so its next frame must be drawn whatever it looks like
    pub fn forget_frame(&mut self) {
        self.last_frame = None;
        self.last_images.clear();
        // prismshell (patch 71): an unmapped window's next frame starts from a clean canvas
        if let Some(k) = self.kept.take() {
            self.give_back(k);
        }
        self.last_items = None;
        self.kept_images.clear();
    }

    /*
     * prismshell (patch 75): a hidden window lets its swapchain go. Every window kept three full buffers (and their sync
     * objects) while hidden: neko's shell held 120 dmabufs and 240 syncobjs for ~40 windows, most of them hidden menus and
     * popups, and ran out of video memory ("lost the gpu (Out of memory)", crash.log) and of open files. A fresh, unconfigured
     * surface holds nothing; the next frame configures it again (a few ms when the window is shown)
     */
    /*
     * prismshell (patch 77): the surface itself is kept and only shrunk to 1×1. Making a fresh VkSurface on every hide had
     * Mesa ask the compositor for dmabuf feedback anew each time, and every answer carried a format table fd that stayed
     * open in the shell: hundreds a minute while popups came and went (crash.log, 14–15 Dec, "dmabuf formats"), even with
     * mango's per-surface feedback off. A 1×1 swapchain holds next to nothing, and showing the window configures the real
     * size again
     */
    pub fn release(&mut self) {
        self.forget_frame();
        if self.configured && (self.config.width > 1 || self.config.height > 1) {
            self.config.width = 1;
            self.config.height = 1;
            self.configure_surface();
        }
        self.configured = false;
        self.starved = false;
        self.spare.clear();
    }

    // PrismShell (patch 67): configure and find out whether it took. A surface the compositor already dropped (a protocol
    // error, a closed layer) fails with "Surface does not support the adapter's queue family", and wgpu then panics in
    // get_current_texture instead of returning an error: that ended the shell (crash.log, 22 Nov, 4 Dec, 9 Dec)
    fn configure_surface(&mut self) -> bool {
        let scope = self.device.push_error_scope(ErrorFilter::Validation);
        self.surface.configure(&self.device, &self.config);
        let error = wait(scope.pop());
        if let Some(e) = &error {
            eprintln!("amane: couldn't configure a window's surface, skipping its frames ({e})");
        }
        self.configured = error.is_none();
        self.configured
    }

    // false when the frame was skipped, so nothing was committed
    pub fn draw(&mut self, commands: Vec<Command>, width: u32, height: u32) -> bool {
        // a size of zero can't be configured; the compositor sends the real one soon
        if width == 0 || height == 0 {
            return false;
        }

        if self.config.width != width || self.config.height != height || !self.configured {
            self.config.width = width;
            self.config.height = height;

            if !self.configure_surface() {
                return false;
            }

            // spares and kept results of the old size would never fit again
            self.spare.clear();
            self.painted.clear();
            self.painted_partial.clear();
            self.last_frame = None;
            self.kept = None;
            self.last_items = None;
        }

        // prismshell (patch 51): the same picture as the one on screen isn't drawn again (AMANE_NOSKIP=1 turns it off, to compare)
        let mut images = Vec::new();
        let print = crate::graphics::renderer::fingerprint::of(&commands, &mut images);
        if print.is_some() && print == self.last_frame && std::env::var_os("AMANE_NOSKIP").is_none() {
            return false;
        }

        // prismshell (patch 71): what changed since the last frame; AMANE_FULL=1 always redraws whole, to compare
        let mut keep = Vec::new();
        let items = damage::items(&commands, &mut keep);
        let kept_fits = self.kept.as_ref().is_some_and(|k| k.width() == width && k.height() == height);
        let damage = match (&self.last_items, &items) {
            (Some(old), Some(new)) if kept_fits && std::env::var_os("AMANE_FULL").is_none() => damage::diff(old, new, width, height),
            _ => Damage::Full,
        };
        // prismshell (patch 71): with AMANE_FRAMES, why a frame was drawn whole
        if damage == Damage::Full && crate::timing::enabled() && std::env::var_os("AMANE_FRAMES").is_some() {
            let why = if items.is_none() { "blur/shader" } else if !kept_fits { "first frame or new size" } else { "big or unmeasured change" };
            eprintln!("  whole: {why}");
        }
        if damage == Damage::None {
            self.last_frame = print;
            self.last_images = images;
            return false;
        }

        let Some(frame) = self.next_frame() else {
            return false;
        };

        self.painting = 0;

        self.quads.start_frame();

        let partial = matches!(damage, Damage::Boxes(_));
        let canvas = match &damage {
            Damage::Boxes(boxes) => {
                // only what touches the boxes, on a fresh canvas, then exactly the boxes onto the kept one
                let kept = self.kept.take().expect("a kept canvas of this size");
                let check = damage::checking().then(|| commands.clone());
                // only the boxes need to start transparent: what lands outside them is never copied
                let fresh = self.take_canvas_dirty(width, height);
                let clear: Vec<super::quads::Clip> = boxes.iter().map(|b| super::quads::Clip {
                    area: crate::graphics::Area::new(b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32),
                    radius: crate::graphics::Corners::from(0.0),
                }).collect();
                let mut encoder = self.take_encoder();
                self.quads.erase_boxes(&self.device, &mut encoder, &fresh, &clear);
                self.keep_encoder(encoder);
                std::mem::swap(&mut self.painted, &mut self.painted_partial);
                self.run(damage::cull(commands, boxes), &fresh);
                let mut encoder = self.take_encoder();
                for b in boxes {
                    let at = Origin3d { x: b[0], y: b[1], z: 0 };
                    encoder.copy_texture_to_texture(
                        TexelCopyTextureInfo { texture: &fresh, mip_level: 0, origin: at, aspect: TextureAspect::All },
                        TexelCopyTextureInfo { texture: &kept, mip_level: 0, origin: at, aspect: TextureAspect::All },
                        Extent3d { width: b[2], height: b[3], depth_or_array_layers: 1 },
                    );
                }
                self.keep_encoder(encoder);
                self.pending_fresh = Some(fresh);
                if let Some(all) = check {
                    // the same frame drawn whole on its own canvas, then both read back and compared
                    std::mem::swap(&mut self.painted, &mut self.painted_partial);
                    let whole = self.take_canvas(width, height);
                    self.run(all, &whole);
                    self.submit();
                    let (a, b) = (damage::read(&self.device, &self.queue, &kept), damage::read(&self.device, &self.queue, &whole));
                    let (n, at) = damage::compare(&a, &b, width);
                    if n > 0 {
                        eprintln!("amane: damage check: {n} pixels differ in {at:?}, boxes {boxes:?} ({width}x{height})");
                    } else {
                        eprintln!("amane: damage check ok, boxes {boxes:?}");
                    }
                    self.give_back(whole);
                    std::mem::swap(&mut self.painted, &mut self.painted_partial);
                }
                kept
            }
            _ => {
                if let Some(old) = self.kept.take() {
                    self.give_back(old);
                }
                let canvas = self.take_canvas(width, height);
                self.run(commands, &canvas);
                canvas
            }
        };
        crate::timing::note_damage(match &damage {
            Damage::Boxes(b) => b.iter().map(|b| u64::from(b[2]) * u64::from(b[3])).sum(),
            _ => u64::from(width) * u64::from(height),
        });
        self.last_damage = match damage {
            Damage::Boxes(b) => Some(b),
            _ => None,
        };

        let target = frame.texture.create_view(&Default::default());

        let mut encoder = self.take_encoder();

        self.present.run(
            &self.device,
            &mut encoder,
            &texture::view(&canvas),
            &target,
            [1.0, 0.0, 0.0, 0.0],
        );

        self.keep_encoder(encoder);

        self.submit();

        if let Some(fresh) = self.pending_fresh.take() {
            self.give_back(fresh);
        }

        if partial {
            // the pictures outside the boxes are still on screen: nothing is forgotten until the next full frame
            self.drawn.clear();
            self.forget_unpainted();
            std::mem::swap(&mut self.painted, &mut self.painted_partial);
        } else {
            self.forget_unshown();
            self.forget_unpainted();
        }

        self.kept = Some(canvas);
        self.last_items = items;
        self.kept_images = keep;

        self.last_frame = print;
        self.last_images = images;

        // prismshell (patch 72): the boxes that changed go with the frame to the compositor (none: all of it)
        wgpu_hal::vulkan::set_next_present_damage(self.last_damage.clone());

        // presenting attaches the frame to the wayland surface and commits it
        self.queue.present(frame);

        true
    }

    // prismshell (patch 74): see OpenWindow::starved
    pub fn starved(&self) -> bool {
        self.starved
    }

    fn next_frame(&mut self) -> Option<SurfaceTexture> {
        self.starved = false;
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) => Some(frame),

            CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),

            // the swapchain no longer fits the surface, a fresh one takes its place
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                if !self.configure_surface() {
                    return None;
                }

                match self.surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(frame) => Some(frame),

                    _ => None,
                }
            }

            // a hidden or busy window skips this frame, the next redraw catches up
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                self.starved = true;
                None
            }

            // already reported to the gpu error log, and the next redraw tries again
            CurrentSurfaceTexture::Validation => None,
        }
    }
}
