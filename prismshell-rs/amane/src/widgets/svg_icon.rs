use std::sync::Arc;

use crate::graphics::icon::IconData;
use crate::graphics::{Area, Renderer};
use crate::{Color, Size, Widget};

// prismshell (patch 11): a one-colour svg icon in a square, tinted with its colour; see graphics/icon.rs
pub struct SvgIcon {
    icon: Option<Arc<IconData>>,
    size: f32,
    color: Color,
}

impl SvgIcon {
    // none draws nothing but still takes its place, like a missing icon
    pub fn new(icon: Option<Arc<IconData>>, size: f32) -> Self {
        Self {
            icon,
            size,
            color: Color::WHITE,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;

        self
    }
}

impl Widget for SvgIcon {
    fn width(&self) -> Size {
        Size::Fixed(self.size)
    }

    fn height(&self) -> Size {
        Size::Fixed(self.size)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        if let Some(icon) = &self.icon {
            renderer.icon(area, icon, self.color);
        }
    }
}
