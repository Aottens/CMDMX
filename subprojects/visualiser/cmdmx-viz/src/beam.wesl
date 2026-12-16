// VIS-80, VIS-83: a beam is the light scattered in the haze along the view ray. One capped cone per
// beam, its back faces drawn and added together. Every function mirrors its Rust twin in
// `cmdmx-scene/src/scatter.rs` and `lib.rs` (`falloff`); the constants come in the uniform.
// FIX-121: with `WIDE` the same maths draws many beams at once into a lower resolution (`wide.rs`): the beams
// come from a buffer, one instanced cone each, and `light` is the same function for both.
@if(!WIDE) import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, view},
    view_transformations::depth_ndc_to_view_z,
};
@if(DEPTH_PREPASS && !WIDE) import bevy_pbr::prepass::utils::prepass_depth;
@if(WIDE) import bevy_render::view::View;
@if(WIDE) import bevy_render::globals::Globals;

struct Beam {
    // xyz: the lens centre (world), w: the lens diameter.
    lens_at: vec4<f32>,
    // xyz: the unit axis, w: the length where the cone is capped.
    axis: vec4<f32>,
    // rgb: linear colour times intensity (and the dimming), w: the scattering coefficient.
    colour: vec4<f32>,
    // x: the cut-off half angle (radians), y: the beam angle (degrees), z: the extinction, w: steps.
    shape: vec4<f32>,
    // x: g, y: the reference lens (m), z: one over the haze tile (1 / m), w: the gobo's blur (VIS-99).
    consts: vec4<f32>,
    // The falloff's four knots: degrees off the axis, the light, the slope.
    xs: vec4<f32>,
    ys: vec4<f32>,
    slopes: vec4<f32>,
    // VIS-95: xyz: the haze's drift (tiles per second, plan axes), w: the unevenness (0 is an even haze).
    haze: vec4<f32>,
    // VIS-99: xyz: the gobo picture's right (world), w: tan of half the field angle.
    gobo_x: vec4<f32>,
    // VIS-99: xyz: the picture's top, w: 1 with a gobo, 0 without.
    gobo_y: vec4<f32>,
    // VIS-105: x: the beam's place in the cut buffer plus one, 0 when no tube cuts it.
    cut: vec4<f32>,
}

struct Beams { data: array<Beam> }
// VIS-105: the tubes that cut the beams (rows as in `cuts.rs`).
struct Cuts { data: array<vec4<f32>> }

@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> beam: Beam;
// VIS-95: the haze's noise (one byte per texel, 127.5 is average) and its linear, repeating sampler.
@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(1) var haze_noise: texture_3d<f32>;
@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(2) var haze_sampler: sampler;

// VIS-99: the gobo's texture and its sampler (mips, anisotropic, clamped).
@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(3) var gobo_picture: texture_2d<f32>;
@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(4) var gobo_sampler: sampler;

@if(!WIDE) @group(constants::MATERIAL_BIND_GROUP) @binding(5) var<storage, read> cuts: Cuts;

// FIX-121: the wide pass's bindings (`wide.rs`): the opaque depth's range per low pixel, every beam, and the
// same tubes and haze. A beam is the one the instance is of, set in `wide_fragment`.
@if(WIDE) @group(0) @binding(0) var<uniform> view: View;
@if(WIDE) @group(0) @binding(1) var<uniform> globals: Globals;
@if(WIDE) @group(0) @binding(2) var ranges: texture_2d<f32>;
@if(WIDE) @group(0) @binding(3) var<storage, read> beams: Beams;
@if(WIDE) @group(0) @binding(4) var<storage, read> cuts: Cuts;
@if(WIDE) @group(0) @binding(5) var haze_noise: texture_3d<f32>;
@if(WIDE) @group(0) @binding(6) var haze_sampler: sampler;
@if(WIDE) var<private> beam: Beam;

const INF: f32 = 1.0e30;
// Rust `CUT_BEAMS` (`shadow.rs`): the tubes' rows start after the beams'.
const CUT_BEAMS: u32 = 1024u;
// Rust `CORE` (`shadow.rs`): the part of a soft edge that counts in a tube's dark stretch.
const CORE: f32 = 0.5;
// Rust `GAUSS` (`shadow.rs`): four-point Gauss-Legendre on 0..1.
const GAUSS_AT: vec4<f32> = vec4<f32>(0.06943184, 0.33000948, 0.66999052, 0.93056816);
const GAUSS_W: vec4<f32> = vec4<f32>(0.17392742, 0.32607258, 0.32607258, 0.17392742);
// VIS-99: Rust `GOBO_MARGIN` (`gobo.rs`): the picture's circle is this much smaller than its texture.
const GOBO_MARGIN: f32 = 1.2;
// FIX-121: Rust `WIDE_STEPS` (`wide.rs`): the pieces a stretch is cut in where its width changes much.
const WIDE_STEPS: u32 = 8u;
// FIX-121: Rust `WIDE_RATIO` (`wide.rs`): under this change of width 4 pieces do.
const WIDE_RATIO: f32 = 2.0;

// Rust `falloff` (`lib.rs`): the cubic Hermite curve through the knots; none from the last knot on.
fn falloff(off_deg: f32) -> f32 {
    let off = abs(off_deg);
    if off >= beam.xs.w {
        return 0.0;
    }
    var i = 0;
    if off >= beam.xs.y {
        i = 1;
    }
    if off >= beam.xs.z {
        i = 2;
    }
    let x0 = beam.xs[i];
    let x1 = beam.xs[i + 1];
    let y0 = beam.ys[i];
    let y1 = beam.ys[i + 1];
    let m0 = beam.slopes[i];
    let m1 = beam.slopes[i + 1];
    let h = x1 - x0;
    let t = clamp((off - x0) / h, 0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    return clamp(
        (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * h * m0
            + (-2.0 * t3 + 3.0 * t2) * y1 + (t3 - t2) * h * m1,
        0.0,
        1.0,
    );
}

// Rust `phase` (`scatter.rs`): Henyey-Greenstein times 4 pi.
fn phase(cos_theta: f32, g: f32) -> f32 {
    let r = inverseSqrt(1.0 + g * g - 2.0 * g * cos_theta);
    return (1.0 - g * g) * r * r * r;
}

// Rust `beam_fade` (`scatter.rs`): the reference lens over the beam's width at `d`, squared, and the extinction.
// `spread` is `2 tan(beam / 2)`, worked out once per fragment.
fn beam_fade(d: f32, spread: f32) -> f32 {
    let width = beam.lens_at.w + d * spread;
    let r = beam.consts.y / width;
    return r * r * exp(-beam.shape.z * d);
}

// Rust `cone_span` (`scatter.rs`): where the ray is inside the capped cone, clipped to [0, far];
// (1, 0) when nothing is left.
fn cone_span(eye: vec3<f32>, ray: vec3<f32>, far: f32) -> vec2<f32> {
    let none = vec2<f32>(1.0, 0.0);
    let axis = beam.axis.xyz;
    let k = tan(beam.shape.x);
    let a0 = beam.lens_at.w * 0.5 / k;
    let apex = beam.lens_at.xyz - axis * a0;
    let w = eye - apex;
    let s0 = dot(w, axis);
    let c = dot(ray, axis);
    let q = 1.0 + k * k;
    let a = 1.0 - q * c * c;
    let b = dot(w, ray) - q * s0 * c;
    let e = dot(w, w) - q * s0 * s0;
    var lo = -INF;
    var hi = INF;
    if abs(c) < 1.0e-7 {
        if s0 < a0 || s0 > a0 + beam.axis.w {
            return none;
        }
    } else {
        let p = (a0 - s0) / c;
        let r = (a0 + beam.axis.w - s0) / c;
        lo = min(p, r);
        hi = max(p, r);
    }
    var s1 = vec2<f32>(1.0, 0.0);
    var s2 = vec2<f32>(1.0, 0.0);
    let disc = b * b - a * e;
    if abs(a) < 1.0e-7 {
        if abs(b) < 1.0e-9 {
            return none;
        }
        let t = -e / (2.0 * b);
        if b > 0.0 {
            s1 = vec2<f32>(-INF, t);
        } else {
            s1 = vec2<f32>(t, INF);
        }
    } else if a > 0.0 && disc < 0.0 {
        return none;
    } else {
        let root = sqrt(max(disc, 0.0));
        let ra = (-b - root) / a;
        let rb = (-b + root) / a;
        let r1 = min(ra, rb);
        let r2 = max(ra, rb);
        if a > 0.0 {
            s1 = vec2<f32>(r1, r2);
        } else {
            s1 = vec2<f32>(-INF, r1);
            s2 = vec2<f32>(r2, INF);
        }
    }
    let a1 = vec2<f32>(max(max(s1.x, lo), 0.0), min(min(s1.y, hi), far));
    if a1.y > a1.x {
        return a1;
    }
    let a2 = vec2<f32>(max(max(s2.x, lo), 0.0), min(min(s2.y, hi), far));
    if a2.y > a2.x {
        return a2;
    }
    return none;
}

// Rust `cut_air`'s half lines `a + b t >= 0`, four at a time, cutting the stretch `s` (x: lo, y: hi).
fn cut_halves(a: vec4<f32>, b: vec4<f32>, s: vec2<f32>) -> vec2<f32> {
    let bb = select(b, vec4<f32>(1.0e-9), abs(b) < vec4<f32>(1.0e-9));
    let q = -a / bb;
    let lo = select(vec4<f32>(-INF), q, bb > vec4<f32>(0.0));
    let hi = select(q, vec4<f32>(INF), bb > vec4<f32>(0.0));
    return vec2<f32>(
        max(s.x, max(max(lo.x, lo.y), max(lo.z, lo.w))),
        min(s.y, min(min(hi.x, hi.y), min(hi.z, hi.w)))
    );
}

// Rust `cut_air` (`shadow.rs`): what the tubes let through in each quarter of the view ray's stretch
// `t0..t1`. Each tube's dark stretch is cut out by five half lines and its mean shade taken at the
// four Gauss points together (`Shadow::shade` less its `full`, which is in the weight).
fn cut_air(eye: vec3<f32>, ray: vec3<f32>, t0: f32, t1: f32) -> vec4<f32> {
    // FIX-121: an edge sharper than a low pixel would show as steps, so it is that much softer.
    @if(WIDE) let least = low_pixel(0.5 * (t0 + t1));
    var out = vec4<f32>(1.0);
    let id = u32(beam.cut.x);
    let head = cuts.data[2u * (id - 1u)];
    let what = cuts.data[2u * (id - 1u) + 1u];
    let w = eye - head.xyz;
    let first = 2u * CUT_BEAMS + 4u * u32(what.x);
    let dt = (t1 - t0) / 4.0;
    let quarter = t0 + dt * vec4<f32>(0.0, 1.0, 2.0, 3.0);
    for (var i = 0u; i < u32(what.y); i++) {
        let a = cuts.data[first + 4u * i];
        let b = cuts.data[first + 4u * i + 1u];
        // Lines x.x + x.y t along the ray.
        let k = vec2<f32>(dot(w, b.xyz), dot(ray, b.xyz));
        let d = vec2<f32>(dot(w, a.xyz), dot(ray, a.xyz));
        var soft = head.w * CORE * vec2<f32>(k.x - 1.0, k.y);
        @if(WIDE) { soft.x += CORE * least; }
        let wide = a.w * k + soft;
        // Behind the tube and between its sides; most rays miss a tube here already.
        var s = cut_halves(
            vec4<f32>(k.x - 1.0, wide.x - d.x, wide.x + d.x, 1.0),
            vec4<f32>(k.y, wide.y - d.y, wide.y + d.y, 0.0),
            vec2<f32>(t0, t1)
        );
        if s.y <= s.x {
            continue;
        }
        // And between its ends.
        let c = cuts.data[first + 4u * i + 2u];
        let weight = cuts.data[first + 4u * i + 3u].x;
        let e = vec2<f32>(dot(w, c.xyz), dot(ray, c.xyz)) - k * b.w;
        s = cut_halves(
            vec4<f32>(e.x + soft.x, k.x * c.w - e.x + soft.x, 1.0, 1.0),
            vec4<f32>(e.y + soft.y, k.y * c.w - e.y + soft.y, 0.0, 0.0),
            s
        );
        if s.y <= s.x {
            continue;
        }
        // The shade at the four Gauss points of the stretch.
        let t = s.x + (s.y - s.x) * GAUSS_AT;
        let k4 = k.x + k.y * t;
        var sf = max(head.w * (k4 - 1.0), vec4<f32>(1.0e-4));
        @if(WIDE) { sf += least; }
        let d4 = d.x + d.y * t;
        let h4 = a.w * k4;
        let e4 = e.x + e.y * t;
        let two = 2.0 * sf;
        let across = smoothstep(vec4<f32>(0.0), vec4<f32>(1.0), (d4 + h4) / two + 0.5)
            - smoothstep(vec4<f32>(0.0), vec4<f32>(1.0), (d4 - h4) / two + 0.5);
        let along = smoothstep(vec4<f32>(0.0), vec4<f32>(1.0), e4 / two + 0.5)
            - smoothstep(vec4<f32>(0.0), vec4<f32>(1.0), (e4 - k4 * c.w) / two + 0.5);
        let shade = select(vec4<f32>(0.0), across * along, k4 > vec4<f32>(1.0));
        let dark = weight * dot(GAUSS_W, shade);
        let share = clamp((min(vec4<f32>(s.y), quarter + dt) - max(vec4<f32>(s.x), quarter)) / dt, vec4<f32>(0.0), vec4<f32>(1.0));
        out *= 1.0 - dark * share;
    }
    return out;
}

// What the tubes let through to piece `i` of `n` equal pieces of the stretch: four pieces one quarter
// each, two the mean of two, one the mean of all four.
fn cut_piece(through: vec4<f32>, i: u32, n: u32) -> f32 {
    if n >= 4u {
        return through[min(i * 4u / n, 3u)];
    }
    if n == 2u {
        return 0.5 * (through[2u * i] + through[2u * i + 1u]);
    }
    return 0.25 * dot(through, vec4<f32>(1.0));
}

// The cone's radius `along` the axis from the lens.
fn radius_at(along: f32, k: f32) -> f32 {
    return max(beam.lens_at.w * 0.5 + along * k, 1.0e-4);
}

// What every point of one fragment shares: tan of the cut-off half, the apex, the fade's spread.
struct Fixed {
    k: f32,
    apex: vec3<f32>,
    spread: f32,
}

fn fixed() -> Fixed {
    let k = tan(beam.shape.x);
    let apex = beam.lens_at.xyz - beam.axis.xyz * (beam.lens_at.w * 0.5 / k);
    let spread = 2.0 * tan(radians(clamp(beam.shape.y, 0.5, 170.0)) * 0.5);
    return Fixed(k, apex, spread);
}

// Rust `haze_at` (`scatter.rs`): how thick the haze is at `p` against the average. The place goes to
// plan axes (x, -z, y) so it is the same noise as Rust's; the drift comes from Bevy's wrapped
// clock, so the material does not change every frame.
fn haze_at(p: vec3<f32>) -> f32 {
    let plan = vec3<f32>(p.x, -p.z, p.y);
    let n = textureSampleLevel(haze_noise, haze_sampler, plan * beam.consts.z - beam.haze.xyz * globals.time, 0.0).r;
    return 1.0 + beam.haze.w * (2.0 * n - 1.0);
}

// One point of the stretch: the light scattered towards the eye, per metre, without colour.
// `radial` is the distance to the axis the profile is taken at.
fn scatter_at(p: vec3<f32>, ray: vec3<f32>, along: f32, radial: f32, f: Fixed) -> f32 {
    let u = radial / radius_at(along, f.k);
    let profile = falloff(u * beam.xs.w);
    if profile <= 0.0 {
        return 0.0;
    }
    let cos_theta = dot(normalize(p - f.apex), -ray);
    return profile * beam_fade(along, f.spread) * phase(cos_theta, beam.consts.x);
}

// FIX-121: `falloff` for four angles at once. Only the wide loop uses it (and `scatter4`): four points at a
// time, 80 beams cost 0.8 ms of 16 on the owner's Mac; that is why they are not the cones' own loop.
@if(WIDE) fn falloff4(off: vec4<f32>) -> vec4<f32> {
    let b = off >= vec4<f32>(beam.xs.y);
    let c = off >= vec4<f32>(beam.xs.z);
    let x0 = select(select(vec4<f32>(beam.xs.x), vec4<f32>(beam.xs.y), b), vec4<f32>(beam.xs.z), c);
    let x1 = select(select(vec4<f32>(beam.xs.y), vec4<f32>(beam.xs.z), b), vec4<f32>(beam.xs.w), c);
    let y0 = select(select(vec4<f32>(beam.ys.x), vec4<f32>(beam.ys.y), b), vec4<f32>(beam.ys.z), c);
    let y1 = select(select(vec4<f32>(beam.ys.y), vec4<f32>(beam.ys.z), b), vec4<f32>(beam.ys.w), c);
    let m0 = select(select(vec4<f32>(beam.slopes.x), vec4<f32>(beam.slopes.y), b), vec4<f32>(beam.slopes.z), c);
    let m1 = select(select(vec4<f32>(beam.slopes.y), vec4<f32>(beam.slopes.z), b), vec4<f32>(beam.slopes.w), c);
    let h = x1 - x0;
    let t = clamp((off - x0) / h, vec4<f32>(0.0), vec4<f32>(1.0));
    let t2 = t * t;
    let t3 = t2 * t;
    let s = 3.0 * t2 - 2.0 * t3;
    let y = (1.0 - s) * y0 + (t3 - 2.0 * t2 + t) * h * m0 + s * y1 + (t3 - t2) * h * m1;
    return select(clamp(y, vec4<f32>(0.0), vec4<f32>(1.0)), vec4<f32>(0.0), off >= vec4<f32>(beam.xs.w));
}

// FIX-121: `scatter_at` for four points of the ray at once, `t` from the eye.
@if(WIDE) fn scatter4(eye: vec3<f32>, ray: vec3<f32>, t: vec4<f32>, f: Fixed) -> vec4<f32> {
    let w = eye - beam.lens_at.xyz;
    let wr = dot(w, ray);
    let along = dot(w, beam.axis.xyz) + t * dot(ray, beam.axis.xyz);
    let radial2 = max(dot(w, w) + t * (2.0 * wr + t) - along * along, vec4<f32>(0.0));
    let half_lens = beam.lens_at.w * 0.5;
    let profile = falloff4(sqrt(radial2) / max(half_lens + along * f.k, vec4<f32>(1.0e-4)) * beam.xs.w);
    let a0 = half_lens / f.k;
    let back = along + a0;
    let cos_theta = -(wr + a0 * dot(ray, beam.axis.xyz) + t) * inverseSqrt(back * back + radial2);
    let r = beam.consts.y / (beam.lens_at.w + along * f.spread);
    let g = beam.consts.x;
    let q = inverseSqrt(1.0 + g * g - 2.0 * g * cos_theta);
    return profile * r * r * exp(-beam.shape.z * along) * (1.0 - g * g) * q * q * q;
}

// Interleaved gradient noise: a static jitter per pixel (there is no TAA to average it).
fn jitter(frag: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
}

// The stretch `a..b` of the ray solved in one: the midpoint for the fade and the phase, the profile
// at the rms radius along the chord, `sqrt(b^2 + h^2 / 3)`, so a side view is not as bright as the
// axis. Times the stretch's length.
fn solve(eye: vec3<f32>, ray: vec3<f32>, a: f32, b: f32, f: Fixed) -> f32 {
    let tm = 0.5 * (a + b);
    let p = eye + ray * tm;
    let rel = p - beam.lens_at.xyz;
    let along = dot(rel, beam.axis.xyz);
    let m = length(rel - beam.axis.xyz * along);
    let c = dot(ray, beam.axis.xyz);
    let h = 0.5 * (b - a) * sqrt(max(1.0 - c * c, 0.0));
    return scatter_at(p, ray, along, sqrt(m * m + h * h / 3.0), f) * (b - a);
}

// Rust `gobo_place` (`gobo_beam.rs`): where `p` lies in the picture: x right, y up, 1 at the field's
// edge across the beam at the point's distance along it.
fn gobo_place(p: vec3<f32>) -> vec2<f32> {
    let rel = p - beam.lens_at.xyz;
    let r = max(beam.lens_at.w * 0.5 + dot(rel, beam.axis.xyz) * beam.gobo_x.w, 1.0e-4);
    return vec2<f32>(dot(rel, beam.gobo_x.xyz), dot(rel, beam.gobo_y.xyz)) / r;
}

// Rust `gobo_light`'s one piece (`gobo_beam.rs`): the picture's mean along the line between two
// places, as one anisotropic sample: at their middle, as long as their difference along the line
// (at least the blur) and the blur across it.
@if(!WIDE) fn gobo_sample(a: vec2<f32>, b: vec2<f32>) -> f32 {
    let to_uv = vec2<f32>(0.5 / GOBO_MARGIN, -0.5 / GOBO_MARGIN);
    let d = (b - a) * to_uv;
    let len = length(d);
    var dir = vec2<f32>(1.0, 0.0);
    if len > 1.0e-6 {
        dir = d / len;
    }
    let uv = 0.5 + 0.5 * (a + b) * to_uv;
    return textureSampleGrad(
        gobo_picture,
        gobo_sampler,
        uv,
        dir * max(len, beam.consts.w),
        vec2<f32>(-dir.y, dir.x) * beam.consts.w,
    ).r;
}

// The light one beam sends along the view ray from `eye`, without colour: the ray's stretch inside the cone,
// clipped to `far`, summed. `at` is the pixel, for the jitter.
fn light(eye: vec3<f32>, ray: vec3<f32>, far: f32, at: vec2<f32>) -> f32 {
    let span = cone_span(eye, ray, far);
    if span.y <= span.x {
        return 0.0;
    }
    let axis = beam.axis.xyz;
    let f = fixed();
    let steps = u32(beam.shape.w);
    var sum = 0.0;
    // VIS-105: only a beam with tubes in it works them out; a stage without tubes has none of this code
    // (VIS-107: it costs time even when it does not run).
    @if(TUBES) var through = vec4<f32>(1.0);
    @if(TUBES) {
        if beam.cut.x > 0.0 {
            through = cut_air(eye, ray, span.x, span.y);
        }
    }
    // FIX-121: the wide pass has no gobos (their beams keep their cones).
    @if(!WIDE) {
        if beam.gobo_y.w > 0.0 {
            // VIS-99: a gobo: `steps` equal pieces, each solved in one and lit by one sample of the
            // picture along its line; no jitter, so no grain.
            let dt = (span.y - span.x) / f32(max(steps, 1u));
            var p0 = gobo_place(eye + ray * span.x);
            for (var i = 0u; i < max(steps, 1u); i++) {
                let a = span.x + f32(i) * dt;
                let b = a + dt;
                let p1 = gobo_place(eye + ray * b);
                var s = solve(eye, ray, a, b, f);
                if beam.haze.w > 0.0 {
                    s *= haze_at(eye + ray * (0.5 * (a + b)));
                }
                @if(TUBES) {
                    s *= cut_piece(through, i, max(steps, 1u));
                }
                sum += s * gobo_sample(p0, p1);
                p0 = p1;
            }
            return sum;
        }
    }
    if steps > 1u {
        @if(WIDE) {
            // FIX-121: pieces of equal fade, four at a time (Rust `fade_pieces`): evenly in one over the
            // beam's width, so they crowd at the lens. No jitter: at a low resolution it turns to blotches.
            let w = eye - beam.lens_at.xyz;
            let at0 = dot(w, axis) + span.x * dot(ray, axis);
            let w0 = beam.lens_at.w + max(at0, 0.0) * f.spread;
            let w1 = beam.lens_at.w + max(at0 + (span.y - span.x) * dot(ray, axis), 0.0) * f.spread;
            // Eight only where the width changes much along the stretch; four give the same there.
            let count = select(4u, WIDE_STEPS, max(w0, w1) > WIDE_RATIO * min(w0, w1));
            for (var i = 0u; i < count; i += 4u) {
                let x = (f32(i) + vec4<f32>(0.5, 1.5, 2.5, 3.5)) / f32(count);
                let y = x * w0 / ((1.0 - x) * w1 + x * w0);
                let t = span.x + y * (span.y - span.x);
                var s = scatter4(eye, ray, t, f);
                // `scatter4` has the fade at `t`; the piece has its mean.
                let wt = w0 + y * (w1 - w0);
                s *= wt * wt / (w0 * w1);
                if beam.haze.w > 0.0 {
                    s *= vec4<f32>(haze_at(eye + ray * t.x), haze_at(eye + ray * t.y), haze_at(eye + ray * t.z), haze_at(eye + ray * t.w));
                }
                @if(TUBES) {
                    // The tubes' quarters of the stretch, the same as `cut_piece`'s.
                    let m = vec4<u32>(min(y * 4.0, vec4<f32>(3.0)));
                    s *= vec4<f32>(through[m.x], through[m.y], through[m.z], through[m.w]);
                }
                sum += dot(s, vec4<f32>(1.0)) * (span.y - span.x) / f32(count);
            }
            return sum;
        }
        // Marched: `steps` equal pieces, each sampled at a jittered place.
        let dt = (span.y - span.x) / f32(steps);
        let j = jitter(at);
        for (var i = 0u; i < steps; i++) {
            let p = eye + ray * (span.x + (f32(i) + j) * dt);
            let rel = p - beam.lens_at.xyz;
            let along = dot(rel, axis);
            var s = scatter_at(p, ray, along, length(rel - axis * along), f);
            // VIS-95: only the scattering is uneven, not the extinction; none at 0, none in one step.
            if beam.haze.w > 0.0 {
                s *= haze_at(p);
            }
            @if(TUBES) {
                s *= cut_piece(through, i, steps);
            }
            sum += s * dt;
        }
    } else {
        sum = solve(eye, ray, span.x, span.y, f);
        @if(TUBES) {
            sum *= cut_piece(through, 0u, 1u);
        }
    }
    return sum;
}

@if(!WIDE) @fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // VIS-68: an orthographic view (clip_from_view[3][3] is 1) has one ray for every pixel, the
    // view's forward, from the point of the camera's plane that lies in line with the fragment.
    let forward = -view.world_from_view[2].xyz;
    var eye = view.world_position;
    var ray = normalize(in.world_position.xyz - eye);
    if view.clip_from_view[3][3] == 1.0 {
        ray = forward;
        eye = in.world_position.xyz - forward * dot(in.world_position.xyz - view.world_position, forward);
    }
    // What is in front: the opaque depth as a distance along the ray (view z over the ray's cosine
    // with the view's forward). MSAA: sample 0, not the fragment's own, so no sample shading.
    var far = INF;
    @if(DEPTH_PREPASS) {
        let d = prepass_depth(in.position, 0u);
        if d > 0.0 {
            far = -depth_ndc_to_view_z(d) / dot(ray, forward);
        }
    }
    let sum = light(eye, ray, far, in.position.xy);
    // Alpha 0: Bevy's `Add` is premultiplied blending (src + dst * (1 - alpha)), so 0 adds only.
    return vec4<f32>(beam.colour.rgb * beam.colour.w * sum, 0.0);
}

// FIX-121: the wide pass's cone: the same capped cone as `BeamUniform::points`, 24 sides, 12 points a side,
// from the instance's beam (`mesh()`'s indices, written out). Back faces, as the material's.
@if(WIDE) struct WideVertex {
    @builtin(position) at: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) id: u32,
}

@if(WIDE) @vertex
fn wide_vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) id: u32) -> WideVertex {
    let b = beams.data[id];
    let axis = b.axis.xyz;
    let side = v / 12u;
    // 0: lens ring, 1: cap ring, 2: lens centre, 3: cap centre; the side or the next one.
    var what = array<vec2<u32>, 12>(
        vec2(0u, 0u), vec2(0u, 1u), vec2(1u, 1u), vec2(0u, 0u), vec2(1u, 1u), vec2(1u, 0u),
        vec2(2u, 0u), vec2(0u, 1u), vec2(0u, 0u), vec2(3u, 0u), vec2(1u, 0u), vec2(1u, 1u));
    let w = what[v % 12u];
    let helper = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(axis.y) < 0.9);
    let e1 = normalize(cross(axis, helper));
    let e2 = cross(axis, e1);
    let turn = 6.2831853 * f32((side + w.y) % 24u) / 24.0;
    let far_end = (w.x & 1u) == 1u;
    let r = select(b.lens_at.w * 0.5, b.lens_at.w * 0.5 + b.axis.w * tan(b.shape.x), far_end);
    var p = b.lens_at.xyz + select(0.0, b.axis.w, far_end) * axis;
    if w.x < 2u {
        p += (e1 * cos(turn) + e2 * sin(turn)) * r;
    }
    return WideVertex(view.clip_from_world * vec4<f32>(p, 1.0), p, id);
}

// near_light: the light in front of the block's nearest opaque surface; far_light: in front of its farthest.
@if(WIDE) struct WideLight {
    @location(0) near_light: vec4<f32>,
    @location(1) far_light: vec4<f32>,
}

// The distance along a ray (`c` its cosine with the view's forward) of a depth; far for no depth.
@if(WIDE) fn depth_at(z: f32, c: f32) -> f32 {
    if z <= 0.0 {
        return INF;
    }
    if view.clip_from_view[3][3] == 1.0 {
        return -(z - view.clip_from_view[3][2]) / view.clip_from_view[2][2] / c;
    }
    return view.clip_from_view[3][2] / z / c;
}

// How far two depths lie apart, as a share of their distance; an orthographic view's eye has no distance, so
// there in tens of metres. `wide.wesl` has the same.
@if(WIDE) fn apart(a: f32, b: f32) -> f32 {
    if view.clip_from_view[3][3] == 1.0 {
        return abs(a - b) / abs(view.clip_from_view[2][2]) * 0.1;
    }
    return abs(a - b) / max(max(a, b), 1.0e-9);
}

// How wide a pixel of the wide pass is at distance `t` along the ray, in metres.
@if(WIDE) fn low_pixel(t: f32) -> f32 {
    let one = 2.0 / (view.clip_from_view[1][1] * f32(textureDimensions(ranges).y));
    return one * select(t, 1.0, view.clip_from_view[3][3] == 1.0);
}

// Alpha is 1 where the block holds two depths (the second `light` is worked out only then), else 0.
@if(WIDE) @fragment
fn wide_fragment(in: WideVertex) -> WideLight {
    beam = beams.data[in.id];
    let forward = -view.world_from_view[2].xyz;
    var eye = view.world_position;
    var ray = normalize(in.world - eye);
    if view.clip_from_view[3][3] == 1.0 {
        ray = forward;
        eye = in.world - forward * dot(in.world - view.world_position, forward);
    }
    let r = textureLoad(ranges, vec2<i32>(in.at.xy), 0).xy;
    let c = dot(ray, forward);
    let k = beam.colour.rgb * beam.colour.w;
    // Reverse z: `r.x` is the block's farthest surface, `r.y` its nearest.
    let behind = light(eye, ray, depth_at(r.x, c), in.at.xy);
    var front = behind;
    let split = apart(r.x, r.y) > 0.02;
    if split {
        front = light(eye, ray, depth_at(r.y, c), in.at.xy);
    }
    return WideLight(vec4<f32>(k * front, select(0.0, 1.0, split)), vec4<f32>(k * behind, 0.0));
}
