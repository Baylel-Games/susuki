// Full-screen passes following the 8 x 8 lamp reduction in lamps.wgsl:
//   fs_spread  1/8 size: bound nearby halo sources and list possible world lights for each block
//   fs_light   the lighting, outline, lamp halo, ground and ground shadow of the skill's lightStack, per pixel
//
// A frame with effects uses cs_lamps_fx and fs_light_fx instead. They read two more pictures from the effects pass:
// `glow_tex`, whose pixels count as lamps for the mask and the halo, and `fx_tex`, which is laid over the finished
// pixel. They are separate entry points, not a switch in the globals, so a frame without effects runs the same
// code, at the same speed, as before effects existed.

struct Globals {
  view: vec4<f32>,     // width, height, squash, optional slice origin table row
  cam: vec4<f32>,      // centre x, y, cos, sin of the camera turn
  shake: vec4<f32>,    // whole px the picture is knocked aside this frame (x, y), how far the ground has moved
  light: vec4<f32>,    // light direction x, y on screen, outline on, lighting on
  ground: vec4<f32>,   // 0 flat colour / 1 city streets / 2 meadow; streets: pitch x, y; meadow: path swing, swing length, half width
  ground2: vec4<f32>,  // streets: block width, height; meadow: the yard's middle x, y and radius
  bg: vec4<f32>,       // flat ground colour 0..255
  world: vec4<f32>,    // world width, height
  wind: vec4<f32>,     // used by slices.wgsl
  wind2: vec4<f32>,
  pushers: array<vec4<f32>, 16>,
  blink: array<vec4<f32>, 128>,
  grade_mul: vec4<f32>,   // the time of day: every pixel but a lamp's is multiplied by rgb (w: 1 if there is one)
  grade_add: vec4<f32>,   // and has this added, 0..255 (w: number of lights)
  lights: array<vec4<f32>, 16>,      // x, y in the world, radius, strength
  light_col: array<vec4<f32>, 16>,   // colour 0..1
  water: vec4<f32>,       // a stream: the y it runs along, its swing, the length of a swing, half its width (0: none)
  weather: vec4<f32>,     // rain 0..1, fog 0..1, dither pattern 0 noise / 2 coarse / 4 fine, steps in a light
  tiles: vec4<f32>,       // the ground's tile layer: the map's corner x, y in the world, px along a tile (0: none), tiles in a row of the sheet
  tiles2: vec4<f32>,      // cells across and down the map, tiles on the sheet
  shadow: vec4<f32>,      // dithered edge in px, then RGB blocked in full shadow (0..255)
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var colour_tex: texture_2d<f32>;
@group(0) @binding(2) var info_tex: texture_2d<u32>;
@group(0) @binding(3) var lamp_tex: texture_2d<u32>;
@group(0) @binding(4) var fx_tex: texture_2d<f32>;     // effects: colour times opacity, opacity
@group(0) @binding(5) var glow_tex: texture_2d<f32>;   // effects that shine: their colour
// The ground's tile layer (tiles.rs), in a group of its own: one pixel each when a scene has none.
@group(1) @binding(0) var tile_map: texture_2d<u32>;   // a cell: 0 empty, or the tile's number from 1 | quarter turns << 12 | mirrored << 14
@group(1) @binding(1) var tile_sheet: texture_2d<f32>; // the tiles, side by side

const LAMP: u32 = 4u;
const SHADOW: u32 = 8u;
const OBJECT: u32 = 16u;
// A shining effect pixel is a lamp of this light scale: its halo reaches 4 px times this.
const GLOW_K: u32 = 2u;
// In the 1/8-size masks: the largest lamp scale in reach in the low two bits, and this bit where shining effect
// pixels are in reach, so only pixels near an effect pay for reading the glow picture.
const NEAR_GLOW: u32 = 4u;
// A lamp is a few pixels, an effect sprite a few dozen: each of its pixels gives this share of a lamp pixel's light.
const GLOW_GAIN: f32 = 0.4;
// With an ordered dither: the steps in a lamp's glow on the ground, and how much of a step of light is pattern (1: all of
// it, less leaves plain bands between).
const GLOW_STEPS: f32 = 8.0;
const MELT: f32 = 0.8;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  return vec4<f32>(f32(i32(vi & 1u) * 4 - 1), f32(i32(vi >> 1u) * 4 - 1), 0.0, 1.0);
}

fn info_at(p: vec2<i32>) -> vec2<u32> {
  let size = vec2<i32>(textureDimensions(info_tex));
  if (p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y) { return vec2<u32>(0u); }
  return textureLoad(info_tex, p, 0).rg;
}
// The colour of a shining effect pixel, 0..1; black where there is none.
fn glow_at(p: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(glow_tex));
  if (p.x < 0 || p.y < 0 || p.x >= size.x || p.y >= size.y) { return vec3<f32>(0.0); }
  return textureLoad(glow_tex, p, 0).rgb;
}
fn height_at(p: vec2<i32>) -> i32 { return i32(info_at(p).r); }
fn is_object(p: vec2<i32>) -> bool { return (info_at(p).g & OBJECT) != 0u; }

// On devices without compute or writable textures, reduce each 8x8 block
// in one fragment. info_at and glow_at handle the two partial edge blocks.
fn fragment_lamps(pos: vec2<f32>, fx: bool) -> vec4<u32> {
  let base = vec2<i32>(pos) * 8;
  var k = 0u;
  var shining = 0u;
  for (var y = 0; y < 8; y++) {
    for (var x = 0; x < 8; x++) {
      let p = base + vec2<i32>(x, y);
      let flags = info_at(p).g;
      if ((flags & LAMP) != 0u) { k = max(k, flags & 3u); }
      if (fx && shining == 0u && any(glow_at(p) > vec3<f32>(0.0))) { shining = NEAR_GLOW; }
    }
  }
  return vec4<u32>(k | shining, 0u, 0u, 0u);
}
@fragment
fn fs_lamps(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  return fragment_lamps(pos.xy, false);
}
@fragment
fn fs_lamps_fx(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  return fragment_lamps(pos.xy, true);
}

// One bit per point light. Project its bounds once per block instead of testing
// all 16 distances at every pixel. world_at adds an object's height to screen
// y, so a light can affect pixels anywhere above its footprint, never below.
fn block_lights(block: vec2<i32>) -> u32 {
  let count = min(u32(g.grade_add.w), 16u);
  if (g.grade_mul.w <= 0.5 || count == 0u) { return 0u; }
  let turn = g.cam.zw;
  let norm2 = dot(turn, turn);
  // Avoid culling with a nonstandard camera or very large world coordinates.
  if (abs(norm2 - 1.0) > 0.01 || g.view.z < 0.05 || g.view.z > 1.0 ||
      any(abs(g.cam.xy) > vec2<f32>(1e6)) || any(abs(g.shake.xy) > vec2<f32>(1e6))) {
    return (1u << count) - 1u;
  }
  let centre = (vec2<f32>(block * 8 + 4) - g.view.xy * 0.5 - g.shake.xy) * norm2;
  var bits = 0u;
  for (var i = 0u; i < count; i++) {
    let l = g.lights[i];
    let rel = l.xy - g.cam.xy;
    let screen = vec2<f32>(rel.x * turn.x - rel.y * turn.y,
                            (rel.x * turn.y + rel.y * turn.x) * g.view.z);
    // Four px to the tile edge, four more for world_at's floor and rounding.
    let reach = l.z * sqrt(norm2) * vec2<f32>(1.0, g.view.z) + vec2<f32>(8.0);
    if (l.z > 1e6 || (abs(centre.x - screen.x) <= reach.x && centre.y - screen.y <= reach.y)) {
      bits |= 1u << i;
    }
  }
  return bits;
}

@fragment
fn fs_spread(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<u32> {
  let p = vec2<i32>(pos.xy);
  let size = vec2<i32>(textureDimensions(lamp_tex));
  var k = 0u;
  var shining = 0u;
  var lo = vec2<i32>(2);
  var hi = vec2<i32>(-2);
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      // Opposite corners are at least sqrt(9² + 9²) px apart, past the
      // largest radius (12.3). Only scale 3 can reach across a whole block.
      if (abs(x) == 2 && abs(y) == 2) { continue; }
      let q = p + vec2<i32>(x, y);
      if (q.x < 0 || q.y < 0 || q.x >= size.x || q.y >= size.y) { continue; }
      var v = textureLoad(lamp_tex, q, 0).r;
      if (abs(x) == 2 || abs(y) == 2) {
        v = select(0u, 3u, (v & 3u) == 3u);
      }
      if (v == 0u) { continue; }
      k = max(k, v & 3u);
      shining |= v & NEAR_GLOW;
      lo = min(lo, vec2<i32>(x, y));
      hi = max(hi, vec2<i32>(x, y));
    }
  }
  // Low three bits describe the halo, then four 3-bit block offsets in
  // [-2, 2]. The high 16 bits are the light list, in original scene order.
  let bounds = vec4<u32>(vec4<i32>(lo, hi) + 2);
  let packed_bounds = (bounds.x << 3u) | (bounds.y << 6u) | (bounds.z << 9u) | (bounds.w << 12u);
  return vec4<u32>(k | shining | packed_bounds | (block_lights(p) << 16u), 0u, 0u, 0u);
}

fn px(v: vec3<f32>) -> vec3<f32> { return floor(clamp(v, vec3<f32>(0.0), vec3<f32>(255.0)) + 0.5); }

// A number 0..1 for a whole-number place. Integer arithmetic only, so scene.rs computes the very same numbers and
// can plant grass where this file paints grass.
fn hash2(p: vec2<i32>) -> f32 {
  var h = (u32(p.x) * 0x9E3779B1u) ^ (u32(p.y) * 0x85EBCA77u);
  h ^= h >> 15u; h *= 0x2C1B3C6Du; h ^= h >> 12u; h *= 0x297A2D39u; h ^= h >> 15u;
  return f32(h & 0xFFFFu) / 65535.0;
}
// What breaks up the edge between two steps of light, glow or fog at a screen pixel: 0..1. Either random specks, or
// Bayer's ordered pattern, which is fixed to the ground so that it does not slide over it when the camera moves.
// Objects keep the specks: over art as detailed as a tree the pattern looks like a net.
fn grain(p: vec2<f32>, ordered: bool) -> f32 {
  if (!ordered) { return hash2(vec2<i32>(p)); }
  let q = vec2<u32>(vec2<i32>(p - g.shake.xy + floor(g.shake.zw + 0.5)) + 4096);
  let one = ((q.x ^ q.y) & 1u) * 2u + (q.y & 1u);                        // 2 x 2: 0 2 / 3 1, so half of it is a checkerboard
  let two = (((q.x ^ q.y) >> 1u) & 1u) * 2u + ((q.y >> 1u) & 1u);
  if (g.weather.z < 3.0) { return (f32(one) + 0.5) / 4.0; }
  return (f32(one * 4u + two) + 0.5) / 16.0;
}
// Smooth noise 0..1 that changes over about `cell` px.
fn vnoise(p: vec2<f32>, cell: f32) -> f32 {
  let q = p / cell;
  let i = floor(q);
  let f = q - i;
  let u = f * f * (3.0 - 2.0 * f);
  let n = vec2<i32>(i);
  return mix(mix(hash2(n), hash2(n + vec2<i32>(1, 0)), u.x), mix(hash2(n + vec2<i32>(0, 1)), hash2(n + vec2<i32>(1, 1)), u.x), u.y);
}

// The meadow at dusk: a grass floor in a few warm greens, bare earth where the noise runs high (scene.rs plants no
// tufts there), and a trodden path that swings south from a round yard. `Meadow` in scene.rs has the same shapes.
fn meadow_at(w: vec2<f32>) -> vec3<f32> {
  let speck = hash2(vec2<i32>(w));
  let yard = g.ground2.xy;
  let south = w.y - yard.y;
  var d = length(w - yard) - g.ground2.z;
  // Only test the path where its swing and ragged edge can reach. Its
  // noise changes d by at most 3.5 and only thresholds -2.5, 0 and 2 matter.
  if (south > 0.0 && abs(w.x - yard.x) < abs(g.ground.y) + g.ground.w + 7.0) {
    let mid = yard.x + g.ground.y * sin(south * 6.2832 / g.ground.z) * clamp((south - 340.0) / 300.0, 0.0, 1.0);
    d = min(d, abs(w.x - mid) - g.ground.w);
  }
  if (abs(d) < 7.0) { d += (vnoise(w, 11.0) - 0.5) * 7.0; }
  // The bank can extend 2.5 px beyond the stream, with 2.5 px of noise.
  if (g.water.w > 0.0 && abs(w.y - g.water.x) < abs(g.water.y) + g.water.w + 6.0) {
    // The stream: it runs east, so its pattern slides that way. Three tones of water from two noises moving at
    // different speeds, glints that come and go, pale foam along the banks, and where the path fords it shallow
    // water over pebbles.
    let dw = abs(w.y - (g.water.x + g.water.y * sin(w.x * 6.2832 / g.water.z))) - g.water.w + (vnoise(w, 9.0) - 0.5) * 5.0;
    if (dw < 0.0) {
      let t = g.wind.w;
      let q = vec2<f32>(w.x - floor(t * 24.0), w.y);
      let q2 = vec2<f32>(w.x - floor(t * 41.0), w.y);
      let n = vnoise(vec2<f32>(q.x, q.y * 2.6), 13.0);
      let n2 = vnoise(vec2<f32>(q2.x, q2.y * 3.4), 6.0);
      let glint = hash2(vec2<i32>(i32(q2.x) / 3, i32(w.y))) > 0.93 && n2 > 0.55;
      if (dw > -2.0 && n2 > 0.42) { return vec3<f32>(150.0, 184.0, 182.0); }
      if (d < 0.0) {
        if (speck > 0.9) { return vec3<f32>(150.0, 140.0, 112.0); }
        if (glint) { return vec3<f32>(196.0, 222.0, 214.0); }
        return select(vec3<f32>(96.0, 132.0, 128.0), vec3<f32>(112.0, 148.0, 140.0), n > 0.5);
      }
      if (glint) { return vec3<f32>(186.0, 220.0, 218.0); }
      if (n > 0.62) { return vec3<f32>(78.0, 128.0, 140.0); }
      if (n > 0.40) { return vec3<f32>(54.0, 98.0, 116.0); }
      return vec3<f32>(40.0, 76.0, 96.0);
    }
    if (dw < 2.5 && d >= 0.0) { return vec3<f32>(60.0, 58.0, 40.0); }   // a wet bank
  }
  if (d < 0.0) {
    if (speck > 0.95) { return vec3<f32>(178.0, 150.0, 110.0); }     // pebbles
    if (speck < 0.08) { return vec3<f32>(126.0, 98.0, 68.0); }
    if (d > -2.5) { return vec3<f32>(128.0, 100.0, 68.0); }          // darker toward the grass
    return vec3<f32>(152.0, 122.0, 84.0);
  }
  if (d < 2.0) { return vec3<f32>(66.0, 66.0, 36.0); }
  let n2 = vnoise(w + vec2<f32>(311.0, 97.0), 53.0);
  let bare = vnoise(w, 190.0) * 0.65 + n2 * 0.35;
  let dither = (speck - 0.5) * 0.09;
  if (bare + dither > 0.63) {
    if (speck > 0.93) { return vec3<f32>(132.0, 106.0, 72.0); }
    if (speck < 0.05) { return vec3<f32>(96.0, 78.0, 54.0); }
    let blotch = vnoise(w + vec2<f32>(57.0, 911.0), 19.0) + dither * 3.0;
    if (blotch > 0.66) { return vec3<f32>(102.0, 90.0, 56.0); }       // a little moss
    return select(vec3<f32>(110.0, 88.0, 60.0), vec3<f32>(120.0, 96.0, 64.0), bare + dither > 0.69);
  }
  if (bare + dither > 0.60) { return vec3<f32>(88.0, 82.0, 46.0); }  // thin grass round the bare patches
  let tone = n2 + (speck - 0.5) * 0.25;
  if (tone > 0.62) { return vec3<f32>(96.0, 100.0, 48.0); }
  if (tone > 0.38) { return vec3<f32>(82.0, 90.0, 44.0); }
  return vec3<f32>(70.0, 80.0, 42.0);
}

// The ground under a screen pixel, 0..255: one flat colour, city blocks and streets, or a meadow, drawn from the
// world position.
fn world_at(p: vec2<f32>) -> vec2<f32> {
  let r = vec2<f32>(p.x - g.view.x * 0.5 - g.shake.x, (p.y - g.view.y * 0.5 - g.shake.y) / g.view.z);
  return floor(g.cam.xy + vec2<f32>(r.x * g.cam.z + r.y * g.cam.w, -r.x * g.cam.w + r.y * g.cam.z));
}

fn ground_at(p: vec2<f32>) -> vec3<f32> {
  if (g.ground.x < 0.5) { return g.bg.rgb; }
  let w = world_at(p);
  if (g.ground.x > 1.5) {
    // Past the world's edge nothing is planted: there it is the dark floor of the wood that stands round the field,
    // with a ragged edge. (The field's own camera never looks this far.)
    let past = max(max(-w.x, w.x - g.world.x), max(-w.y, w.y - g.world.y));
    if (past > -13.0 && (past > 13.0 || past > (vnoise(w, 23.0) - 0.5) * 24.0)) {
      return select(vec3<f32>(24.0, 30.0, 22.0), vec3<f32>(30.0, 36.0, 25.0), hash2(vec2<i32>(w)) > 0.6);
    }
    return meadow_at(w);
  }
  if (w.x < 0.0 || w.y < 0.0 || w.x >= g.world.x || w.y >= g.world.y) { return vec3<f32>(16.0, 19.0, 25.0); }
  let pitch = g.ground.yz;
  let block = g.ground2.xy;
  let l = w - floor(w / pitch) * pitch;
  if (l.x < block.x && l.y < block.y) {
    let edge = l.x < 2.0 || l.y < 2.0 || l.x >= block.x - 2.0 || l.y >= block.y - 2.0;
    if (edge) { return vec3<f32>(74.0, 80.0, 94.0); }
    let tile = (i32(l.x) % 16 == 0) || (i32(l.y) % 16 == 0);
    return select(vec3<f32>(52.0, 57.0, 70.0), vec3<f32>(46.0, 51.0, 63.0), tile);
  }
  var road = vec3<f32>(30.0, 34.0, 42.0);
  let across = l.y - block.y - (pitch.y - block.y) * 0.5;          // distance from the middle of the east-west street
  if (l.y >= block.y && abs(across) < 1.0 && i32(w.x) % 24 < 12) { road = vec3<f32>(120.0, 112.0, 84.0); }
  let along = l.x - block.x - (pitch.x - block.x) * 0.4;           // parking line on the north-south street
  if (l.x >= block.x && l.y < block.y && abs(along) < 1.0) { road = vec3<f32>(58.0, 62.0, 72.0); }
  return road;
}

// The ground with the scene's tile layer painted over it: `base` where the cell is empty or the tile's pixel is
// see-through. A tile pixel is read whole, never filtered, at the whole world px under the screen pixel, so tiles
// turn and squash with the camera like the rest of the ground. `Tile::source` in tiles.rs does the same sum.
fn tiles_over(base: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
  let size = i32(g.tiles.z);
  if (size == 0) { return base; }
  let w = vec2<i32>(world_at(p) - g.tiles.xy);
  if (w.x < 0 || w.y < 0) { return base; }
  let c = w / size;
  if (c.x >= i32(g.tiles2.x) || c.y >= i32(g.tiles2.y)) { return base; }
  let cell = textureLoad(tile_map, c, 0).r;
  let number = i32(cell & 0xFFFu);
  if (number == 0 || number > i32(g.tiles2.z)) { return base; }      // empty, or a tile the sheet does not have
  let l = w - c * size;
  let n = size - 1;
  var s = l;
  switch ((cell >> 12u) & 3u) {
    case 1u { s = vec2<i32>(l.y, n - l.x); }
    case 2u { s = vec2<i32>(n - l.x, n - l.y); }
    case 3u { s = vec2<i32>(n - l.y, l.x); }
    default {}
  }
  if ((cell & 0x4000u) != 0u) { s.x = n - s.x; }
  let columns = i32(g.tiles.w);
  let t = textureLoad(tile_sheet, vec2<i32>((number - 1) % columns, (number - 1) / columns) * size + s, 0);
  if (t.a >= 1.0) { return t.rgb * 255.0; }
  if (t.a <= 0.0) { return base; }
  return px(mix(base, t.rgb * 255.0, t.a));                          // a stain: partly see-through
}

// Whether a ground pixel is in shadow when shadows have a dithered edge (`Scene::shadow_edge` px either side of it).
// It looks along eight directions for the nearest ground pixel of the other kind (lit for a shadowed pixel, shadowed
// for a lit one): the nearer that is, the nearer to half the pixel's share of shadow, and the pattern (`speck`)
// decides. Pixels an object covers are not ground and say nothing either way, so a shadow stays whole where it
// runs under the thing that casts it.
fn soft_shadow(p: vec2<i32>, shadowed: bool, speck: f32) -> bool {
  let reach = i32(g.shadow.x);
  let size = vec2<i32>(textureDimensions(info_tex));
  var near = reach + 1;
  for (var k = reach; k >= 1; k--) {
    for (var n = 0; n < 9; n++) {
      if (n == 4) { continue; }
      let q = p + vec2<i32>(n % 3 - 1, n / 3 - 1) * k;
      if (q.x < 0 || q.y < 0 || q.x >= size.x || q.y >= size.y) { continue; }
      let i = textureLoad(info_tex, q, 0).g;
      if ((i & OBJECT) == 0u && ((i & SHADOW) != 0u) != shadowed) { near = k; }
    }
  }
  if (near > reach) { return shadowed; }
  let part = 0.5 - f32(near) / f32(2 * reach + 1);
  return select(part, 1.0 - part, shadowed) > speck;
}

// Visit only the intersection of the halo square, possible source blocks,
// and the screen. Keep the original row-major floating point addition order.
fn halo_masked(p: vec2<i32>, mask: u32, fx: bool) -> vec3<f32> {
  var acc = vec3<f32>(0.0);
  let near_glow = fx && (mask & NEAR_GLOW) != 0u;
  let reach = 4 * i32(max(mask & 3u, select(0u, GLOW_K, near_glow)));
  let block = p / 8;
  let first = block + vec2<i32>(i32((mask >> 3u) & 7u), i32((mask >> 6u) & 7u)) - 2;
  let last = block + vec2<i32>(i32((mask >> 9u) & 7u), i32((mask >> 12u) & 7u)) - 2;
  let lo = max(first * 8, p - reach);
  let hi = min(min(last * 8 + 7, p + reach), vec2<i32>(textureDimensions(info_tex)) - 1);
  for (var y = lo.y; y <= hi.y; y++) {
    for (var x = lo.x; x <= hi.x; x++) {
      let q = vec2<i32>(x, y);
      var flags = 0u;
      if ((mask & 3u) != 0u) { flags = textureLoad(info_tex, q, 0).g; }
      var kq = f32(flags & 3u);
      var shine = vec3<f32>(0.0);
      if ((flags & LAMP) != 0u) {
        shine = textureLoad(colour_tex, q, 0).rgb;
      } else {
        if (!near_glow) { continue; }
        shine = textureLoad(glow_tex, q, 0).rgb * GLOW_GAIN;
        if (max(shine.r, max(shine.g, shine.b)) <= 0.0) { continue; }
        kq = f32(GLOW_K);
      }
      let rr = 4.0 * kq + 0.3;
      let d = length(vec2<f32>(q - p));
      if (d > rr || d == 0.0) { continue; }
      let w = 1.0 - d / rr;
      acc += shine * 255.0 * (w * w * 0.085 / (kq * kq));
    }
  }
  return acc;
}

// Custom floor_colour and shade functions can ask for a halo at any pixel.
// The built-in light pass already has that pixel's mask and can reuse it.
fn halo(p: vec2<i32>) -> vec3<f32> {
  return halo_masked(p, textureLoad(lamp_tex, p / 8, 0).r, false);
}
fn halo_fx(p: vec2<i32>) -> vec3<f32> {
  return halo_masked(p, textureLoad(lamp_tex, p / 8, 0).r, true);
}

fn light(pos: vec4<f32>, fx: bool, see_through: bool) -> vec4<f32> {
  let p = vec2<i32>(pos.xy);
  let me = textureLoad(info_tex, p, 0).rg;
  let mask = textureLoad(lamp_tex, p / 8, 0).r;
  let object = (me.g & OBJECT) != 0u;
  let lamp = (me.g & LAMP) != 0u;
  let lit = g.light.w > 0.5;
  var colour = vec3<f32>(0.0);
  var outline = false;

  if (object) {
    colour = textureLoad(colour_tex, p, 0).rgb * 255.0;
    if (lit && !lamp) {
      let k = i32(me.g & 3u);
      let h = i32(me.r);
      let lx = g.light.x;
      let ly = g.light.y;
      let wx = abs(lx);
      var sx = 0;
      if (lx > 0.2) { sx = 1; } else if (lx < -0.2) { sx = -1; }
      var f = 1.0;
      if (height_at(p + vec2<i32>(0, -1)) > h) { f = 0.82 + 0.3 * ly; }               // wall: lit from the front, dim from behind
      if (sx != 0) {
        let toward = height_at(p + vec2<i32>(sx * 2 * k, 0));
        let away = height_at(p - vec2<i32>(sx * 2 * k, 0));
        if (toward >= h + 2 * k) { f *= 1.0 - 0.38 * wx; }                             // in the shade of something taller
        else if (toward < h - k) { f *= 1.0 + 0.28 * wx; }                             // edge facing the light
        if (away < h - k && toward >= h - k) { f *= 1.0 - 0.16 * wx; }                 // edge facing away
      }
      if (ly < -0.2 && height_at(p + vec2<i32>(0, -3 * k)) > h + 4 * k) { f *= 1.0 + 0.3 * ly; }   // shadow from a taller part behind
      if (ly > 0.2 && height_at(p + vec2<i32>(0, 3 * k)) > h + k) { f *= 1.0 - 0.3 * ly; }         // or from one in front
      f *= 0.92;
      colour = px(colour * f * vec3<f32>(0.95, 1.0, 1.06));
    }
  } else if (g.light.z > 0.5) {
    outline = is_object(p + vec2<i32>(-1, 0)) || is_object(p + vec2<i32>(1, 0)) || is_object(p + vec2<i32>(0, -1)) || is_object(p + vec2<i32>(0, 1));
  }

  var acc = vec3<f32>(0.0);
  if (lit && (mask & 7u) != 0u) {
    acc = halo_masked(p, mask, fx);
  }
  let m = max(acc.r, max(acc.g, acc.b));
  var ground = vec3<f32>(0.0);
  if (!object && !outline) { ground = tiles_over(floor_colour(pos.xy), pos.xy); }
  let ordered = g.weather.z > 0.5 && !object;
  let speck = grain(pos.xy, ordered);

  var out = ground;
  if (object) {
    out = colour;
    if (m >= 3.0 && !lamp) { out = px(colour + acc); }
  } else if (outline) {
    out = vec3<f32>(6.0, 8.0, 14.0);
    if (m >= 3.0) { out = px(out + acc); }
  } else if (m >= 3.0) {
    var a = floor(min(170.0, m * 1.5) + 0.5) / 255.0;                                  // a translucent glow over the ground
    if (ordered) { a = floor(a * GLOW_STEPS + speck) / GLOW_STEPS; }
    out = px(acc / m * 255.0) * a + ground * (1.0 - a);
  } else if (g.shadow.x < 0.5) {
    // a shadow darkens the ground, it does not cover it: what is painted there (a tile, a road marking) stays readable
    if ((me.g & SHADOW) != 0u) { out = ground * (vec3<f32>(1.0) - g.shadow.yzw / 255.0); }
  } else if (soft_shadow(p, (me.g & SHADOW) != 0u, speck)) {
    out = ground * (vec3<f32>(1.0) - g.shadow.yzw / 255.0);
  }
  // the shadows and outlines of see-through objects and sprites go on the ground here: see_through.wgsl
  if (see_through) { out = st_under(p, out, me); }
  // The time of day colours everything but the lamps. Near a light the pixel goes back toward what it was before
  // that, tinted by the light: by night a lantern stands in a pool of its own daylight, and whoever walks into it
  // is lit. The light falls on the ground under the pixel, which for an object is as far below it as it is high.
  if (g.grade_mul.w > 0.5 && !lamp) {
    let plain = out;
    out = out * g.grade_mul.rgb + g.grade_add.rgb;
    var pending = mask >> 16u;
    if (pending != 0u) {
      var at = pos.xy;
      if (object) { at.y += f32(me.r); }
      let w = world_at(at);
      var lit_by = vec3<f32>(0.0);
      var share = 0.0;
      while (pending != 0u) {
        let i = firstTrailingBit(pending);
        pending &= pending - 1u;
        let l = g.lights[i];
        let d = length(w - l.xy) / l.z;
        if (d >= 1.0) { continue; }
        // steps of brightness, not a smooth fade: the picture is pixel art
        let a = floor((1.0 - d) * (1.0 - d) * l.w * g.weather.w + 0.5 + (speck - 0.5) * select(0.6, MELT, ordered)) / g.weather.w;
        lit_by += g.light_col[i].rgb * a;
        share += a;
      }
      if (share > 0.0) {
        let a = min(share, 1.0);
        out = mix(out, plain * (lit_by / share) * 1.12, a);
      }
    }
  }
  // and they themselves over the solid picture here, with the time of day already in both
  if (see_through) { out = st_over(pos.xy, out, acc); }
  // Fog: drifts of it roll downwind over everything, thicker in places, in a few steps of thickness.
  if (g.weather.y > 0.0) {
    let t = g.wind.w;
    let w = world_at(pos.xy) - g.wind.xy * (t * 16.0);
    let n = vnoise(w, 110.0) * 0.6 + vnoise(w + vec2<f32>(t * 9.0, 0.0), 41.0) * 0.4;
    var a = g.weather.y * (0.2 + 1.1 * n);
    a = floor(clamp(a, 0.0, 0.85) * 7.0 + speck * 0.9) / 7.0;
    var veil = vec3<f32>(172.0, 180.0, 188.0);
    if (g.grade_mul.w > 0.5) { veil = veil * g.grade_mul.rgb + g.grade_add.rgb; }
    out = mix(out, veil, select(a, a * 0.45, lamp));
  }
  // Rain: the picture goes a little darker and bluer, short slanted streaks fall across it, and drops splash on
  // the ground. The streaks are fixed to the world, not the screen, so they do not slide when the camera moves.
  if (g.weather.x > 0.0) {
    let rain = g.weather.x;
    let t = g.wind.w;
    out = out * mix(vec3<f32>(1.0), vec3<f32>(0.82, 0.87, 0.95), rain);
    let c = g.cam.xy;
    let s = pos.xy + floor(vec2<f32>(c.x * g.cam.z - c.y * g.cam.w, (c.x * g.cam.w + c.y * g.cam.z) * g.view.z));
    let column = i32(floor(s.x + s.y * 0.3));
    let h = hash2(vec2<i32>(column, 11));
    let fall = (s.y - t * (250.0 + 150.0 * h)) / 96.0 + h * 7.0;
    let which = i32(floor(fall));
    if (fract(fall) < (6.0 + 6.0 * h) / 96.0 && hash2(vec2<i32>(column, which)) < 0.05 + 0.22 * rain) {
      out = mix(out, vec3<f32>(196.0, 212.0, 232.0), 0.42);
    } else if (!object) {
      let w = world_at(pos.xy);
      let beat = i32(floor(t * 9.0));
      let cell = vec2<i32>(floor(w / 3.0));
      if (hash2(cell + vec2<i32>(beat * 131, beat * 57)) > 1.0 - 0.012 * rain) { out = mix(out, vec3<f32>(190.0, 206.0, 226.0), 0.5); }
    }
  }
  // hit flash: an object or sprite pixel goes toward white, whatever the lighting and the dusk made of it
  let flash = me.g >> 8u;
  if (object && flash != 0u) { out = mix(out, vec3<f32>(255.0), f32(flash) / 255.0); }
  out = shade(pos.xy, out, me);
  // effects go over everything: fx.a of the scene is hidden, fx.rgb is added
  if (fx) {
    let f = textureLoad(fx_tex, p, 0);
    out = out * (1.0 - f.a) + f.rgb * 255.0;
  }
  return vec4<f32>(out / 255.0, 1.0);
}

@fragment
fn fs_light(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> { return light(pos, false, false); }

@fragment
fn fs_light_fx(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> { return light(pos, true, false); }
