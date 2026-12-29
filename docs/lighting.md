# Lighting presets

`Scene::lighting` adjusts the ambient brightness, colour grade and ground shadows over
the current day cycle. It starts at `LightingPreset::NEUTRAL`. Existing scenes keep their
original colours and shadows. `Setup::lighting` still selects a custom WGSL shader.

## Fade into golden hour

Build a track once, then sample it with elapsed time in seconds.

```rust
use susuki::cinematic::{Ease, Track};
use susuki::scene::LightingPreset;

let light = Track::new(LightingPreset::NEUTRAL)
    .at(4.0, LightingPreset::GOLDEN_HOUR, Ease::Smooth)
    .at(6.0, LightingPreset::GOLDEN_HOUR, Ease::Hold)
    .at(9.0, LightingPreset::NEUTRAL, Ease::Smooth);

scene.lighting = light.sample(scene.time);
```

For a manual transition, import `susuki::cinematic::Blend` and use
`scene.lighting = start.blend(end, fraction)`. Fractions outside 0 through 1
hold the nearest endpoint. Use two fixed endpoints throughout the fade.

## Choose the colours

Set `lighting` in a level file or assign a `LightingPreset` in Rust. Omitted
fields use neutral values. Saving a neutral level leaves out the entire field.

```json
{
  "lighting": {
    "ambient": 1.05,
    "mul": [1.12, 0.96, 0.76],
    "add": [9, 3, 5],
    "shadow_tint": [0.40, 0.48, 0.69]
  }
}
```

- `shadow_tint` gives the fraction of each ground colour channel left in shadow,
  clamped to 0 through 1. The default keeps 135/255 of each channel. Opaque,
  projected and translucent shadows use the same tint, scaled by opacity.
- `Scene::grade` overrides the day colour. The preset multiplies this base
  colour by `ambient` and `mul`, then adds `add` in RGB byte units. A negative
  ambient value acts as zero. `Scene::sky()` returns the combined grade.
- The base sky still sets local light strength. Emissive pixels keep their
  colour through grading. Rain and fog apply over the world afterward. The UI
  and display-resolution HUD are drawn separately.

## Check the result

The [lab scene](../examples/lab/golden.rs) passes through noon, golden hour,
night and dawn in sixteen seconds. In the window, press B to cycle weather.
With `--day` the clock holds still.

```sh
cargo run --release --example lab -- --bench --scene golden
cargo run --release --example lab -- --bench --scene golden --day 0.72 --frames 1 --shot out/golden.png
cargo run --release --example lab -- --bench --scene golden --day 0.0 --rain 0.4 --fog 0.2 --frames 1 --shot out/night.png
cargo test --release --lib lighting_ -- --include-ignored --test-threads=1
```

The last command needs a graphics adapter. It checks actual lamp, HUD and
shadow pixels alongside the colour, timing and level round-trip tests.
