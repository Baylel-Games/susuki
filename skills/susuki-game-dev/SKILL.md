---
name: susuki-game-dev
description: Build, modify and test 2.5D pixel-art games with Susuki, the Rust sprite-stacking engine. Use for Susuki starter games, layered game audio with Susuki Foley, optional TinyAudio generation, cutscene sync, scripted gameplay tests, off-screen PNG captures and WebGPU builds.
---

# Susuki game development

## Find the game

Use the project's existing checkout and follow its `AGENTS.md`. Run commands from the Susuki root containing `Cargo.toml`, `src/app.rs` and `examples/`.

For a new project without a checkout, use Git and Rust with Cargo. This small clone skips Aegean Rally. Choose an unused destination.

```sh
git clone --filter=blob:none --no-checkout https://github.com/Baylel-Games/susuki
cd susuki
git sparse-checkout set --no-cone '*' '!examples/viraj/**'
git checkout main
```

## Choose a starter for a new game

Copy the whole starter folder to a fresh `examples/mygame/`. Cargo discovers the copy's `main.rs`. Set the title in `main`. Keep game rules in the example and shared engine behavior in `src/`.

- **Combat or exploration** — Copy `examples/field/`. Choose scenes in `make`. Give `SaveStore::new` in `settings.rs` a unique ID to isolate saved options. Before editing the map, copy `levels/field.json` and point `LEVEL` to the new file.
- **Non-combat** — Copy `examples/lamplighter/`. Change the second entry in `PACKS` to `examples/mygame/assets`. Choose scenes in `play`. Its default script expects a win and `--scene late` expects a loss. See the [worked example](https://github.com/Baylel-Games/susuki/blob/main/docs/first-game.md).
- **Custom rendering or driving** — Study `examples/rainstrike/` for its camera and ground shader or `examples/viraj/` for vehicle physics. Each has its own loop and CLI. Check its README before using flags from Field.

For new objects, see the [sprite-stack-object skill](https://github.com/andthattoo/sprite-stack-object-skill). Edit source art and export to a game-specific pack over the shared `assets` as described in `AGENTS.md`. Hand edits to generated sheets disappear on export.

## Build sound effects with Susuki Foley

Use [Foley](https://github.com/Baylel-Games/susuki/blob/main/tools/foley/README.md) from the checkout root. It runs in Rust at authoring time. Start with WAV for a model-free pass. Inspect an existing recipe before tuning it.

```sh
cargo foley mix laser --describe
cargo foley mix laser --charge-ms 800 -o out/laser.wav --bank out/weapon.wav
cargo foley inspect out/laser.wav
```

- For a new effect, name each layer. Combine a short attack, a body and a tail. For instance, run `cargo foley mix --layer snap noise ms=18 highpass=900 --layer body sine hz=175:46 ms=230 --save out/hit.json -o out/hit.wav`. Use `--solo`, `--mute` and `--gain body=3` on the saved recipe. Check the onset and peak, then listen to the result in context.
- Set one marker per game event. For the laser, trigger `charge` on windup and `blast` only on confirmed fire. Put the bank and `weapon.wav.json` together under `music/` for prepared builds. Load the bank once with `susuki::sound::load_bank`. Enable `Play::has_sound` and play the named clip once from `Play::sound`. Record a scripted run with `--bench --wav out/check.wav` to check timing.
- Ogg Vorbis and FLAC export need FFmpeg. For neural layers only, follow the [TinyAudio setup](https://github.com/Baylel-Games/susuki/blob/main/tools/foley/README.md#tinyaudio-setup). Reuse cached takes when changing effects. Ship the finished audio, leaving model weights and ONNX Runtime out of the game.
- For a synchronized cutscene, study `examples/other_stag/`. Run `cargo run --release --locked --example other_stag -- --bench --wav out/stag.wav` and check for 900 frames and 19 cues. Its `--bake-art` switch regenerates sprite sheets. The engine's `--bake DIR` writes a prepared game.
- After editing the authoring tool, run `cargo test --release --locked --manifest-path tools/foley/Cargo.toml --all-targets`. The two Viraj baker targets require the rally source. In the small checkout, use `--lib --bins --tests` in place of `--all-targets` or fetch the missing source.

## Make the outcome testable

For games using `Play` in `src/app.rs`, drive the same game logic from `auto` as from `update`. End the script with `done`. In `report`, check an observable outcome such as the number of lit lanterns and the end screen. Return `false` on failure to make the process exit unsuccessfully. Test menu clicks with `UiInput` in unit tests because the stand-in player skips menu interactions.

Run `cargo test --release --locked` even on CPU-only machines. Substitute the actual example name for `mygame` in all commands. Run `cargo test --release --locked --example mygame` for the game's own tests. If no compatible graphics adapter is available, report which gameplay and visual checks remain unverified.

With a GPU, run the Field combat check and the changed game's full script. `--bench` renders off-screen without opening a game window.

```sh
cargo run --release --locked --example field -- --bench --scene fight-test
cargo run --release --locked --example mygame -- --bench
```

Check exit status and the reported outcome. On failure, include the first failing check and the command that reproduces it.

## Inspect a frame

Use this [Field example](https://susuki.baylel.games/guides/test-a-pixel-art-game/) to verify capture on the default path through the meadow.

```sh
cargo run --release --locked --example field -- --bench --size 640x360 --frames 342 --shot out/field-342.png
```

Check that this run wrote a new 640 × 360 PNG, then open it and inspect the player and surrounding terrain. For the user's game, choose a frame from its own script and save to a distinct path under `out/`. Compare the same scene, frame and size before and after a visual change. Share the capture path and what you observed.

For an ending screen, use `--shot FILE` alone with `--bench`. To capture a moment during the run and still check the ending, use `--shot-frame N --shot FILE`. Choose a frame the script reaches, starting at 1. A `Play` script normally ends at `done` or 3,000 frames. A later frame produces no file. Setting `--frames N` marks the report as cut short and can skip ending checks. See the [CLI reference](https://susuki.baylel.games/docs/cli/) for camera and weather options.

## Build for a browser when requested

Check [web prerequisites](https://susuki.baylel.games/docs/#web), including Node.js, the `wasm32-unknown-unknown` target and a `wasm-bindgen` CLI matching `Cargo.lock`. The browser needs WebGPU.

- A small checkout can run `node tools/build-lab.js` followed by `node tools/serve-web.js`. Open `http://localhost:8080/lab.html`.
- For the full demo site, the small clone above needs `git sparse-checkout disable` to fetch the rally. Build with `node tools/build-web.js` and `node tools/build-lab.js` before serving.
- A new Cargo example needs its own web entry point, asset pack and browser loading code. Follow Field's WebAssembly entry point, `tools/build-web.js` and `web/play.html`. For a Lamplighter copy, pack both directories with that example's `--pack` and use `app::web_with` with the same `PACKS`. Verify the new game itself in a WebGPU browser.
