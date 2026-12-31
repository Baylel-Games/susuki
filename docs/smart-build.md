# Smart builds

Susuki prepares game art once on the build machine. The same Rust loader selects
palettes in development and when baking a release. This is the build path adapted
from Harmony Arena. A game supplies its own pack order, flat sprites and extra files.

## Build and run

Run these commands from the repository root. The [README](../README.md) lists the
WebAssembly target and tools required for the browser builds.

```sh
cargo run --release --example field
node tools/build-native.js field
node tools/build-native.js lab
node tools/build-web.js
node tools/build-lab.js
node tools/serve-web.js
```

For development the first command reads your latest art. The native builder puts the
executable and its matching `field.susuki/` directory in `out/native/field/`. Ship both
together. A standard game finds the directory beside its executable regardless of the
working directory. Rebuild after changing source art, runtime files or the engine.

Use `node tools/build-native.js NAME` with the viewer (`susuki`), Field, Lab,
Lamplighter, Rainstrike or your own example that supports `--bake`. The web scripts build
Field, Rainstrike and Lab with this same baker. Aegean Rally retains its independent
stage loader and release tools. The save example has no art build.

## Graphics on the player's machine

The renderer and shaders ship in the executable or Wasm. The baker stores art
independently of the build machine's graphics card. Rebuild the executable
or web package to pick up renderer changes. There is no separate GPU pack.

Susuki selects rendering paths when the game opens. Integrated GPUs and
WebGPU browsers that hide the adapter type can draw dense ground cover
directly from opaque pixels when the device has enough storage bindings.
This applies to shared, trampleable scenery at half-height projection
(Field's 30-degree camera). Other cameras, thinly scattered scenery, large
atlases and unsupported devices keep the ordinary slice path. Compute lamp
masks also have a fragment shader fallback. Games still need a compatible
graphics device, and a web release requires WebGPU.

For a game using the shared app loop, set `scene.share_scenery = true`
when the game can share repeated models. Keep it off if the game needs to
edit every individual slice in `Play::frame`. In a release benchmark,
`ground cover in final frame` reports how many placements used the sparse
path. It is omitted if none did. No adapter selection or resolution change
is needed to ship the game.

For custom lighting shaders, `g.view.w` is reserved for the renderer's
slice table. The `halo` and `halo_fx` helpers read the packed lighting data.
If you read `lamp_tex` directly in a lighting pass, use `value & 7u` for
the lamp scale and glow bit. Higher bits store tile bounds and light indices.

## How colours stay exact

1. Susuki resolves pack order and replacements by object ID. A replacement keeps
   the original slot. Superseded sheets consume no space in the bake.
2. The loader trims transparent borders and counts distinct RGBA values for one
   paint variant across its frames and parts. Transparency, glow and blink codes
   count as distinct values. Separate colour variants can use different banks.
3. For each paint, the loader chooses the bank that needs the fewest additional
   colours. Ties favour a fuller bank, then its lower number. There are 16 banks
   of 256 entries each. The order follows the manifest and the first occurrence
   of each colour, so repeated builds produce the same palette.
4. An indexed slice stores four colour indices per texel. Sparse rows can omit empty
   margins. Identical slices with the same layout and bank share verified bytes.
   Paints that exceed the colour limit, cannot fit a bank or would spend at least
   as much space on aligned indices as on RGBA keep full-colour rectangles. A
   tiny pack can stay entirely RGBA if that saves a row of palette overhead.
5. The GPU follows logical addresses across texture layers. Flat sprites have a
   separate RGBA texture. All layers are resident while the game runs.

No authoring tags are required. An object in `objects.json` can set `"indexed": false`
to keep RGBA or `"paletteBank": 3` to prefer a specific bank from 0 to 15. When a
preferred bank is full, Susuki still checks the others. Read stack pixels on the CPU
with `assets.slice_pixel(slice, x, y)` using local coordinates in a trimmed slice.
Pass the stored slice coordinates unchanged to custom stack draws.

## Add a game

Use `app::main_with` with the folders in their intended order. The built-in baker
includes `levels/`, `music/` and each pack's `tiles/`. An independent game loop can
call `prepared::bake(assets, extra_paths, output_dir)` and
`prepared::load(output_dir, pack_dirs)` itself. Keep pack names relative and stable
across machines. Read auxiliary files through `susuki::files`.

For the web build, call `bakeWeb(game, output_dir)` from
[smart-build.js](../tools/smart-build.js). Export a Wasm function taking a
`PreparedLoader` and pass it to `app::web_prepared` with the same folders as the desktop
build. See [Field](../examples/field/main.rs) and [play.html](../web/play.html).
[Rainstrike](../examples/rainstrike/web.rs) shows how a game with its own renderer
can take the prepared assets directly.

The native folder holds a versioned `index.bin`, `slices.bin`, `sprites.bin` and
`files.pack`. The index contains metadata, stream sizes and CRCs. Loading rejects a
mismatched version, wrong pack order or damaged data before mounting the file pack.
Rebake from source when the format changes.

For the web, serve the generated `NAME.art.json` and the referenced `.bin` files
alongside the Wasm and JavaScript. The browser reads the compressed index, then
inflates chunks of up to 16 MiB of raw data into the final Wasm buffers. It fetches
one part ahead. Serve the chunks as binary data with their gzip bytes intact. The
loader handles decompression. A new manifest can reuse unchanged hashed files.

## Diagnose a build

```sh
cargo run --release --example field -- --bake out/check
cargo run --release --example field -- --prepared out/check --bench --frames 1
cargo run --release --example field -- --prepared out/check --compare
cargo run --release --example field -- --rgba --bench --frames 1
cargo test --release --test prepared
cargo test --release --test atlas_gpu -- --ignored
node --test tools/test-smart-build.js
node tools/test-lab.js --only releases --size 1920x1080
```

The standard app accepts `--source-assets` to bypass a prepared folder, `--rgba`
to load plain source stacks and `--prepared DIR` to select a specific bake.
`--compare` needs the reference PNGs in the source checkout. A native `--level FILE`
can open an external level even with a packaged executable. Existing integrations
using `--pack FILE` and `app::web_with` can still load a source pack.

The GPU test compares compact and RGBA pixels across several scene and shadow paths.
The browser release check needs the output of `node tools/build-web.js`. The usual
`node tools/test-lab.js` covers the interactive lab after `node tools/build-lab.js`.

## What changed on one Windows desktop

These are local measurements of Field on an RTX 5080, using the same checkout of
the game art and Susuki 0.2.1 (`d68c1d9`) for the baseline. Both builds used release
optimisations. Timings include renderer startup and depend on the machine.

| Field measurement | 0.2.1 | Prepared build |
| --- | ---: | ---: |
| Desktop process start to exit after one frame | 633 ms | 513 ms |
| Desktop peak working set | 253.8 MiB | 233.1 MiB |
| Browser navigation to first canvas submission | 202 ms | 166 ms |
| Wasm linear memory at that submission | 108.8 MiB | 48.0 MiB |

Desktop figures are medians of seven fresh processes running `--bench --frames 1`.
The browser figures are medians of five navigations per version in headless Chrome 159
with HTTP caching disabled, using the localhost server. The first canvas submission
is the first queue submit after acquiring the canvas texture. Linear memory excludes
JavaScript and GPU allocations. The OS file cache was left in place.

In a separate nine-pack Harmony Arena sample, the stack atlas occupied 75.8 MiB.
The same loader with `AtlasMode::Rgba` needed 590.3 MiB on four layers. Comparing
153,995,912 trimmed pixels found no RGBA differences. These sizes cover the stack
texture alone. Flat sprites and runtime files are separate.
