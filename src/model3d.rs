// 3D-виджет (неко, 13.11): каркасная фигура на столе — тетраэдр, куб или сферический многогранник (икосаэдр, поделённый на
// треугольники и натянутый на шар), только рёбра. Тянешь мышью — крутится за рукой, отпустил — продолжает по инерции и плавно
// переходит на свою скорость по X и Y (в настройках виджета, 0 — стоит). Дальние рёбра тише ближних, так глубину видно и без
// заливки. Пока на странице есть окна, фигура замирает, как частицы
// a 3D widget (neko, 13 Nov): a wireframe shape on the desktop: a tetrahedron, a cube or a spherical polyhedron (an icosahedron
// split into triangles and pulled onto a sphere), edges only. Drag it and it turns with your hand; let go and it carries on with
// its momentum, easing into its own X and Y speed (in the widget's options, 0 stops it). Far edges are quieter than near ones, so
// depth shows without a fill. While the page has windows the shape freezes, like the particles

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use amane::{Canvas, Line, Pointer, Rectangle, Shape};

use crate::theme::Theme;

type V3 = [f32; 3];

struct Mesh {
    verts: Vec<V3>,
    edges: Vec<(usize, usize)>,
}

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

// рёбра из треугольников, без повторов / edges from triangles, without repeats
fn edges_of(faces: &[[usize; 3]]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for f in faces {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            let e = (a.min(b), a.max(b));
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

fn tetra() -> Mesh {
    let verts = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]].map(norm).to_vec();
    Mesh { verts, edges: edges_of(&[[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]]) }
}

fn cube() -> Mesh {
    let mut verts = Vec::new();
    for i in 0..8 {
        let p = |b: usize| if i & b != 0 { 1.0 } else { -1.0 };
        verts.push(norm([p(1), p(2), p(4)]));
    }
    let mut edges = Vec::new();
    for a in 0..8usize {
        for b in [1usize, 2, 4] {
            if a & b == 0 {
                edges.push((a, a | b));
            }
        }
    }
    Mesh { verts, edges }
}

// икосаэдр, каждый треугольник поделён на четыре, вершины — на шар (42 вершины, 120 рёбер)
// an icosahedron with each triangle split into four, the vertices on a sphere (42 vertices, 120 edges)
fn sphere() -> Mesh {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut verts: Vec<V3> = [
        [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
        [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
        [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
    ].map(norm).to_vec();
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    let mut mid: HashMap<(usize, usize), usize> = HashMap::new();
    let mut half = |a: usize, b: usize, verts: &mut Vec<V3>| -> usize {
        let k = (a.min(b), a.max(b));
        *mid.entry(k).or_insert_with(|| {
            let (p, q) = (verts[a], verts[b]);
            verts.push(norm([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0]));
            verts.len() - 1
        })
    };
    let mut fine: Vec<[usize; 3]> = Vec::new();
    for f in faces {
        let (a, b, c) = (half(f[0], f[1], &mut verts), half(f[1], f[2], &mut verts), half(f[2], f[0], &mut verts));
        fine.extend([[f[0], a, c], [f[1], b, a], [f[2], c, b], [a, b, c]]);
    }
    Mesh { edges: edges_of(&fine), verts }
}

fn mesh(kind: &str) -> Mesh {
    match kind {
        "cube" => cube(),
        "sphere" => sphere(),
        _ => tetra(),
    }
}

#[derive(Clone, Copy)]
struct Spin {
    // углы, градусы / the angles, degrees
    rx: f32,
    ry: f32,
    // текущая скорость, градусы в секунду / the current speed, degrees a second
    vx: f32,
    vy: f32,
    at: Instant,
    // где была рука в прошлый раз (пока тянут) / where the hand was last time (while dragging)
    hand: Option<(f32, f32, Instant)>,
}

thread_local! {
    static SPIN: RefCell<HashMap<String, Spin>> = RefCell::new(HashMap::new());
}

// виджет: фигура kind в квадрате w × h; sx, sy — своя скорость по осям (градусы в секунду); still — замереть
// the widget: the shape kind in a w × h box; sx, sy are its own speed around the axes (degrees a second); still freezes it
#[allow(clippy::too_many_arguments)]
pub fn view(th: &Theme, id: &str, kind: &str, file: &str, w: f32, h: f32, sx: f32, sy: f32, still: bool, interactive: bool) -> Rectangle {
    let now = Instant::now();
    let key = id.to_string();
    let s = SPIN.with(|m| {
        let mut m = m.borrow_mut();
        let s = m.entry(key.clone()).or_insert(Spin { rx: -20.0, ry: 30.0, vx: sx, vy: sy, at: now, hand: None });
        let dt = now.duration_since(s.at).as_secs_f32().min(0.1);
        s.at = now;
        if s.hand.is_none() && !still && !crate::motion::reduced() {
            // инерция плавно сходит к своей скорости (~0.6 с) / the momentum eases into its own speed (~0.6 s)
            let k = 1.0 - (-dt / 0.6).exp();
            s.vx += (sx - s.vx) * k;
            s.vy += (sy - s.vy) * k;
            s.rx = (s.rx + s.vx * dt) % 360.0;
            s.ry = (s.ry + s.vy * dt) % 360.0;
        }
        *s
    });
    let moving = !still && !crate::motion::reduced() && (s.vx.abs() > 0.01 || s.vy.abs() > 0.01);
    if moving || s.hand.is_some() {
        amane::request_frame();
    }

    let (cx, cy) = (w / 2.0, h / 2.0);
    let (ax, ay) = (s.rx.to_radians(), s.ry.to_radians());
    let (sxr, cxr, syr, cyr) = (ax.sin(), ax.cos(), ay.sin(), ay.cos());
    // поворот: вокруг Y, потом вокруг X / the turn: around Y, then around X
    let turn = |v: V3| -> V3 {
        let x1 = v[0] * cyr + v[2] * syr;
        let z1 = -v[0] * syr + v[2] * cyr;
        [x1, v[1] * cxr - z1 * sxr, v[1] * sxr + z1 * cxr]
    };
    // лёгкая перспектива / a light perspective
    let project = |v: V3, r: f32| -> (f32, f32) {
        let f = 3.2 / (3.2 + v[2]);
        (cx + v[0] * r * f, cy - v[1] * r * f)
    };
    let mut extra: Option<Box<dyn amane::Widget>> = None;
    let shapes: Vec<Box<dyn Shape>> = if file.trim().is_empty() {
        wire(th, &mesh(kind), w, h, &turn, &project)
    } else {
        let st = crate::model3d_load::get(file.trim());
        let st = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*st {
            crate::model3d_load::State::Ready(m) => solid(m, w, h, &turn, &project),
            crate::model3d_load::State::Loading => {
                extra = Some(Box::new(crate::loading::indicator(th, (w.min(h) * 0.3).clamp(24.0, 64.0), true)));
                Vec::new()
            }
            crate::model3d_load::State::Failed(e) => {
                extra = Some(Box::new(crate::ui::para_c(format!("{}\n{e}", crate::l10n::t("модель не открылась")), 11.0, th.text_dim.c(), w * 0.86, 4)));
                Vec::new()
            }
        }
    };
    let canvas: Box<dyn amane::Widget> = match extra {
        Some(e) => Box::new(Rectangle::new().width(w).height(h).align_child(amane::Center, amane::Center).child(e)),
        None => Box::new(Canvas::new().width(w).height(h).shapes(shapes)),
    };
    // в правке стола фигуру таскает редактор, а не крутит рука / while editing the desktop the editor moves the shape, the hand
    // doesn't turn it
    if !interactive {
        return Rectangle::new().width(w).height(h).child(canvas);
    }
    let r = w.min(h) * 0.38;
    let id_drag = key.clone();
    let id_up = key;
    Rectangle::new().width(w).height(h).cursor(Pointer)
        .on_drag(move |p| {
            SPIN.with(|m| {
                let mut m = m.borrow_mut();
                let Some(s) = m.get_mut(&id_drag) else { return };
                let now = Instant::now();
                if let Some((x, y, t)) = s.hand {
                    let (dx, dy) = (p.x - x, p.y - y);
                    // полкруга за ширину квадрата / half a turn per box width
                    let k = 180.0 / r.max(20.0) / 2.6;
                    s.ry += dx * k;
                    s.rx += dy * k;
                    let dt = now.duration_since(t).as_secs_f32().max(0.004);
                    // скорость руки — для броска; сглаженная, чтобы последний рывок не решал всё / the hand's speed for the fling,
                    // smoothed so the last jerk doesn't decide everything
                    s.vy = s.vy * 0.6 + (dx * k / dt) * 0.4;
                    s.vx = s.vx * 0.6 + (dy * k / dt) * 0.4;
                }
                s.hand = Some((p.x, p.y, now));
                s.at = now;
            });
            amane::request_frame();
        })
        .on_release(move || {
            SPIN.with(|m| {
                if let Some(s) = m.borrow_mut().get_mut(&id_up) {
                    // рука давно стоит — броска нет / the hand stood still a while: no fling
                    if s.hand.is_some_and(|(_, _, t)| t.elapsed().as_millis() > 80) {
                        s.vx = 0.0;
                        s.vy = 0.0;
                    }
                    s.vx = s.vx.clamp(-720.0, 720.0);
                    s.vy = s.vy.clamp(-720.0, 720.0);
                    s.hand = None;
                    s.at = Instant::now();
                }
            });
            amane::request_frame();
        })
        .child(canvas)
}

// каркас: дальние рёбра — сначала, тише и тоньше / the wireframe: far edges first, quieter and thinner
fn wire(th: &Theme, m: &Mesh, w: f32, h: f32, turn: &dyn Fn(V3) -> V3, project: &dyn Fn(V3, f32) -> (f32, f32)) -> Vec<Box<dyn Shape>> {
    let r = w.min(h) * 0.38;
    let pts: Vec<(f32, f32, f32)> = m.verts.iter().map(|v| {
        let t = turn(*v);
        let (x, y) = project(t, r);
        (x, y, t[2])
    }).collect();
    let thick = (w.min(h) * 0.012).clamp(1.4, 3.2);
    let ink = th.accent.c();
    let mut order: Vec<(usize, usize, f32)> = m.edges.iter().map(|&(a, b)| (a, b, (pts[a].2 + pts[b].2) / 2.0)).collect();
    order.sort_by(|x, y| y.2.partial_cmp(&x.2).unwrap_or(std::cmp::Ordering::Equal));
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
    for (a, b, z) in order {
        // z от −1 (близко) до 1 (далеко) / z from −1 (near) to 1 (far)
        let near = ((1.0 - z) / 2.0).clamp(0.0, 1.0);
        let alpha = (0.22 + 0.78 * near) * f32::from(ink.alpha()) / 255.0;
        let col = amane::Color::rgba(ink.red(), ink.green(), ink.blue(), (alpha * 255.0) as u8);
        shapes.push(Box::new(Line::new().from(pts[a].0, pts[a].1).to(pts[b].0, pts[b].1)
            .stroke(thick * (0.7 + 0.3 * near), col).cap(amane::Cap::Round)));
    }
    shapes
}

// цветная модель: многоугольники от дальних к ближним, свет сверху слева спереди / a colour model: polygons far to near, the
// light from the top left front
fn solid(m: &crate::model3d_load::Model, w: f32, h: f32, turn: &dyn Fn(V3) -> V3, project: &dyn Fn(V3, f32) -> (f32, f32)) -> Vec<Box<dyn Shape>> {
    let r = w.min(h) * 0.42;
    let light = norm([-0.45, 0.65, -0.6]);
    let mut list: Vec<(f32, Box<dyn Shape>)> = Vec::with_capacity(m.faces.len());
    for f in &m.faces {
        let n = f.n as usize;
        let t: Vec<V3> = f.pts[..n].iter().map(|p| turn(*p)).collect();
        let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
        let mut nrm = norm([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
        // нормаль — к смотрящему (он со стороны −z) / the normal towards the viewer (on the −z side)
        if nrm[2] > 0.0 {
            nrm = [-nrm[0], -nrm[1], -nrm[2]];
        }
        let lit = 0.5 + 0.5 * (nrm[0] * light[0] + nrm[1] * light[1] + nrm[2] * light[2]).max(0.0);
        let c = f.color;
        let k = |x: u8| (f32::from(x) * lit).round().min(255.0) as u8;
        let col = amane::Color::rgba(k(c[0]), k(c[1]), k(c[2]), c[3]);
        let z = t.iter().map(|p| p[2]).sum::<f32>() / n as f32;
        let p: Vec<(f32, f32)> = t.iter().map(|q| project(*q, r)).collect();
        let mut path = amane::Path::new().move_to(p[0].0, p[0].1);
        for q in &p[1..] {
            path = path.line_to(q.0, q.1);
        }
        // обводка тем же цветом прячет щели между соседями / an outline in the same colour hides the seams between neighbours
        list.push((z, Box::new(path.close().fill(col).stroke(0.6, col))));
    }
    list.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    list.into_iter().map(|(_, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // у фигур правильное число вершин и рёбер / the shapes have the right number of vertices and edges
    #[test]
    fn meshes_have_known_counts() {
        let t = tetra();
        assert_eq!((t.verts.len(), t.edges.len()), (4, 6));
        let c = cube();
        assert_eq!((c.verts.len(), c.edges.len()), (8, 12));
        let s = sphere();
        assert_eq!((s.verts.len(), s.edges.len()), (42, 120));
    }
}
