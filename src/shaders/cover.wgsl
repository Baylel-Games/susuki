// Appended to slices.wgsl. At half-height projection a rotated unit texel spans
// at most sqrt(2) pixels horizontally and sqrt(2)/2 vertically. Check those two
// possible centres with the same inverse transform as slice_texel.
struct CoverInstance {
  x: f32, y: f32, c: f32, s: f32, time: f32, first: u32, count: u32,
}
struct Sample {
  xy: u32, colour: u32, bend: f32, depth: f32,
}
@group(0) @binding(2) var<storage, read> tufts: array<CoverInstance>;
@group(0) @binding(3) var<storage, read> samples: array<Sample>;
@group(0) @binding(4) var<storage, read_write> winners: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read> visible: array<u32>;
struct Motion {
  tread: f32, start: u32, wind: vec2<f32>, anchor: vec2<f32>,
}
@group(0) @binding(6) var<storage, read_write> wind_out: array<Motion>;
@group(0) @binding(7) var<storage, read> motion: array<Motion>;

@compute @workgroup_size(64)
fn cs_wind(@builtin(global_invocation_id) id: vec3<u32>) {
  let index = id.x + samples[0].xy;
  if (index >= samples[0].colour) { return; }
  let tuft = tufts[index];
  let at = vec2<f32>(tuft.x, tuft.y);
  let anchor = on_screen(at);
  let l = lean(at);
  let wind = vec2<f32>(l.x * g.cam.z - l.y * g.cam.w, (l.x * g.cam.w + l.y * g.cam.z) * 0.5);
  wind_out[index] = Motion(l.w, samples[1u + tuft.first].xy, wind, anchor);
}

@compute @workgroup_size(64)
fn cs_cover(@builtin(workgroup_id) id: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let index = id.x + samples[0].xy;
  let tuft = tufts[index];
  let range = samples[1u + tuft.first];
  let size = vec2<u32>(g.view.xy);
  let tread = motion[index].tread;
  let wind = motion[index].wind;
  let anchor = motion[index].anchor;
  for (var n = lane; n < range.colour; n += 64u) {
    let a = samples[range.xy + n];
    let height = (a.xy >> 16u) & 63u;
    let lift = f32(height) - 1.0;
    if (lift * tread > TREAD) { continue; }
    let cell = vec2<f32>(f32(a.xy & 255u), f32((a.xy >> 8u) & 255u)) - 128.0;
    let mid = cell + 0.5;
    let x = floor(mid.x * tuft.c - mid.y * tuft.s - 0.5);
    let y = floor((mid.x * tuft.s + mid.y * tuft.c) * 0.5);
    let ey = 2.0 * y + 1.0;
    let shift = select(vec2<f32>(0.0, -lift), vec2<f32>(3.0), height == 0u);
    let centre = anchor + shift + wind_offset(wind, a.bend);
    // Higher layers win first. At equal depth the later placement wins,
    // just as it does with GreaterEqual and the original draw order.
    let key = ((height + 1u) << 26u) | (index << 10u) | n;
    let ex = x + vec2<f32>(0.5, 1.5);
    let hit = (floor(ex * tuft.c + ey * tuft.s) == vec2<f32>(cell.x)) &
              (floor(-ex * tuft.s + ey * tuft.c) == vec2<f32>(cell.y));
    let pos = vec2<u32>(vec2<i32>(centre + vec2<f32>(x, y)));
    let dst = pos.y * size.x + pos.x;
    if (hit.x && pos.x < size.x && pos.y < size.y) { atomicMax(&winners[dst], key); }
    if (hit.y && pos.x + 1u < size.x && pos.y < size.y) { atomicMax(&winners[dst+1u], key); }
  }
}

@vertex
fn vs_cover(@builtin(vertex_index) n: u32) -> @builtin(position) vec4<f32> {
  return vec4<f32>(select(-1.0, 3.0, n == 1u), select(-1.0, 3.0, n == 2u), 0.0, 1.0);
}
struct CoverOutput {
  @location(0) colour: vec4<f32>,
  @location(1) info: vec4<u32>,
  @builtin(frag_depth) depth: f32,
}
@fragment
fn fs_cover(@builtin(position) p: vec4<f32>) -> CoverOutput {
  let size = vec2<u32>(g.view.xy);
  let key = visible[u32(p.y) * size.x + u32(p.x)];
  if (key == 0u) { discard; }
  let index = (key >> 10u) & 65535u;
  let a = samples[motion[index].start + (key & 1023u)];
  let height = (key >> 26u) - 1u;
  let shade = 1.0 - TREAD_SHADE * motion[index].tread;
  let rgb = unpack4x8unorm(a.colour).rgb * shade;
  let flags = select(OBJECT | (a.xy >> 22u), SHADOW, height == 0u);
  return CoverOutput(vec4<f32>(rgb, 1.0), vec4<u32>(height, flags, 0u, 0u), a.depth);
}
