use crate::graphics::{Area, Corners};

// nothing clips: far bigger than any canvas
pub const NO_CLIP: Clip = Clip {
    area: Area::new(-1.0e6, -1.0e6, 2.0e6, 2.0e6),
    radius: Corners {
        top_left: 0.0,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    },
};

// a rounded rectangle on the canvas that quads only show inside
#[derive(Clone, Copy)]
pub struct Clip {
    pub area: Area,
    pub radius: Corners,
}

// at most two rounded clips reach a quad, the outer one and the one inside it
#[derive(Clone, Copy, Default)]
pub struct Clips {
    pub outer: Option<Clip>,
    pub inner: Option<Clip>,
}

impl Clips {
    // a clip inside the ones already there; with two there already, the outer two merge
    pub fn within(self, clip: Clip) -> Clips {
        match (self.outer, self.inner) {
            (None, _) => Clips {
                outer: Some(clip),
                inner: None,
            },

            (Some(outer), None) => Clips {
                outer: Some(outer),
                inner: Some(clip),
            },

            (Some(outer), Some(inner)) => Clips {
                outer: Some(narrow(outer, inner)),
                inner: Some(clip),
            },
        }
    }
}

/*
 * only two rounded clips reach a quad, so deeper ones merge into their
 * overlap, rounded like the inner one; clips inside clips are almost
 * always smaller, so this is close enough for them
 */
fn narrow(outer: Clip, inner: Clip) -> Clip {
    let area = outer.area.intersect(inner.area);

    // prismshell (patch 82): a corner of the overlap that sits on a corner of either clip keeps the bigger rounding of
    // the two; before, a square clip the same size inside a rounded one took the corners square (popups with 90° corners)
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    let corner = |x: f32, y: f32, pick: fn(&Clip) -> (f32, f32, f32)| {
        [outer, inner]
            .iter()
            .filter_map(|c| {
                let (cx, cy, r) = pick(c);
                (near(cx, x) && near(cy, y)).then_some(r)
            })
            .fold(0.0f32, f32::max)
    };
    let (l, t, r, b) = (area.x, area.y, area.x + area.width, area.y + area.height);

    Clip {
        area,
        radius: Corners {
            top_left: corner(l, t, |c| (c.area.x, c.area.y, c.radius.top_left)),
            top_right: corner(r, t, |c| (c.area.x + c.area.width, c.area.y, c.radius.top_right)),
            bottom_right: corner(r, b, |c| (c.area.x + c.area.width, c.area.y + c.area.height, c.radius.bottom_right)),
            bottom_left: corner(l, b, |c| (c.area.x, c.area.y + c.area.height, c.radius.bottom_left)),
        },
    }
}
