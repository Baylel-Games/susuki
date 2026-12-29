# Susuki Foley

Build short effects at development time. The game reads a single audio bank and its JSON index.
Use `cargo foley` at the repository root or install the standalone Rust CLI with
`cargo install --locked --path tools/foley` and run `susuki-foley` from your project.
The game has no build or runtime dependency on the authoring crate.

- Synthesis, editing, WAV I/O, previews and WAV banks work with the executable alone.
- Ogg Vorbis and FLAC export use FFmpeg on PATH, with libvorbis for Ogg.
- For neural effects see [TinyAudio setup](#tinyaudio-setup). Dialogue uses local system voices.
- Use `cargo foley --help` or `cargo foley mix --help`. The CLI prints JSON lines except for help and `effects`.
- Old JSON recipes retain their structure. The Rust random generator, resampler and filters can
  change the sound of a given seed. Keep existing masters if you need exact sample identity.

## Create any layered sound

Give each layer a name, source, timing and effects. Start with the attack, body and tail.

```sh
cargo foley mix --layer snap noise ms=18 highpass=900 --layer body sine hz=175:46 ms=230 --layer ring fm hz=612:395 ms=620 db=-12 at=6 reverb=445,0.28 --save out/hit.json -o out/hit.wav --bank out/hit.ogg
cargo foley mix out/hit.json --gain body=3 --mute ring -o out/dry.wav
```

The first command creates a sound from scratch and writes the recipe, preview and game bank together.
The second auditions a change without touching the original. Add more layers to an existing recipe in
the same way. To assemble a recipe on a machine without audio dependencies, use just `--save` or
send JSON on stdin with `mix -`. Use `--describe` for a JSON summary without rendering or writing.

| Source after the layer name | What it does |
|---|---|
| `impact hz=270 ms=165 hardness=0.8 modes=1,2.4,5.1` | Strike a resonant body with three modes |
| `string hz=210:165 ms=480 position=0.12` | Release a taut string that settles at 165 Hz |
| `texture hz=3800:1300 ms=240 density=650 grain=3` | Scatter short bursts around a falling center frequency |
| `noise ms=35 highpass=2300` | A short noise burst with a high-pass filter |
| `sine hz=160:40 ms=280` | A pitch sweep from 160 to 40 Hz |
| `fm hz=510 ratio=1.41 index=3 end_index=0.2` | A ringing tone whose modulation fades |
| `engine hz=45:160 ms=1700` | A four-cylinder engine accelerating from 1,350 to 4,800 RPM |
| `wav "raw/metal hit.wav" pitch=-2` | A source WAV relative to the working directory |
| `tiny "A steel lock clicking open" seed=65 ms=750` | A local TinyAudio take cropped to 750 ms |
| `speech "The gate is open."` | A line from a local system voice |

Use `at=MS` or `at=MARKER+MS` to place a layer and `db=-6` for its gain. Synthesis defaults to
250 ms. Sine, FM, noise and engine default to a short attack and a release lasting 80% of the clip.
Override with `fade=ATTACK,RELEASE`. Impact, string and texture shape their own envelopes.
Effects run left to right. Run `cargo foley effects` for the list. New inline mixes peak at
-2 dBFS before any additional master `--fx`. Noise seeds follow layer names unless explicitly set.

### Shape the source

The three sources below are seeded and peak at -1 dBFS before effects. Duration is 1–60000 ms.
Use 20–18000 Hz. Set `hardness` higher for a brighter attack and `damping` higher for faster
loss of upper partials on strings and impacts. Both controls range from 0 to 1.

- `impact` excites damped vibrations with a short contact pulse. Specify up to 32 frequency ratios
  with `modes`. At 300 Hz, `modes=1,2.4,5.1` gives 300, 720 and 1530 Hz. Modes above 21 kHz drop out.
  Try short, damped impacts for wood and longer, harder ones for ringing metal.
- `string` uses stretched partials with an exponential pitch change. Move `position` from the center
  (0.5) toward either end (0.01 or 0.99) to change which partials sound. Increase `stiffness`
  from 0 toward 0.02 to move the upper frequencies away from exact harmonics.
- `texture` scatters windowed bursts. `density` sets bursts per second (1–2000), `grain` sets
  their duration in ms (0.5–120) and `spread` sets pitch deviation in semitones (0–36).
  Try sparse, short grains for grit or dense overlapping grains for a rush of air.

Use the effect `resonate=320,180,0.35,0.45,0.65` on any layer, including an imported or generated
sample. The numbers are body frequency in Hz, decay in ms, wet fraction, damping and hardness.
It adds a tail. Check the end before splitting into game cues.

### Compare takes in Rust

Compare arbitrary named recipes in order, or generate variants of one sound. The first is
the reference. Shared tuning preserves intervals. Gain and source seeds vary per layer, so
reordering named layers keeps their random streams. Use repeated `--only NAME` to constrain edits.

```sh
cargo foley audition bolt=tools/foley/hybrid/crossbow.json --takes 3 --seed 15 --cents 25 --gain-db 1 --only cord --only limb --bank wav -o out/bolt-takes
cargo foley mix out/bolt-takes/recipes/bolt-02.json --gain cord=2 -o out/bolt-02.wav
```

For agent code, depend on the `susuki-foley` crate by path in a development tool.
Reuse one `Sources` value to share model sessions.

```rust
use susuki_foley::{design::{render, variations, audition}, recipe::{layer, Recipe}, sources::Sources};
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let recipe = Recipe {
        layers: vec![
            layer(&["lock", "impact", "hz=900", "ms=36", "db=-5"])?,
            layer(&["cord", "string", "hz=195:171", "at=5", "ms=300"])?,
            layer(&["air", "texture", "hz=2100:600", "at=8", "ms=240", "db=-8"])?,
        ],
        fx: vec!["peak=-3".into()],
        ..Default::default()
    };
    let mut sources = Sources::default();
    let mix = render(&recipe, &mut sources, &[], &[])?;
    let takes = variations(&recipe, 3, 15, "bolt", 25., 1., &[])?;
    let report = audition(&takes, Path::new("out/bolts"), Some("wav"), 300., &mut sources)?;
    println!("{} frames, {report}", mix.audio.len());
    Ok(())
}
```

- Choose a fresh folder. Only `preview.wav` matches the loudest 50 ms RMS across takes
  with 2 dB peak headroom. The masters and bank retain the recipe levels.
- `preview.wav.json` includes start frames, level adjustments and `edge_warnings` for cue
  endpoints above -40 dBFS. Listen before changing the boundaries.
- Pass `--bank wav`, `--bank ogg` or `--bank flac` to include a bank. Multiple markers
  produce `TAKE-MARKER` names. Both preview and bank must fit in 60 seconds.

### Attach sounds to events

```sh
cargo foley mix --marker draw=0 --marker strike=400 --layer air noise ms=380 lowpass=2200 fade=350,26 --layer hit wav examples/rainstrike/audio/parry.wav at=strike --layer sub sine hz=161:40 ms=200 at=strike+8 db=-6 --save out/swing.json --bank out/swing.ogg
cargo foley mix out/swing.json --duration draw=600 --bank out/heavy.ogg
```

The bank now has two cues, `draw` and `strike`. Play them on the corresponding game events.
Without markers a bank gets one cue named after the bank file. Use a simple filename such as
`hit.ogg` or specify `--marker hit=0`. A duration edit scales the starts, oscillator lengths,
envelopes and fades within the section up to the next marker. Later cues shift together.
WAV and neural takes retain their original speed. Check tails near the cut before shipping.

### Reuse generated layers

With TinyAudio and a local voice available, try

```sh
cargo foley mix --layer lock tiny "A single metallic latch clicks open." ms=750 seed=65 --layer motor engine at=120 hz=48:110 ms=680 db=-12 --layer radio speech "The gate is open." at=850 highpass=300 --save out/gate.json -o out/gate.wav
cargo foley mix out/gate.json --gain lock=-6 --bank out/gate.ogg
```

The first render stores dry model output in `out/foley-cache` or the folder specified by `--cache`.
Edits reuse it without running inference. Change the prompt or TinyAudio seed for a new take. Check `cache_hits` and `generated` in the command output. Unselected layers skip inference.
Keep this cache and recipes private to the development project. They can contain prompt and voice data.
Generated layers trim quiet edges automatically unless you include `cut`, `trim` or `isolate`.
For a generated layer in JSON, use `"generate":{"kind":"tiny","text":"Wind in leaves","seed":12}`
in place of `synth`. Saving resolves positions to milliseconds and rebases file paths. Solo and mute
are temporary audition controls and leave all layers in the saved recipe.

## Build a charged laser

For a game-ready bank, set the windup in milliseconds and adjust any named layer in dB. This command
builds the whole effect in one pass. Use WAV to skip the optional FFmpeg encoder.

```sh
cargo foley mix laser --charge-ms 800 --gain sub=3 --bank out/weapon.ogg
```

Add `-o out/preview.wav` to hear the full sequence from the same render. `--charge-ms` accepts
400–6000 ms and defaults to 1600. It changes the windup and moves the firing event. The blast keeps
its pitch and duration. `--gain` adds a relative dB change and can be repeated.

Run `cargo foley mix laser --describe` to see the controls as JSON.
Replace `laser` with a recipe path for other sounds. Layer selection, gain adjustments and direct
bank export are generic. `--charge-ms 800` is shorthand for `--duration charge=800` on any recipe
with a charge marker followed by another marker.

[The laser recipe](laser.json) uses 20 procedural layers. A relay accelerates under two rising coils.
The charge drops out just before a sharp arc, descending beam and bass impact fire together at 1.6 s.
The noise, sparks and reflected beam decay independently. No recordings or models are needed.

Run these from the repository root.

```sh
cargo foley mix tools/foley/laser.json -o out/laser.wav --stems out/stems --split out/cues
cargo foley mix tools/foley/laser.json --solo beam --solo plasma -o out/beam.wav
cargo foley mix tools/foley/laser.json --mute sub -o out/no-sub.wav
cargo foley pack out/cues/charge.wav out/cues/blast.wav -o out/laser.ogg --quality 6
```

Only the last command needs FFmpeg. Use the full WAV for a fixed sequence or play the two bank
clips separately. Start `charge` on button press and start `blast` on the firing event. In a game
with a fixed windup, 1.6 s is 96 frames at 60 Hz. The clips play once. A longer hold leaves a
quiet gap, and an early shot can overlap the charge.

- Set `name` on a layer for `--solo` or `--mute`. Unnamed layers get `layer-01`, `layer-02`, etc.
  Selection preserves offsets and skips unused inputs. Master effects still run on the selection.
- Set `at` in ms. After the layer's effects, `envelope` interpolates pairs of local time in ms and
  level in dB. For example, `[[0,-30],[200,0],[600,-12]]` swells and recedes. `gain_db` adjusts the
  overall layer level. Replace a `synth` with `"file":"take.wav"` to layer a generated sound.
- For `fm` synthesis, `ratio` sets modulator frequency relative to carrier frequency. `index` and
  `end_index` change modulation depth over the sweep. `tremolo=4,1,18,4` accelerates from 4 to 18
  pulses per second with full depth and a narrow pulse.
- `--stems DIR` writes aligned float32 WAVs after per-layer processing, before master effects.
  Sum at unity and apply the master chain once. The mix sidecar includes each layer's starting frame
  and measurements relative to its own start.
- `--split DIR` writes PCM16 sections of the final master. `"markers":{"charge":0,"blast":1600}`
  names section starts in ms. The first must start at zero. Choose quiet boundaries for clean cuts.
  Keep the stems for editing and ship just the bank and index.

## Play the Field demo

Run from the repository root. The demo reads the checked-in Rainstrike WAVs.

```sh
cargo foley demo -o out/field.ogg
```

This combines Rainstrike's effects with generated layers to replace 12 Field cues, including the
whirl, guard and gale. The demo needs no model download. On Windows PowerShell run

```powershell
$env:SUSUKI_FOLEY = 'out/field.ogg'
cargo run --release --example field -- --scene fight-test
Remove-Item Env:SUSUKI_FOLEY
```

On macOS or Linux run

```sh
SUSUKI_FOLEY=out/field.ogg cargo run --release --example field -- --scene fight-test
```

Move with WASD, attack with J, parry with F, whirl with Q and cast a gale with E.
Add `--bench --wav out/fight.wav` for a scripted run and mix capture. The default game is unchanged
when the variable is unset. The environment variable is for the desktop example.

## TinyAudio setup

Use the [ONNX Runtime CPU release](https://github.com/microsoft/onnxruntime/releases)
for your OS and architecture (tested with 1.24.4). Set `ORT_DYLIB_PATH` to the absolute path of
`onnxruntime.dll`, `libonnxruntime.so` or `libonnxruntime.dylib`, or place the native library
beside the executable. This library is only loaded when generating uncached audio.

The first use fetches and verifies the five necessary files under
`out/foley-models/hub` or `$HF_HOME/hub`. To run offline set `SUSUKI_TINYAUDIO` or pass
`--model-dir` pointing to [cpu/standard](https://huggingface.co/junxiliu/TinyAudio/tree/28e4c990d18044131e77e8528d5d79c3e7714891/cpu/standard).
Keep `pipeline.json`, `text_encoder.onnx`, `meanflow_step.onnx`, `vae_decode.onnx` and
`tokenizer/tokenizer.json` in that layout. `HF_HUB_OFFLINE=1` prevents automatic downloads.
The CLI runs the tokenizer and all three graphs locally. It never uploads your prompt.

### Hybrid showcase

These recipes layer fresh model takes over procedural sounds. The latch and release are
separate layers. The sword uses a single trimmed contact and the three footfalls reuse
different parts of one leaf recording.

```sh
cargo foley audition tools/foley/hybrid/crossbow.json tools/foley/hybrid/swords.json tools/foley/hybrid/step-1.json tools/foley/hybrid/step-2.json tools/foley/hybrid/step-3.json --gap-ms 165 --bank wav -o out/hybrid
```

## Make game assets

Generate three takes with different seeds. Inspect the dry WAVs, audition them, then use an ordered
effect chain on the preferred take. Commands report one JSON object per output. Existing files are
protected unless you pass `--force`. Keep editing the WAV master to avoid repeated lossy encoding.

```sh
cargo foley generate "A single sword striking a steel shield." --takes 3 --seed 23 -o out/steel.wav
cargo foley inspect out/steel-01.wav out/steel-02.wav out/steel-03.wav
cargo foley process out/steel-02.wav --fx isolate=1,-24,120,15 highpass=85 eq=2350,2,1.3 reverb=390,0.12 fade=1,30 peak=-3 -o out/parry.wav
cargo foley pack out/parry.wav -o out/duel.ogg
```

Set `SUSUKI_FOLEY` to `out/duel.ogg` for a one-cue override. Field uses the WAV stems as event
names. Use `swing`, `swing_foe`, `hit`, `kill`, `hurt`, `clang`, `dash`, `whirl`, `gale`, `guard`,
`parry`, `refused`, `tick`, `take` or `step`. Your own game can choose other names.

[Small CPU model](https://huggingface.co/junxiliu/TinyAudio) ·
[Upstream code](https://github.com/junxi25liu/TinyAudio) ·
[Examples](https://tinyaudio-project.github.io/)

`generate` fetches the pinned MIT-licensed TinyAudio-MF ONNX export on first use (about 356 MB).
Prompts run on the local CPU. Use `HF_HUB_OFFLINE=1` after the weights are cached or pass
`--model-dir PATH` pointing at a local `cpu/standard` directory. The model emits roughly ten seconds,
sometimes with a long lead-in, multiple events or background noise. Listen before choosing the take.
`isolate` selects a burst above a relative threshold, counting from 1. If the background is loud or
the ring dies away too early, use an explicit `cut=START,END` in ms. A supplied `--fx` chain replaces
the default `peak=-1` on generation. Peak normalization alone leaves the full duration intact.

## Render the ambush

A car accelerates, brakes on leaves and receives a radio warning before a laser strikes a blade.
The [mix recipe](ambush.json) combines oscillator sweeps, noise, two generated WAVs and two of
Rainstrike's effects. Run from the repository root.

```sh
cargo foley generate "A single footstep on crunchy dry leaves." --seed 85 -o out/ambush/leaves.wav
cargo foley speak "The bridge is out. Take the forest road." -o out/ambush/voice.wav
cargo foley mix tools/foley/ambush.json -o out/Ambush.ogg
```

`speak` and `speech` use the local Windows speech synthesizer, macOS `say` or Linux
`espeak-ng`. Leave `--voice` unset for the default or choose an installed voice
with `--voice NAME` or `voice=NAME` on a layer. Replace old Pocket TTS voice IDs
such as `alba` with an installed voice, or import a previously rendered WAV.
System speech has no stochastic seed. Multiple speech takes can sound identical.

## Edit and measure

```sh
cargo foley effects
cargo foley process examples/rainstrike/audio/swish.wav --fx grains=950,45,65,4,11 lowpass=5000 loop=45 peak=-4 -o out/wind.flac
cargo test --release --locked --manifest-path tools/foley/Cargo.toml --all-targets
```

For the in-game timing test, build `cargo build --release --example field` and set
`SUSUKI_FIELD_EXE` to the absolute executable path, then run `cargo test --release --manifest-path tools/foley/Cargo.toml --test foley field_timing -- --ignored`. This check needs a GPU and
FFmpeg. It records the scripted fight twice, changing only the parry, then checks that the first
audible difference falls on the frame the game reports.

- `effects` lists the argument order and defaults. Use milliseconds, Hz and dB. Effects run left
  to right in floating point. Tape pitch changes duration. The delay and reverb keep their tails.
  Loop crossfades shorten the clip. Finish with `peak` for headroom or `limit` to hard-clip peaks.
- `mix` reads a JSON object with `layers`, optional `markers` and master `fx`. Each layer has a WAV `file`
  relative to the recipe, or a `synth` object with `kind` (sine, fm, noise, engine, impact, string or texture), `ms`, optional
  `start_hz`, `end_hz` and `seed`. Per-layer `fx` runs before placement. `at` is the offset in ms,
  rounded once to the nearest sample. For the four-cylinder engine, firing frequency is RPM / 30.
- `inspect` measures the mono 44.1 kHz PCM that feeds the effects. Onset is the first sample
  above 1% of the clip peak. Silence is reported as -180 dBFS and a null onset. Full-scale counts
  flag possible clipping. Inspect the waveform or listen for stray sounds near a cue.
- Each output has a companion `.json` with pre-encoding levels, onset, frame count and byte size.
  Takes also record model, prompt, seed and processing. Mixes record their recipe. Reuse the same
  inputs and versions when recreating a sound. Different inference libraries can change the result.
- Source WAVs can be float or PCM and are downmixed and resampled. Maximum duration per effect
  or bank is 60 seconds including tails and guards. For longer collections use multiple banks.

## Ship a bank

```sh
cargo foley pack out/parry.wav out/hit.wav out/step.wav -o out/fight.ogg --quality 4
```

Pass explicit WAV paths. Names must be unique. Ship `fight.ogg` and `fight.ogg.json` together.
The bank index only lists names, frame ranges and measurements. Keep generation prompts and masters
with the development project. The silent gaps isolate adjacent sounds during compression. They are
removed when reading individual clips.

```rust
use susuki::sound::load_bank;
use std::path::Path;

let bank = load_bank(Path::new("music/fight.ogg"))?;
// Inside Play::sound, once per confirmed collision at the point of contact.
sound.play(&bank["parry"], 0.6, pan, 1.0);
```

For prepared builds, copy both files to the game's packed `music/` directory before baking.
Load once at startup. `load_bank` also works with a mounted Susuki file pack. Use
`decode_bank(audio_bytes, index_bytes)` for embedded data. The game decides when and where to play.
Clips in the bank are sample-indexed. Event dispatch in Field still follows its simulation ticks.

Choose Vorbis (`.ogg`, quality 0–10, default 4) for small downloads. Choose FLAC for exact PCM16
transients or loops, WAV for editing. All decode to mono f32 in memory, about 176 KB per second.
A compression test on Rainstrike's 13 original WAVs (615,932 bytes) gave a roughly 57 KB Vorbis
bank including its index, or about 214 KB with FLAC, after conversion to the mixer's 44.1 kHz.

## Regenerate example assets

Run the authoring examples from the repository root. Preview the outputs before replacing assets.

```sh
cargo run --release --manifest-path tools/foley/Cargo.toml --example rainstrike-foley -- out/strikes
cargo run --release --manifest-path tools/foley/Cargo.toml --example viraj-engines -- out/engines.wav donors.wav
cargo run --release --manifest-path tools/foley/Cargo.toml --example viraj-intercom -- path/to/kokoro out/intercom
```

- Rainstrike writes 13 seeded 48 kHz mono effects.
- Viraj takes a seven-family mono 24 kHz WAV with 42 anchors of 19,200 samples each.
  To extract anchors from originals instead, omit the donor WAV and run the compiled baker
  from the directory of the [credited recordings](../../examples/viraj/art/engine-credits.txt) with FFmpeg on PATH.
- The intercom needs the native ONNX runtime and the Kokoro-82M v1.0 files `tokenizer.json`,
  `model.onnx`, `bm_george.bin` and `bm_daniel.bin` together in the specified folder.
  An optional final argument overrides the output tensor name `waveform`. Keep the generated
  `pace_bank.rs` and `art/pace.pcm` together. The example also writes preview and full WAVs.
