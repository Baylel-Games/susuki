//! Grounded forest dressing. Culling only affects submission, never the seed.
use super::{stage::Camera, Rig, Rng, P};
use std::f32::consts::TAU;

fn plant(r: &mut Rig, span: f32, kind: &str, p: P, angle: f32, size: f32, reflection: bool) {
    let (rad, h) = match kind {
        "oak" => (237., 553.),
        "beech" => (163., 480.),
        "sapling" => (78., 228.),
        "canopy" => (97., 69.),
        "bush" => (71., 62.),
        "fern" => (58., 58.),
        "reed" => (23., 44.),
        "rock" => (31., 24.),
        _ => (25., 28.),
    };
    let [x, y] = r.camera.project(p);
    let extent = (rad * size + 6.) * r.camera.zoom;
    let rise = h * size * r.camera.rise() * r.camera.zoom;
    let w = span * r.camera.zoom;
    let pad = w * 0.287 + extent * r.camera.tilt.to_radians().sin() + 4.;
    if x.abs() > w * 0.5 + extent || y > pad + rise || y < -pad - if reflection { rise } else { 0. }
    {
        return;
    }
    r.base([0.; 3], 0., 1., reflection);
    let depth = ((-p[1] - 100.) / 740.).clamp(0., 1.);
    r.tint = [(255. - depth * 116.) as u8, (255. - depth * 53.) as u8, 255];
    r.put(kind, p, angle, 0., 0., size);
}
fn water(x: f32, y: f32) -> bool {
    ((x - 132. + 0.35 * y) / 102.).powi(2) + (y / 340.).powi(2) < 1.17
}
pub fn place(r: &mut Rig, f: f32) {
    let span = Camera::path(f, 1.).zoom.recip();
    let mut random = Rng(900573);
    // Hero tree is anchored to the branch. Its crown clears the chase.
    plant(r, span, "oak", [-738., -93., -1.], 3.72, 1.29, false);
    for &(x, y, id, a, s, reflection) in &[
        (-801., -83., "beech", 0.9, 1.39, false),
        (-379., -221., "beech", 4.2, 0.94, false),
        (-123., -172., "oak", 2.4, 1.14, true),
        (18., -258., "beech", 5.5, 1.21, true),
        (442., -252., "beech", 3.9, 1.09, true),
        (696., -207., "oak", 0.6, 1.17, false),
        (753., 2., "beech", 4.27, 1.03, false),
        (890., -6., "oak", 1.82, 1., false),
    ] {
        plant(r, span, id, [x, y, 0.], a, s, reflection);
    }
    // Stagger the back rows. Openings between trunks reveal the next ridge.
    for row in 0..8 {
        let d = 340. + row as f32 * 151.;
        for i in -10..=10 {
            let x = (i as f32 + (row % 2) as f32 * 0.52) * 148. + random.range(-45., 45.);
            let y = -d + random.range(-49., 41.);
            let choice = random.unit();
            let id = if choice < 0.24 {
                "oak"
            } else if choice < 0.80 {
                "beech"
            } else {
                "sapling"
            };
            let s = random.range(0.7, 1.41);
            plant(r, span, id, [x, y, -3.], random.range(0., TAU), s, false);
        }
    }
    // Wood edge, with broad drifts of lower foliage preserving a clear
    // opening down the middle towards the far shore.
    for i in 0..150 {
        let x = random.range(-912., 1071.);
        let y = random.range(-651., -226.);
        let id = if i % 5 == 1 {
            "sapling"
        } else if i % 7 == 3 {
            "rock"
        } else {
            "bush"
        };
        let s = random.range(0.68, 1.57);
        if !water(x, y) {
            plant(r, span, id, [x, y, -1.], random.range(0., TAU), s, false);
        }
    }
    // Thickets on both sides of the shallow deer path. Grouped instead
    // of evenly scattered, so the ground has alternating bare and lush patches.
    for i in 0..116 {
        let x = random.range(-702., 875.);
        let y = random.range(-260., 258.);
        if water(x, y) || (y > 0. && x > -173. && x < 300.) {
            continue;
        }
        for j in 0..7 {
            let a = random.range(0., TAU);
            let d = random.range(2., 61.);
            let (x, y) = (x + a.cos() * d, y + a.sin() * d);
            if water(x, y) || (x > -166. && y > -80. && x < 298.) {
                continue;
            }
            let path = x > 213. && x < 707. && y > -166. && y < 72.;
            let id = match j {
                0 if !path => "bush",
                1 if !path => "fern",
                2 if !path => "rock",
                3 if i % 3 == 0 => "flowers",
                _ => "grass",
            };
            let s = random.range(0.52, 1.21) * if path { 0.52 } else { 1. };
            plant(r, span, id, [x, y, -0.8], a, s, false);
        }
    }
    // Waterline stones, rushes and isolated flowers. The near side stays
    // open throughout the low orbit around the reflected crown.
    for i in 0..61 {
        let y = -330. + i as f32 * 4.68 + random.range(-6., 6.);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let bank = 132. - 0.35 * y + side * 102. * (1. - (y / 340.).powi(2)).max(0.).sqrt();
        let id = match i % 9 {
            0 | 1 | 5 => "rock",
            2 => "fern",
            3 => "flowers",
            6 => "grass",
            _ => "reed",
        };
        let s = random.range(0.43, 1.27);
        let x = bank
            + side
                * if id == "rock" {
                    6.
                } else {
                    random.range(4., 26.)
                };
        plant(
            r,
            span,
            id,
            [x, y, -2.],
            random.range(0., TAU),
            s,
            matches!(id, "rock" | "reed"),
        );
    }
    for (x, y, z, s) in [
        (-731., 5., 392., 1.4),
        (-485., -95., 451., 1.54),
        (-337., -149., 391., 1.15),
        (-41., -127., 385., 1.21),
        (782., -68., 234., 1.49),
    ] {
        plant(
            r,
            span,
            "canopy",
            [x, y, z],
            random.range(0., TAU),
            s,
            false,
        );
    }
    r.base([0.; 3], 0., 1., false);
}
