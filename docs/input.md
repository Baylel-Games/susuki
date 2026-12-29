# Remapping controls

The [input lab](../examples/lab/input.rs) has one lantern and a menu. Press Space or the bottom face button to toggle the light. Hold that control while pressing C, Tab or Start. The menu counter should stay put until the next press. Press R or the left face button to change the binding in this context. Escape cancels capture. Backspace or Select restores all defaults.

```sh
cargo run --release --example lab -- --scene input
cargo run --release --example lab -- --bench --scene input
```

The second command drives a simulated pad through both contexts and reports PASS or FAIL. It leaves the player's saved controls alone.

## Set up the game

Store one `Actions` in your game and return it for the life of your `Play` implementation. A game that omits this hook keeps the original fixed window controls.

```rust
use susuki::input::{Actions, Axis, Bindings, Button, Control, KeyCode};
use Control::{Button as Pad, Key, Negative, Positive};

fn controls() -> Actions {
    let mut defaults = Bindings::default();
    defaults.bind("play", "left", [Key(KeyCode::KeyA), Negative(Axis::LeftStickX)]);
    defaults.bind("play", "right", [Key(KeyCode::KeyD), Positive(Axis::LeftStickX)]);
    defaults.bind("play", "jump", [Key(KeyCode::Space), Pad(Button::South)]);
    defaults.bind("menu", "accept", [Key(KeyCode::Space), Pad(Button::South)]);
    for mode in ["play", "menu"] {
        defaults.bind(mode, "back", [Key(KeyCode::Escape), Pad(Button::Start)]);
    }
    Actions::new("play", defaults)
}

// Inside impl Play for Game
// fn input(&mut self) -> Option<&mut Actions> { Some(&mut self.controls) }
```

Use `self.controls.pressed("jump")` in `update`. A tap between frames counts. Use `held` for repeated movement, `released` for the last release, and `value` for analog strength from 0 to 1. Alternatives use the strongest input. Sticks have the usual dead zone and separate press and release thresholds. The positive Y direction on a gamepad's left stick is up.

Call `self.controls.set_context("menu")` when opening a menu. Each context has its own bindings. This clears pending edges and suppresses controls already held until they return to neutral. Repeating the current context leaves it alone. For text entry, use an empty context to silence shortcuts while a separate text input handler owns typing.

## Connect actions to existing game code

Choose any names for your own queries. These specific names also drive the window's existing adapters.

| Action | Destination |
| --- | --- |
| `left`, `right`, `up`, `down` | `Keys.mv` and directional presses in `UiInput` |
| `primary`, `secondary`, `skill1`, `skill2`, `skill3` | Presses in `Keys` |
| `sprint` | Held state in `Keys.sprint` |
| `turn_left`, `turn_right`, `tilt_up`, `tilt_down` | Camera, unless fixed |
| `accept`, `back` | `UiInput.accept` and `UiInput.back` |
| `restart` | Rebuild the scene when allowed |

With the hook enabled the game owns keyboard shortcuts, including Escape. Return `Ask::Quit` from `ui` if back should close a native window. A cutscene that locks input keeps the built-in skip controls. Pointer motion, left clicks and touches still reach the UI. Bind `Control::Mouse` for gameplay. While paused, use `ui` to read actions and handle remapping. The window clears press and release edges after the UI each frame.

## Rebind and persist

Call `actions.listen()` when the player opens a binding prompt. Poll `actions.take_captured()` each frame. The first new key, mouse button, pad button or stick direction stays available until consumed. Decide which inputs to reserve, then call `actions.bind("jump", [control])` to replace the active context's entire list. An empty list unbinds the action. To keep keyboard and pad alternatives together, start with `actions.controls("jump").to_vec()` and edit the relevant alternatives. A control may intentionally serve multiple actions.

To edit gameplay controls while staying in the settings menu, read `actions.controls_in("play", "jump")` and call `actions.bind_in("play", "jump", [control])`.

Use `actions.load(&store)` at startup and `actions.save(&store)` after a change. The [SaveStore](saves.md) automatically gets a separate `bindings` subdirectory under your game's save root. Only overrides are stored, so new defaults remain available. Loading returns `Ok(None)` on first use and `Ok(Some(true))` on backup recovery. Handle errors in your UI. To persist defaults call `actions.reset()` followed by `save`. For multiple players give each profile its own store.

## Standalone loops and local multiplayer

Feed physical keys through `actions.key(code, down, repeat)` and pointer buttons through `actions.mouse(button, down)`. Use `pads.poll_with(&mut [&mut player_one, &mut player_two])` once per frame in place of `pads.poll()`. It delivers individual pad events before producing the legacy combined state. Select a session ID from `pads.connected()` and call `actions.set_gamepad(Some(id))` to restrict a player to a single controller. By default each player accepts every pad. Controller IDs can change between runs.

Call `focus_lost()` when the window loses focus and `suppress_held()` after polling while inactive. Finish with `end_frame()` after all readers have run. For a different device backend, feed `button`, `axis` and `disconnect` directly. The `Play` window handles these steps for games using its hook.
