use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use swash::FontRef;

use crate::graphics::image::Bitmap;
use crate::graphics::{Area, letter};

use super::Gpu;
use super::quads::Clips;

/*
 * prismshell (patch 29): a colour letter (an emoji) is a small picture, not a coverage mask, so it doesn't go to the letter
 * atlas: it's drawn like an image, at its own pixels on a whole pixel, and keeps its own colours
 * цветная буква (эмодзи) — маленькая картинка, а не маска покрытия, поэтому не в атлас букв: рисуется как изображение, своими
 * пикселями на целом пикселе, и цвета у неё свои
 */

// the font, the letter and the size, which change the pixels; the colour of the text doesn't
type Key = (u64, u16, u32);

// pictures kept per size; a long list of different emoji at many sizes is emptied now and then instead of growing forever
const MAX_PICTURES: usize = 1024;

thread_local! {
    static PICTURES: RefCell<HashMap<Key, Option<(Arc<Bitmap>, f32, f32)>>> = RefCell::new(HashMap::new());
}

pub(super) fn picture(font: FontRef<'static>, id: u16, size: f32) -> Option<(Arc<Bitmap>, f32, f32)> {
    let key = (font.key.value(), id, size.to_bits());

    PICTURES.with_borrow_mut(|pictures| {
        if pictures.len() >= MAX_PICTURES && !pictures.contains_key(&key) {
            pictures.clear();
        }

        pictures
            .entry(key)
            .or_insert_with(|| {
                let letter = letter::rasterize_color(font, id, size)?;

                let image = Bitmap::from_rgba(letter.width, letter.height, letter.rgba);

                Some((Arc::new(image), letter.left, letter.top))
            })
            .clone()
    })
}

impl Gpu {
    // x and y are where the letter's baseline starts, on a whole pixel
    #[allow(clippy::too_many_arguments)]
    pub(super) fn color_letter(&mut self, font: FontRef<'static>, id: u16, size: f32, x: f32, y: f32, clips: Clips) {
        let Some((image, left, top)) = picture(font, id, size) else {
            return;
        };

        // the window keeps its copy of the picture while it shows it
        self.note_shown(&image);

        let area = Area::new(x + left, y + top, image.width() as f32, image.height() as f32);

        self.quads.picture(&self.device, &self.queue, &image, area, clips);
    }
}
