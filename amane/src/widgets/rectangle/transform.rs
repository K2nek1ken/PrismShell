use crate::Rectangle;
use crate::graphics::{Area, Transform};

impl Rectangle {
    // clockwise, around the rectangle's center
    pub fn rotate(mut self, degrees: f32) -> Self {
        self.rotation = degrees;

        self
    }

    // around the rectangle's center, 1 keeps the size
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;

        self
    }

    // prismshell (patch 23): a scale per axis, multiplied with `scale` / a scale per axis, multiplied with `scale`
    pub fn stretch(mut self, x: f32, y: f32) -> Self {
        self.stretch = (x, y);

        self
    }

    // prismshell (patch 23): the point scale, stretch and rotation turn around, as fractions of the size (0.5, 0.5 is the
    // centre, 0, 1 the bottom left corner)
    pub fn origin(mut self, x: f32, y: f32) -> Self {
        self.origin = (x, y);

        self
    }

    // prismshell (patch 33): turns the drawing in perspective around the origin: `pitch` degrees around the horizontal axis (more:
    // the top edge goes away), `yaw` around the vertical one (more: the right edge goes away). The eye sits two sizes away.
    // Costs a canvas of its own while turned, so meant for motion; the hit area stays flat
    // prismshell (patch 33): turns the drawing in perspective; a canvas of its own while turned, meant for motion
    pub fn tilt(mut self, pitch: f32, yaw: f32) -> Self {
        self.tilt = (pitch, yaw);

        self
    }

    // moves the drawing and the hit area without changing the layout
    pub fn translate(mut self, x: f32, y: f32) -> Self {
        self.translate_x = x;
        self.translate_y = y;

        self
    }
}

// scales, then rotates, then moves, all around the origin (the center unless set otherwise)
pub fn local(rectangle: &Rectangle, area: Area) -> Transform {
    local_k(rectangle, area, 1.0)
}

// prismshell (patch 45): with an extra scale on top (the button feel); only the drawing uses it, the hit area stays put
pub fn local_k(rectangle: &Rectangle, area: Area, k: f32) -> Transform {
    let center_x = area.x + area.width * rectangle.origin.0;
    let center_y = area.y + area.height * rectangle.origin.1;

    let to_origin = Transform::from_translate(-center_x, -center_y);
    let scale = Transform::from_scale(rectangle.scale * k * rectangle.stretch.0, rectangle.scale * k * rectangle.stretch.1);
    let rotate = Transform::from_rotate(rectangle.rotation);

    let back_x = center_x + rectangle.translate_x;
    let back_y = center_y + rectangle.translate_y;

    let back = Transform::from_translate(back_x, back_y);

    to_origin
        .post_concat(scale)
        .post_concat(rotate)
        .post_concat(back)
}
