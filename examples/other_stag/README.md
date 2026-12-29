# The Other Stag

A 15-second woodland short for Susuki. Two squirrels drop an acorn, a fawn follows the ripples and a pair of golden antlers grows in the reflection. The camera moves continuously from the branch to the water.

## Play

Run from the root of the Susuki checkout. The default opens a window. Space skips to the last frame. Escape closes the window.

```sh
cargo run --release --locked --example other_stag
```

The film uses Susuki's depth-tested sprite stacks for the animals, plants, acorn and reflected crown. The orthographic 3D camera follows a continuous path with changes in yaw, elevation, aim and framing. The stereo score is embedded. Playback needs no inference runtime.

## Rebuild the models

The checked-in `art/objects.json` and `art/sheets` are ready to load. After changing a sculpture, run this once from the repository root.

```sh
cargo run --release --locked --example other_stag -- --bake-art
```

The baker writes one horizontal PNG per model, with the lowest layer on the left. The two values of `pos` in this pack encode world units per texel and the first layer's signed height in slices. An articulated part can rotate around a joint inside or outside its volume. The reflected sheets reverse the vertical order.

## Record

These commands run without opening a window. Use a GPU and FFmpeg with libx264rgb for the recording. The camera renders a one-pixel border on each side for Susuki's capture crop. The resulting 640 × 360 picture scales by three for 1080p.

```sh
cargo test --release --locked --example other_stag
cargo run --release --locked --example other_stag -- --bench --video out/stag.mkv --wav out/stag.wav --shot-scale 1
ffmpeg -i out/stag.mkv -i out/stag.wav -map 0:v:0 -map 1:a:0 -vf scale=1920:1080:flags=neighbor -c:v libx264 -crf 15 -preset medium -pix_fmt yuv420p -c:a aac -b:a 256k -movflags +faststart out/stag.mp4
```

`--scene N` starts on a zero-based frame. For example, inspect the fully grown antlers with this command.

```sh
cargo run --release --locked --example other_stag -- --bench --scene 785 --frames 1 --shot out/crown.png --shot-scale 2
```

## Edit

- `main.rs` contains the Susuki sequence and score cues. The camera keys in `stage.rs` give the frame, XYZ target, horizontal field width, yaw and tilt in degrees. The rig scales positions and models together for orthographic zoom. Positive Z points up. The pool sits above the engine floor to leave depth for the reflection.
- `squirrels.rs` and `deer.rs` animate paws, planted hooves, ears, eyes and body poses. The unit tests check the handoff and nose contact.
- `bake.rs` converts the volumes in `woods.rs`, `grove.rs` and the animal modules into shaded horizontal slices. `forest.rs` plants and culls the trees and shore vegetation.
- `pond.rs` animates the acorn, splash, motes and branching antlers. `stage.rs` reflects the articulated pose below the surface. `light.wgsl` calculates the shoreline, refracts the mirrored stacks and adds mist and glow. The reflection uses one step of the engine’s hit flash channel to tag its pixels for the lighting pass.
- `pool.pcm` contains 661,500 stereo sample frames in little-endian PCM16 at 44,100 Hz. Each picture covers exactly 735 sample frames. The offline mix uses 15 local TinyAudio takes and Susuki Foley. Its 171 sound placements include the dry acorn taps heard again as resonances when the antlers emerge.

| Frames at 60 fps | Picture and sound |
|---|---|
| 21, 86 | Two squirrel runs with staggered paw contacts |
| 147, 177, 192, 218 | Acorn release, two wooden knocks and splash |
| 279 | Doe listens |
| 332, 356, 395, 418, 462 | Five hoof contacts, including twig and wet ground |
| 490, 574, 588 | Close breath, hush and muzzle contact |
| 601, 616, 785 | Reflected tines start on each side and reach full extent |
| 825 | Droplet sends a second wave through the antlers |
