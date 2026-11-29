// Rotation-only async timewarp: sample the previous world colour along the
// current view ray, rotated into the previous camera. No depth, no motion vectors.
struct Params {
    warp: mat4x4<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var prev_tex: texture_2d<f32>;
@group(0) @binding(2) var prev_samp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    var corners = array<vec2<f32>, 3>(
        vec2(-1.0, -1.0),
        vec2(3.0, -1.0),
        vec2(-1.0, 3.0),
    );
    let p = corners[i];
    var o: VsOut;
    o.pos = vec4(p, 0.0, 1.0);
    // uv (0,0) at the top-left of the framebuffer (NDC y = +1).
    o.uv = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return o;
}

@fragment
fn fs(inp: VsOut) -> @location(0) vec4<f32> {
    let ndc = vec2(inp.uv.x * 2.0 - 1.0, 1.0 - inp.uv.y * 2.0);
    let p = params.warp * vec4(ndc, 1.0, 1.0);
    if (abs(p.w) < 1e-5) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let prev = p.xy / p.w;
    let uv = vec2(prev.x * 0.5 + 0.5, 0.5 - prev.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    return textureSampleLevel(prev_tex, prev_samp, uv, 0.0);
}
