// Appended to slices.wgsl. Project a rigid slice onto the ground, keeping
// the ordinary atlas lookup, pivot, scale and pixel snapping.
@vertex
fn project(@builtin(vertex_index) vi: u32, layer: Instance) -> Varying {
  var ground_layer = layer;
  ground_layer.misc.w |= 256;
  ground_layer.ltd = vec4<f32>(0., 0., 0.5, 0.);
  var v = stand(vi, ground_layer);
  let offset = round(-clamp(g.light.xy, vec2<f32>(-1.), vec2<f32>(1.)) * layer.ltd.x);
  v.centre = vec4<f32>(v.centre.xy + offset, v.centre.zw);
  v.pos = vec4<f32>(v.pos.xy + vec2<f32>(2., -2.) * offset / g.view.xy, v.pos.zw);
  return v;
}

@fragment
fn mask(v: Varying) -> @location(0) vec2<u32> {
  // slice_texel discards holes. Overlap writes the same flag, never extra darkness.
  _ = slice_texel(v);
  return vec2<u32>(0u, SHADOW);
}
