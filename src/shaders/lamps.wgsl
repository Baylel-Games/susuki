// One workgroup handles one mask texel. Each invocation sees one scene pixel.
// Adjacent threads now fetch adjacent pixels, with no 64-step loop per tile.
@group(0) @binding(2) var info_tex: texture_2d<u32>;
@group(0) @binding(5) var glow_tex: texture_2d<f32>;
@group(0) @binding(3) var lamps: texture_storage_2d<r32uint, write>;

const LAMP: u32 = 4u;
const NEAR_GLOW: u32 = 4u;
// Workgroup memory starts at zero. Bits 0..3 record which lamp scales occur,
// bit 4 records any visible RGB from glowing effects. Empty pixels never contend.
var<workgroup> seen: atomic<u32>;

fn lamp_block(p: vec2<u32>, lane: u32, fx: bool) {
  if (all(p < textureDimensions(info_tex))) {
    let flags = textureLoad(info_tex, p, 0).g;
    var bits = select(0u, 1u << (flags & 3u), (flags & LAMP) != 0u);
    if (fx) {
      let colour = textureLoad(glow_tex, p, 0).rgb;
      if (any(colour > vec3<f32>(0.0))) { bits |= 16u; }
    }
    if (bits != 0u) { atomicOr(&seen, bits); }
  }
  // Even the unused lanes at the right and bottom must reach this barrier.
  workgroupBarrier();
  if (lane == 0u) {
    let mask = atomicLoad(&seen);
    let scale = firstLeadingBit((mask & 15u) | 1u);
    let glow = select(0u, NEAR_GLOW, (mask & 16u) != 0u);
    textureStore(lamps, p / 8u, vec4<u32>(scale | glow, 0u, 0u, 0u));
  }
}

@compute @workgroup_size(8, 8)
fn cs_lamps(@builtin(global_invocation_id) p: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  lamp_block(p.xy, lane, false);
}

@compute @workgroup_size(8, 8)
fn cs_lamps_fx(@builtin(global_invocation_id) p: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  lamp_block(p.xy, lane, true);
}
