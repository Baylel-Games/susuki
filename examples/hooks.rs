//! Not a game: a small program that shows, and checks, what a game can do to the screen beyond the usual.
//! A stand-in "driver" goes round the engine's test city, with a HUD of round and slanted shapes over it.
//!
//!   cargo run --release --example hooks -- --bench --size 480x270 --frames 240 --shot out/hooks.png --shot-scale 2
//!
//! `--bench` opens no window, and ends with PASS or FAIL lines.

use std::f32::consts::TAU;
use susuki::app::{self, Args, Keys, Play, Setup};
use susuki::assets::Assets;
use susuki::scene::Scene;
use susuki::ui::{self, Ui, UiInput, TURN};

const HELP: &str = "\
hooks [options]

  (no mode)         open a window: WASD or the arrows steer the driver
  --ui sharp        draw the HUD at the window's resolution, about 400 UI px tall, instead of into the picture
  --ui native       the same, one UI px to the screen px
";

/// The driver's loop round the middle of the city takes this many seconds.
const LAP: f32 = 24.0;

struct Hooks {
    /// Where the driver is and which way it goes, in the world.
    pos: [f32; 2],
    dir: [f32; 2],
    /// Px a second, and the fastest it goes.
    speed: f32,
    clock: f32,
    world: [f32; 2],
    /// Every moving thing near the driver, for the minimap: its place relative to the driver.
    near: Vec<[f32; 2]>,
    /// What the checks at the end look at: quads in the last UI, and the most a frame had.
    quads: (usize, usize),
    /// `--ui sharp` or `--ui native`: the HUD is drawn at the window's resolution, about this many UI px tall
    /// (0: one UI px is one screen px).
    sharp: Option<f32>,
    /// The size and grain of the last UI.
    last_ui: ([f32; 2], f32),
}

const TOP: f32 = 240.0;
/// How far the minimap sees, in world px, and its radius on screen.
const SIGHT: f32 = 380.0;
const MAP: f32 = 30.0;

impl Hooks {
    fn new(args: &Args, scene: &Scene) -> Result<Hooks, String> {
        let sharp = match args.ui.as_deref() {
            None => None,
            Some("sharp") => Some(400.0),
            Some("native") => Some(0.0),
            Some(other) => return Err(format!("unknown --ui {other}: there are sharp and native")),
        };
        Ok(Hooks { pos: scene.focus, dir: [1.0, 0.0], speed: 0.0, clock: 0.0, world: scene.world, near: Vec::new(), quads: (0, 0), sharp, last_ui: ([0.0; 2], 0.0) })
    }

    /// Where the stand-in driver is at a time: a loop round the middle, faster on the long sides.
    fn path(&self, t: f32) -> [f32; 2] {
        let a = t / LAP * TAU;
        [self.world[0] * 0.5 + a.cos() * self.world[0] * 0.22, self.world[1] * 0.5 + (2.0 * a).sin() * self.world[1] * 0.12]
    }

    fn step(&mut self, scene: &Scene, to: [f32; 2], dt: f32) {
        let d = [to[0] - self.pos[0], to[1] - self.pos[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len > 1e-3 && dt > 0.0 {
            (self.dir, self.speed) = ([d[0] / len, d[1] / len], len / dt);
        } else {
            self.speed = 0.0;
        }
        self.pos = to;
        self.clock += dt;
        self.near.clear();
        for o in &scene.objects {
            let d = [o.pos[0] - self.pos[0], o.pos[1] - self.pos[1]];
            if matches!(o.motion, susuki::scene::Motion::Travel { .. }) && d[0] * d[0] + d[1] * d[1] < SIGHT * SIGHT {
                self.near.push(d);
            }
        }
    }

    /// A speed dial, a round minimap and slanted bars: everything `Ui` has for round and slanted things.
    fn hud(&self, ui: &mut Ui) {
        let [w, h] = ui.size;
        let part = (self.speed / TOP).clamp(0.0, 1.0);

        // the dial, bottom right: three quarters of a ring, from bottom left over the top to bottom right
        let (cx, cy, r) = (w - 44.0, h - 44.0, 34.0);
        let (from, sweep) = (TURN * 0.625, TURN * 0.75);
        ui.disc(cx, cy, r + 3.0, [12, 12, 18, 200]);
        ui.ring(cx, cy, r + 3.0, 1.0, [96, 92, 84, 255]);
        ui.arc(cx, cy, r, 5.0, from, from + sweep, [58, 56, 62, 255]);
        ui.arc(cx, cy, r, 5.0, from + sweep * 0.8, from + sweep, [112, 44, 40, 255]);
        ui.arc(cx, cy, r, 5.0, from, from + sweep * part, if part > 0.8 { ui::RED } else { ui::GOLD });
        for n in 0..=6 {
            let (s, c) = (from + sweep * n as f32 / 6.0).sin_cos();
            ui.line([cx + s * (r - 9.0), cy - c * (r - 9.0)], [cx + s * (r - 6.0), cy - c * (r - 6.0)], 1.0, ui::DIM);
        }
        let (s, c) = (from + sweep * part).sin_cos();
        ui.line([cx - s * 5.0, cy + c * 5.0], [cx + s * (r - 8.0), cy - c * (r - 8.0)], 2.0, ui::WHITE);
        ui.disc(cx, cy, 3.0, ui::WHITE);
        let number = format!("{:.0}", self.speed);
        ui.label((cx - ui::width(&number, 1.0) * 0.5).round(), cy + 14.0, 1.0, ui::WHITE, &number);

        // the minimap, top right: north is up, the driver in the middle, a dot for every moving thing near
        let (mx, my) = (w - 42.0, 50.0);
        ui.disc(mx, my, MAP + 2.0, ui::INK);
        ui.disc(mx, my, MAP, [34, 52, 60, 255]);
        ui.ring(mx, my, MAP * 0.5, 1.0, [52, 76, 84, 255]);
        for d in &self.near {
            let at = [d[0] / SIGHT * (MAP - 2.0), d[1] / SIGHT * (MAP - 2.0)];
            ui.rect(mx + at[0] - 1.0, my + at[1] - 1.0, 2.0, 2.0, ui::TEAL);
        }
        ui.line([mx, my], [mx + self.dir[0] * 9.0, my + self.dir[1] * 9.0], 1.0, ui::GOLD);
        ui.disc(mx, my, 2.0, ui::WHITE);
        ui.ring(mx, my, MAP + 2.0, 2.0, [150, 142, 128, 255]);
        ui.label(mx - 2.0, my - MAP - 13.0, 1.0, ui::WHITE, "N");

        // slanted bars, top left: one that empties and fills, one that leans the other way, and a cooldown
        let wave = 0.5 + 0.5 * (self.clock * 0.9).sin();
        ui.panel(4.0, 4.0, 142.0, 52.0);
        ui.label(10.0, 8.0, 1.0, ui::WHITE, "HULL");
        ui.slant_bar(10.0, 19.0, 92.0, 9.0, 7.0, 0.25 + 0.75 * wave, ui::RED, [50, 24, 24, 255]);
        ui.label(10.0, 32.0, 1.0, ui::WHITE, "BOOST");
        ui.slant_bar(10.0, 43.0, 62.0, 7.0, -5.0, part, ui::TEAL, [22, 44, 46, 255]);
        for n in 0..3 {
            ui.slant(84.0 + n as f32 * 9.0, 43.0, 6.0, 7.0, -5.0, if (n as f32) < wave * 3.0 { ui::GOLD } else { [70, 60, 40, 255] });
        }
        let (px, py) = (126.0, 28.0);
        ui.disc(px, py, 13.0, ui::INK);
        ui.disc(px, py, 11.0, [70, 60, 40, 255]);
        ui.pie(px, py, 11.0, 0.0, TURN * (self.clock * 0.3).fract(), ui::GOLD);
        ui.ring(px, py, 13.0, 1.0, [150, 142, 128, 255]);
    }
}

impl Play for Hooks {
    fn update(&mut self, scene: &mut Scene, _assets: &Assets, keys: &Keys, cam_angle: f32, dt: f32) {
        let mv = susuki::scene::screen_to_world(keys.mv, cam_angle);
        let to = [self.pos[0] + mv[0] * TOP * dt, self.pos[1] + mv[1] * TOP * dt];
        self.step(scene, to, dt);
    }

    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        let to = self.path(self.clock + dt);
        self.step(scene, to, dt);
    }

    fn done(&self) -> bool {
        self.clock >= LAP
    }

    fn report(&self, _cut: bool) -> bool {
        let mut ok = true;
        let mut check = |pass: bool, what: String| {
            println!("{}  {what}", if pass { "PASS" } else { "FAIL" });
            ok &= pass;
        };
        check(self.quads.0 > 100, format!("the HUD of dials and bars was drawn: {} quads in the last frame, {} at most", self.quads.0, self.quads.1));
        check(self.quads.1 < 4000, format!("round shapes stay cheap: at most {} quads a frame", self.quads.1));
        let ([w, h], px) = self.last_ui;
        match self.sharp {
            Some(_) => check(px >= 1.0 && px.fract() == 0.0, format!("the HUD is drawn at the window's resolution: {w} x {h} UI px, each {px} screen px")),
            None => check(px == 1.0, format!("the HUD is drawn into the picture: {w} x {h} px")),
        }
        ok
    }

    fn focus(&self) -> [f32; 2] {
        self.pos
    }

    fn hud_scale(&self, window: [f32; 2], _picture_scale: f32) -> Option<f32> {
        self.sharp.map(|tall| if tall > 0.0 { (window[1] / tall).floor().max(1.0) } else { 1.0 })
    }

    fn ui(&mut self, ui: &mut Ui, _input: &UiInput) -> app::Ask {
        self.last_ui = (ui.size, ui.px);
        // something over a place in the world, which must stay there whatever the UI's px are
        let at = ui.over(self.pos, 30.0);
        let name = "DRIVER";
        ui.label(at[0] - (ui::width(name, 1.0) * 0.5).floor(), at[1] - 9.0, 1.0, ui::GOLD, name);
        ui.line([at[0], at[1]], ui.over(self.pos, 0.0), 1.0, ui::GOLD);
        self.hud(ui);
        self.quads = (ui.quads.len(), self.quads.1.max(ui.quads.len()));
        app::Ask::Nothing
    }

    fn stats(&self) -> String {
        format!("{:.0} px a second, {} moving things near", self.speed, self.near.len())
    }
}

fn make(args: &Args, assets: &Assets) -> Result<Setup, String> {
    let scene = Scene::city(assets, args.count.unwrap_or(2500), 7)?;
    let play = Hooks::new(args, &scene)?;
    Ok(Setup { play: Some(Box::new(play)), ..Setup::new(scene) })
}

fn main() {
    app::main("Hooks", &format!("{HELP}{}", app::OPTIONS), &|_| false, &make);
}
