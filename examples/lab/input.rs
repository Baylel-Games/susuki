//! Try holding the lantern button while opening the menu. The menu counter
//! should only advance after a release and a new press.
use super::{find, on_grass, ui, Ask, Assets, Effects, Keys, Object, Play, Scene, Setup, Ui, UiInput};
use susuki::input::{Actions, Bindings, Button, Control, KeyCode};
use susuki::save::SaveStore;
use susuki::scene::Light;

const CENTRE: [f32; 2] = [320., 240.];
const LAMP: [f32; 2] = [320., 263.];
const SWITCH: [Control; 3] = [
    Control::Key(KeyCode::Tab),
    Control::Key(KeyCode::KeyC),
    Control::Button(Button::Start),
];
const REBIND: [Control; 2] = [Control::Key(KeyCode::KeyR), Control::Button(Button::West)];
const RESET: [Control; 2] = [Control::Key(KeyCode::Backspace), Control::Button(Button::Select)];
const ESC: Control = Control::Key(KeyCode::Escape);

fn is_pad(c: Control) -> bool {
    matches!(c, Control::Button(_) | Control::Positive(_) | Control::Negative(_))
}

fn label(c: Control) -> String {
    match c {
        Control::Key(k) => format!("{k:?}").trim_start_matches("Key").to_owned(),
        Control::Mouse(b) => format!("Mouse {b:?}"),
        Control::Button(b) => format!("Pad {b:?}"),
        Control::Positive(a) => format!("Pad {a:?}+"),
        Control::Negative(a) => format!("Pad {a:?}-"),
    }.to_ascii_uppercase()
}

struct Demo {
    actions: Actions,
    store: Option<SaveStore>,
    lamps: [usize; 2],
    lit: bool,
    accepted: u32,
    status: &'static str,
    frame: u32,
}

impl Demo {
    fn action(&self) -> &'static str {
        if self.actions.context() == "play" { "primary" } else { "accept" }
    }

    fn save(&mut self) {
        self.status = if self.store.as_ref().is_some_and(|s| self.actions.save(s).is_ok()) {
            "Saved for the next visit"
        } else {
            "Storage unavailable - using this session only"
        };
    }
}

impl Play for Demo {
    fn input(&mut self) -> Option<&mut Actions> { Some(&mut self.actions) }

    fn update(&mut self, scene: &mut Scene, _: &Assets, keys: &Keys, _: f32, _: f32) {
        if let Some(c) = self.actions.take_captured() {
            if c == ESC {
                self.status = "Cancelled";
            } else if SWITCH.contains(&c) || REBIND.contains(&c) || RESET.contains(&c) {
                self.status = "Reserved control - try another";
            } else {
                // Reassign the keyboard/mouse or pad without erasing the other.
                let action = self.action();
                let mut controls = self.actions.controls(action).to_vec();
                controls.retain(|&old| is_pad(c) != is_pad(old));
                controls.push(c);
                self.actions.bind(action, controls);
                self.save();
            }
        } else if self.actions.pressed("switch") {
            self.actions.set_context(if self.actions.context() == "play" { "menu" } else { "play" });
            self.status = "Release held controls before pressing again";
        } else if self.actions.pressed("rebind") {
            self.actions.listen();
            self.status = "";
        } else if self.actions.pressed("reset") {
            self.actions.reset();
            self.save();
        } else if keys.primary {
            self.lit = !self.lit;
            scene.objects[0].def = self.lamps[self.lit as usize];
            scene.lights[0].strength = self.lit as u8 as f32;
            self.status = if self.lit { "Lantern on" } else { "Lantern off" };
        }
    }

    fn auto(&mut self, scene: &mut Scene, assets: &Assets, angle: f32, dt: f32) {
        // Simulate a pad through the mapper without touching saved settings.
        self.frame += 1;
        self.actions.end_frame();
        match self.frame {
            1 => self.actions.reset(),
            15 | 60 => self.actions.button(0, Button::South, true),
            30 | 90 => self.actions.button(0, Button::Start, true),
            31 | 91 => self.actions.button(0, Button::Start, false),
            45 | 75 => self.actions.button(0, Button::South, false),
            _ => {}
        }
        let keys = Keys { primary: self.actions.pressed("primary"), ..Keys::default() };
        self.update(scene, assets, &keys, angle, dt);
    }
    fn focus(&self) -> [f32; 2] { CENTRE }
    fn done(&self) -> bool { self.frame >= 100 }
    fn report(&self, cut: bool) -> bool {
        if cut { return true; }
        let ok = !self.lit && self.accepted == 1 && self.actions.context() == "play";
        println!("{}  one lantern toggle and one menu press across two context switches", if ok { "PASS" } else { "FAIL" });
        ok
    }

    fn ui(&mut self, ui: &mut Ui, input: &UiInput) -> Ask {
        if input.back { return Ask::Quit; }
        if input.accept || (self.frame > 0 && self.actions.pressed("accept")) {
            self.accepted += 1;
            self.status = "Menu selection accepted";
        }
        let [w, h] = ui.size;
        let playing = self.actions.context() == "play";
        let accent = if playing { ui::GOLD } else { ui::TEAL };
        ui.rect(0., 0., w, 46., ui::INK);
        ui.centred(8., 2., accent, if playing { "PLAY" } else { "MENU" });
        let prompt = if self.actions.listening() {
            "Press a new control or Esc to cancel".to_owned()
        } else {
            let controls = self.actions.controls(self.action()).iter().copied().map(label).collect::<Vec<_>>().join(" / ");
            if playing { format!("{controls}   Toggle lantern") }
            else { format!("{controls}   Accept   ({})", self.accepted) }
        };
        ui.centred(30., 1., ui::WHITE, &prompt);
        ui.rect(0., h - 46., w, 46., ui::INK);
        ui.centred(h - 40., 1., accent, self.status);
        ui.centred(h - 26., 1., ui::WHITE, "Tab or C / Start   Switch between play and menu");
        ui.centred(h - 13., 1., ui::DIM, "R / West   Rebind       Backspace / Select   Defaults");
        Ask::Nothing
    }
}

pub fn build(assets: &Assets) -> Result<Setup, String> {
    let mut defaults = Bindings::default();
    for (context, action) in [("play", "primary"), ("menu", "accept")] {
        defaults.bind(context, action, [Control::Key(KeyCode::Space), Control::Button(Button::South)]);
        defaults.bind(context, "switch", SWITCH);
        defaults.bind(context, "rebind", REBIND);
        defaults.bind(context, "reset", RESET);
        defaults.bind(context, "back", [ESC]);
    }
    let mut actions = Actions::new("play", defaults);
    let store = SaveStore::new("susuki-lab-input").ok();
    let status = match store.as_ref().map(|s| actions.load(s)) {
        Some(Ok(Some(false))) => "Saved bindings loaded",
        Some(Ok(Some(true))) => "Bindings recovered from backup",
        Some(Ok(None)) => "Hold the action while switching contexts",
        _ => "Could not load bindings - using defaults",
    };
    let lamps = [find(assets, "lantern-out@1.5")?, find(assets, "lantern@1.5")?];
    let mut objects = vec![Object { def: lamps[1], pos: LAMP, ..Object::default() }];
    for (name, pos) in [("maple", [184., 231.]), ("pine", [447., 204.]), ("pine", [476., 250.])] {
        objects.push(Object { def: find(assets, name)?, pos, ..Object::default() });
    }
    let mut scene = on_grass(Scene::new(objects, [640., 480.], None, Effects::new(&assets.sprites)));
    scene.day = Some(0.);
    scene.lights.push(Light { pos: LAMP, radius: 165., colour: [1.35, 1., 0.6], strength: 1. });
    let play = Demo { actions, store, lamps, lit: true, accepted: 0, status, frame: 0 };
    Ok(Setup { play: Some(Box::new(play)), size: Some((400, 225)), ..Setup::new(scene) })
}
