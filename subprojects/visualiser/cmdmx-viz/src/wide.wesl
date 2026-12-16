// FIX-121 (VIS-13, VIS-84): the two passes round the beams `beam.wesl` draws together at one Nth of the view's
// resolution: `range` finds the farthest and nearest opaque depth under each low pixel, `up` adds the beams'
// light back to the picture. Rust `wide.rs` has the passes.
import bevy_render::view::View;
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var<uniform> view: View;
// x: N, the factor the beams are drawn smaller by (the other lanes are the same).
@group(0) @binding(6) var<uniform> factor: vec4<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;

// The range of the opaque depth in each N x N block of the view, `x` the farthest and `y` the nearest
// (reverse z: 1 is near, 0 is far, so `x` is the smaller). Without it a low pixel on an edge has one depth
// to clip the beams by, and the edge shows.
@if(DEPTH) @fragment
fn range(@builtin(position) at: vec4<f32>) -> @location(0) vec2<f32> {
    let n = i32(factor.x);
    let first = vec2<i32>(view.viewport.xy);
    let last = first + vec2<i32>(view.viewport.zw) - 1;
    let corner = first + vec2<i32>(at.xy) * n;
    var lo = 1.0;
    var hi = 0.0;
    for (var y = 0; y < n; y++) {
        for (var x = 0; x < n; x++) {
            let z = textureLoad(depth, clamp(corner + vec2<i32>(x, y), first, last), 0);
            lo = min(lo, z);
            hi = max(hi, z);
        }
    }
    return vec2<f32>(lo, hi);
}

@if(!DEPTH) @group(0) @binding(2) var ranges: texture_2d<f32>;
// The beams' light in front of the nearest surface of a block and of its farthest (the same where they are one).
@if(!DEPTH) @group(0) @binding(3) var near_light: texture_2d<f32>;
@if(!DEPTH) @group(0) @binding(4) var far_light: texture_2d<f32>;

// How far two depths lie apart, as a share of their distance; an orthographic view's eye has no distance, so
// there in tens of metres. `beam.wesl` has the same.
@if(!DEPTH) fn apart(a: f32, b: f32) -> f32 {
    if view.clip_from_view[3][3] == 1.0 {
        return abs(a - b) / abs(view.clip_from_view[2][2]) * 0.1;
    }
    return abs(a - b) / max(max(a, b), 1.0e-9);
}

// The beams' light at a full-resolution pixel, added to the picture: the four nearest low pixels, each
// mixing its near and far light by where this pixel's own depth lies in the block's range, weighted by
// the bilinear share and less the farther its depth is from the block's, so light does not run over an edge.
@if(!DEPTH) @fragment
fn up(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let at_low = (at.xy - view.viewport.xy) / factor.x;
    let z = textureLoad(depth, vec2<i32>(at.xy), 0);
    let p = at_low - 0.5;
    let base = floor(p);
    let f = p - base;
    let top = vec2<i32>(textureDimensions(ranges)) - 1;
    var sum = vec3<f32>(0.0);
    var all = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1);
        let q = clamp(vec2<i32>(base) + o, vec2<i32>(0), top);
        let r = textureLoad(ranges, q, 0).xy;
        let t = clamp((z - r.x) / max(r.y - r.x, 1.0e-9), 0.0, 1.0);
        let c = mix(textureLoad(far_light, q, 0).rgb, textureLoad(near_light, q, 0).rgb, t);
        let off = min(apart(z, r.x), apart(z, r.y));
        let b = mix(1.0 - f, f, vec2<f32>(o));
        let w = (b.x * b.y + 1.0e-4) / (1.0 + 1000.0 * off);
        sum += w * c;
        all += w;
    }
    // Alpha 0: the target adds, as the cones do.
    return vec4<f32>(sum / all, 0.0);
}
