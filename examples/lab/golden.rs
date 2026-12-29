//! A complete day in sixteen seconds. The lights, weather and shadows belong to the level.
use super::*;
use susuki::scene::{Light, LightingPreset};

struct Golden {
    focus: [f32; 2],
    presets: Track<LightingPreset>,
    day: f32,
    elapsed: f32,
    cycling: bool,
    seen: [bool; 3],
}

impl Golden {
    fn step(&mut self, scene: &mut Scene) {
        self.elapsed = scene.time;
        self.cycling = scene.day_secs > 0.0;
        self.day = scene.day.unwrap_or(0.5).rem_euclid(1.0);
        scene.lighting = self.presets.sample(self.day);
        for (visited, at) in self.seen.iter_mut().zip([0.5, 0.72, 0.96]) {
            *visited |= (self.day - at).abs() < 0.01;
        }
    }
}

impl Play for Golden {
    fn update(&mut self, scene: &mut Scene, _: &Assets, _: &Keys, _: f32, _: f32) {
        self.step(scene);
    }

    fn auto(&mut self, scene: &mut Scene, _: &Assets, _: f32, _: f32) {
        self.step(scene);
    }

    fn done(&self) -> bool {
        self.elapsed >= 16.0
    }

    fn report(&self, cut: bool) -> bool {
        if cut || !self.cycling {
            return true;
        }
        let all = self.seen.iter().all(|visited| *visited);
        println!(
            "{}  visited noon, golden hour and night",
            if all { "PASS" } else { "FAIL" }
        );
        all
    }

    fn focus(&self) -> [f32; 2] {
        self.focus
    }

    fn ui(&mut self, ui: &mut Ui, _: &UiInput) -> Ask {
        let (phase, colour) = match self.day {
            t if !(0.20..0.86).contains(&t) => ("NIGHT", [148, 183, 255, 255]),
            t if t < 0.38 => ("DAWN", [255, 177, 152, 255]),
            t if t < 0.62 => ("DAYLIGHT", ui::WHITE),
            t if t < 0.76 => ("GOLDEN HOUR", ui::GOLD),
            _ => ("DUSK", [214, 168, 229, 255]),
        };
        let minutes = (self.day * 1440.0) as u32;
        let time = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        ui.rect(9.0, 9.0, 133.0, 21.0, ui::INK);
        ui.disc(19.0, 19.0, 4.0, colour);
        ui.text(29.0, 16.0, 1.0, colour, phase);
        ui.text(106.0, 16.0, 1.0, ui::WHITE, &time);
        Ask::Nothing
    }
}

pub fn build(assets: &Assets) -> Result<Setup, String> {
    let mut scene = Level::load(Path::new("levels/tiles.json"))?.scene(assets)?;
    // Keep the gate in frame and the path clear enough to see the colour of the shadows.
    scene.focus[1] -= 40.0;
    scene.objects.retain(|o| assets.defs[o.def].id != "gunship");
    scene.objects.push(Object {
        def: find(assets, "lamplighter-idle")?,
        pos: [472.0, 337.0],
        ..Object::default()
    });
    scene.lights.push(Light {
        pos: [465.0, 337.0],
        radius: 72.0,
        colour: [1.0, 0.79, 0.47],
        strength: 0.95,
    });
    scene.regrid();
    scene.day = Some(0.5);
    scene.day_secs = 16.0;
    scene.project_shadows = true;
    scene.shadow_edge = 1.0;
    let night = LightingPreset {
        ambient: 0.90,
        shadow_tint: [0.46, 0.52, 0.75],
        ..LightingPreset::default()
    };
    let presets = Track::new(night)
        .at(0.20, night, Ease::Hold)
        .at(0.38, LightingPreset::NEUTRAL, Ease::Smooth)
        .at(0.62, LightingPreset::NEUTRAL, Ease::Hold)
        .at(0.72, LightingPreset::GOLDEN_HOUR, Ease::Smooth)
        .at(0.86, night, Ease::Smooth);
    let play = Golden {
        focus: scene.focus,
        presets,
        day: 0.5,
        elapsed: 0.0,
        cycling: true,
        seen: [false; 3],
    };
    Ok(Setup {
        play: Some(Box::new(play)),
        size: Some((560, 315)),
        ..Setup::new(scene)
    })
}
