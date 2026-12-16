/*
 * prismshell (patch 71): redrawing only what changed. A frame is laid out flat: each drawn thing with its place on the canvas
 * (in device pixels) and a hash of what it is, clips it sits in included. Comparing with last frame's list gives the boxes where
 * something appeared, went or changed. The window keeps last frame's canvas; for each box the commands touching it are drawn
 * on a fresh canvas (the others dropped whole, nothing clipped, so nested rounded clips stay exact) and exactly that box is
 * copied over the kept canvas. Inside the box the pixels are the same as a full redraw would give, outside nothing is touched.
 * A frame with a blur (it reads pixels around itself) or a custom shader (it may follow the time) is drawn whole as before; a cut only changes its own box, so it is an ordinary item; so is anything that
 * can't be measured, or a change over most of the window. The boxes also go to the compositor (patch 72), so mango redraws
 * and re-blurs only them instead of the whole surface
 */

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use vello::kurbo::Rect;

use crate::graphics::image::Bitmap;
use crate::graphics::renderer::Command;
use crate::graphics::{Area, Corners, Transform};

// one drawn thing: what it is (with its clips) and where, none when it can't be measured
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    hash: u64,
    rect: Option<Rect>,
}

#[derive(Debug, PartialEq)]
pub enum Damage {
    // the same picture
    None,
    Full,
    // boxes in whole device pixels: x, y, width, height
    Boxes(Vec<[u32; 4]>),
}

// more boxes than this merge (the closest first); each costs one small copy, the compositor takes a list of any length
const MAX_BOXES: usize = 32;
// past this share of the window a full redraw is as cheap
const MOST: f64 = 0.6;

// the frame laid out flat; none when it holds a blur, a cut or a custom shader (they read the canvas)
pub fn items(commands: &[Command], keep: &mut Vec<Arc<Bitmap>>) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    walk(commands, 0, None, keep, &mut out).then_some(out)
}

fn walk(commands: &[Command], context: u64, clip: Option<Rect>, keep: &mut Vec<Arc<Bitmap>>, out: &mut Vec<Item>) -> bool {
    for command in commands {
        match command {
            // a blur reads pixels around itself, a shader may follow the time: those frames are drawn whole. A cut only changes
            // pixels inside its own box, so with everything touching the box replayed in order it comes out the same
            Command::Blur { .. } | Command::Shader { .. } => return false,
            Command::Clip { area, radius, transform, commands } => {
                let own = placed(*area, *transform);
                let mut h = DefaultHasher::new();
                context.hash(&mut h);
                clip_key(&mut h, *area, *radius, *transform);
                let inner = Some(match clip {
                    Some(c) => c.intersect(own),
                    None => own,
                });
                if !walk(commands, h.finish(), inner, keep, out) {
                    return false;
                }
            }
            Command::Group { commands, warp, .. } => {
                // a group is laid down as one: it changes as a whole
                if has_canvas_ops(commands) {
                    return false;
                }
                let rect = if warp.is_some() { None } else { union_bounds(commands) };
                out.push(item(command, context, rect, clip, keep));
            }
            other => {
                let rect = leaf_bounds(other);
                out.push(item(other, context, rect, clip, keep));
            }
        }
    }
    true
}

fn item(command: &Command, context: u64, rect: Option<Rect>, clip: Option<Rect>, keep: &mut Vec<Arc<Bitmap>>) -> Item {
    let mut h = DefaultHasher::new();
    context.hash(&mut h);
    // the frame fingerprint of this one command (pictures by address, kept alive by `keep`)
    crate::graphics::renderer::fingerprint::of(std::slice::from_ref(command), keep).unwrap_or(u64::MAX).hash(&mut h);
    let rect = match (rect, clip) {
        (Some(r), Some(c)) => Some(r.intersect(c)),
        (r, _) => r,
    };
    Item { hash: h.finish(), rect }
}

fn clip_key(h: &mut DefaultHasher, area: Area, radius: Corners, t: Transform) {
    for v in [area.x, area.y, area.width, area.height, radius.top_left, radius.top_right, radius.bottom_right, radius.bottom_left,
        t.sx, t.ky, t.kx, t.sy, t.tx, t.ty] {
        h.write_u32(v.to_bits());
    }
}

fn has_canvas_ops(commands: &[Command]) -> bool {
    commands.iter().any(|c| match c {
        Command::Blur { .. } | Command::Shader { .. } => true,
        Command::Group { commands, .. } | Command::Clip { commands, .. } => has_canvas_ops(commands),
        _ => false,
    })
}

fn placed(area: Area, transform: Transform) -> Rect {
    let r = Rect::new(f64::from(area.x), f64::from(area.y), f64::from(area.x + area.width), f64::from(area.y + area.height));
    super::convert::affine(transform).transform_rect_bbox(r)
}

// where a command draws, in device pixels; letters and icons with the same room as the clip culling gives them
pub(super) fn leaf_bounds(command: &Command) -> Option<Rect> {
    match command {
        Command::Glyph { size, x, y, .. } => Some(Rect::new(
            f64::from(x - size), f64::from(y - size * 1.5), f64::from(x + size * 2.0), f64::from(y + size * 0.6))),
        Command::Icon { side, x, y, .. } => Some(Rect::new(
            f64::from(*x), f64::from(*y), f64::from(x + *side as f32), f64::from(y + *side as f32))),
        Command::Group { commands, warp, .. } => if warp.is_some() { None } else { union_bounds(commands) },
        Command::Cut { area, transform, .. } => Some(placed(*area, *transform)),
        other => super::bounds::command_bounds(other),
    }
}

fn union_bounds(commands: &[Command]) -> Option<Rect> {
    let mut all: Option<Rect> = None;
    for c in commands {
        let r = match c {
            // what's inside a clip can't spill past it
            Command::Clip { area, transform, .. } => placed(*area, *transform),
            other => leaf_bounds(other)?,
        };
        all = Some(all.map_or(r, |a| a.union(r)));
    }
    // an empty group draws nothing
    Some(all.unwrap_or(Rect::ZERO))
}

// what changed between two frames, as boxes in whole device pixels
pub fn diff(old: &[Item], new: &[Item], width: u32, height: u32) -> Damage {
    let key = |i: &Item| (i.hash, i.rect.map(|r| [r.x0.to_bits(), r.y0.to_bits(), r.x1.to_bits(), r.y1.to_bits()]));
    let mut left: HashMap<_, usize> = HashMap::new();
    for i in old {
        *left.entry(key(i)).or_default() += 1;
    }
    let mut changed: Vec<Option<Rect>> = Vec::new();
    for i in new {
        match left.get_mut(&key(i)) {
            Some(n) if *n > 0 => *n -= 1,
            _ => changed.push(i.rect),
        }
    }
    for i in old {
        if let Some(n) = left.get_mut(&key(i))
            && *n > 0
        {
            *n -= 1;
            changed.push(i.rect);
        }
    }
    if changed.is_empty() {
        return Damage::None;
    }
    if std::env::var_os("AMANE_DAMAGE_DEBUG").is_some() {
        let show: Vec<String> = changed.iter().take(8).map(|r| match r {
            Some(r) => format!("{:.0},{:.0} {:.0}x{:.0}", r.x0, r.y0, r.width(), r.height()),
            None => String::from("?"),
        }).collect();
        eprintln!("  changed {} items: {}", changed.len(), show.join(" | "));
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let mut boxes: Vec<Rect> = Vec::new();
    for r in changed {
        let Some(r) = r else { return Damage::Full };
        // a little room for antialiased edges, whole pixels, inside the window
        let r = Rect::new((r.x0.floor() - 2.0).max(0.0), (r.y0.floor() - 2.0).max(0.0), (r.x1.ceil() + 2.0).min(w), (r.y1.ceil() + 2.0).min(h));
        if r.width() <= 0.0 || r.height() <= 0.0 {
            continue;
        }
        add_box(&mut boxes, r);
    }
    if boxes.is_empty() {
        return Damage::None;
    }
    while boxes.len() > MAX_BOXES {
        // the two whose union grows least
        let mut best = (0, 1, f64::MAX);
        for a in 0..boxes.len() {
            for b in a + 1..boxes.len() {
                let u = boxes[a].union(boxes[b]);
                let grow = u.area() - boxes[a].area() - boxes[b].area();
                if grow < best.2 {
                    best = (a, b, grow);
                }
            }
        }
        let b = boxes.remove(best.1);
        let a = boxes.remove(best.0);
        add_box(&mut boxes, a.union(b));
    }
    let total: f64 = boxes.iter().map(Rect::area).sum();
    if total > w * h * MOST {
        return Damage::Full;
    }
    Damage::Boxes(boxes.into_iter().map(|r| [r.x0 as u32, r.y0 as u32, r.width() as u32, r.height() as u32]).collect())
}

// adds a box, merging it with every box it overlaps (and those with each other)
fn add_box(boxes: &mut Vec<Rect>, mut r: Rect) {
    loop {
        let Some(i) = boxes.iter().position(|b| overlaps(*b, r)) else { break };
        r = r.union(boxes.remove(i));
    }
    boxes.push(r);
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

// the commands that draw something into any of the boxes; the others are dropped whole (a clip keeps only its touching insides)
pub fn cull(commands: Vec<Command>, boxes: &[[u32; 4]]) -> Vec<Command> {
    let rs: Vec<Rect> = boxes.iter()
        .map(|b| Rect::new(f64::from(b[0]), f64::from(b[1]), f64::from(b[0] + b[2]), f64::from(b[1] + b[3]))).collect();
    cull_in(commands, &rs)
}

fn cull_in(commands: Vec<Command>, rs: &[Rect]) -> Vec<Command> {
    let touches = |b: Rect| rs.iter().any(|r| overlaps(b, *r));
    commands.into_iter().filter_map(|c| match c {
        Command::Clip { area, radius, transform, commands } => {
            if !touches(placed(area, transform)) {
                return None;
            }
            let inner = cull_in(commands, rs);
            (!inner.is_empty()).then_some(Command::Clip { area, radius, transform, commands: inner })
        }
        other => match leaf_bounds(&other) {
            Some(b) if !touches(b) => None,
            _ => Some(other),
        },
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Color;

    fn rect(x: f32, y: f32, w: f32, h: f32, c: u8) -> Command {
        Command::Rectangle { area: Area::new(x, y, w, h), radius: Corners::from(0.0), transform: Transform::IDENTITY, color: Color::rgb(c, c, c) }
    }

    fn of(c: &[Command]) -> Vec<Item> {
        items(c, &mut Vec::new()).unwrap()
    }

    #[test]
    fn a_changed_thing_damages_its_box_only() {
        let a = vec![rect(0.0, 0.0, 1000.0, 60.0, 10), rect(900.0, 10.0, 60.0, 40.0, 200)];
        let b = vec![rect(0.0, 0.0, 1000.0, 60.0, 10), rect(900.0, 10.0, 60.0, 40.0, 201)];
        assert_eq!(diff(&of(&a), &of(&a), 1000, 60), Damage::None);
        assert_eq!(diff(&of(&a), &of(&b), 1000, 60), Damage::Boxes(vec![[898, 8, 64, 44]]));
    }

    #[test]
    fn far_changes_stay_apart_and_many_merge() {
        let base: Vec<Command> = (0..6).map(|i| rect(i as f32 * 300.0, 0.0, 20.0, 20.0, 1)).collect();
        let mut two = (0..6).map(|i| rect(i as f32 * 300.0, 0.0, 20.0, 20.0, 1)).collect::<Vec<_>>();
        two[0] = rect(0.0, 0.0, 20.0, 20.0, 9);
        two[5] = rect(1500.0, 0.0, 20.0, 20.0, 9);
        let Damage::Boxes(b) = diff(&of(&base), &of(&two), 1920, 1080) else { panic!() };
        assert_eq!(b.len(), 2);
        let all: Vec<Command> = (0..6).map(|i| rect(i as f32 * 300.0, 0.0, 20.0, 20.0, 9)).collect();
        let Damage::Boxes(b) = diff(&of(&base), &of(&all), 1920, 1080) else { panic!() };
        assert!(b.len() <= MAX_BOXES);
    }

    #[test]
    fn a_cut_is_a_measured_item() {
        let cut = |s: f32| vec![rect(0.0, 0.0, 1000.0, 1000.0, 1),
            Command::Cut { area: Area::new(10.0, 10.0, 28.0, 28.0), radius: Corners::from(28.0), transform: Transform::IDENTITY, strength: s }];
        assert_eq!(diff(&of(&cut(1.0)), &of(&cut(0.5)), 1000, 1000), Damage::Boxes(vec![[8, 8, 32, 32]]));
    }

    #[test]
    fn blur_or_most_of_the_window_redraws_whole() {
        let blur = vec![Command::Blur { path: Area::new(0.0, 0.0, 10.0, 10.0).trace(Corners::from(0.0)).unwrap(), transform: Transform::IDENTITY, amount: 4.0 }];
        assert!(items(&blur, &mut Vec::new()).is_none());
        let a = vec![rect(0.0, 0.0, 100.0, 100.0, 1)];
        let b = vec![rect(0.0, 0.0, 100.0, 100.0, 2)];
        assert_eq!(diff(&of(&a), &of(&b), 100, 100), Damage::Full);
    }

    #[test]
    fn a_moved_thing_damages_where_it_was_and_is() {
        let a = vec![rect(10.0, 10.0, 10.0, 10.0, 5)];
        let b = vec![rect(500.0, 10.0, 10.0, 10.0, 5)];
        let Damage::Boxes(bx) = diff(&of(&a), &of(&b), 1000, 1000) else { panic!() };
        assert_eq!(bx.len(), 2);
    }

    #[test]
    fn cull_keeps_what_touches_the_box_and_clips_with_their_touching_insides() {
        let frame = vec![
            rect(0.0, 0.0, 1000.0, 60.0, 1),
            rect(10.0, 10.0, 20.0, 20.0, 2),
            Command::Clip { area: Area::new(800.0, 0.0, 200.0, 60.0), radius: Corners::from(8.0), transform: Transform::IDENTITY,
                commands: vec![rect(810.0, 5.0, 10.0, 10.0, 3), rect(950.0, 5.0, 10.0, 10.0, 4)] },
        ];
        let kept = cull(frame, &[[940, 0, 40, 40]]);
        assert_eq!(kept.len(), 2);
        let Command::Clip { commands, .. } = &kept[1] else { panic!() };
        assert_eq!(commands.len(), 1);
    }

    #[test]
    fn a_change_inside_a_clip_stays_inside_it() {
        let clip = |c: u8| vec![Command::Clip { area: Area::new(100.0, 100.0, 50.0, 50.0), radius: Corners::from(0.0), transform: Transform::IDENTITY,
            commands: vec![rect(0.0, 0.0, 1000.0, 1000.0, c)] }];
        let Damage::Boxes(b) = diff(&of(&clip(1)), &of(&clip(2)), 1000, 1000) else { panic!() };
        assert_eq!(b, vec![[98, 98, 54, 54]]);
    }
}

// ─── самопроверка (AMANE_DAMAGE_CHECK=1): частичный кадр против полного / self-check: the partial frame against a full one ───

pub(super) fn checking() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("AMANE_DAMAGE_CHECK").is_some());
    *ON
}

// the canvas's pixels (premultiplied RGBA), read back from the gpu: slow, for the self-check only
pub(super) fn read(device: &vello::wgpu::Device, queue: &vello::wgpu::Queue, texture: &vello::wgpu::Texture) -> Vec<u8> {
    use vello::wgpu::{BufferDescriptor, BufferUsages, Extent3d, MapMode, PollType, TexelCopyBufferInfo, TexelCopyBufferLayout};
    let (w, h) = (texture.width(), texture.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(row) * u64::from(h),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo { buffer: &buffer, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(MapMode::Read, move |r| {
        let _ = send.send(r);
    });
    let _ = device.poll(PollType::wait_indefinitely());
    if !matches!(receive.recv(), Ok(Ok(()))) {
        return Vec::new();
    }
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        out.extend_from_slice(&data[y * row as usize..y * row as usize + w as usize * 4]);
    }
    out
}

// how many pixels differ (by more than 1 in a channel: blending order may round apart) and their box
pub(super) fn compare(a: &[u8], b: &[u8], width: u32) -> (usize, Option<[u32; 4]>) {
    let (mut n, mut b0) = (0, None::<[u32; 4]>);
    for (i, (pa, pb)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        if pa.iter().zip(pb).any(|(x, y)| x.abs_diff(*y) > 1) {
            n += 1;
            let (x, y) = (i as u32 % width, i as u32 / width);
            b0 = Some(match b0 {
                None => [x, y, x, y],
                Some(r) => [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)],
            });
        }
    }
    (n, b0)
}
