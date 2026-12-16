use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform as SkiaTransform};
use resvg::usvg::{Node, Options, Tree};

use super::letter::Letter;
use super::path::{BezierPath, Segment};

/*
 * prismshell (patch 11): a one-colour svg icon. Drawn like a letter: turned into coverage once per pixel size,
 * kept in the letter atlas and tinted with any colour when drawn, so icons are as cheap as text and take
 * hover fades and theme colours; turned or stretched, it is drawn from its outline instead. Its shapes and
 * lines are what counts, their own colours are ignored
 */
pub struct IconData {
    pub(crate) key: u64,
    tree: Tree,

    // the icon's own size, from its svg
    pub(crate) width: f32,
    pub(crate) height: f32,

    // every shape and line as one filled outline, in the icon's own size
    pub(crate) outline: Option<BezierPath>,
}

impl std::fmt::Debug for IconData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "IconData({:x})", self.key)
    }
}

// none for text that isn't an svg
pub fn parse(bytes: &[u8]) -> Option<Arc<IconData>> {
    let tree = Tree::from_data(bytes, &Options::default()).ok()?;

    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);

    // the top bit keeps icon keys apart from font keys in the atlas
    let key = hasher.finish() | (1 << 63);

    let size = tree.size();

    let mut segments = Vec::new();
    collect(tree.root().children(), &mut segments);

    let outline = if segments.is_empty() { None } else { Some(BezierPath { segments }) };

    Some(Arc::new(IconData {
        key,
        width: size.width(),
        height: size.height(),
        tree,
        outline,
    }))
}

fn collect(nodes: &[Node], out: &mut Vec<Segment>) {
    for node in nodes {
        match node {
            Node::Group(group) => collect(group.children(), out),

            Node::Path(path) if path.is_visible() => {
                let transform = path.abs_transform();

                if path.fill().is_some() {
                    if let Some(data) = path.data().clone().transform(transform) {
                        push(&data, out);
                    }
                }

                // a line becomes the outline of its stroke; prismshell (patch 49): laid out finer (4 instead of 1), so a curved
                // line doesn't go faceted when the icon is drawn from its outline, scaled up on hover or turned
                if let Some(stroke) = path.stroke() {
                    if let Some(outline) = path.data().stroke(&stroke.to_tiny_skia(), 4.0)
                        && let Some(data) = outline.transform(transform)
                    {
                        push(&data, out);
                    }
                }
            }

            _ => {}
        }
    }
}

fn push(path: &resvg::tiny_skia::Path, out: &mut Vec<Segment>) {
    use resvg::tiny_skia::PathSegment;

    for segment in path.segments() {
        out.push(match segment {
            PathSegment::MoveTo(p) => Segment::MoveTo(p.x, p.y),
            PathSegment::LineTo(p) => Segment::LineTo(p.x, p.y),
            PathSegment::QuadTo(a, p) => Segment::QuadTo(a.x, a.y, p.x, p.y),
            PathSegment::CubicTo(a, b, p) => Segment::CubicTo(a.x, a.y, b.x, b.y, p.x, p.y),
            PathSegment::Close => Segment::Close,
        });
    }
}

// the icon's coverage at a square of side pixels, placed from its top left corner
pub(crate) fn rasterize(icon: &IconData, side: u32) -> Option<Letter> {
    if side == 0 || icon.width <= 0.0 || icon.height <= 0.0 {
        return None;
    }

    let mut pixmap = Pixmap::new(side, side)?;

    // the longer side fills the square, the shorter one is centred
    let scale = side as f32 / icon.width.max(icon.height);
    let dx = (side as f32 - icon.width * scale) / 2.0;
    let dy = (side as f32 - icon.height * scale) / 2.0;

    resvg::render(
        &icon.tree,
        SkiaTransform::from_row(scale, 0.0, 0.0, scale, dx, dy),
        &mut pixmap.as_mut(),
    );

    let coverage: Vec<u8> = pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect();

    if coverage.iter().all(|&a| a == 0) {
        return None;
    }

    Some(Letter {
        width: side,
        height: side,
        left: 0.0,
        top: 0.0,
        coverage,
    })
}
