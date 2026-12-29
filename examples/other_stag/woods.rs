//! Tree and ground-cover sculptures in local XYZ. Every bole, bough and
//! leaf is part of the stack, including the hidden sides of the trees.
use super::{mix, Pack, Rng, Voxel, P};
use std::f32::consts::TAU;

const ROOT: P = [0.; 3];
const GOLDEN: f32 = 2.399963;
const MOSS: [u32; 4] = [0x193e42, 0x366351, 0x758749, 0xadb353];
const OAK: [u32; 4] = [0x112f40, 0x1c4c51, 0x29625c, 0x518068];
const BEECH: [u32; 4] = [0x1b3754, 0x26546a, 0x337479, 0x509491];
const AMBER: [u32; 4] = [0x532e37, 0x894637, 0xbf6335, 0xe29b49];

fn shift(p: P, a: f32, r: f32, h: f32) -> P {
    [p[0] + a.cos() * r, p[1] + a.sin() * r, p[2] + h]
}
fn between(a: P, b: P, t: f32) -> P {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

// Round groups with torn edges and little lit shelves at the top. Leave
// gaps between the groups so the sky shows through when the shot turns.
fn spray(v: &mut Voxel, g: &mut Rng, center: P, r: f32, pal: [u32; 4]) {
    v.oval(center, [0.84 * r, 0.78 * r, 0.46 * r], pal[0]);
    let offset = g.range(0., TAU);
    for i in 0..15 {
        let t = i as f32 / 15.;
        let a = offset + i as f32 * GOLDEN;
        let lobe = shift(
            center,
            a,
            r * (0.78 - 0.65 * t),
            r * (0.6 * t + g.range(-0.2, 0.05)),
        );
        let k = r * g.range(0.27, 0.55);
        let shade = (t * 2.7 + g.range(-0.22, 0.28)) as usize;
        v.oval(
            lobe,
            [k, k * g.range(0.7, 1.26), k * g.range(0.52, 0.78)],
            pal[shade],
        );
        for j in 0..7 {
            let u = j as f32 * GOLDEN + a;
            let tip = shift(lobe, u, k * g.range(0.7, 1.27), k * g.range(-0.2, 0.58));
            let sz = k * g.range(0.16, 0.42);
            let col = pal[(shade + usize::from(g.unit() < 0.45)).min(3)];
            v.oval(tip, [sz, sz * g.range(0.65, 1.45), sz * 0.66], col);
        }
    }
}

#[derive(Clone, Copy)]
struct Tree {
    // (x, y, height, radius) of successive trunk sections.
    spine: &'static [(f32, f32, f32, f32)],
    // (trunk node, azimuth, reach from tree center, height, spray radius).
    limbs: &'static [(usize, f32, f32, f32, f32)],
    bark: [u32; 3],
    leaves: [u32; 4],
    top: f32,
}

const OLD: Tree = Tree {
    spine: &[
        (0., 0., 22., 42.),
        (5., 6., 31., 41.),
        (-7., 9., 83., 36.),
        (-22., 2., 137., 34.),
        (-17., -11., 193., 31.),
        (13., -18., 248., 29.),
        (22., -18., 307., 24.),
        (5., -12., 359., 21.),
        (-28., 14., 427., 15.),
        (-11., 22., 480., 10.),
        (4., 12., 504., 4.),
    ],
    limbs: &[
        (3, 3.33, 169., 358., 44.),
        (4, 0.26, 144., 365., 50.),
        (5, 1.91, 146., 396., 45.),
        (5, 5.25, 172., 375., 44.),
        (6, 6.03, 157., 420., 47.),
        (6, 0.99, 130., 435., 47.),
        (7, 4.14, 155., 426., 48.),
        (7, 2.71, 139., 439., 55.),
        (8, 1.3, 96., 473., 53.),
        (8, 5.25, 93., 464., 53.),
        (8, 3.24, 102., 474., 48.),
        (9, 0.32, 54., 490., 45.),
    ],
    bark: [0x1d2536, 0x383748, 0x5b4a49],
    leaves: OAK,
    top: 51.,
};
const SILVER: Tree = Tree {
    spine: &[
        (0., 0., 15., 25.),
        (-4., -4., 45., 24.),
        (6., -9., 107., 22.),
        (12., -7., 163., 21.),
        (8., 3., 227., 18.),
        (-8., 8., 283., 16.),
        (-27., 7., 335., 13.),
        (-29., -6., 394., 10.),
        (-21., -16., 438., 4.),
    ],
    limbs: &[
        (3, 0.18, 89., 275., 29.),
        (3, 3.67, 92., 315., 31.),
        (4, 1.72, 94., 355., 37.),
        (5, 5.14, 96., 333., 36.),
        (5, 0.52, 80., 369., 39.),
        (6, 2.98, 112., 391., 32.),
        (6, 4.22, 77., 406., 37.),
        (7, 1.55, 49., 428., 33.),
        (7, 5.76, 43., 416., 34.),
    ],
    bark: [0x29354a, 0x475465, 0x68676a],
    leaves: BEECH,
    top: 39.,
};
const YOUNG: Tree = Tree {
    spine: &[
        (0., 0., 5., 8.),
        (3., 1., 33., 7.),
        (8., 4., 74., 6.),
        (3., 2., 111., 5.),
        (-10., -3., 154., 4.),
        (-6., -4., 199., 2.),
    ],
    limbs: &[
        (2, 0., 45., 122., 17.),
        (2, 2.74, 46., 136., 16.),
        (3, 4.88, 39., 155., 16.),
        (3, 1.23, 31., 163., 21.),
        (4, 3.72, 43., 178., 18.),
        (4, 0.23, 24., 192., 17.),
    ],
    bark: [0x293243, 0x42474a, 0x696052],
    leaves: [0x173844, 0x265951, 0x507850, 0x899f52],
    top: 22.,
};

fn roots(v: &mut Voxel, g: &mut Rng, r: f32, bark: [u32; 3]) {
    for i in 0..10 {
        let a = GOLDEN * i as f32;
        let s = r * g.range(0.3, 0.57);
        let top = shift(ROOT, a, r * 0.43, r * g.range(0.64, 1.63));
        let knee = shift(ROOT, a, r * 1.14, r * g.range(0.17, 0.45));
        let foot = shift(knee, a + g.range(-0.54, 0.54), r * 0.65, 2. - knee[2]);
        let toe = shift(foot, a + g.range(-0.8, 0.8), r * g.range(0.43, 1.64), -3.);
        let shade = mix(bark[0], bark[2], g.range(0.16, 0.64));
        v.tube(top, knee, s * 0.55, s, shade);
        v.tube(knee, foot, s, s * 0.6, shade);
        v.tube(foot, toe, s * 0.6, s * 0.08, shade);
        v.tube(
            foot,
            shift(foot, a + 1.23, s * 1.94, -4.),
            s * 0.34,
            s * 0.12,
            bark[0],
        );
        for j in 0..8 {
            let t = g.unit();
            let stone = shift(
                between(knee, foot, t),
                a + 1.57,
                s * g.range(-0.83, 0.83),
                s * (0.76 - 0.27 * t),
            );
            let size = s * g.range(0.2, 0.7);
            v.oval(stone, [size, size * 0.91, size * 0.66], MOSS[j % 3]);
        }
    }
}

fn tree(v: &mut Voxel, shape: Tree, seed: u32) {
    let mut g = Rng(seed);
    let Tree {
        spine,
        limbs,
        bark,
        leaves,
        top,
    } = shape;
    let pos = |n: usize| {
        let (x, y, z, _) = spine[n];
        [x, y, z]
    };
    let size = spine[1].3;
    // Keep ridges on a gently spiralling course along the entire trunk.
    for i in 1..spine.len() {
        let (a, b) = (pos(i - 1), pos(i));
        let (r, s) = (spine[i - 1].3, spine[i].3);
        v.tube(a, b, r, s, bark[1]);
        for k in 0..24 {
            let theta = k as f32 * TAU / 24. + i as f32 * 0.17;
            let edge = shift(a, theta, r * 0.93, 0.);
            let end = shift(b, theta + 0.17, s * 0.93, 0.);
            let mid = shift(
                between(edge, end, 0.44),
                theta + 1.57,
                r * g.range(-0.13, 0.13),
                0.,
            );
            let tone = mix(bark[1], bark[k % 2 * 2], g.range(0.35, 0.93));
            let w = g.range(0.095, 0.199);
            v.tube(edge, mid, r * w, r * w, tone);
            v.tube(mid, end, r * w, s * w, tone);
        }
        // Occasional knots with a dark core, and trails of climbing leaves.
        if i % 3 == 2 {
            let a0 = i as f32 * 1.34;
            let p = shift(between(a, b, 0.63), a0, r * 0.99, 0.);
            v.oval(p, [r * 0.34, r * 0.36, r * 0.58], bark[2]);
            v.oval(
                shift(p, a0, r * 0.17, 0.),
                [r * 0.25, r * 0.27, r * 0.42],
                bark[0],
            );
        }
        for k in 0..2 {
            if g.unit() < 0.37 {
                continue;
            }
            let theta = g.range(0., TAU) + k as f32 * 3.1;
            for j in 0..11 {
                let t = j as f32 * 0.093;
                let an = theta + t * 0.6 + (j % 2) as f32 * 0.27;
                let p = shift(between(a, b, t), an, (r + (s - r) * t) * 1.087, 0.);
                let w = g.range(0.13, 0.26) * s;
                v.oval(p, [w, w, w * 1.03], MOSS[j % 3]);
            }
        }
    }
    roots(v, &mut g, size, bark);
    let mut buds = vec![];
    let mut twigs = Rng(seed ^ 0x313591);
    // A few bare, storm-broken shoots and a hanging tuft of ivy. These
    // interrupt the silhouette well below the leaf line.
    for (i, a, rise) in [(2, 3.8, 0.63), (3, 0.18, 1.94), (4, 2.38, 1.43)] {
        let r = spine[i].3;
        let base = pos(i);
        let b = shift(base, a, r * 1.65, r * rise * 0.74);
        let c = shift(b, a + 0.46, r * 0.39, r * rise * 0.3);
        v.tube(base, b, r * 0.36, r * 0.22, bark[1]);
        v.tube(b, c, r * 0.24, r * 0.21, bark[1]);
        v.oval(c, [r * 0.21, r * 0.21, r * 0.13], bark[2]);
        if i == 3 {
            let end = shift(b, a - 0.42, r * 1.74, r * 0.27);
            let last = shift(end, a + 0.3, r * 0.74, r * 0.67);
            v.tube(b, end, r * 0.2, r * 0.16, bark[1]);
            v.tube(end, last, r * 0.16, r * 0.055, bark[1]);
            v.tube(
                end,
                shift(end, a - 0.53, r * 0.41, r * 0.64),
                r * 0.16,
                r * 0.03,
                bark[1],
            );
            for n in 0..4 {
                let mut p = between(b, end, 0.15 + n as f32 * 0.23);
                for k in 0..(5 + n * 2) {
                    let q = shift(p, k as f32 * 1.37, 0.13 * r, -0.23 * r);
                    v.tube(p, q, r * 0.08, r * 0.05, MOSS[0]);
                    let leaf = shift(q, k as f32 * 3.1, r * 0.16, 0.);
                    let tone = if twigs.unit() > 0.61 {
                        MOSS[2]
                    } else {
                        MOSS[1]
                    };
                    v.oval(leaf, [r * 0.19, r * 0.13, r * 0.17], tone);
                    p = q;
                }
            }
        }
    }
    for (i, &(node, az, reach, h, r)) in limbs.iter().enumerate() {
        let start = pos(node);
        let tip = shift(ROOT, az, reach, h);
        let mut elbow = shift(
            between(start, tip, 0.39),
            az + 1.57,
            reach * g.range(-0.1, 0.21),
            0.,
        );
        elbow[2] -= g.range(0.03, 0.16) * (h - start[2]);
        let fork = shift(
            between(elbow, tip, 0.55),
            az + 1.57,
            reach * g.range(-0.12, 0.12),
            0.,
        );
        let width = (spine[node].3 * 0.68).min(r * 0.45);
        v.tube(start, elbow, width, width * 0.83, bark[1]);
        v.tube(
            elbow,
            fork,
            width * 0.87,
            width * 0.51,
            mix(bark[1], bark[2], 0.27),
        );
        v.tube(fork, tip, width * 0.51, width * 0.2, bark[1]);
        let light = if i == 2 || i == 8 { AMBER } else { leaves };
        buds.push((tip, r, light));
        // Secondary twigs fork laterally, away from each bough's main axis.
        let side = if i % 2 == 0 { 1. } else { -1. };
        let leaf = shift(fork, az + side * 1.23, r * 1.26, r * 0.64);
        let spur = shift(between(fork, leaf, 0.55), az, r * 0.21, -r * 0.19);
        v.tube(fork, spur, width * 0.41, width * 0.23, bark[1]);
        v.tube(spur, leaf, width * 0.26, width * 0.09, bark[1]);
        if leaf[2] > h - 0.5 * r {
            spray(v, &mut twigs, leaf, r * 0.46, leaves);
        }
        if i % 2 == 0 {
            let twig = shift(elbow, az + 1.23, width * 2.9, width * 1.34);
            v.tube(elbow, twig, width * 0.37, width * 0.15, bark[1]);
            v.tube(
                twig,
                shift(twig, az + 0.2, width * 1.35, width * 1.92),
                width * 0.18,
                width * 0.064,
                bark[2],
            );
        }
        for j in 0..3 {
            let sign = if j % 2 == 0 { 1. } else { -1. };
            let at = if j == 0 { elbow } else { fork };
            let mut end = shift(
                tip,
                az + sign * g.range(1.38, 2.84),
                r * g.range(0.66, 1.51),
                g.range(-0.36, 0.55) * r,
            );
            if j == 0 {
                end = between(start, end, 0.73);
                end[2] = h - r * 0.36;
            }
            let crook = shift(
                between(at, end, 0.53),
                az,
                r * g.range(-0.4, 0.19),
                -0.17 * r,
            );
            v.tube(at, crook, width * 0.48, width * 0.28, bark[1]);
            v.tube(crook, end, width * 0.31, width * 0.094, bark[2]);
            buds.push((
                end,
                r * g.range(0.52, 0.83),
                if j == 2 { light } else { leaves },
            ));
        }
    }
    for (p, r, pal) in buds {
        spray(v, &mut g, p, r, pal);
    }
    spray(v, &mut g, pos(spine.len() - 1), top, leaves);
}

// Separate crown piece for near-field branches crossing the camera's path.
fn canopy(v: &mut Voxel) {
    let mut g = Rng(55339);
    let pivot = [0., 0., 6.];
    for i in 0..15 {
        let a = i as f32 * GOLDEN;
        let mut p = shift(pivot, a, g.range(0.69, 1.) * 56., g.range(12., 34.));
        p[1] *= 0.63;
        let elbow = shift(between(pivot, p, 0.61), a + 1.57, 6., -5.);
        v.tube(pivot, elbow, 4.7, 3.8, OLD.bark[1]);
        v.tube(elbow, p, 3.8, 1.8, OLD.bark[2]);
        let size = g.range(17., 29.);
        let pal = match i {
            2 | 8 | 9 => AMBER,
            1 | 6 | 11 => BEECH,
            _ => OAK,
        };
        spray(v, &mut g, p, size, pal);
    }
    spray(v, &mut g, [0., 7., 37.], 34., OAK);
}

fn bush(v: &mut Voxel) {
    let mut g = Rng(79103);
    for i in 0..22 {
        let a = i as f32 * GOLDEN;
        let r = g.range(10., 41.);
        let p = shift(ROOT, a, r, 49. - r * 0.85 + g.range(-5., 5.));
        v.tube(ROOT, p, 3., 1.16, 0x353639);
        let width = g.range(10., 19.);
        let pal = if i % 3 == 0 {
            [0x1d3c3e, 0x26554a, 0x467248, 0x72954e]
        } else {
            OAK
        };
        spray(v, &mut g, p, width, pal);
        if i % 4 == 0 {
            for _ in 0..6 {
                let b = shift(p, a + g.range(-0.49, 0.49), width * 1.04, g.range(1., 9.));
                v.tube(p, b, 1.54, 1.11, 0x3c5a35);
                v.oval(b, [2.1, 2.1, 2.3], 0xba5034);
            }
        }
    }
}

// Ferns carry paired, tapered pinnae along each curved spine.
fn fern(v: &mut Voxel) {
    let mut g = Rng(52399);
    for i in 0..13 {
        let u = i as f32 / 13.;
        let a = i as f32 * GOLDEN;
        let r = (50. - u * 21.) * g.range(0.84, 1.08);
        let end = 7. + u * 33.;
        let rise = 67. + u * 7.;
        let point = |t: f32| {
            shift(
                ROOT,
                a,
                r * t.powf(1.48),
                2. * t * (1. - t) * rise + t * t * end,
            )
        };
        let color = mix(0x103e3f, 0x669442, 0.68 * u + g.range(0., 0.31));
        let axis = mix(color, 0xd7b75b, 0.48);
        for j in 1..=13 {
            let t = j as f32 / 13.;
            let p = point(t);
            v.tube(
                point(t - 1. / 13.),
                p,
                1.75 - t * 0.68,
                1.71 - t * 0.68,
                axis,
            );
            if j < 3 {
                continue;
            }
            for side in [-1., 1.] {
                let tilt = side * g.range(0.81, 1.24);
                let len = (1.33 + 8.8 * (t * 3.13).sin()) * g.range(0.85, 1.1);
                let q = shift(p, a + tilt, len, len * (0.54 - t * 0.86));
                let shade = if side > 0. {
                    color
                } else {
                    mix(color, 0x94b75b, 0.23)
                };
                v.tube(p, q, len * 0.092 + 0.83, 0.65, shade);
            }
        }
    }
    for i in 0..3 {
        let a = i as f32 * GOLDEN;
        let mut last = shift(ROOT, a, 7., 45. + g.range(-5., 3.));
        v.tube(ROOT, last, 1.72, 1.26, 0x729543);
        let middle = shift(last, a, 4., 0.);
        for j in 0..14 {
            let s = j as f32 * 0.42;
            let p = shift(middle, a, -s.cos() * 4., s.sin() * 4.);
            v.tube(last, p, 1.34, 1.21, 0x9cad52);
            last = p;
        }
    }
}

fn blades(v: &mut Voxel, seed: u32, height: f32) {
    let mut g = Rng(seed);
    for i in 0..29 {
        let a = i as f32 * GOLDEN;
        let root = shift(ROOT, a, g.range(0., 6.), 0.);
        let h = height * g.range(0.52, 1.07);
        let reach = g.range(4., 15.) * (1.35 - h / height * 0.61);
        let knee = shift(root, a, reach * 0.26, h * 0.59);
        let point = shift(root, a, reach, h);
        let col = mix(0x1d4b44, 0x91a34c, g.range(0., 0.84));
        v.tube(root, knee, 1.36, 1.07, col);
        v.tube(knee, point, 1.11, 0.45, mix(col, 0xcac069, 0.22));
        if height > 23. && i % 5 == 0 {
            let tip = shift(point, a, 1.5, 5.);
            v.tube(point, tip, 1.57, 1.43, 0x976031);
            v.oval(tip, [1.34, 1.32, 1.54], 0xd4a74e);
        }
    }
}

fn flowers(v: &mut Voxel) {
    blades(v, 4446, 10.);
    let mut g = Rng(56813);
    for i in 0..7 {
        let a = i as f32 * GOLDEN;
        let p = shift(ROOT, a, g.range(6., 15.), g.range(13., 24.));
        v.tube(shift(ROOT, a, 4., 0.), p, 1.11, 0.84, 0x6a8c41);
        let stem = between(ROOT, p, 0.46);
        for dir in [-1., 1.] {
            let q = shift(stem, a + 1.33 * dir, 7., 5.);
            v.tube(stem, q, 1.61, 0.96, 0x80a445);
        }
        let color = if i % 3 == 0 { 0xfb8a2c } else { 0xffeaae };
        for n in 0..5 {
            let q = shift(p, n as f32 * TAU / 5. + a, 2.11, g.range(-0.81, 1.14));
            v.oval(q, [1.69, 1.65, 1.28], color);
        }
        v.oval(shift(p, 0., 0., 1.02), [1.64, 1.65, 1.21], 0xffb239);
    }
}

pub fn bake(p: &mut Pack) {
    p.add("oak", 5., |v| tree(v, OLD, 16893));
    p.add("beech", 4.4, |v| tree(v, SILVER, 18301));
    p.add("sapling", 2.65, |v| tree(v, YOUNG, 81285));
    p.add("canopy", 3.1, canopy);
    p.add("bush", 2.4, bush);
    p.add("fern", 1.5, fern);
    p.add("reed", 1.2, |v| blades(v, 2314, 32.));
    p.add("grass", 1.2, |v| blades(v, 62313, 16.9));
    p.add("flowers", 0.84, flowers);
}
