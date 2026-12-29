//! Per-player actions, contexts and remapping. Games own the names, defaults and save slot.
//! See `docs/input.md` and the input scene of `examples/lab`.

use crate::pad::{eased, PadState};
use crate::save::{SaveError, SaveStore};
use crate::ui::UiInput;
pub use gilrs::{Axis, Button};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
pub use winit::{event::MouseButton, keyboard::KeyCode};

/// One physical input. The two directions of an axis can drive unrelated actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Control {
    Key(KeyCode),
    Mouse(MouseButton),
    Button(Button),
    Positive(Axis),
    Negative(Axis),
}

/// Context -> action -> alternatives. One control may serve several actions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bindings(BTreeMap<String, BTreeMap<String, Vec<Control>>>);

impl Bindings {
    /// Replace all alternatives. An empty list explicitly unbinds the action.
    pub fn bind(
        &mut self,
        context: &str,
        action: &str,
        controls: impl IntoIterator<Item = Control>,
    ) {
        let mut unique = Vec::new();
        for control in controls {
            if !unique.contains(&control) {
                unique.push(control);
            }
        }
        self.0
            .entry(context.into())
            .or_default()
            .insert(action.into(), unique);
    }

    fn get(&self, context: &str, action: &str) -> Option<&[Control]> {
        Some(self.0.get(context)?.get(action)?.as_slice())
    }
}

// Keep the device until after edges and suppression are resolved. Two pads holding
// the same button must be able to release it independently.
#[derive(Default)]
struct Sample {
    value: f32,
    down: bool,
    pressed: bool,
    released: bool,
    blocked: bool,
}

/// Live inputs for one player. Only the player's binding overrides are saved.
pub struct Actions {
    defaults: Bindings,
    overrides: Bindings,
    context: String,
    pad: Option<usize>,
    samples: HashMap<(Option<usize>, Control), Sample>,
    listening: bool,
    captured: Option<Control>,
}

impl Actions {
    pub fn new(context: &str, defaults: Bindings) -> Self {
        Self {
            defaults,
            overrides: Bindings::default(),
            context: context.into(),
            pad: None,
            samples: HashMap::new(),
            listening: false,
            captured: None,
        }
    }

    pub fn context(&self) -> &str {
        &self.context
    }

    /// Block inputs already down until released. Reasserting the active context is harmless.
    pub fn set_context(&mut self, context: &str) {
        if self.context != context {
            self.suppress_held();
            self.context = context.into();
        }
    }

    /// Select a connected controller by session ID or listen to all pads (the default).
    /// Keyboard and mouse are independent. Route them only to the intended player.
    pub fn set_gamepad(&mut self, id: Option<usize>) {
        if self.pad != id {
            self.samples.retain(|(pad, _), _| pad.is_none());
            self.pad = id;
        }
    }

    /// Current alternatives, suitable for building prompts.
    pub fn controls(&self, action: &str) -> &[Control] {
        self.controls_in(&self.context, action)
    }

    /// Ask about another context without activating it in a settings menu.
    pub fn controls_in(&self, context: &str, action: &str) -> &[Control] {
        self.overrides
            .get(context, action)
            .or_else(|| self.defaults.get(context, action))
            .unwrap_or_default()
    }

    /// Change one action in the active context. An empty list unbinds it.
    pub fn bind(&mut self, action: &str, controls: impl IntoIterator<Item = Control>) {
        self.suppress_held();
        self.overrides.bind(&self.context, action, controls);
    }

    /// Edit gameplay controls while a menu continues to own input.
    pub fn bind_in(
        &mut self,
        context: &str,
        action: &str,
        controls: impl IntoIterator<Item = Control>,
    ) {
        if self.context == context {
            self.suppress_held();
        }
        self.overrides.bind(context, action, controls);
    }

    pub fn reset(&mut self) {
        self.suppress_held();
        self.overrides = Bindings::default();
    }

    /// Save to the game's `bindings` subdirectory, leaving its progress slot alone.
    pub fn save(&self, game: &SaveStore) -> Result<(), SaveError> {
        SaveStore::from_directory(game.directory().join("bindings")).save(&self.overrides, 1)
    }

    /// None means no save, Some(true) means a backup was used. Errors leave the map unchanged.
    pub fn load(&mut self, game: &SaveStore) -> Result<Option<bool>, SaveError> {
        let saved =
            SaveStore::from_directory(game.directory().join("bindings")).load::<Bindings>(1)?;
        let recovered = saved.as_ref().map(|s| s.recovered_from_backup);
        self.suppress_held();
        self.overrides = saved.map(|s| s.data).unwrap_or_default();
        Ok(recovered)
    }

    /// Ignore the button that opened the remapping screen. Catch the next press
    /// without also triggering whatever used to be bound to it.
    pub fn listen(&mut self) {
        self.suppress_held();
        self.listening = true;
    }

    pub fn listening(&self) -> bool {
        self.listening
    }

    pub fn take_captured(&mut self) -> Option<Control> {
        let captured = self.captured.take()?;
        self.listening = false;
        Some(captured)
    }

    /// Drop pending edges and cancel capture. Each held control must return to neutral.
    pub fn suppress_held(&mut self) {
        self.listening = false;
        self.captured = None;
        self.samples.retain(|_, s| {
            if s.value == 0. && !s.blocked {
                return false;
            }
            *s = Sample {
                blocked: true,
                ..Sample::default()
            };
            true
        });
    }

    /// A window may never see key-up events while out of focus. Ignore repeat
    /// events after it returns. A pad continues to be polled while unfocused.
    pub fn focus_lost(&mut self) {
        self.samples.retain(|(id, _), _| id.is_some());
        self.suppress_held();
    }

    /// For standalone loops. `app::Play` delivers these automatically.
    pub fn key(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        if !repeat || !pressed {
            self.feed(None, Control::Key(code), pressed as u8 as f32);
        }
    }

    pub fn mouse(&mut self, button: MouseButton, pressed: bool) {
        self.feed(None, Control::Mouse(button), pressed as u8 as f32);
    }

    pub fn button(&mut self, id: usize, button: Button, pressed: bool) {
        if button != Button::Unknown {
            self.feed(Some(id), Control::Button(button), pressed as u8 as f32);
        }
    }

    /// A signed axis. Apply the same dead zone as the built-in pad controls.
    pub fn axis(&mut self, id: usize, axis: Axis, value: f32) {
        if axis == Axis::Unknown {
            return;
        }
        let v = if value.is_finite() {
            eased(value.clamp(-1., 1.))
        } else {
            0.
        };
        self.feed(Some(id), Control::Positive(axis), v.max(0.));
        self.feed(Some(id), Control::Negative(axis), (-v).max(0.));
    }

    pub fn disconnect(&mut self, id: usize) {
        self.samples.retain(|(pad, _), _| *pad != Some(id));
    }

    fn feed(&mut self, pad: Option<usize>, control: Control, value: f32) {
        if pad.is_some() && self.pad.is_some() && pad != self.pad {
            return;
        }
        let source = (pad, control);
        if value == 0. && !self.samples.contains_key(&source) {
            return;
        }
        let s = self.samples.entry(source).or_default();
        if s.blocked {
            if value == 0. {
                self.samples.remove(&source);
            }
            return;
        }
        // A stick can jitter near a threshold. Require a clear return toward
        // the centre before allowing another press.
        let down = value > if s.down { 0.3 } else { 0.6 };
        if self.listening {
            if down {
                self.captured.get_or_insert(control);
                s.blocked = true;
            }
            return;
        }
        s.pressed |= down && !s.down;
        s.released |= !down && s.down;
        s.down = down;
        s.value = value;
    }

    fn samples(&self, action: &str) -> impl Iterator<Item = &Sample> {
        let controls = self.controls(action);
        self.samples
            .iter()
            .filter_map(move |((_, c), s)| controls.contains(c).then_some(s))
    }

    /// Strongest bound input, from zero to one, after dead zone adjustment.
    pub fn value(&self, action: &str) -> f32 {
        self.samples(action).fold(0., |v, s| v.max(s.value))
    }

    /// A fresh press since the last frame, including a tap that already ended.
    pub fn pressed(&self, action: &str) -> bool {
        self.samples(action).any(|s| s.pressed)
    }
    /// True while any bound control is down.
    pub fn held(&self, action: &str) -> bool {
        self.samples(action).any(|s| s.down)
    }
    /// A physical release with no other alternative still held.
    pub fn released(&self, action: &str) -> bool {
        self.samples(action).any(|s| s.released) && !self.held(action)
    }

    /// Clear one-frame edges after gameplay and UI have both read them.
    pub fn end_frame(&mut self) {
        self.samples.retain(|_, s| {
            s.pressed = false;
            s.released = false;
            s.value > 0. || s.blocked
        });
    }

    // Adapt conventional names to Play without requiring an action enum in games.
    pub(crate) fn pad_state(&self) -> PadState {
        PadState {
            mv: [
                self.value("right") - self.value("left"),
                self.value("down") - self.value("up"),
            ],
            spin: self.value("turn_right") - self.value("turn_left"),
            tilt: self.value("tilt_up") - self.value("tilt_down"),
            primary: self.pressed("primary"),
            secondary: self.pressed("secondary"),
            skills: ["skill1", "skill2", "skill3"].map(|name| self.pressed(name)),
            ..PadState::default()
        }
    }

    pub(crate) fn menu(&self, ui: &mut UiInput) {
        ui.up = self.pressed("up");
        ui.down = self.pressed("down");
        ui.left = self.pressed("left");
        ui.right = self.pressed("right");
        ui.accept = self.pressed("accept");
        ui.back = self.pressed("back");
        let pointer = self.samples.get(&(None, Control::Mouse(MouseButton::Left)));
        ui.click = pointer.is_some_and(|s| s.pressed);
        ui.held = pointer.is_some_and(|s| s.down);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Control::{Button as Pad, Key, Negative, Positive};
    use KeyCode::{KeyA, KeyJ, Space};

    fn sample() -> Actions {
        let mut defaults = Bindings::default();
        defaults.bind("play", "primary", [Key(KeyJ), Pad(Button::South)]);
        defaults.bind("play", "left", [Key(KeyA), Negative(Axis::LeftStickX)]);
        defaults.bind("play", "right", [Positive(Axis::LeftStickX)]);
        defaults.bind("menu", "accept", [Key(Space), Pad(Button::South)]);
        defaults.bind("menu", "right", [Positive(Axis::LeftStickX)]);
        Actions::new("play", defaults)
    }

    #[test]
    fn context_switch_swallows_held_sources_until_release() {
        let mut a = sample();
        a.button(2, Button::South, true);
        a.key(Space, true, false);
        a.axis(2, Axis::LeftStickX, 1.);
        assert!(a.pad_state().primary && a.held("right"));
        a.set_context("menu");
        let mut ui = UiInput::default();
        a.menu(&mut ui);
        assert!(!ui.right && !ui.accept && !a.held("primary"));
        a.end_frame();
        a.axis(2, Axis::LeftStickX, 0.8);
        a.key(Space, true, true);
        a.button(2, Button::South, true);
        assert_eq!(a.value("right"), 0.);
        assert!(!a.held("accept"));
        a.button(2, Button::South, false);
        a.button(2, Button::South, true);
        a.menu(&mut ui);
        assert!(ui.accept && a.held("accept"));
        a.end_frame();
        a.button(2, Button::South, false);
        assert!(a.released("accept") && !a.held("accept"));
        a.key(Space, false, false);
        a.key(Space, true, false);
        assert!(a.pressed("accept"));
    }

    #[test]
    fn capture_lasts_until_consumed_and_cannot_trigger_old_or_new_action() {
        let mut a = sample();
        a.key(KeyA, true, false);
        a.listen();
        a.key(KeyA, true, true);
        assert!(a.take_captured().is_none());
        a.key(KeyJ, true, false);
        a.end_frame();
        assert_eq!(a.take_captured(), Some(Key(KeyJ)));
        assert!(!a.held("primary"));
        a.bind("jump", [Key(KeyJ)]);
        assert!(!a.held("jump"));
        a.key(KeyJ, false, false);
        a.key(KeyJ, true, false);
        a.key(KeyJ, false, false);
        assert!(a.pressed("jump") && a.released("jump"));
        a.bind("jump", [Key(KeyJ)]);
        a.key(KeyJ, true, false);
        assert!(a.pressed("jump"));
    }

    #[test]
    fn settings_can_edit_another_context_without_activating_it() {
        let mut a = sample();
        a.set_context("menu");
        a.key(Space, true, false);
        a.bind_in("play", "primary", [Key(Space)]);
        assert_eq!(a.controls_in("play", "primary"), &[Key(Space)]);
        assert!(a.held("accept") && !a.held("primary"));
        a.set_context("play");
        assert!(!a.held("primary"));
        a.key(Space, false, false);
        a.key(Space, true, false);
        assert!(a.pressed("primary"));
    }

    #[test]
    fn mouse_capture_and_fast_clicks_do_not_leak_into_a_new_context() {
        let mut a = sample();
        let mut ui = UiInput::default();
        a.listen();
        a.mouse(MouseButton::Left, true);
        a.mouse(MouseButton::Left, false);
        a.menu(&mut ui);
        assert!(!ui.click && !ui.held);
        let mouse = a.take_captured().unwrap();
        assert_eq!(mouse, Control::Mouse(MouseButton::Left));
        a.bind("primary", [mouse]);
        a.mouse(MouseButton::Left, true);
        assert!(a.pad_state().primary);
        a.set_context("menu");
        a.menu(&mut ui);
        assert!(!ui.click && !ui.held);
        a.mouse(MouseButton::Left, false);
        a.mouse(MouseButton::Left, true);
        a.mouse(MouseButton::Left, false);
        a.menu(&mut ui);
        assert!(ui.click && !ui.held);
        a.end_frame();
        a.menu(&mut ui);
        assert!(!ui.click && !ui.held);
    }

    #[test]
    fn devices_release_independently_and_focus_loss_clears_edges() {
        let mut a = sample();
        a.button(1, Button::South, true);
        a.button(2, Button::South, true);
        a.button(1, Button::South, false);
        assert!(a.held("primary") && !a.released("primary"));
        a.disconnect(2);
        assert!(!a.held("primary"));
        a.set_gamepad(Some(1));
        a.button(2, Button::South, true);
        assert!(!a.held("primary"));
        a.key(KeyJ, true, false);
        a.axis(1, Axis::LeftStickX, 1.);
        a.focus_lost();
        a.key(KeyJ, true, true);
        a.axis(1, Axis::LeftStickX, 1.);
        assert!(!a.held("right") && !a.pressed("primary"));
        // A stick can cross centre between polls.
        a.axis(1, Axis::LeftStickX, -0.6);
        assert!((a.pad_state().mv[0] + 0.5).abs() < 0.0001);
        a.axis(1, Axis::LeftStickX, f32::NAN);
        assert_eq!(a.pad_state().mv, [0., 0.]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn round_trip_rebinding_and_reset_leave_progress_alone() {
        let dir = std::env::temp_dir().join(format!(
            "susuki-input-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let game = SaveStore::from_directory(&dir);
        game.save(&42_u32, 1).unwrap();
        let mut a = sample();
        a.bind(
            "primary",
            [Key(Space), Pad(Button::West), Positive(Axis::RightStickY)],
        );
        a.bind("left", []);
        a.save(&game).unwrap();
        let mut b = sample();
        assert_eq!(b.load(&game).unwrap(), Some(false));
        assert!(b.controls("left").is_empty());
        b.button(1, Button::West, true);
        assert!(b.pad_state().primary);
        b.key(Space, true, false);
        b.set_context("menu");
        assert!(!b.pressed("accept") && !b.held("accept"));
        b.set_context("play");
        b.reset();
        b.save(&game).unwrap();
        a.load(&game).unwrap();
        assert_eq!(a.controls("primary"), sample().controls("primary"));
        assert_eq!(game.load::<u32>(1).unwrap().unwrap().data, 42);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
