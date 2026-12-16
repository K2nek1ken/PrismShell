// цветные 3D-модели для 3D-виджета (неко, 14.11: «он уже умеет в отображение 3д-моделей? цветных… например, из blockbench»).
// Читаем сами, без новых зависимостей:
// - .obj (+ .mtl): цвет материала (Kd), цвет вершин (`v x y z r g b`), текстура (map_Kd, PNG) — по точке в середине треугольника;
// - .gltf / .glb: узлы с их поворотами и масштабом, цвет материала (baseColorFactor), цвет вершин (COLOR_0), текстура (PNG) —
//   так же по середине треугольника;
// - .bbmodel (Blockbench): кубы и сетки, повороты элементов и групп; текстура раскладывается по текселям — каждая клеточка
//   пиксель-арта своим квадратиком, прозрачные пропускаются. Так модель из Blockbench выглядит как в нём самом.
// Модель приводится к единичному шару (по центру рамки), грузится в фоне и запоминается по пути и времени правки файла.
// colour 3D models for the 3D widget (neko, 14 Nov: "can it show 3D models yet? coloured ones… say, from blockbench"). We read
// them ourselves, without new dependencies:
// - .obj (+ .mtl): the material colour (Kd), vertex colours (`v x y z r g b`), a texture (map_Kd, PNG) sampled at the middle of
//   each triangle;
// - .gltf / .glb: nodes with their rotations and scale, the material colour (baseColorFactor), vertex colours (COLOR_0), a
//   texture (PNG), also sampled at the middle of each triangle;
// - .bbmodel (Blockbench): cubes and meshes, element and group rotations; the texture is laid out texel by texel, each cell of
//   the pixel art its own little quad, transparent ones skipped. So a Blockbench model looks the way it does in Blockbench.
// A model is fitted into the unit sphere (centred on its box), loaded in the background and remembered by path and file time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;

pub type V3 = [f32; 3];

// многоугольник модели: 3 или 4 точки и цвет (RGBA) / a model polygon: 3 or 4 points and a colour (RGBA)
#[derive(Clone, Debug)]
pub struct Face {
    pub pts: [V3; 4],
    pub n: u8,
    pub color: [u8; 4],
}

pub struct Model {
    pub faces: Vec<Face>,
}

pub enum State {
    Loading,
    Ready(Arc<Model>),
    Failed(String),
}

// больше — не рисуем: холст строит каждый многоугольник заново в каждом кадре / beyond this we don't draw: the canvas builds every
// polygon anew each frame
pub const MAX_FACES: usize = 24_000;

static CACHE: Mutex<Vec<(String, u64, Arc<Mutex<State>>)>> = Mutex::new(Vec::new());

fn mtime(p: &str) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

// модель по пути: готова, грузится или не вышло / the model at a path: ready, loading or failed
pub fn get(path: &str) -> Arc<Mutex<State>> {
    let t = mtime(path);
    let mut c = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, _, s)) = c.iter().find(|(p, m, _)| p == path && *m == t) {
        return s.clone();
    }
    c.retain(|(p, ..)| p != path);
    let st = Arc::new(Mutex::new(State::Loading));
    c.push((path.to_string(), t, st.clone()));
    let (p, st2) = (path.to_string(), st.clone());
    std::thread::spawn(move || {
        let res = load(&p);
        let new = match res {
            Ok(m) if m.faces.is_empty() => State::Failed(crate::l10n::t("в файле нет треугольников").to_string()),
            Ok(m) => State::Ready(Arc::new(m)),
            Err(e) => State::Failed(e),
        };
        *st2.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = new;
        amane::Lock::refresh();
    });
    st
}

fn load(path: &str) -> Result<Model, String> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut faces = match ext.as_str() {
        "obj" => obj(path)?.faces,
        "gltf" | "glb" => gltf(path)?.faces,
        "bbmodel" => bbmodel(path)?.faces,
        _ => return Err(crate::l10n::t("этот формат не знаю: нужен .obj, .gltf, .glb или .bbmodel").to_string()),
    };
    faces.truncate(MAX_FACES);
    fit(&mut faces);
    Ok(Model { faces })
}

// в единичный шар по центру рамки / into the unit sphere, centred on the box
fn fit(faces: &mut [Face]) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for f in faces.iter() {
        for p in &f.pts[..f.n as usize] {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let mut r: f32 = 1e-6;
    for f in faces.iter() {
        for p in &f.pts[..f.n as usize] {
            r = r.max(((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)).sqrt());
        }
    }
    for f in faces.iter_mut() {
        for p in f.pts.iter_mut() {
            *p = [(p[0] - c[0]) / r, (p[1] - c[1]) / r, (p[2] - c[2]) / r];
        }
    }
}

fn tri(a: V3, b: V3, c: V3, color: [u8; 4]) -> Face {
    Face { pts: [a, b, c, c], n: 3, color }
}

// ─── картинки / pictures ───

pub struct Tex {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Tex {
    // u, v — 0…1, v сверху вниз / u, v in 0…1, v top to bottom
    fn at(&self, u: f32, v: f32) -> [u8; 4] {
        let x = ((u.rem_euclid(1.0) * self.w as f32) as usize).min(self.w.saturating_sub(1));
        let y = ((v.rem_euclid(1.0) * self.h as f32) as usize).min(self.h.saturating_sub(1));
        self.px_at(x, y)
    }
    fn px_at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        if i + 3 < self.px.len() { [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]] } else { [255, 255, 255, 255] }
    }
}

// PNG → RGBA8 (палитра и серый тоже) / PNG → RGBA8 (palette and grey too)
fn png_rgba(bytes: &[u8]) -> Option<Tex> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let src = &buf[..info.buffer_size()];
    let px: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => src.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => src.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Tex { w, h, px })
}

fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let Some(v) = val(c) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

// «data:…;base64,XXXX» или файл рядом / "data:…;base64,XXXX" or a file next to it
fn uri_bytes(uri: &str, dir: &Path) -> Option<Vec<u8>> {
    if let Some(rest) = uri.strip_prefix("data:") {
        return Some(b64(rest.split_once(',')?.1));
    }
    std::fs::read(dir.join(percent_decode(uri))).ok()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn rgba(c: [f32; 4]) -> [u8; 4] {
    c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn mul(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    [0, 1, 2, 3].map(|i| ((u16::from(a[i]) * u16::from(b[i])) / 255) as u8)
}

// ─── OBJ ───

fn obj(path: &str) -> Result<Model, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let dir = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let mut v: Vec<V3> = Vec::new();
    let mut vc: Vec<Option<[f32; 3]>> = Vec::new();
    let mut vt: Vec<[f32; 2]> = Vec::new();
    let mut mats: HashMap<String, ([u8; 4], Option<Arc<Tex>>)> = HashMap::new();
    let mut cur: ([u8; 4], Option<Arc<Tex>>) = ([200, 200, 200, 255], None);
    let mut faces = Vec::new();
    let num = |s: Option<&str>| s.and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let p = [num(it.next()), num(it.next()), num(it.next())];
                let rest: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
                v.push(p);
                vc.push((rest.len() >= 3).then(|| [rest[0], rest[1], rest[2]]));
            }
            Some("vt") => vt.push([num(it.next()), num(it.next())]),
            Some("mtllib") => {
                let name: Vec<&str> = it.collect();
                mats.extend(mtl(&dir.join(name.join(" ")), &dir));
            }
            Some("usemtl") => {
                let name: Vec<&str> = it.collect();
                cur = mats.get(&name.join(" ")).cloned().unwrap_or(([200, 200, 200, 255], None));
            }
            Some("f") => {
                // «v», «v/vt», «v//vn», «v/vt/vn»; отрицательные — с конца / "v", "v/vt", "v//vn", "v/vt/vn"; negative from the end
                let idx = |s: &str, len: usize| -> Option<usize> {
                    let n: i64 = s.parse().ok()?;
                    let i = if n < 0 { len as i64 + n } else { n - 1 };
                    (i >= 0 && (i as usize) < len).then_some(i as usize)
                };
                let corners: Vec<(usize, Option<usize>)> = it.filter_map(|c| {
                    let mut p = c.split('/');
                    let vi = idx(p.next()?, v.len())?;
                    let ti = p.next().and_then(|t| idx(t, vt.len()));
                    Some((vi, ti))
                }).collect();
                for k in 1..corners.len().saturating_sub(1) {
                    let tri_c = [corners[0], corners[k], corners[k + 1]];
                    let mut color = cur.0;
                    if let Some(tex) = &cur.1 {
                        if tri_c.iter().all(|(_, t)| t.is_some()) {
                            let (mut u, mut w) = (0.0, 0.0);
                            for (_, t) in tri_c {
                                let t = vt[t.unwrap_or(0)];
                                u += t[0] / 3.0;
                                w += t[1] / 3.0;
                            }
                            // у OBJ v растёт вверх / OBJ's v grows upwards
                            color = mul(color, tex.at(u, 1.0 - w));
                        }
                    }
                    if tri_c.iter().all(|(i, _)| vc[*i].is_some()) {
                        let mut s = [0.0f32; 3];
                        for (i, _) in tri_c {
                            let c = vc[i].unwrap_or([1.0; 3]);
                            for j in 0..3 {
                                s[j] += c[j] / 3.0;
                            }
                        }
                        color = mul(color, rgba([s[0], s[1], s[2], 1.0]));
                    }
                    if color[3] > 8 {
                        faces.push(tri(v[tri_c[0].0], v[tri_c[1].0], v[tri_c[2].0], color));
                    }
                }
            }
            _ => {}
        }
        if faces.len() > MAX_FACES {
            break;
        }
    }
    Ok(Model { faces })
}

fn mtl(path: &PathBuf, dir: &Path) -> HashMap<String, ([u8; 4], Option<Arc<Tex>>)> {
    let mut out = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else { return out };
    let mut name = String::new();
    let mut kd = [1.0f32, 1.0, 1.0];
    let mut d = 1.0f32;
    let mut tex: Option<Arc<Tex>> = None;
    let flush = |name: &str, kd: [f32; 3], d: f32, tex: &Option<Arc<Tex>>, out: &mut HashMap<String, ([u8; 4], Option<Arc<Tex>>)>| {
        if !name.is_empty() {
            out.insert(name.to_string(), (rgba([kd[0], kd[1], kd[2], d]), tex.clone()));
        }
    };
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("newmtl") => {
                flush(&name, kd, d, &tex, &mut out);
                name = it.collect::<Vec<_>>().join(" ");
                kd = [1.0; 3];
                d = 1.0;
                tex = None;
            }
            Some("Kd") => {
                let p: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
                if p.len() >= 3 {
                    kd = [p[0], p[1], p[2]];
                }
            }
            Some("d") => d = it.next().and_then(|x| x.parse().ok()).unwrap_or(1.0),
            Some("map_Kd") => {
                // имя файла — последнее слово (перед ним бывают ключи вроде -s 1 1 1) / the file name is the last word (options
                // like -s 1 1 1 may come before it)
                if let Some(f) = it.last() {
                    tex = std::fs::read(dir.join(f.replace('\\', "/"))).ok().and_then(|b| png_rgba(&b)).map(Arc::new);
                }
            }
            _ => {}
        }
    }
    flush(&name, kd, d, &tex, &mut out);
    out
}

// ─── glTF ───

type M4 = [f32; 16];

const ID: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

// по столбцам, как в glTF / column-major, as in glTF
fn m4_mul(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}

fn m4_apply(m: &M4, p: V3) -> V3 {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn node_matrix(n: &Value) -> M4 {
    let f = |k: &str| -> Option<Vec<f32>> { n.get(k)?.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()) };
    if let Some(m) = f("matrix").filter(|m| m.len() == 16) {
        let mut o = [0.0; 16];
        o.copy_from_slice(&m);
        return o;
    }
    let t = f("translation").filter(|v| v.len() == 3).unwrap_or(vec![0.0; 3]);
    let q = f("rotation").filter(|v| v.len() == 4).unwrap_or(vec![0.0, 0.0, 0.0, 1.0]);
    let s = f("scale").filter(|v| v.len() == 3).unwrap_or(vec![1.0; 3]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w),
        2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w),
        2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y),
    ];
    [
        r[0] * s[0], r[1] * s[0], r[2] * s[0], 0.0,
        r[3] * s[1], r[4] * s[1], r[5] * s[1], 0.0,
        r[6] * s[2], r[7] * s[2], r[8] * s[2], 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}

struct Gltf {
    j: Value,
    bufs: Vec<Vec<u8>>,
    dir: PathBuf,
}

impl Gltf {
    fn view(&self, i: usize) -> Option<&[u8]> {
        let bv = self.j.pointer(&format!("/bufferViews/{i}"))?;
        let b = self.bufs.get(bv.get("buffer")?.as_u64()? as usize)?;
        let off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let len = bv.get("byteLength")?.as_u64()? as usize;
        b.get(off..off + len)
    }

    // значения доступа как числа с плавающей точкой (нормализованные — в 0…1) / an accessor's values as floats (normalised ones
    // in 0…1)
    fn read(&self, i: usize) -> Option<(Vec<f32>, usize)> {
        let a = self.j.pointer(&format!("/accessors/{i}"))?;
        let count = a.get("count")?.as_u64()? as usize;
        let comp = match a.get("type")?.as_str()? { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, _ => return None };
        let ct = a.get("componentType")?.as_u64()?;
        let size = match ct { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return None };
        let norm = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let bv_i = a.get("bufferView")?.as_u64()? as usize;
        let data = self.view(bv_i)?;
        let off = a.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let stride = self.j.pointer(&format!("/bufferViews/{bv_i}/byteStride")).and_then(Value::as_u64).map(|s| s as usize).unwrap_or(comp * size);
        let mut out = Vec::with_capacity(count * comp);
        for e in 0..count {
            for c in 0..comp {
                let p = off + e * stride + c * size;
                let b = data.get(p..p + size)?;
                let v = match ct {
                    5126 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                    5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                    5123 => { let x = u16::from_le_bytes([b[0], b[1]]) as f32; if norm { x / 65535.0 } else { x } }
                    5122 => { let x = i16::from_le_bytes([b[0], b[1]]) as f32; if norm { (x / 32767.0).max(-1.0) } else { x } }
                    5121 => { let x = f32::from(b[0]); if norm { x / 255.0 } else { x } }
                    _ => { let x = f32::from(b[0] as i8); if norm { (x / 127.0).max(-1.0) } else { x } }
                };
                out.push(v);
            }
        }
        Some((out, comp))
    }

    fn texture(&self, ti: usize) -> Option<Tex> {
        let src = self.j.pointer(&format!("/textures/{ti}/source"))?.as_u64()? as usize;
        let img = self.j.pointer(&format!("/images/{src}"))?;
        let bytes = if let Some(bv) = img.get("bufferView").and_then(Value::as_u64) {
            self.view(bv as usize)?.to_vec()
        } else {
            uri_bytes(img.get("uri")?.as_str()?, &self.dir)?
        };
        // только PNG (JPEG читать нечем) / PNG only (nothing to read JPEG with)
        png_rgba(&bytes)
    }
}

fn gltf(path: &str) -> Result<Model, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let dir = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let (j, bin): (Value, Option<Vec<u8>>) = if raw.starts_with(b"glTF") {
        // GLB: заголовок 12 байт, потом куски: JSON и BIN / GLB: a 12-byte header, then chunks: JSON and BIN
        let mut p = 12;
        let (mut j, mut bin) = (None, None);
        while p + 8 <= raw.len() {
            let len = u32::from_le_bytes([raw[p], raw[p + 1], raw[p + 2], raw[p + 3]]) as usize;
            let kind = &raw[p + 4..p + 8];
            let body = raw.get(p + 8..p + 8 + len).ok_or("GLB: битый кусок")?;
            if kind == b"JSON" {
                j = serde_json::from_slice(body).ok();
            } else if kind == b"BIN\0" {
                bin = Some(body.to_vec());
            }
            p += 8 + len;
        }
        (j.ok_or("GLB: нет JSON")?, bin)
    } else {
        (serde_json::from_slice(&raw).map_err(|e| e.to_string())?, None)
    };
    let mut bufs = Vec::new();
    for (i, b) in j.get("buffers").and_then(Value::as_array).cloned().unwrap_or_default().iter().enumerate() {
        let data = match b.get("uri").and_then(Value::as_str) {
            Some(u) => uri_bytes(u, &dir).unwrap_or_default(),
            None if i == 0 => bin.clone().unwrap_or_default(),
            None => Vec::new(),
        };
        bufs.push(data);
    }
    let g = Gltf { j, bufs, dir };
    let mut textures: HashMap<usize, Option<Arc<Tex>>> = HashMap::new();
    let mut faces = Vec::new();
    // обход узлов сцены с накоплением матриц / walk the scene's nodes, accumulating matrices
    let scene = g.j.get("scene").and_then(Value::as_u64).unwrap_or(0) as usize;
    let roots: Vec<usize> = g.j.pointer(&format!("/scenes/{scene}/nodes")).and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_u64().map(|v| v as usize)).collect())
        .unwrap_or_else(|| (0..g.j.get("nodes").and_then(Value::as_array).map_or(0, Vec::len)).collect());
    let mut stack: Vec<(usize, M4, u32)> = roots.into_iter().map(|n| (n, ID, 0)).collect();
    while let Some((ni, parent, depth)) = stack.pop() {
        let Some(node) = g.j.pointer(&format!("/nodes/{ni}")) else { continue };
        if depth > 64 {
            continue;
        }
        let m = m4_mul(&parent, &node_matrix(node));
        for c in node.get("children").and_then(Value::as_array).into_iter().flatten() {
            if let Some(c) = c.as_u64() {
                stack.push((c as usize, m, depth + 1));
            }
        }
        let Some(mi) = node.get("mesh").and_then(Value::as_u64) else { continue };
        let prims = g.j.pointer(&format!("/meshes/{mi}/primitives")).and_then(Value::as_array).cloned().unwrap_or_default();
        for pr in prims {
            if pr.get("mode").and_then(Value::as_u64).unwrap_or(4) != 4 {
                continue;
            }
            let Some((pos, 3)) = pr.pointer("/attributes/POSITION").and_then(Value::as_u64).and_then(|a| g.read(a as usize)) else { continue };
            let n = pos.len() / 3;
            let cols = pr.pointer("/attributes/COLOR_0").and_then(Value::as_u64).and_then(|a| g.read(a as usize));
            let uvs = pr.pointer("/attributes/TEXCOORD_0").and_then(Value::as_u64).and_then(|a| g.read(a as usize));
            let mat = pr.get("material").and_then(Value::as_u64).and_then(|m| g.j.pointer(&format!("/materials/{m}")).cloned());
            let base = mat.as_ref().and_then(|m| m.pointer("/pbrMetallicRoughness/baseColorFactor")).and_then(Value::as_array)
                .map(|a| { let f = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(1.0) as f32; rgba([f(0), f(1), f(2), f(3)]) })
                .unwrap_or([255, 255, 255, 255]);
            let tex = mat.as_ref().and_then(|m| m.pointer("/pbrMetallicRoughness/baseColorTexture/index")).and_then(Value::as_u64)
                .and_then(|ti| textures.entry(ti as usize).or_insert_with(|| g.texture(ti as usize).map(Arc::new)).clone());
            let idx: Vec<usize> = match pr.get("indices").and_then(Value::as_u64).and_then(|a| g.read(a as usize)) {
                Some((v, _)) => v.into_iter().map(|x| x as usize).collect(),
                None => (0..n).collect(),
            };
            let p_at = |i: usize| m4_apply(&m, [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]);
            for t in idx.chunks(3) {
                if t.len() < 3 || t.iter().any(|&i| i >= n) {
                    continue;
                }
                let mut color = base;
                if let (Some(tex), Some((uv, 2))) = (&tex, &uvs) {
                    let (u, v) = t.iter().fold((0.0, 0.0), |(a, b), &i| (a + uv[i * 2] / 3.0, b + uv[i * 2 + 1] / 3.0));
                    color = mul(color, tex.at(u, v));
                }
                if let Some((c, k)) = &cols {
                    let mut s = [0.0f32; 4];
                    for &i in t {
                        for j in 0..4 {
                            s[j] += if j < *k { c[i * k + j] } else { 1.0 } / 3.0;
                        }
                    }
                    color = mul(color, rgba(s));
                }
                if color[3] > 8 {
                    faces.push(tri(p_at(t[0]), p_at(t[1]), p_at(t[2]), color));
                }
            }
            if faces.len() > MAX_FACES {
                return Ok(Model { faces });
            }
        }
    }
    Ok(Model { faces })
}

// ─── Blockbench (.bbmodel) ───

fn rot_zyx(p: V3, origin: V3, r: V3) -> V3 {
    // порядок Blockbench: сначала X, потом Y, потом Z (эйлер «ZYX» у three.js) / Blockbench's order: X first, then Y, then Z
    // (three.js "ZYX" Euler)
    let (mut x, mut y, mut z) = (p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]);
    let (sx, cx) = r[0].to_radians().sin_cos();
    let (sy, cy) = r[1].to_radians().sin_cos();
    let (sz, cz) = r[2].to_radians().sin_cos();
    let (y1, z1) = (y * cx - z * sx, y * sx + z * cx);
    y = y1;
    z = z1;
    let (x2, z2) = (x * cy + z * sy, -x * sy + z * cy);
    x = x2;
    z = z2;
    let (x3, y3) = (x * cz - y * sz, x * sz + y * cz);
    [x3 + origin[0], y3 + origin[1], z + origin[2]]
}

fn v3(v: Option<&Value>) -> V3 {
    let a = v.and_then(Value::as_array);
    let f = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    [f(0), f(1), f(2)]
}

struct BbTex {
    tex: Tex,
    // сколько пикселей картинки на единицу UV / picture pixels per UV unit
    sx: f32,
    sy: f32,
}

fn bbmodel(path: &str) -> Result<Model, String> {
    let j: Value = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let dir = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let res = j.get("resolution");
    let (rw, rh) = (
        res.and_then(|r| r.get("width")).and_then(Value::as_f64).unwrap_or(16.0) as f32,
        res.and_then(|r| r.get("height")).and_then(Value::as_f64).unwrap_or(16.0) as f32,
    );
    let texs: Vec<Option<BbTex>> = j.get("textures").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|t| {
        let bytes = t.get("source").and_then(Value::as_str).filter(|s| s.starts_with("data:")).and_then(|s| uri_bytes(s, &dir))
            .or_else(|| t.get("path").and_then(Value::as_str).and_then(|p| std::fs::read(p).ok()))?;
        let tex = png_rgba(&bytes)?;
        let uw = t.get("uv_width").and_then(Value::as_f64).map(|v| v as f32).unwrap_or(rw);
        let uh = t.get("uv_height").and_then(Value::as_f64).map(|v| v as f32).unwrap_or(rh);
        Some(BbTex { sx: tex.w as f32 / uw.max(1.0), sy: tex.h as f32 / uh.max(1.0), tex })
    }).collect();
    // повороты групп: uuid элемента → цепочка (центр, поворот) от внутренней группы к внешней / group rotations: an element's uuid
    // → the chain of (origin, rotation) from the innermost group out
    let mut chain: HashMap<String, Vec<(V3, V3)>> = HashMap::new();
    fn walk(node: &Value, up: &[(V3, V3)], out: &mut HashMap<String, Vec<(V3, V3)>>) {
        match node {
            Value::String(uuid) => {
                out.insert(uuid.clone(), up.to_vec());
            }
            Value::Object(o) => {
                if o.get("visibility").and_then(Value::as_bool) == Some(false) {
                    return;
                }
                let mut me = vec![(v3(o.get("origin")), v3(o.get("rotation")))];
                me.extend_from_slice(up);
                for c in o.get("children").and_then(Value::as_array).into_iter().flatten() {
                    walk(c, &me, out);
                }
            }
            _ => {}
        }
    }
    for n in j.get("outliner").and_then(Value::as_array).into_iter().flatten() {
        walk(n, &[], &mut chain);
    }
    let mut faces = Vec::new();
    for el in j.get("elements").and_then(Value::as_array).into_iter().flatten() {
        if el.get("visibility").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let uuid = el.get("uuid").and_then(Value::as_str).unwrap_or("");
        // элемент вне дерева групп (или скрытой группы) — без цепочки; в скрытой группе — не рисуем / an element outside the
        // group tree has no chain; one in a hidden group isn't drawn
        let groups = match chain.get(uuid) {
            Some(c) => c.clone(),
            None if j.get("outliner").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) && !uuid.is_empty() => continue,
            None => Vec::new(),
        };
        let place = |p: V3| -> V3 {
            let mut q = rot_zyx(p, v3(el.get("origin")), v3(el.get("rotation")));
            for (o, r) in &groups {
                q = rot_zyx(q, *o, *r);
            }
            q
        };
        let kind = el.get("type").and_then(Value::as_str).unwrap_or("cube");
        if kind == "mesh" {
            mesh_el(el, &texs, &place, &mut faces);
        } else if kind == "cube" {
            cube_el(el, &texs, &place, &mut faces);
        }
        if faces.len() > MAX_FACES {
            break;
        }
    }
    Ok(Model { faces })
}

fn cube_el(el: &Value, texs: &[Option<BbTex>], place: &dyn Fn(V3) -> V3, faces: &mut Vec<Face>) {
    let inf = el.get("inflate").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let (a, b) = (v3(el.get("from")), v3(el.get("to")));
    let f = [a[0] - inf, a[1] - inf, a[2] - inf];
    let t = [b[0] + inf, b[1] + inf, b[2] + inf];
    // углы грани: верх-лево, верх-право, низ-лево, низ-право (как Minecraft раскладывает UV) / a face's corners: top-left,
    // top-right, bottom-left, bottom-right (the way Minecraft lays out UV)
    let sides: [(&str, [V3; 4]); 6] = [
        ("north", [[t[0], t[1], f[2]], [f[0], t[1], f[2]], [t[0], f[1], f[2]], [f[0], f[1], f[2]]]),
        ("south", [[f[0], t[1], t[2]], [t[0], t[1], t[2]], [f[0], f[1], t[2]], [t[0], f[1], t[2]]]),
        ("east", [[t[0], t[1], t[2]], [t[0], t[1], f[2]], [t[0], f[1], t[2]], [t[0], f[1], f[2]]]),
        ("west", [[f[0], t[1], f[2]], [f[0], t[1], t[2]], [f[0], f[1], f[2]], [f[0], f[1], t[2]]]),
        ("up", [[f[0], t[1], f[2]], [t[0], t[1], f[2]], [f[0], t[1], t[2]], [t[0], t[1], t[2]]]),
        ("down", [[f[0], f[1], t[2]], [t[0], f[1], t[2]], [f[0], f[1], f[2]], [t[0], f[1], f[2]]]),
    ];
    for (name, mut c) in sides {
        let Some(face) = el.pointer(&format!("/faces/{name}")) else { continue };
        let tex_i = face.get("texture").and_then(Value::as_u64);
        if face.get("texture").is_some_and(Value::is_null) {
            continue;
        }
        let c = c.iter_mut().map(|p| place(*p)).collect::<Vec<_>>();
        let corners = [c[0], c[1], c[2], c[3]];
        let uv = face.get("uv").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<_>>())
            .filter(|a| a.len() == 4);
        let rot = face.get("rotation").and_then(Value::as_f64).unwrap_or(0.0) as i32;
        let bt = tex_i.and_then(|i| texs.get(i as usize)).and_then(Option::as_ref)
            .or_else(|| texs.iter().flatten().next());
        quad_textured(corners, uv.as_deref(), rot, bt, faces);
    }
}

// грань по текселям: UV-прямоугольник делится на клеточки картинки, каждая — своим цветом (не больше 32×32 на грань)
// a face texel by texel: the UV rectangle is split into the picture's cells, each its own colour (at most 32×32 per face)
fn quad_textured(c: [V3; 4], uv: Option<&[f32]>, rot: i32, bt: Option<&BbTex>, faces: &mut Vec<Face>) {
    let lerp3 = |a: V3, b: V3, k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    // точка грани по долям (s вправо, t вниз) / a point of the face by fractions (s rightwards, t downwards)
    let at = |s: f32, t: f32| lerp3(lerp3(c[0], c[1], s), lerp3(c[2], c[3], s), t);
    let (Some(bt), Some(uv)) = (bt, uv) else {
        faces.push(Face { pts: [c[0], c[1], c[3], c[2]], n: 4, color: [200, 200, 200, 255] });
        return;
    };
    let (u1, v1, u2, v2) = (uv[0] * bt.sx, uv[1] * bt.sy, uv[2] * bt.sx, uv[3] * bt.sy);
    let nx = ((u2 - u1).abs().round() as usize).clamp(1, 32);
    let ny = ((v2 - v1).abs().round() as usize).clamp(1, 32);
    for j in 0..ny {
        for i in 0..nx {
            let (s0, s1) = (i as f32 / nx as f32, (i + 1) as f32 / nx as f32);
            let (t0, t1) = (j as f32 / ny as f32, (j + 1) as f32 / ny as f32);
            // поворот UV грани: клеточку картинки берём из повёрнутых долей / the face's UV rotation: take the picture cell from
            // the rotated fractions
            let (sm, tm) = ((s0 + s1) / 2.0, (t0 + t1) / 2.0);
            let (su, tv) = match rot.rem_euclid(360) {
                90 => (tm, 1.0 - sm),
                180 => (1.0 - sm, 1.0 - tm),
                270 => (1.0 - tm, sm),
                _ => (sm, tm),
            };
            let px = u1 + (u2 - u1) * su;
            let py = v1 + (v2 - v1) * tv;
            let x = (px.floor().max(0.0) as usize).min(bt.tex.w.saturating_sub(1));
            let y = (py.floor().max(0.0) as usize).min(bt.tex.h.saturating_sub(1));
            let color = bt.tex.px_at(x, y);
            if color[3] < 16 {
                continue;
            }
            faces.push(Face { pts: [at(s0, t0), at(s1, t0), at(s1, t1), at(s0, t1)], n: 4, color });
        }
    }
}

fn mesh_el(el: &Value, texs: &[Option<BbTex>], place: &dyn Fn(V3) -> V3, faces: &mut Vec<Face>) {
    let Some(verts) = el.get("vertices").and_then(Value::as_object) else { return };
    let origin = v3(el.get("origin"));
    let vpos = |k: &str| -> Option<V3> {
        let p = v3(verts.get(k));
        verts.get(k)?;
        Some(place([p[0] + origin[0], p[1] + origin[1], p[2] + origin[2]]))
    };
    for face in el.get("faces").and_then(Value::as_object).into_iter().flat_map(|o| o.values()) {
        let ids: Vec<String> = face.get("vertices").and_then(Value::as_array).into_iter().flatten()
            .filter_map(|v| v.as_str().map(String::from)).collect();
        let pts: Vec<V3> = ids.iter().filter_map(|k| vpos(k)).collect();
        if pts.len() < 3 || pts.len() != ids.len() {
            continue;
        }
        let bt = face.get("texture").and_then(Value::as_u64).and_then(|i| texs.get(i as usize)).and_then(Option::as_ref);
        // цвет — из середины UV грани / the colour comes from the middle of the face's UV
        let color = bt.and_then(|bt| {
            let uv = face.get("uv")?.as_object()?;
            let (mut u, mut v, mut n) = (0.0, 0.0, 0.0);
            for k in &ids {
                let p = uv.get(k)?.as_array()?;
                u += p.first()?.as_f64()? as f32;
                v += p.get(1)?.as_f64()? as f32;
                n += 1.0;
            }
            let (x, y) = ((u / n * bt.sx) as usize, (v / n * bt.sy) as usize);
            Some(bt.tex.px_at(x.min(bt.tex.w.saturating_sub(1)), y.min(bt.tex.h.saturating_sub(1))))
        }).unwrap_or([200, 200, 200, 255]);
        if color[3] < 16 {
            continue;
        }
        if pts.len() == 4 {
            // у Blockbench четырёхугольник хранит вершины не по кругу: 0, 1, 3, 2 / Blockbench stores a quad's vertices not in
            // order around it: 0, 1, 3, 2
            faces.push(Face { pts: [pts[0], pts[1], pts[3], pts[2]], n: 4, color });
        } else {
            for k in 1..pts.len() - 1 {
                faces.push(tri(pts[0], pts[k], pts[k + 1], color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes() {
        assert_eq!(b64("aGVsbG8="), b"hello");
    }

    #[test]
    fn obj_with_material_colour() {
        let dir = std::env::temp_dir().join(format!("prism-obj-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("m.mtl"), "newmtl red\nKd 1 0 0\n").unwrap_or_default();
        std::fs::write(dir.join("m.obj"), "mtllib m.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nusemtl red\nf 1 2 3 4\n").unwrap_or_default();
        let m = load(&dir.join("m.obj").to_string_lossy()).unwrap_or(Model { faces: vec![] });
        assert_eq!(m.faces.len(), 2);
        assert_eq!(m.faces[0].color, [255, 0, 0, 255]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bbmodel_cube_without_texture() {
        let dir = std::env::temp_dir().join(format!("prism-bb-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let j = r#"{"resolution":{"width":16,"height":16},"elements":[{"from":[0,0,0],"to":[16,16,16],"origin":[8,8,8],
            "faces":{"north":{"uv":[0,0,16,16]},"south":{"uv":[0,0,16,16]},"east":{"uv":[0,0,16,16]},"west":{"uv":[0,0,16,16]},
            "up":{"uv":[0,0,16,16]},"down":{"uv":[0,0,16,16]}}}],"outliner":[],"textures":[]}"#;
        std::fs::write(dir.join("c.bbmodel"), j).unwrap_or_default();
        let m = load(&dir.join("c.bbmodel").to_string_lossy()).unwrap_or(Model { faces: vec![] });
        assert_eq!(m.faces.len(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn element_rotation_turns_around_origin() {
        let p = rot_zyx([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 90.0, 0.0]);
        assert!((p[0]).abs() < 1e-5 && (p[2] + 1.0).abs() < 1e-5);
    }
}
