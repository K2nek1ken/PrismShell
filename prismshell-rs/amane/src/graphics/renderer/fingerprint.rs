// prismshell (patch 51): отпечаток кадра — чтобы не рисовать заново то же самое. Окно перерисовывается, когда меняется любая
// служба, которую оно читало (наведение, часы, ступицы кассеты…), но картинка часто выходит та же до пикселя: панель при
// наведении внутри всплывашки, обои при смене часов. Тогда видеокарта не трогается вовсе — раньше полноэкранные окна
// гоняли её по каждому такому поводу и отнимали время у окна, с которым работают.
// Кадр со своим шейдером считается всегда новым: шейдер может читать время сам
// prismshell (patch 51): a frame's fingerprint, so the same picture isn't drawn again. A window redraws whenever any service it
// read changes (hover, the clock, the cassette's hubs…), yet the picture often comes out the same to the pixel: the bar on a
// hover inside a popup, the wallpaper on a clock tick. Then the GPU isn't touched at all; full-screen windows used to run it
// on every such occasion and take time away from the window being used.
// A frame with a custom shader always counts as new: the shader may read the time on its own

use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;

use crate::graphics::image::Bitmap;

use crate::graphics::{Area, BezierPath, Color, Corners, Gradient, Transform};
use crate::graphics::path::Segment;

use super::Command;

// keep собирает картинки кадра: пока они живы, их адреса не достанутся новым картинкам, и сравнение по адресу честное
// keep gathers the frame's pictures: while they live, their addresses can't go to new pictures, so comparing by address is fair
pub fn of(commands: &[Command], keep: &mut Vec<Arc<Bitmap>>) -> Option<u64> {
    let mut h = DefaultHasher::new();
    walk(commands, &mut h, keep).then(|| h.finish())
}

fn f(h: &mut DefaultHasher, v: f32) {
    h.write_u32(v.to_bits());
}

fn area(h: &mut DefaultHasher, a: Area) {
    for v in [a.x, a.y, a.width, a.height] {
        f(h, v);
    }
}

fn corners(h: &mut DefaultHasher, c: Corners) {
    for v in [c.top_left, c.top_right, c.bottom_right, c.bottom_left] {
        f(h, v);
    }
}

fn transform(h: &mut DefaultHasher, t: Transform) {
    for v in [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty] {
        f(h, v);
    }
}

fn color(h: &mut DefaultHasher, c: Color) {
    h.write(&[c.r, c.g, c.b, c.a]);
}

fn path(h: &mut DefaultHasher, p: &BezierPath) {
    h.write_usize(p.segments.len());
    for s in &p.segments {
        match *s {
            Segment::MoveTo(a, b) => { h.write_u8(0); f(h, a); f(h, b); }
            Segment::LineTo(a, b) => { h.write_u8(1); f(h, a); f(h, b); }
            Segment::QuadTo(a, b, c, d) => { h.write_u8(2); for v in [a, b, c, d] { f(h, v); } }
            Segment::CubicTo(a, b, c, d, e, g) => { h.write_u8(3); for v in [a, b, c, d, e, g] { f(h, v); } }
            Segment::Close => h.write_u8(4),
        }
    }
}

fn gradient(h: &mut DefaultHasher, g: &Gradient) {
    let stops = match g {
        Gradient::Linear { angle, stops } => { h.write_u8(0); f(h, *angle); stops }
        Gradient::Radial { stops } => { h.write_u8(1); stops }
    };
    for (at, c) in stops {
        f(h, *at);
        color(h, *c);
    }
}

// false — кадр не сравнить (свой шейдер) / false: the frame can't be compared (a custom shader)
fn walk(commands: &[Command], h: &mut DefaultHasher, keep: &mut Vec<Arc<Bitmap>>) -> bool {
    h.write_usize(commands.len());
    for c in commands {
        match c {
            Command::Icon { icon, side, color: col, x, y } => {
                h.write_u8(1); h.write_u64(icon.key); h.write_usize(std::sync::Arc::as_ptr(icon) as usize);
                h.write_u32(*side); color(h, *col); f(h, *x); f(h, *y);
            }
            Command::Glyph { font, id, size, color: col, x, y } => {
                h.write_u8(2); h.write_u64(font.key.value()); h.write_u32(font.offset); h.write_u16(*id);
                f(h, *size); color(h, *col); f(h, *x); f(h, *y);
            }
            Command::Rectangle { area: a, radius, transform: t, color: col } => {
                h.write_u8(3); area(h, *a); corners(h, *radius); transform(h, *t); color(h, *col);
            }
            Command::Border { area: a, radius, thickness, transform: t, color: col } => {
                h.write_u8(4); area(h, *a); corners(h, *radius); f(h, *thickness); transform(h, *t); color(h, *col);
            }
            Command::Fill { path: p, transform: t, color: col } => {
                h.write_u8(5); path(h, p); transform(h, *t); color(h, *col);
            }
            Command::Gradient { path: p, area: a, transform: t, gradient: g } => {
                h.write_u8(6); path(h, p); area(h, *a); transform(h, *t); gradient(h, g);
            }
            Command::Stroke { path: p, transform: t, thickness, color: col, cap } => {
                h.write_u8(7); path(h, p); transform(h, *t); f(h, *thickness); color(h, *col); h.write_u8(*cap as u8);
            }
            Command::Image { image, transform: t, area: a, radius, clip_transform, hole } => {
                // та же картинка — тот же общий буфер пикселей / the same picture is the same shared pixel buffer
                h.write_u8(8); h.write_usize(Arc::as_ptr(image) as usize); h.write_usize(Arc::as_ptr(&image.pixels) as usize);
                keep.push(image.clone());
                transform(h, *t); area(h, *a); corners(h, *radius); transform(h, *clip_transform); f(h, *hole);
            }
            Command::Shadow { area: a, radius, transform: t, color: col, blur } => {
                h.write_u8(9); area(h, *a); corners(h, *radius); transform(h, *t); color(h, *col); f(h, *blur);
            }
            Command::InnerShadow { clip, hole, radius, transform: t, color: col, blur } => {
                h.write_u8(10); path(h, clip); area(h, *hole); corners(h, *radius); transform(h, *t); color(h, *col); f(h, *blur);
            }
            Command::Shader { .. } => return false,
            Command::Blur { path: p, transform: t, amount } => {
                h.write_u8(12); path(h, p); transform(h, *t); f(h, *amount);
            }
            Command::Cut { area: a, radius, transform: t, strength } => {
                h.write_u8(13); area(h, *a); corners(h, *radius); transform(h, *t); f(h, *strength);
            }
            Command::Group { commands, opacity, warp } => {
                h.write_u8(14); f(h, *opacity);
                if let Some(w) = warp {
                    for v in w { f(h, *v); }
                }
                if !walk(commands, h, keep) {
                    return false;
                }
            }
            Command::Clip { area: a, radius, transform: t, commands } => {
                h.write_u8(15); area(h, *a); corners(h, *radius); transform(h, *t);
                if !walk(commands, h, keep) {
                    return false;
                }
            }
        }
    }
    true
}
