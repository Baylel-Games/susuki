# Start a Susuki game and test both endings

Make a small desktop game called **Dusk Run**. Give the player 75 seconds to light eight lanterns.
Use the same game logic for a human player and a scripted one. Capture a PNG partway through the
winning run and check that running out of time shows the loss screen.

Start in the root of a [Susuki checkout](https://susuki.baylel.games/docs/#setup).
The small checkout works. For a game with combat, use [Field](../examples/field/) instead and
give the copy its own save ID as described in [AGENTS.md](../AGENTS.md#start-a-new-game).

## Copy the non-combat starter

Copy the entire [Lamplighter](../examples/lamplighter/) directory to a new
`examples/duskrun/` directory, including its art and assets. Cargo discovers the new
`main.rs` automatically. Make the following edits only in the copy.

1. In `main.rs`, set the window title passed to `app::main_with` to `"Dusk Run"`.
   Keep the shared assets first and load the copy's own lantern and player second.

   ```rust
   const PACKS: [&str; 2] = ["assets", "examples/duskrun/assets"];
   ```

2. In `hud.rs`, change the title menu's heading from `"LAMPLIGHTER"` to `"DUSK RUN"`.
3. In `game.rs`, replace the 60-second limit. Both the timer bar and the transition from
   dusk to night use this constant.

   ```rust
   pub const LIMIT: f32 = 75.0;
   ```

## Check pause and restart on a CPU

```sh
cargo test --release --locked --example duskrun
```

The two tests check that pausing stops the clock and restarting after a loss resets the game.
Run `cargo test --release --locked` separately for the engine's standard tests.
Both commands work without a GPU.

## Save a mid-game screenshot and verify a win

The following commands need a compatible GPU. The `--bench` option runs the game without a window.

```sh
cargo run --release --locked --example duskrun -- --bench --size 640x360 --shot-frame 342 --shot out/dusk-342.png
```

Open `out/dusk-342.png` and check the lantern counter and timer. The scripted player keeps walking
after frame 342. Look for eight lit lanterns, a `Won` result, the winning screen and a zero exit
status. Using `--frames 342` would stop the run early and skip the checks for the ending.

## Verify the loss screen

```sh
cargo run --release --locked --example duskrun -- --bench --scene late --size 640x360 --shot out/dusk-late.png
```

The `late` scene starts with 12 seconds left. The player lights one lantern and waits for night.
A successful test prints `Some(Lost), wanted Lost` and exits with status zero.
Without `--shot-frame`, Susuki saves the last frame.

![Dusk Run showing Night has fallen, one of eight lanterns lit and a Try again option](dusk-late.png)

## Change the objective

When the rules change, update [the scripted player](../examples/lamplighter/pilot.rs) in your copy.
`Play::auto` supplies inputs to the same update logic used by a person. `Play::done` allows time
for the ending to appear. `Play::report` checks the objective and the visible screen independently.
Return `false` on a failed check so the command fails in CI.

Run `cargo run --release --locked --example duskrun` to play in a window. The desktop example
needs its own WebAssembly entry point and asset pack for a [browser build](https://susuki.baylel.games/docs/#web).
