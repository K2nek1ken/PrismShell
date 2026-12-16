// prismshell (patch 33): the maths of a group laid in perspective: where a rectangle's corners land when it turns around its
// own axes in front of an eye, and the matrix that takes a pixel of the picture back to the spot of the flat drawing it shows
// prismshell (patch 33): where a rectangle's corners land when it turns around its own axes in front of an eye, and the matrix
// that takes a pixel of the picture back to the spot of the flat drawing it shows

use super::Area;

// corners clockwise from the top left / corners clockwise from the top left
pub type Quad = [(f32, f32); 4];

pub fn corners(area: Area) -> Quad {
    let (x, y, w, h) = (area.x, area.y, area.width, area.height);
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

/*
 * the rectangle turned by `pitch` degrees around its horizontal axis (more: the top edge goes away) and `yaw` degrees around
 * the vertical one (more: the right edge goes away), around the point (ox, oy), seen by an eye `depth` away in front of that
 * point
 */
pub fn tilted(area: Area, pitch: f32, yaw: f32, ox: f32, oy: f32, depth: f32) -> Quad {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (sp, cp) = pitch.to_radians().sin_cos();
    corners(area).map(|(x, y)| {
        let (x, y) = (x - ox, y - oy);
        // around the vertical axis / around the vertical axis
        let (x, z) = (x * cy, x * sy);
        // around the horizontal axis: the top (y < 0) goes away at a positive pitch / around the horizontal axis
        let (y, z) = (y * cp + z * sp, -y * sp + z * cp);
        let k = depth / (depth + z).max(depth * 0.05);
        (ox + x * k, oy + y * k)
    })
}

type Matrix = [f64; 9];

// the unit square's corners (0,0) (1,0) (1,1) (0,1) to the quad's, after Heckbert / after Heckbert
fn square_to(q: Quad) -> Matrix {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q.map(|(x, y)| (f64::from(x), f64::from(y)));
    let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
        return [x1 - x0, x3 - x0, x0, y1 - y0, y3 - y0, y0, 0.0, 0.0, 1.0];
    }
    let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let den = dx1 * dy2 - dx2 * dy1;
    let g = (sx * dy2 - dx2 * sy) / den;
    let h = (dx1 * sy - sx * dy1) / den;
    [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1.0]
}

// the adjugate is the inverse up to a factor, and a homography doesn't mind factors / up to a factor, which a homography
// doesn't mind
fn adjugate(m: Matrix) -> Matrix {
    let [a, b, c, d, e, f, g, h, i] = m;
    [e * i - f * h, c * h - b * i, b * f - c * e, f * g - d * i, a * i - c * g, c * d - a * f, d * h - e * g, b * g - a * h, a * e - b * d]
}

fn times(m: Matrix, n: Matrix) -> Matrix {
    let mut out = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = (0..3).map(|k| m[r * 3 + k] * n[k * 3 + c]).sum();
        }
    }
    out
}

// takes a point of `to` back to the matching point of `from`; none when `to` has folded flat / none when `to` folded flat
pub fn back(from: Quad, to: Quad) -> Option<[f32; 9]> {
    let d = square_to(to);
    let det = d[0] * (d[4] * d[8] - d[5] * d[7]) - d[1] * (d[3] * d[8] - d[5] * d[6]) + d[2] * (d[3] * d[7] - d[4] * d[6]);
    if !det.is_finite() || det.abs() < 1e-9 {
        return None;
    }
    let m = times(square_to(from), adjugate(d));
    // scaled so the last number is about one, for the gpu's f32 / scaled for the gpu's f32
    let s = if m[8].abs() > 1e-12 { m[8] } else { 1.0 };
    Some(m.map(|v| (v / s) as f32))
}

// the same matrix when the canvas and the group's canvas both move by dx, dy / both canvases moved by dx, dy
pub fn moved(m: [f32; 9], dx: f32, dy: f32) -> [f32; 9] {
    let m = m.map(f64::from);
    let (dx, dy) = (f64::from(dx), f64::from(dy));
    let to = [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0];
    let back = [1.0, 0.0, -dx, 0.0, 1.0, -dy, 0.0, 0.0, 1.0];
    times(times(to, m), back).map(|v| v as f32)
}

// where the box (x, y, w, h) of the flat drawing lands on the window; none when part of it goes behind the eye
pub fn landing(back: [f32; 9], x: f32, y: f32, w: f32, h: f32) -> Option<(f32, f32, f32, f32)> {
    let f = adjugate(back.map(f64::from));
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
        let (px, py) = (f64::from(px), f64::from(py));
        let z = f[6] * px + f[7] * py + f[8];
        // the adjugate may come out negated; the corners must agree on the side / corners must agree on the side
        if z.abs() < 1e-9 {
            return None;
        }
        let (qx, qy) = ((f[0] * px + f[1] * py + f[2]) / z, (f[3] * px + f[4] * py + f[5]) / z);
        b = (b.0.min(qx), b.1.min(qy), b.2.max(qx), b.3.max(qy));
    }
    let signs: Vec<bool> = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].iter()
        .map(|(px, py)| f[6] * f64::from(*px) + f[7] * f64::from(*py) + f[8] > 0.0).collect();
    if signs.iter().any(|s| *s != signs[0]) {
        return None;
    }
    Some((b.0 as f32, b.1 as f32, (b.2 - b.0) as f32, (b.3 - b.1) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: [f32; 9], (x, y): (f32, f32)) -> (f32, f32) {
        let w = m[6] * x + m[7] * y + m[8];
        ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w)
    }

    #[test]
    fn corners_go_back_to_corners() {
        let area = Area::new(100.0, 50.0, 400.0, 250.0);
        let from = corners(area);
        let to = tilted(area, 18.0, -30.0, 300.0, 175.0, 900.0);
        let m = back(from, to).expect("a real quad");
        for (a, b) in to.iter().zip(from.iter()) {
            let (x, y) = apply(m, *a);
            assert!((x - b.0).abs() < 0.05 && (y - b.1).abs() < 0.05, "{a:?} → ({x}, {y}), wanted {b:?}");
        }
    }

    #[test]
    fn landing_box_holds_the_turned_corners() {
        let area = Area::new(100.0, 50.0, 400.0, 250.0);
        let to = tilted(area, 25.0, 30.0, 300.0, 175.0, 900.0);
        let m = back(corners(area), to).expect("a real quad");
        let (x, y, w, h) = landing(m, area.x, area.y, area.width, area.height).expect("in front of the eye");
        for (px, py) in to {
            assert!(px >= x - 0.5 && px <= x + w + 0.5 && py >= y - 0.5 && py <= y + h + 0.5, "({px}, {py}) outside");
        }
    }

    #[test]
    fn moving_both_canvases_moves_the_matrix() {
        let area = Area::new(100.0, 50.0, 400.0, 250.0);
        let to = tilted(area, 10.0, -20.0, 300.0, 175.0, 900.0);
        let m = back(corners(area), to).expect("a real quad");
        let s = moved(m, -40.0, -30.0);
        let (x, y) = apply(s, (to[0].0 - 40.0, to[0].1 - 30.0));
        assert!((x - 60.0).abs() < 0.05 && (y - 20.0).abs() < 0.05, "({x}, {y})");
    }

    #[test]
    fn no_tilt_stays_put() {
        let area = Area::new(0.0, 0.0, 200.0, 100.0);
        assert_eq!(tilted(area, 0.0, 0.0, 100.0, 50.0, 400.0), corners(area));
    }

    #[test]
    fn turning_away_shrinks_the_far_side() {
        let area = Area::new(0.0, 0.0, 200.0, 100.0);
        // yaw > 0: the right edge goes away and gets shorter / the right edge goes away and gets shorter
        let q = tilted(area, 0.0, 30.0, 100.0, 50.0, 400.0);
        assert!(q[2].1 - q[1].1 < q[3].1 - q[0].1);
        // pitch > 0: the top edge goes away and gets shorter / the top edge goes away and gets shorter
        let q = tilted(area, 30.0, 0.0, 100.0, 50.0, 400.0);
        assert!(q[1].0 - q[0].0 < q[2].0 - q[3].0);
    }
}
