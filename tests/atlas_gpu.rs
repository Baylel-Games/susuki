//! cargo test --release --test atlas_gpu -- --ignored
//! Run the same scenes through the complete renderer with both atlas layouts.
use std::path::Path;
use susuki::{
    app,
    assets::{self, Assets, AtlasMode},
    render::Extras,
    scene::{Camera, Motion, Object, Options},
};

#[allow(dead_code)]
#[path = "../examples/stacks.rs"]
mod stacks;

const SIZE: (u32, u32) = (800, 480);

fn pictures(assets: &Assets) -> Vec<Vec<u8>> {
    let mut renderer = app::headless(assets, SIZE).unwrap();
    let mut frames = Vec::new();
    for name in ["mixed", "see-through"] {
        let mut scene = stacks::build(name, assets).unwrap().scene;
        let [x, y] = scene.focus;
        // A rigid shadow caster outside the shared runs and two animated
        // copies of one model inside the runs. All sit in the foreground.
        scene.objects.push(Object {
            def: assets.def("pine").unwrap(),
            pos: [x - 190., y + 168.],
            sway: Some(0.),
            ..Object::default()
        });
        for dx in [-55., 55.] {
            scene.objects.push(Object {
                def: assets.def("swordsman-run").unwrap(),
                pos: [x + dx, y + 175.],
                motion: Motion::Free,
                ..Object::default()
            });
        }
        for (angle, tilt, t, share, project) in [
            (0., app::default_tilt(), 0., false, false),
            (0.25, 30., 0.21, true, true),
            (-0.37, 62., 0.52, true, false),
        ] {
            let (squash, spacing) = app::tilted(tilt);
            let camera = Camera {
                center: scene.focus,
                angle,
                view: [SIZE.0 as f32, SIZE.1 as f32],
                squash,
                shake: [0.; 2],
            };
            scene.time = t;
            scene.day = Some(if share { 0.0 } else { 0.5 });
            scene.share_scenery = share;
            scene.share_moving = share;
            scene.project_shadows = project;
            let opts = Options { spacing, top_first: true };
            let mut extras = Extras::default();
            let (mut slices, mut solid, mut fx) = (Vec::new(), Vec::new(), Vec::new());
            scene.emit_with(assets, &camera, &opts, &mut slices, &mut extras);
            scene.emit_sprites_with(assets, &camera, &mut solid, &mut fx, &mut extras);
            assert_eq!(extras.shared_runs() > 0, share);
            assert_eq!(!extras.casters.is_empty(), project);
            assert!(!extras.see_through.is_empty());
            if name == "mixed" {
                assert!(extras.slabs.iter().any(|s| s.tilt[0] != 0. || s.tilt[1] != 0.));
            } else {
                assert!(!extras.sprites.is_empty());
            }
            renderer.set_extras(&extras);
            let globals = app::globals(assets, &scene, &camera, true, true);
            renderer.draw(&globals, &slices, &solid, &fx, None);
            let pixels = renderer.read_picture();
            assert_eq!(pixels.len(), (SIZE.0 * SIZE.1 * 4) as usize);
            assert!(pixels.chunks_exact(4).any(|p| p[..3] == [255, 190, 96]), "no lantern in {name}, tilt {tilt}");
            frames.push(pixels);
        }
    }
    frames
}

#[test]
#[ignore = "requires a GPU"]
fn compact_stacks_match_rgba_pixels_across_render_passes() {
    let packs = [Path::new("assets")];
    let reference = assets::load_packs_with(&packs, None, AtlasMode::Rgba).unwrap();
    let compact = assets::load_packs(&packs, None).unwrap();
    assert!(compact.atlas.len() < reference.atlas.len());
    let original = pictures(&reference);
    let packed = pictures(&compact);
    assert_eq!(original.len(), packed.len());
    for (frame, (a, b)) in original.iter().zip(&packed).enumerate() {
        let mut changes = a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate().filter(|(_, (l, r))| l != r);
        if let Some((at, (expected, actual))) = changes.next() {
            let (x, y) = (at % SIZE.0 as usize, at / SIZE.0 as usize);
            panic!("frame {frame}: {} changed pixels, first at ({x}, {y}): {expected:?} vs {actual:?}", 1 + changes.count());
        }
    }
}
