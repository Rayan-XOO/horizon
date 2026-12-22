<!-- chapter: World warp -->
<!-- separator: 1 -->

### World warp

A world warp bends what the client draws: every camera-relative world position goes through the mod's
function before the projection. A world on the inside of a ring, for example, draws the ground far ahead curving
up overhead. Only the picture bends. Collision, picking and simulation stay flat, and so does the world's own
data.

The mod supplies the bend as a `horizon_client::gfx::world_warp::WarpShape`:

| Method | What it is |
|---|---|
| `shader()` | WGSL defining `fn world_warp(p: vec3<f32>, params: vec4<f32>) -> vec3<f32>` and its inverse `fn world_unwarp(q: vec3<f32>, params: vec4<f32>) -> vec3<f32>` |
| `point(params, p)` | `world_warp` on the CPU |
| `unpoint(params, q)` | `world_unwarp` on the CPU |
| `envelope(params, min, max)` | A box holding every bent point of the box `min..max`. The CPU culls by it. Leave out the method and bent boxes are never culled. |

Two `[[native.mixin]]` rows wire the shape in:

- `horizon_client::game::Game<'_>::world_warp_shape` returns `Some(&YOUR_SHAPE)`. The game asks once at start,
  before the first renderer, and builds every world shader with the shape's WGSL.
- `horizon_client::game::Game<'_>::frame_world_warp(camera)` returns the frame's four parameters, or `None` for a
  flat frame. The game asks every frame. The parameters reach each of the shape's functions on the GPU and the CPU.

The shader may define helper functions and constants. A binding, a global variable, an entry point, a
pipeline-overridable constant (`override`) or a name starting `horizon_` is refused, and the world is then drawn
flat; the log names the reason. Every name the shader declares is renamed `horizon_shape_<name>` when the renderer
splices it in, so a shader pack's names never meet the shape's.

What bends: terrain, fluids, entities, clouds, rain, snow, lightning, particles, block outlines, the world border,
mods' world primitives, and the camera motion that TAA and frame generation reproject through. The sky box, sun,
moon and stars stay flat. Under a warp, GPU culling, box occlusion and mesh-shader terrain are off, and back faces
are kept: the CPU culls each box by its envelope instead, for the shadow pass as for the view. A render capture
replays its frame flat: the capture keeps no warp.
