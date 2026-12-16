mod atlas;
mod blur;
mod bounds;
mod clip;
mod convert;
mod cut;
pub(crate) mod damage;
mod dispatch;
mod emoji;
mod encoder;
mod flush;
mod forget;
mod glyph;
mod gradient;
mod group;
mod image;
mod paint;
mod painted;
mod pass;
mod pipeline_cache;
// prismshell (patch 34): a group on a canvas its own size / a group on a canvas its own size
mod part;
mod picture;
mod pool;
mod present;
mod quads;
mod shade;
mod shader;
mod shadow;
mod shape;
mod shared;
mod target;
mod texture;
mod wait;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use vello::peniko::ImageData;
use vello::wgpu::{
    BlendState, CommandEncoder, Device, Queue, Surface, SurfaceConfiguration, Texture,
    TextureFormat,
};

use crate::graphics::image::Bitmap;

use pass::Pass;
use shader::Shader;
use shared::Shared;

// Outlives the backend so cached GPU resources are released after every window.
pub(crate) struct Session;

impl Drop for Session {
    fn drop(&mut self) {
        shared::clear();
    }
}

/*
 * the only part of amane that knows how drawing is done,
 * vello draws the shapes and wgpu runs everything else on the gpu
 */
pub struct Gpu {
    device: Device,
    queue: Queue,

    surface: Surface<'static>,
    config: SurfaceConfiguration,

    // PrismShell (patch 67): whether the last configure took; an unconfigured surface makes wgpu panic on the next frame
    configured: bool,

    // prismshell (patch 74): the last frame found no free swapchain image in time: the compositor still holds them all
    starved: bool,

    // prismshell (patch 75): libwayland's display and surface, to make the gpu surface again after a hidden window let its
    // swapchain go (addresses, the wayland objects outlive the gpu); since patch 77 the surface is kept, these stay for a
    // surface lost for good
    #[allow(dead_code)]
    raw_display: usize,
    #[allow(dead_code)]
    raw_surface: usize,

    // one renderer for every window, see shared.rs
    vello: Rc<RefCell<vello::Renderer>>,

    // images already turned into vello's form, keyed by where the loaded image lives
    images: HashMap<usize, ImageData>,

    // images this window keeps copies of, and the ones it drew this frame
    shown: HashMap<usize, Arc<Bitmap>>,
    drawn: HashSet<usize>,

    // letters already drawn into pictures, none for letters without pixels like a space
    glyphs: HashMap<glyph::GlyphKey, Option<glyph::Glyph>>,

    quads: quads::Quads,

    // the shared count of atlas drops, and the one this window last sent its images again after
    atlas_drops: Rc<Cell<u64>>,
    atlas_seen: u64,

    // custom shaders, compiled once and kept by the path they were read from
    shaders: HashMap<PathBuf, Shader>,

    // finished window-sized textures waiting to be reused
    spare: Vec<Texture>,

    // prismshell (patch 51): the last presented frame's fingerprint and its pictures (kept alive so addresses stay unique)
    last_frame: Option<u64>,
    last_images: Vec<Arc<Bitmap>>,

    // prismshell (patch 71): last frame's canvas, its layout (see damage.rs) and the pictures that layout points at; the boxes
    // the last frame changed, for the compositor (patch 72)
    kept: Option<Texture>,
    last_items: Option<Vec<damage::Item>>,
    kept_images: Vec<Arc<Bitmap>>,
    pub(crate) last_damage: Option<Vec<[u32; 4]>>,
    pending_fresh: Option<Texture>,
    // vello results of partial frames, apart from the full frames' ones (they're matched by order)
    painted_partial: Vec<Option<painted::Painted>>,

    // last frame's vello results in the order they were painted, and how far this frame got
    painted: Vec<Option<painted::Painted>>,
    painting: usize,

    // prismshell: where the scene being gathered draws, see bounds.rs
    bounds: Option<vello::kurbo::Rect>,
    unbounded: bool,

    // the frame's jobs not mailed yet; none between frames and right after mailing
    pending: RefCell<Option<CommandEncoder>>,

    composite: Pass,
    // prismshell (patch 33): a group laid in perspective / a group laid in perspective
    warp: Pass,
    present: Pass,
    box_blur: Pass,
    erase: Pass,
}

impl Gpu {
    // the pointers are libwayland's display and surface, which have to outlive the gpu
    pub fn new(display: *mut c_void, surface: *mut c_void) -> Self {
        let instance = shared::instance(display);
        let (raw_display, raw_surface) = (display as usize, surface as usize);

        let surface = target::create(&instance, display, surface);

        let Shared {
            adapter,
            device,
            queue,
            vello,
            atlas_drops,
        } = shared::get(&instance, &surface);

        let config = target::configure(&surface, &adapter);

        // the canvas and the surface hold premultiplied colors
        let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);

        let composite = Pass::new(&device, "composite", TextureFormat::Rgba8Unorm, over);
        let warp = Pass::warp(&device, TextureFormat::Rgba8Unorm, over);
        let present = Pass::new(&device, "composite", config.format, None);
        let box_blur = Pass::new(&device, "box_blur", TextureFormat::Rgba8Unorm, None);
        let erase = cut::erase(&device);

        let quads = quads::Quads::new(&device, &queue);

        Self {
            device,
            queue,

            surface,
            config,
            configured: false,
            starved: false,
            raw_display,
            raw_surface,

            vello,

            images: HashMap::new(),
            shown: HashMap::new(),
            drawn: HashSet::new(),
            glyphs: HashMap::new(),
            quads,
            atlas_drops,
            atlas_seen: 0,

            shaders: HashMap::new(),
            spare: Vec::new(),
            last_frame: None,
            last_images: Vec::new(),

            kept: None,
            last_items: None,
            kept_images: Vec::new(),
            last_damage: None,
            pending_fresh: None,
            painted_partial: Vec::new(),

            painted: Vec::new(),
            painting: 0,

            bounds: None,
            unbounded: false,

            pending: RefCell::new(None),

            composite,
            warp,
            present,
            box_blur,
            erase,
        }
    }
}
