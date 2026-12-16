use smithay_client_toolkit::shell::wlr_layer::LayerSurface;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::wl_callback::{self, WlCallback},
    protocol::wl_region::{self, WlRegion},
};

use crate::scale::ScaleFactor;
use crate::{InputArea, LayerWindow};

use super::{
    WaylandState,
    layer::{self, Settings},
    surface::{Content, OpenWindow, Role},
};

impl OpenWindow {
    // settings changed by input or services reach the compositor before anything is drawn
    pub fn update_surface(&mut self, content: &Content) {
        // a normal window's title and size are only read when it opens
        let Content::Layer(window) = content else {
            return;
        };

        self.update_input_region(window);

        // the compositor sizes lock screens itself, and never lets them hide
        let Role::Layer {
            surface: layer_surface,
            settings: current,
        } = &mut self.role
        else {
            return;
        };

        let settings = Settings::from(window);

        if settings == *current {
            return;
        }

        let was_visible = current.visible;
        let layer_changed = current.layer != settings.layer;

        // prismshell: a new raise token means a fresh surface, made after this round of events
        if settings.raise != current.raise && settings.visible {
            self.reopen = true;

            return;
        }

        *current = settings;

        // the rest waits until the window shows again, which sends every setting
        if !settings.visible {
            if was_visible {
                self.hide();
            }

            return;
        }

        /*
         * a commit without a buffer also shows a hidden window again,
         * the compositor answers with a configure and drawing starts there
         */
        layer::apply(layer_surface, &settings, self.scale_factor, layer_changed);

        self.role.commit();
    }

    // only a changed region is sent, it takes effect with the next commit like the rest
    pub fn update_input_region(&mut self, window: &LayerWindow) {
        if window.input_region == self.input_region {
            return;
        }

        self.input_region = window.input_region.clone();

        let surface = self.role.wl_surface();

        // no region set means the whole window takes the pointer again
        let Some(areas) = &self.input_region else {
            surface.set_input_region(None);

            return;
        };

        let region = self.compositor.create_region(&self.qh, ());

        for area in areas {
            let area = scaled_region(*area, self.scale_factor);
            region.add(area.x, area.y, area.width, area.height);
        }

        surface.set_input_region(Some(&region));

        // the surface keeps its own copy, so the region can go right away
        region.destroy();
    }

    fn hide(&mut self) {
        /*
         * prismshell (patch 73): unmapping resets the layer surface, and the compositor forgets the configures it already
         * sent; one still on its way would be acked and end the connection with "wrong configure serial" (mango, on hiding a
         * window right as something changed). Configures until the sync below comes back are from before the reset and are
         * dropped (vendor/smithay-client-toolkit). Only a mapped surface resets: hiding one never shown keeps its configure
         */
        let resetting = match &self.role {
            Role::Layer { surface, .. } if self.mapped => {
                surface.begin_reset();
                Some(surface.clone())
            }
            _ => None,
        };
        self.mapped = false;
        self.starved = false;

        // taking the buffer away unmaps the window and gives back its reserved space
        self.role.wl_surface().attach(None, 0, 0);
        self.gpu.forget_frame();

        self.role.commit();

        // prismshell (patch 75): hidden, the window lets its swapchain go (graphics/gpu/present.rs)
        self.gpu.release();

        if let Some(surface) = resetting {
            super::DISPLAY.with(|d| match d.borrow().as_ref() {
                Some(display) => {
                    display.sync(&self.qh, ResetDone(surface));
                }
                None => surface.end_reset(),
            });
        }

        // nothing is drawn until showing the window brings a new configure
        self.width = 0;
        self.height = 0;

        // a frame callback asked for before hiding may never come
        self.frame_requested = false;
    }
}

// round outward so a fractional scale does not leave the edge of a clickable area out
fn scaled_region(area: InputArea, scale_factor: ScaleFactor) -> InputArea {
    let factor = f64::from(scale_factor.get());
    let x = (f64::from(area.x) * factor).floor() as i32;
    let y = (f64::from(area.y) * factor).floor() as i32;
    let right = ((f64::from(area.x) + f64::from(area.width)) * factor).ceil() as i32;
    let bottom = ((f64::from(area.y) + f64::from(area.height)) * factor).ceil() as i32;

    InputArea {
        x,
        y,
        width: if area.width > 0 {
            right.saturating_sub(x)
        } else {
            0
        },
        height: if area.height > 0 {
            bottom.saturating_sub(y)
        } else {
            0
        },
    }
}

// a region never sends events, but wayland-client still needs somewhere to send them
// prismshell (patch 73): the compositor has handled the unmapping commit, configures from now on are real again
pub struct ResetDone(LayerSurface);

impl Dispatch<WlCallback, ResetDone> for WaylandState {
    fn event(
        _: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        data: &ResetDone,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            data.0.end_reset();
        }
    }
}

impl Dispatch<WlRegion, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &WlRegion,
        _: wl_region::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_input_regions_cover_their_edges_and_preserve_empty_areas() {
        let area = InputArea {
            x: 1,
            y: -1,
            width: 3,
            height: 2,
        };

        assert_eq!(scaled_region(area, ScaleFactor::default()), area);
        assert_eq!(
            scaled_region(area, ScaleFactor::new(1.5)),
            InputArea {
                x: 1,
                y: -2,
                width: 5,
                height: 4
            },
        );

        let empty = InputArea {
            width: 0,
            height: 0,
            ..area
        };
        let scaled = scaled_region(empty, ScaleFactor::new(1.5));
        assert_eq!((scaled.width, scaled.height), (0, 0));
    }
}
