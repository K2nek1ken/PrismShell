// prismshell (patch 33): a group laid in perspective. settings[0..3] are the rows of a 3×3 matrix that takes a pixel of the
// target to the spot of the group's canvas it shows (a homography, so straight lines stay straight and far parts shrink);
// settings[0].w is the opacity, settings[1].w and settings[2].w where the group's canvas starts on the window. The canvas holds premultiplied colours, so mixing four neighbours is exact
// prismshell (patch 33): a group laid in perspective. settings[0..3] are the rows of a 3×3 matrix taking a pixel of the target
// to the spot of the group's canvas it shows; settings[0].w is the opacity

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> settings: array<vec4<f32>, 3>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;

    return vec4<f32>(x, y, 0.0, 1.0);
}

// past the canvas edge nothing shows
fn texel(at: vec2<i32>, size: vec2<i32>) -> vec4<f32> {
    if at.x < 0 || at.y < 0 || at.x >= size.x || at.y >= size.y {
        return vec4<f32>(0.0);
    }

    return textureLoad(source, at, 0);
}

@fragment
fn warp(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec3<f32>(position.xy, 1.0);
    let q = vec3<f32>(dot(settings[0].xyz, p), dot(settings[1].xyz, p), dot(settings[2].xyz, p));

    // behind the eye
    if q.z <= 0.00001 {
        return vec4<f32>(0.0);
    }

    // pixel centres sit at .5, so a texel's own spot is a whole number after the shift
    // prismshell (patch 34): the group's canvas starts at (settings[1].w, settings[2].w) of the window / where its canvas starts
    let spot = q.xy / q.z - vec2<f32>(settings[1].w, settings[2].w) - vec2<f32>(0.5);
    let base = floor(spot);
    let f = spot - base;
    let at = vec2<i32>(base);
    let size = vec2<i32>(textureDimensions(source));

    let top = mix(texel(at, size), texel(at + vec2<i32>(1, 0), size), f.x);
    let bottom = mix(texel(at + vec2<i32>(0, 1), size), texel(at + vec2<i32>(1, 1), size), f.x);

    return mix(top, bottom, f.y) * settings[0].w;
}
