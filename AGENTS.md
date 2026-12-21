# Susuki, for coding agents

Susuki is a pixel-art game engine in Rust, drawing sprite stacks with WebGPU (`wgpu`). Art, levels and games are code
and text files: there is no editor. Every run can be checked without a window. `README.md` has the details and the
measurements; "Not done yet" there lists the known limits.

## Commands

Run from the repository root. Drawing needs a GPU; `cargo test` does not.

```
cargo test --release                                                    # unit and save tests
cargo run --release --example field -- --bench --scene fight-test       # scripted fight: PASS/FAIL lines, exit code 1 on a failure
cargo run --release --example field -- --bench                          # a stand-in player plays the whole field; prints hits, stops and timings
cargo run --release -- --compare                                        # draws every object and counts pixels that differ from its reference picture
cargo run --release --example field -- --help                           # every flag
cargo run --release --example lamplighter -- --bench                    # a stand-in player wins the quiet game: PASS/FAIL. With --scene late it loses
cargo run --release --example rainstrike -- --bench                     # pictures of its districts and a scripted fight, in out/rainstrike-preview/
cargo run --release --example viraj -- --bench                          # the rally's autopilot drives all ten stages: PASS/FAIL, exit code 1 on a failure
cargo run --release --example stacks -- --bench --scene mixed --shot out/x.png   # see-through, tinted and tilted objects; --help lists the scenes
cargo run --release --example hooks -- --bench --scene director --ui sharp      # UI shapes, the sharp HUD and a game's own camera and drawing: PASS/FAIL
cargo run --release --example field -- --bench --scene tiles --shot out/tiles.png   # the ground tile demo
cargo test --release --example viraj                                    # a game's own tests; also with lamplighter and rainstrike. The rally's take 90 seconds
```

## See, hear and test a change

**Use `--bench`: it opens no window.** Without it a game opens one on the user's screen and waits for keys.

```
# frame 342 as a PNG, every pixel 2 x 2
cargo run --release --example field -- --bench --size 640x360 --frames 342 --shot out/shot.png --shot-scale 2
# what would be heard, as a WAV
cargo run --release --example field -- --bench --frames 600 --wav out/run.wav
# a clip (needs ffmpeg; lossless and large, about 45 MB a second at this size: shrink it before sharing)
cargo run --release --example field -- --bench --size 322x182 --frames 300 --video out/run.mkv --shot-scale 4
```

- Write pictures and recordings to `out/`, which git ignores, and open the PNG: a change that compiles can still look wrong.
- Frames are 1/60 s. The same flags give the same run, so a frame number from one report can be used in the next.
- These flags belong to the engine's `app` module, which the field and Lamplighter use. Rainstrike and the rally have their
  own `main` and know only what is listed in their READMEs; the rally's `--bench` also takes `--stage N` and `--wav FILE`.
- `--bench` stops after 3000 frames (50 seconds) unless `--frames N` says otherwise, and `--frames` does not stop when
  the game is done. It presses nothing in menus and ignores `Ask::Restart`: test those with unit tests that call
  `Play::ui` with a `UiInput`. For an ending that comes later, add a scene that starts near it.
- `--day T`, `--rain X`, `--fog X`, `--look X,Y`, `--turn DEG` and `--ui NAME` set up what a picture should show.

## Where things are

| Path | What |
| --- | --- |
| `src/` | The engine, a library. `src/lib.rs` lists the modules. It knows no game: game rules do not go here |
| `src/app.rs` | The `Play` trait a game implements, `Setup`, the flags, the window and `--bench` |
| `src/shaders/` | WGSL. `slices` draws objects, `light` does light, ground and shadows |
| `examples/field/` | Starter game: a fight in a windy field. Runs from a fresh clone |
| `examples/lamplighter/` | Starter game without fighting, under 900 lines: walk, light lanterns, a timer, title, pause, won and lost screens, objects of its own |
| `examples/rainstrike/` | Starter game: a brawler in a harbor, with its own camera and ground shader |
| `examples/viraj/` | Starter game: Aegean Rally. Driving physics, rivals, its own light shader. About 240 MB of art and music; README.md says how to clone without it |
| `examples/lab/`, `web/lab.html` | The browser test page and its program: one live scene per engine feature, shown as tabs |
| `examples/stacks.rs`, `examples/hooks.rs` | Not games: demos and self-checks of how stacks are drawn, and of the UI shapes, HUD and `Play` hooks |
| `src/tiles.rs` | The ground's tile layer. `assets/tiles/ground.png` and `levels/tiles.json` are its demo, made by `node tools/make-tiles.js` |
| `src/shaders/slabs.wgsl`, `see_through.wgsl` | Tinted, see-through and tilted objects; appended to `slices` and `light` |
| `levels/field.json` | The field's level: objects, lights, wind, marks, walls |
| `tools/sculpt.js`, `tools/sculptor/` | The sculptor: a local page where a person asks for an object in words, picks one of three versions, and marks a part, an area or empty space to change only that. `tools/sculptor/AGENT.md` says how an agent answers its requests |
| `art/*.html` | Objects drawn as code. `assets/` is made from these: do not edit it by hand |
| `web/` | The site. `web/pkg` and `web/img` are built |

## Start a new game

1. Copy `examples/field` for a game with fighting, or `examples/lamplighter` for anything else, to `examples/NAME`.
   Cargo finds it by itself: `cargo run --release --example NAME`.
2. In its `main.rs` change the title and the scenes in `make`. From the field, also change the name given to
   `SaveStore::new` in `settings.rs`, or the two games share their saved options. From Lamplighter, also change
   the second entry of `PACKS` to your copy's folder.
3. Lamplighter has no saved options, levels from files or browser build: take those from the field when you need them.
   For driving, read `physics.rs` and `track.rs` in `examples/viraj`, but start from Lamplighter: the rally does not use `Play`.
4. Delete what the game does not use. The field's `reel.rs` is only its trailer.
5. Write `Play::auto` and `Play::report` early. They let the game play itself under `--bench` and say PASS or FAIL,
   which is how you find out whether it works.

A game implements `Play`: `update` (one frame with a person at the keys), `auto`, `done`, `report` and `focus` (what
the camera follows) are required; `ui`, `sound`, `paused` and the rest have defaults. Some of the defaults a game may want to replace:

- `camera` and `tilt` set the camera every frame, in a window and under `--bench`. Such a camera is not smoothed or kept inside the
  world, and `--turn` and `--look` do not move it.
- `hud_scale` draws the UI at the window's resolution instead of into the low-res picture, so text stays sharp.
- `frame` changes a frame before it is drawn: add, remove or sort instances and sprites, change `Globals`.
- `has_pass` and `pass` draw with the game's own pipelines into the engine's colour, info and depth before the light
  (`Stage::Scene`), or into the finished picture (`Stage::Picture`).
- `Setup::lighting` gives a light shader (WGSL like `shaders/default.wgsl`) and `Setup::size` a fixed picture size.

What the window's keys do in a game (`Keys` in `src/app.rs`):

| Key | Reaches the game as |
| --- | --- |
| WASD, arrows, left stick | `mv`, as seen on screen: turn it with `scene::screen_to_world` |
| J, left mouse button | `primary` |
| Space, Shift | `secondary` (Shift held is also `sprint`) |
| F, right mouse button | `skills[2]` |
| Q, E | `skills[0]`, `skills[1]`, only if `Play::fixed_camera` is true. Otherwise they turn the camera |
| R | Starts again. With `fixed_camera` it is `secondary`: offer a restart in a menu, with `Ask::Restart` |
| Esc | `UiInput::back` if `Play::has_menu` is true. Otherwise it quits |
| N, B, P, M, L, O, 0 to 4 | Not the game's: time of day, weather, dither, sound, light, outlines, pixel size |

New objects are drawn in a page like `art/field-objects.html`:

1. For a variation of an object that is there, copy its page into your game's folder
   (`examples/lamplighter/art/lantern-out.html` is one), keep everything from
   `//CORE-START` to `//CORE-END`, and replace what is in `var OBJECTS = [`. Ids must be new. For something new, the
   [sprite-stack-object skill](https://github.com/andthattoo/sprite-stack-object-skill) helps, but is not needed.
2. Export only your own pages into a folder of your own, over the shared pack:
   `node tools/export.js --out examples/NAME/assets --over assets examples/NAME/art.html`
3. Start the game with `app::main_with(&["assets", "examples/NAME/assets"], ...)` instead of `app::main` (and
   `app::web_with` instead of `app::web`). The shared objects keep their indices and the game's own come after them.
   An id may be in one pack only; to draw your object in place of a shared one, export it with `--replace ID`.
   `--assets DIR` replaces the last folder only. (`app::main_in` with one folder still works: then the exporter must be
   given every page the game uses, because it rewrites `objects.json` with only the pages it is given.)

A lamp in the art (`emissive`) always glows. One that can be put out needs a second object without it: change `Object::def`.

## Rules and traps

- The world is in px, x right and y down the screen; `alt` is height above the ground. One art px is one picture px: do not scale art to
  make it bigger, ask for another size with `Assets::sized`.
- The field's fight steps at a fixed 120 Hz, whatever the frame rate. Time anything that matters in ticks or seconds, not frames.
- After moving an object that is `Motion::Still`, call `Scene::regrid`, or it vanishes at the edge of the picture.
- Only the 16 lights nearest the camera shine, and only as much as it is dark: their `strength` is
  multiplied by the sky's `dark`, 0 at noon, 0.35 at sunset, 1 at night. For a full light at dusk use `1.0 / dark`.
  Most of a light falls in the inner half of its `radius`.
- `Scene::dither` chooses how light, lamp glow and fog fade on the ground: `Pattern::Noise` (the default), `Fine` or `Coarse`,
  and the number of `steps` in a light (6; 4 shows the pattern more). Try it with `--dither fine --light-steps 4`.
- Build objects with `Object { def, pos, ..Object::default() }`: `Object` gains fields over time.
- `Object::opacity` (1 solid) and `Object::tint` make a see-through or coloured object, and the alpha of `Sprite::tint` does it
  for a character. A see-through object is one surface: it does not get denser where its slices overlap. Of two see-through
  things over one pixel only the nearer shows, and a see-through lamp glows but casts no halo.
- `Object::pitch` and `roll` (radians) tilt an object about a point `tilt_at` slices above its base: roll first (top toward the
  right of the art), then pitch (top toward the front), then `turn`. What dips under the ground is cut: add
  `scene::tilt_lift(def, pitch, roll, tilt_at, scale)` to `alt` to rest it on the ground. A tilted object does not sway. Its walls
  look slightly different from an upright one's, so keep an object that will fall at a roll of 1e-4 from the start.
- `Object::speed` (1 as drawn, 0 frozen, negative backwards) runs its frames, moving parts, bob and blinking lamps. Change it
  mid-run with `Object::set_speed(speed, scene.time)`, or the animation jumps.
- A game with its own `main` gets none of the three above, nor tiles, until it calls `Scene::emit_with`,
  `Scene::emit_sprites_with`, `Renderer::set_extras` and `Renderer::set_tiles` every frame. `app` does. Rainstrike and the
  rally make the first three calls (the rally has only sprites); neither calls `set_tiles`.
- Paint ground with `Scene::tiles`: a `TileMap` over a sheet PNG cut into squares. Tile 1 is top left, 0 is an empty cell,
  +4096 per quarter turn clockwise, +16384 mirrored. Empty cells and see-through pixels show the built-in ground. One layer only.
  In a level file: `"tiles": { "sheet": "assets/tiles/ground.png", "tile": 16, "origin": [240, 160], "rows": [[0, 1], [4099]] }`.
  A sheet in a game's own folder is packed for the browser only under `<assets>/tiles/`.
- Shadows darken what is painted on the ground and never cover it. `Scene::shadow_edge` (0 to 3 px, 0 by default) dithers a
  shadow's edge with `Scene::dither`'s pattern; thin shadows such as grass break up at 2 or 3. Try `--shadow-edge 2`.
- `Ui::disc`, `ring`, `arc`, `pie`, `line`, `slant` and `slant_bar`: angles are radians, 0 straight up, clockwise.
- With `Play::hud_scale` returning `Some(k)`, `Ui::size` is the window size divided by k: give a whole number, such as
  `(window[1] / 360.0).floor().max(1.0)`. `--bench --shot` shows such a HUD; `--video` and a window's `--shot` leave it out.
- Where a slice sits in the atlas changes whenever the assets do: never store atlas coordinates.
- Starting again keeps the old scene's time of day, weather and dither. If they are part of the game, set `Scene::day` every
  frame in `update` and leave `day_secs` at 0.
- Trees hide what stands up to about 190 px behind them at the field's tilt. Keep what must be seen clear, and add the player to
  `Scene::pushers` every frame: what covers a pusher turns see-through.
- `ui::Menu` is in the middle of the picture, over the player. Move `Play::focus` away if the player should be seen.
- Music can be Ogg Vorbis, MP3, FLAC or WAV. Opus does not play, even in a file called `.ogg`.
- Browser builds have no files: read through `susuki::files`, not `std::fs`. Assets, levels and music are packed in.
- `tools/` is Node without packages.

## Browser build

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version VERSION    # the wasm-bindgen version in Cargo.lock
node tools/build-web.js                             # builds the games into web/; add a new one to the list in this file
node tools/serve-web.js                             # then open http://localhost:8080
node tools/build-lab.js                             # the test page: then open http://localhost:8080/lab.html
node tools/test-lab.js                              # runs the test page in a hidden Chrome: PASS/FAIL, exit code 1 on a failure
node tools/sculpt.js                                # the sculptor: then open http://127.0.0.1:8090. Asks Claude (ANTHROPIC_API_KEY) or OpenAI (OPENAI_API_KEY), else a coding agent: --pending lists what waits
node tools/sculpt.js --state                        # beside the open page: what is open and selected. Then --preview FILE and --push FILE (tools/sculptor/AGENT.md)
node tools/test-sculpt.js                           # the sculptor's object model and export, no browser: PASS/FAIL
```

`web/lab.html` is the browser test page: a tab for every engine feature, each a small live scene of `examples/lab` with a
list of what to look for. "Run every scene" opens them all and notes which start, draw and stay free of errors; a person
ticks the rest. After a change to drawing, the UI or `app`, build it and run `node tools/test-lab.js`: it opens no window, runs
every scene, moves a real pointer over the pointer scene and watches for frames that pop while the camera turns and things
fall. `--browser edge`, `--dpr 2` and `--phone` (a phone-sized page with touch) run it another way. A new feature gets a scene in
`examples/lab/main.rs` and a tab in the `TABS` list of `web/lab.html`. Link to one scene with `lab.html#tiles/1`.

## Before you finish

Run `cargo test --release` and the fight test, and the `--bench` of the game you changed. After a change to drawing also run `--compare`, which should report 0
pixels off, the `stacks` and `hooks` examples, and look at a picture. Say what you could not check: how a game feels and sounds needs a person.
