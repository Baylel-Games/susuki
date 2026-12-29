//! The Other Stag. Run from the repository root with --bench --video out/stag.mkv --wav out/stag.wav.
mod bake;
mod deer;
mod forest;
mod grove;
mod pond;
mod squirrels;
mod stage;
mod woods;
use bake::{Pack, Voxel};
use stage::{Camera, Rig};
type P = [f32; 3];
const ART: &str = "examples/other_stag/art";
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0., 1.) * 256.) as u32;
    let rb = 0xff00ff;
    let g = 0xff00;
    ((((a & rb) * (256 - t) + (b & rb) * t) >> 8) & rb)
        | ((((a & g) * (256 - t) + (b & g) * t) >> 8) & g)
}
use susuki::{
    app::{self, Args, Keys, Play, Setup},
    assets::Assets,
    cinematic::{End, Sequence, Shot},
    scene::Scene,
};
const SCORE: &[u8; 900 * 735 * 4] = include_bytes!("pool.pcm");
const CUES: &[(u16, &str)] = &[
    (21, "scurry"),
    (86, "chase"),
    (147, "fall"),
    (177, "knock"),
    (192, "bounce"),
    (218, "splash"),
    (279, "listen"),
    (332, "step-1"),
    (356, "step-2"),
    (395, "snap"),
    (418, "mud"),
    (462, "step-5"),
    (490, "sniff"),
    (574, "hold"),
    (588, "touch"),
    (601, "gold-left"),
    (616, "gold-right"),
    (785, "crown"),
    (825, "droplet"),
];
// Sample the 40-cell mark from tools/make-logo.js at half size. The
// lower-case wordmark uses the same Susuki font as docs/logo.svg.
fn logo() -> Vec<(f32, f32, [u8; 4])> {
    let png = include_bytes!("../../docs/logo.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgb).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type),
        (512, 512, png::ColorType::Rgb)
    );
    let mut mark = Vec::new();
    for y in 0..20 {
        for x in 0..20 {
            let at = ((66 + y * 20) * 512 + 66 + x * 20) * 3;
            if rgb[at..at + 3] != rgb[..3] {
                mark.push((x as f32, y as f32, [rgb[at], rgb[at + 1], rgb[at + 2], 242]));
            }
        }
    }
    mark
}
struct Film {
    logo: Vec<(f32, f32, [u8; 4])>,
    seq: Option<Sequence>,
    width: f32,
    peak: usize,
    start: usize,
    bench: bool,
    start_audio: bool,
    seen: Vec<&'static str>,
    frames: usize,
}
fn ease(f: f32, a: f32, b: f32) -> f32 {
    let t = ((f - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
struct Rng(u32);
impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.unit())
    }
}
impl Film {
    fn camera_path(&self) -> Camera {
        Camera::path(self.frame_index(), self.width)
    }

    fn frame_index(&self) -> f32 {
        // Susuki's bench steps the clock before drawing, while recording the preceding interval.
        self.seq.as_ref().map_or(899., |s| {
            let t = s.time() * 60.;
            if self.bench {
                (t.round() - 1.).clamp(0., 899.)
            } else {
                t.min(899.)
            }
        })
    }
}
impl Play for Film {
    fn sequence(&mut self) -> Option<&mut Sequence> {
        self.seq.as_mut()
    }
    fn direct(&self, _: &Scene, assets: &Assets, shot: &mut Shot) {
        let cam = self.camera_path();
        shot.camera.center = cam.centre();
        shot.camera.angle = cam.yaw;
        shot.camera.tilt = cam.tilt;
        for o in stage::cast(assets, cam, self.frame_index()) {
            shot.spawn(o).shadow = false;
        }
    }
    fn finish_sequence(&mut self, _: End, scene: &mut Scene, assets: &Assets) {
        self.seq = None;
        scene.objects = stage::cast(assets, self.camera_path(), 899.);
    }
    fn cue(&mut self, name: &str, _: &mut Scene) {
        if let Some(&(_, key)) = CUES.iter().find(|k| k.1 == name) {
            self.seen.push(key)
        }
    }
    fn ui(&mut self, ui: &mut susuki::ui::Ui, _: &susuki::ui::UiInput) -> app::Ask {
        let x = ui.size[0] - 70.;
        let y = ui.size[1] - 31.;
        for &(dx, dy, _) in &self.logo {
            ui.rect(x + dx + 1., y + dy + 1., 1., 1., [8, 12, 24, 164]);
        }
        for &(dx, dy, color) in &self.logo {
            ui.rect(x + dx, y + dy, 1., 1., color);
        }
        ui.label(x + 22., y + 6., 1., [244, 246, 250, 242], "susuki");
        app::Ask::Nothing
    }
    fn has_sound(&self) -> bool {
        true
    }
    fn sound(&mut self, _: &Scene, sound: &mut susuki::sound::Sound, _: f32) {
        // Desktop playback doesn't have a start screen to unlock audio.
        if self.start_audio {
            sound.open();
            if let Some(seq) = &mut self.seq {
                seq.pause(false)
            }
            self.start_audio = false;
        }
    }
    fn frame(&mut self, frame: &mut app::Frame) {
        let c = self.camera_path();
        let f = self.frame_index();
        let g = &mut frame.globals;
        g.ground = [
            pond::bounce(f)[0],
            c.zoom,
            stage::SURFACE * c.rise() * c.zoom,
            f,
        ];
        let at = stage::fawn(f);
        g.ground2 = [at[0], at[1], c.at[0], c.at[1]];
        g.light[2] = 0.;
        g.light[3] = 0.;
        g.wind[3] = f / 60.;
        g.wind[2] = 0.22;
        self.peak = self.peak.max(frame.instances.len());
        self.frames += 1;
    }
    fn focus(&self) -> [f32; 2] {
        self.camera_path().centre()
    }
    fn camera(&self) -> Option<([f32; 2], f32)> {
        Some((self.focus(), self.camera_path().yaw))
    }
    fn tilt(&self) -> Option<f32> {
        Some(self.camera_path().tilt)
    }
    fn update(&mut self, _: &mut Scene, _: &Assets, _: &Keys, _: f32, _: f32) {}
    fn auto(&mut self, _: &mut Scene, _: &Assets, _: f32, _: f32) {}
    fn done(&self) -> bool {
        self.seq.is_none()
    }
    fn report(&self, _: bool) -> bool {
        let expected = CUES
            .iter()
            .filter(|(k, _)| {
                (*k as usize) > self.start && (*k as usize) <= self.start + self.frames
            })
            .map(|k| k.1);
        println!(
            "Peak {} ordinary native slices, plus tilted or tinted stacks",
            self.peak
        );
        let ok = self.peak > 0 && expected.eq(self.seen.iter().copied()) && self.frames > 0;
        println!(
            "{} The Other Stag - {} frames, {} cues. First frame {}",
            if ok { "PASS" } else { "FAIL" },
            self.frames,
            self.seen.len(),
            self.start
        );
        ok
    }
}
fn make(args: &Args, _: &Assets) -> Result<Setup, String> {
    let start = args
        .scene
        .as_deref()
        .unwrap_or("0")
        .parse::<usize>()
        .ok()
        .filter(|n| *n < 900)
        .ok_or("use --scene 0..899 to start at a frame")?;
    let mut seq = Sequence::new(15.).with_score(SCORE);
    seq.policy.hud = true;
    for &(k, name) in CUES {
        seq = seq.cue(k as f64 / 60., name)
    }
    if start != 0 {
        seq.seek(start as f64 / 60.)
    }
    let start_audio = !cfg!(target_arch = "wasm32") && !args.bench && !args.hidden && !args.mute;
    seq.pause(start_audio);
    let film = Film {
        logo: logo(),
        start_audio,
        bench: args.bench,
        seq: Some(seq),
        width: if args.size_given {
            args.size.0 as f32
        } else {
            642.
        },
        peak: 0,
        start,
        frames: 0,
        seen: Vec::new(),
    };
    Ok(Setup {
        play: Some(Box::new(film)),
        size: Some((642, 362)),
        lighting: Some(include_str!("light.wgsl").to_owned()),
        keep_in: false,
        ..Setup::new(Scene::new(vec![], [2400., 1000.], None, Default::default()))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rail_tracks_the_fall_and_reflection() {
        let assets = susuki::assets::load(std::path::Path::new(ART), None).unwrap();
        let mut rig = Rig::new(&assets, Camera::path(147., 642.));
        rig.base([0., 0., 220.], 0., 1., false);
        let release = squirrels::draw(&mut rig, 147.);
        assert_eq!(rig.world(release), pond::bounce(147.));
        for n in 0..900 {
            let f = n as f32;
            let c = Camera::path(f, 642.);
            if (147..=218).contains(&n) {
                let [x, y] = c.project(pond::bounce(f));
                assert!(x.abs() < 302. && y.abs() < 164., "missed acorn at {n}");
            }
            if n >= 588 {
                let [x, y, z] = deer::nose(f);
                let a = c.project([297. + x, y, z]);
                let b = c.project([297. + x, y, -z]);
                assert_eq!(a[0], b[0]);
                assert!(a[1] <= b[1] && a[1].abs() < 150. && b[1].abs() < 150.);
            }
            for o in stage::cast(&assets, c, f) {
                assert!(
                    o.scale.is_finite() && o.scale > 0. && o.alt.is_finite(),
                    "invalid stack {} at frame {n}",
                    o.def
                );
            }
        }
    }
    #[test]
    fn framing_and_timing() {
        assert_eq!(SCORE.len(), 15 * 44100 * 4);
        assert!(CUES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for n in 0..900 {
            let c = Camera::path(n as f32, 642.);
            assert!(c.zoom > 0. && c.tilt >= 15. && c.tilt < 48.);
        }
        assert_eq!(deer::nose(588.), [-108., 0., 0.]);
        assert_eq!(deer::travel(462.), 170.);
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--bake-art") {
        bake::all(ART);
        return;
    }
    app::main_in(
        ART,
        "The Other Stag",
        &format!("--scene N   start at frame N (0..899)\n--bake-art  rebuild sprite sheets from the Rust models\n{}", app::OPTIONS),
        &|_| false,
        &make,
    );
}
