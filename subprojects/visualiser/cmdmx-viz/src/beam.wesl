// VIS-80, VIS-83: a beam is the light scattered in the haze along the view ray. One capped cone per
// beam, its back faces drawn and added together. Every function mirrors its Rust twin in
// `cmdmx-scene/src/scatter.rs` and `lib.rs` (`falloff`); the constants come in the uniform.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, view},
    view_transformations::depth_ndc_to_view_z,
};
@if(DEPTH_PREPASS) import bevy_pbr::prepass::utils::prepass_depth;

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
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> beam: Beam;
// VIS-95: the haze's noise (one byte per texel, 127.5 is average) and its linear, repeating sampler.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var haze_noise: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var haze_sampler: sampler;

// VIS-99: the gobo's texture and its sampler (mips, anisotropic, clamped).
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var gobo_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var gobo_sampler: sampler;

const INF: f32 = 1.0e30;
// VIS-99: Rust `GOBO_MARGIN` (`gobo.rs`): the picture's circle is this much smaller than its texture.
const GOBO_MARGIN: f32 = 1.2;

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
fn gobo_sample(a: vec2<f32>, b: vec2<f32>) -> f32 {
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

@fragment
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
    let span = cone_span(eye, ray, far);
    if span.y <= span.x {
        return vec4<f32>(0.0);
    }
    let axis = beam.axis.xyz;
    let f = fixed();
    let steps = u32(beam.shape.w);
    var sum = 0.0;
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
            sum += s * gobo_sample(p0, p1);
            p0 = p1;
        }
    } else if steps > 1u {
        // Marched: `steps` equal pieces, each sampled at a jittered place.
        let dt = (span.y - span.x) / f32(steps);
        let j = jitter(in.position.xy);
        for (var i = 0u; i < steps; i++) {
            let p = eye + ray * (span.x + (f32(i) + j) * dt);
            let rel = p - beam.lens_at.xyz;
            let along = dot(rel, axis);
            var s = scatter_at(p, ray, along, length(rel - axis * along), f);
            // VIS-95: only the scattering is uneven, not the extinction; none at 0, none in one step.
            if beam.haze.w > 0.0 {
                s *= haze_at(p);
            }
            sum += s * dt;
        }
    } else {
        sum = solve(eye, ray, span.x, span.y, f);
    }
    // Alpha 0: Bevy's `Add` is premultiplied blending (src + dst * (1 - alpha)), so 0 adds only.
    return vec4<f32>(beam.colour.rgb * beam.colour.w * sum, 0.0);
}
