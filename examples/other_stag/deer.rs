//! Articulated deer sprite stacks. Every contact is solved in the animal's
//! floor coordinates. The shoulder travels over the planted split hooves.
use super::{mix, Pack, Rig, P};

const DARK: u32 = 0x392136;
const UMBER: u32 = 0x783c34;
const CHESTNUT: u32 = 0xaa5231;
const COAT: u32 = 0xc36a3b;
const LIGHT: u32 = 0xe89951;
const CREAM: u32 = 0xf3c896;
const WHITE: u32 = 0xffebc6;

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn s(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn blip(f: f32, center: f32, width: f32) -> f32 {
    s(width, 0., (f - center).abs())
}
fn pt(a: P, b: P, t: f32) -> P {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}
fn radial(origin: P, d: P, yaw: f32, roll: f32, size: f32) -> P {
    let (a, b) = roll.sin_cos();
    let (u, v) = yaw.sin_cos();
    let [x, y, z] = d;
    let x1 = x * b + z * a;
    [
        origin[0] + size * (x1 * v - y * u),
        origin[1] + size * (x1 * u + y * v),
        origin[2] + size * (z * b - x * a),
    ]
}
/// Profiles run along the spine. Each knot gives x, centre height,
/// half-width and half-height. Surface markings use the same loft as the coat.
fn section(table: &[[f32; 4]], x: f32) -> P {
    let i = table
        .partition_point(|p| p[0] < x)
        .clamp(1, table.len() - 1);
    let [a, z, w, h] = table[i - 1];
    let [b, d, m, n] = table[i];
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    [lerp(z, d, t), lerp(w, m, t), lerp(h, n, t)]
}
const BACK: &[[f32; 4]] = &[
    [-18., 0., 4., 8.],
    [-14., -1., 12., 16.],
    [-6., -1., 18., 22.],
    [5., -4., 21., 28.],
    [16., -5., 22.5, 28.5],
    [32., -6., 23.5, 26.5],
    [46., -5., 23., 24.],
    [61., -4., 21., 22.5],
    [77., -1., 18.5, 21.5],
    [89., 2., 18., 21.],
    [102., 3., 21.5, 22.],
    [114., 1., 23., 25.],
    [125., 0., 21.8, 23.5],
    [133., 0., 18., 18.],
    [139., 1., 12., 12.],
    [141., 1., 6., 7.],
];
const HEAD: &[[f32; 4]] = &[
    [1., 4.5, 4., 3.],
    [6., 5., 6.6, 5.7],
    [12., 6.7, 7.5, 7.4],
    [19., 9., 10.1, 10.],
    [25., 12., 13.4, 13.4],
    [30., 14., 14.9, 15.8],
    [36., 15.4, 15.5, 16.9],
    [40., 15.6, 15., 16.],
    [45., 15.5, 13.8, 14.],
    [49., 15., 11., 11.5],
    [52., 15., 6.5, 7.2],
];
fn back(p: &mut Pack, adult: bool) {
    let name = if adult { "d_doe" } else { "d_fawn" };
    p.add(name, 1.52, |v| {
        let coat = if adult { 0xac5b3b } else { COAT };
        let spine = if adult { 0x924531 } else { 0xb6592d };
        // A darker saddle, copper flanks and cream ventral fur.
        for x in -18..=141 {
            let x = x as f32;
            let [z, w, h] = section(BACK, x);
            v.oval([x - 61., 0., z], [3.15, w, h], coat);
            v.oval(
                [x - 61., 0., z + 0.54 * h],
                [3.05, w * 0.73, h * 0.48],
                spine,
            );
            v.oval(
                [x - 61., 0., z - 0.44 * h],
                [3.05, w * 0.89, h * 0.55],
                if adult { 0x824035 } else { 0xa54b2b },
            );
            let p = s(-10., 22., x) * (1. - s(72., 111., x));
            if p > 0. {
                v.oval(
                    [x - 61., 0., z - 0.8 * h],
                    [3.25, w * (0.43 + p * 0.35), h * 0.235],
                    mix(UMBER, CREAM, p),
                );
            }
        }
        let skin = |x: f32, a: f32, k: f32| {
            let [z, w, h] = section(BACK, x);
            [x - 61., k * w * a.cos(), z + h * a.sin()]
        };
        for k in [-1., 1.] {
            for i in 0..68 {
                let x = -6. + (i * 53 % 139) as f32;
                let a = -0.52 + (i * 19 % 61) as f32 * 0.032;
                let col = match i % 5 {
                    0 => CHESTNUT,
                    1 => 0xe0914e,
                    _ => 0xcc743f,
                };
                let start = skin(x, a, k);
                let end = skin(x + 3.5, a - 0.072, k);
                v.tube(start, end, 1.18, 0.64, mix(coat, col, 0.72));
            }
            if adult {
                continue;
            }
            // Twin rows along the back, breaking up toward the flanks.
            for (row, angle) in [1.32, 0.89, 0.44, 0.055, -0.307].into_iter().enumerate() {
                for i in 0..12 {
                    let j = i * 47 + row * 113 + if k > 0. { 11 } else { 0 };
                    if (row >= 3 && j % 4 == 0) || (row == 4 && j % 3 != 0) {
                        continue;
                    }
                    let x = 2.
                        + i as f32 * 11.
                        + (row % 2) as f32 * 5.7
                        + ((j * 23) % 11) as f32 * 0.41;
                    let a = angle + ((j * 29) % 17) as f32 * 0.013 - 0.102;
                    let r = 1.65 + ((j * 37) % 13) as f32 * 0.117;
                    let [x, y, z] = skin(x, a, k);
                    v.oval(
                        [x, y * 0.957, z - 0.83 * a.sin()],
                        [r * 1.14, r * 0.93, r],
                        mix(WHITE, CREAM, 0.1 * (i % 4) as f32),
                    );
                }
            }
        }
    });
}
fn head(p: &mut Pack, name: &str, lid: f32, gold: bool) {
    p.add(name, 0.92, |v| {
        // A wedge-shaped muzzle, the cheeks full and the brow higher at the poll.
        for x in 2..=52 {
            let x = x as f32;
            let [z, w, h] = section(HEAD, x);
            v.oval([x, 0., z], [1.6, w, h], COAT);
            v.oval(
                [x, 0., z + 0.58 * h],
                [1.6, w * 0.74, h * 0.44],
                if x < 25. { 0xb6592e } else { 0xcd7133 },
            );
            if x < 45. {
                let throat = 1. - s(14., 42., x);
                v.oval(
                    [x, 0., z - h * 0.58],
                    [1.6, w * 0.89, h * 0.45],
                    mix(CREAM, WHITE, throat),
                );
            }
        }
        for k in [-1., 1.] {
            let d = |x: f32, y: f32, z: f32| [x, y * k, z];
            // Soft patches around the mouth and along the bridge.
            v.oval(d(8., 4.3, 4.3), [6.1, 3.8, 4.8], WHITE);
            v.tube(d(4., 5.7, 1.8), d(13.5, 7.8, 2.4), 0.94, 0.77, DARK);
            v.tube(d(13., 7.7, 2.4), d(15., 7.9, 3.7), 0.86, 0.54, UMBER);
            v.tube(d(8., 4.7, 10.), d(23., 10.2, 17.), 1.84, 3.3, 0x90412e);
            v.tube(d(12., 3.8, 13.), d(25., 7.2, 23.), 1.25, 2.38, LIGHT);
            v.tube(d(19., 9.2, 12.), d(38., 11., 22.), 2.55, 3.13, CHESTNUT);
            v.oval(d(35., 12.1, 11.3), [8.3, 3.4, 5.9], 0xcf753e);
            v.oval(d(28., 12.6, 16.5), [8.15, 3.56, 6.64], CREAM);
            v.tube(d(22., 9.9, 20.), d(31., 12., 24.), 1.65, 2.11, 0xf2b263);
            v.tube(d(31., 12., 24.), d(36., 12.5, 23.), 2., 1.33, LIGHT);
            v.oval(
                d(28.6, 14.1, 17.4),
                [7.06, 2.69, 5.73],
                if lid > 0.5 { CHESTNUT } else { 0x63302c },
            );
            if lid < 0.92 {
                let h = 1. - lid;
                v.oval(d(28.5, 15., 16.8), [5.66, 2.77, h * 4.8], 0x190f21);
                v.oval(d(27.4, 16., 17.), [4.17, 2.1, h * 4.25], 0x110e1b);
                v.oval(
                    d(26., 17.64, 16.9 + 1.36 * h),
                    [1.46, 0.96, 1.38 * h],
                    0xffffff,
                );
                v.oval(
                    d(30., 17.05, 15.7),
                    [0.98, 0.93, 0.91 * h],
                    if gold { 0xffee8e } else { 0xe59859 },
                );
                if gold {
                    v.tube(d(26., 17.1, 14.6), d(29., 17.3, 14.1), 0.78, 0.62, 0xffcf56);
                }
            }
            let lash = lerp(21.3, 15.5, lid);
            v.tube(
                d(21.9, 13.4, 14.3),
                d(26., 16.2, lash - 0.23),
                1.03,
                1.28,
                DARK,
            );
            v.tube(
                d(26., 16.2, lash - 0.23),
                d(32., 15.7, lash),
                1.24,
                1.04,
                DARK,
            );
            v.tube(
                d(32., 15.7, lash),
                d(36.5, 15.4, lash + 2.6),
                1.2,
                0.57,
                DARK,
            );
            v.tube(
                d(33., 15.4, lash - 1.),
                d(37., 15.3, lash + 0.6),
                1.06,
                0.55,
                DARK,
            );
            for (x, y, z) in [(12., 7., 6.), (9.4, 7.9, 5.5), (10.8, 7.1, 7.6)] {
                v.oval(d(x, y, z), [0.69, 0.79, 0.72], 0xa2664e);
            }
            for (x, y, z) in [
                (34., 12.8, 24.),
                (37., 14., 10.),
                (41., 14., 16.),
                (31., 10., 27.3),
                (19., 7., 16.5),
                (34., 14.8, 11.),
            ] {
                v.tube(d(x, y, z), d(x + 1.73, y, z + 1.), 1.07, 0.68, 0xf5b46a);
            }
        }
        v.tube([10., 0., 12.8], [17., 0., 17.9], 0.92, 1.77, 0xd87933);
        v.tube([16., 0., 16.8], [30., 0., 29.9], 1.2, 2.17, 0xe18842);
        v.tube([20., -0.7, 20.23], [26., 0.7, 26.67], 0.9, 1.12, 0xffcb76);
        v.oval([2.2, 0., 4.2], [4.2, 6.55, 4.25], 0x28192a);
        for k in [-1., 1.] {
            v.oval([1.5, k * 5.45, 4.5], [2., 1.38, 1.64], 0x100e21);
            v.oval(
                [0., k * 3., 7.2],
                [1.03, 1.1, 0.91],
                if gold { 0xf6c368 } else { 0xa17680 },
            );
        }
        for i in 0..7 {
            let y = (i - 3) as f32 * 2.15;
            v.tube(
                [27. + (i % 3) as f32, y, 26.3],
                [
                    36. + (i % 3) as f32 * 2.7,
                    y * 1.3,
                    34.4 - y.abs() * 0.34 + (i % 2) as f32 * 1.35,
                ],
                2.63,
                0.57,
                if i % 3 == 0 { LIGHT } else { 0xcd7133 },
            );
        }
    });
}

pub fn bake(p: &mut Pack) {
    back(p, false);
    back(p, true);
    head(p, "d_head", 0., false);
    head(p, "d_blink", 0.58, false);
    head(p, "d_lid", 1., false);
    head(p, "d_amber", 0., true);
    p.add("d_ear", 0.95, |v| {
        // Tapered pinna and recessed pink cup. Its open side is +Y.
        for z in 0..=35 {
            let z = z as f32;
            let u = z / 35.;
            let w = lerp(5., 9.5, s(0., 13., z)) * (1. - s(13., 38., z)).powf(0.61);
            let y = 4. * u * u;
            let x = 1.6 * (u * std::f32::consts::PI).sin();
            let d = lerp(4.5, 1.35, u);
            v.oval([x, y, z], [w, d, 1.71], if z > 29. { UMBER } else { COAT });
            let rim = (w - 1.42).max(0.75);
            v.oval([x, y + d * 0.47, z], [rim, d * 0.68, 1.67], CREAM);
            if (5.0..30.).contains(&z) {
                let mask = s(4., 12., z) * (1. - s(23., 31., z));
                v.oval(
                    [x, y + d, z],
                    [(w - 3.).max(0.5) * mask, d * 0.42, 1.65],
                    0x77383f,
                );
                v.oval(
                    [x - 0.45, y + d * 1.35, z],
                    [(w - 4.9).max(0.5) * mask, 0.82, 1.51],
                    0xc76c5f,
                );
            }
        }
        for i in -2..=2 {
            let x = i as f32;
            v.tube(
                [x * 1.1, 3., 0.],
                [x * 2.35, 5., 7. + (i % 2) as f32 * 2.75],
                2.65,
                0.68,
                WHITE,
            );
        }
    });
    p.add("d_flag", 1.24, |v| {
        v.tube([0., 0., 0.], [1., 0., 13.], 6.9, 8., WHITE);
        v.tube([1., 0., 13.], [-1., 0., 25.], 7.9, 1.4, WHITE);
        v.tube([3.5, 0., 0.], [4.5, 0., 12.], 5.4, 6.8, CHESTNUT);
        v.tube([4.5, 0., 12.], [0., 0., 25.], 6.6, 0.87, LIGHT);
    });
    p.add("d_neck", 1.3, |v| {
        // Collar segments nest. The pale throat is on the -X side.
        v.oval([0., 0., 0.], [16.4, 14.4, 20.5], CHESTNUT);
        v.oval([4.6, 0., 0.], [12.5, 13.4, 20.4], COAT);
        v.oval([12.2, 0., 0.], [5.3, 8.5, 18.3], 0xd97a3d);
        v.oval([-10.5, 0., 0.], [6.4, 10.6, 18.3], 0xe9b580);
        v.oval([-14.7, 0., 0.], [3.3, 7., 16.8], WHITE);
        for k in [-1., 1.] {
            v.tube([-12., k * 6., 8.], [-15., k * 7., -8.], 3.4, 0.8, CREAM);
            v.tube([12., k * 8., 8.], [15., k * 7., -4.], 2.1, 0.67, LIGHT);
        }
    });
    // The leg parts below run bottom to top along +Z. Positive X is the rear edge.
    p.add("d_fore", 1.32, |v| {
        v.tube([0., 0., 0.], [0., 0., 30.], 6.3, 12.1, CHESTNUT);
        v.oval([0., 0., 26.], [13.2, 9.3, 20.8], COAT);
        v.tube([-2., 0., 31.], [-2., 0., 12.], 9.2, 6.6, COAT);
        for k in [-1., 1.] {
            v.tube([-4., k * 7.8, 32.], [1., k * 6.2, 9.], 3., 1.4, 0xb75c31);
            v.tube([4., k * 7., 33.], [3., k * 5., 15.], 2.31, 1., LIGHT);
        }
    });
    p.add("d_thigh", 1.4, |v| {
        v.tube([0., 0., 0.], [0., 0., 27.], 8.4, 14.7, CHESTNUT);
        v.oval([1., 0., 23.], [17.7, 11.4, 21.6], COAT);
        v.oval([0., 0., 34.], [16., 10.4, 13.], 0xba633b);
        v.tube([-4., 0., 18.], [-4., 0., 3.], 8.8, 5.1, CHESTNUT);
        for k in [-1., 1.] {
            v.tube([3., k * 9., 32.], [3., k * 8., 11.], 3.4, 2., 0xd87b3e);
            v.tube([6., k * 7.9, 26.], [8., k * 5.8, 9.], 2.62, 1.6, LIGHT);
        }
    });
    for (name, len, w) in [("d_hock", 46., 8.2), ("d_carpus", 40., 5.8)] {
        p.add(name, 1.13, |v| {
            v.tube([0., 0., 0.], [0., 0., len], 4., w, CHESTNUT);
            v.oval([0., 0., 1.], [4.39, 4.08, 4.39], 0xae5731);
            v.tube([0., 0., 2.], [0., 0., len - 2.], 3.77, w, 0xbb6335);
            v.tube(
                [1.66, 0., 6.],
                [w * 0.54, 0., len - 4.],
                2.4,
                w * 0.53,
                0xe68c47,
            );
            v.tube(
                [-2.4, 0., 3.],
                [-w * 0.56, 0., len - 4.],
                1.9,
                w * 0.56,
                if len > 42. { CREAM } else { UMBER },
            );
        });
    }
    p.add("d_shank", 1.07, |v| {
        v.tube([0., 0., 1.], [0., 0., 38.], 2.76, 3.8, CHESTNUT);
        v.tube([0.87, 0., 2.], [1.3, 0., 34.], 2.38, 2.77, 0xe38b47);
        v.tube([1., 0., 33.], [1., 0., 39.], 2.6, 3.37, 0xc96b36);
        v.tube([-0.7, 0., 3.], [-0.8, 0., 24.], 2.8, 1.28, CREAM);
        v.oval([0., 0., 2.], [3.92, 3.72, 5.15], UMBER);
        v.oval([0., 0., 3.5], [3.75, 3.54, 4.8], CREAM);
    });
    p.add("d_hoof", 0.91, |v| {
        v.tube([0., 0., 0.], [-2., 0., -2.5], 3.58, 3.18, UMBER);
        v.oval([-2., 0., -3.57], [5.34, 3.9, 3.25], DARK);
        for k in [-1., 1.] {
            v.tube(
                [-2., k * 1.58, -3.3],
                [-6.3, k * 1.88, -4.95],
                2.18,
                1.89,
                0x443044,
            );
            v.tube(
                [-3.5, k * 2.75, -2.16],
                [-6.97, k * 2.38, -4.55],
                1.05,
                0.65,
                0x93625b,
            );
        }
    });
}

pub fn travel(f: f32) -> f32 {
    let x = (f - 302.).clamp(0., 160.);
    1.25 * if x < 24. {
        x * x / 48.
    } else if x > 136. {
        136. - (160. - x).powi(2) / 48.
    } else {
        x - 12.
    }
}
fn leg(r: &mut Rig, f: f32, mut root: P, rear: bool, near: bool, adult: bool) {
    let side = if near { 1. } else { -1. };
    let contacts: &[(f32, f32)] = match (rear, near) {
        (false, true) => &[(332., -24.), (395., -25.), (462., -22.)],
        (false, false) => &[(356., -25.), (418., -18.)],
        (true, true) => &[(321., -18.), (382., -27.), (436., -9.)],
        (true, false) => &[(345., -24.), (407., -22.), (458., 10.)],
    };
    let mut x = if adult {
        if rear {
            side * 16.
        } else {
            -side * 12.
        }
    } else {
        side * 14.
    };
    let (mut h, mut tilt) = (0., 0.);
    if !adult {
        for &(end, rel) in contacts {
            let begin = (end - if rear { 21. } else { 23. }).max(302.);
            if f < begin {
                break;
            }
            let u = ((f - begin) / (end - begin)).clamp(0., 1.);
            let target = rel - travel(end);
            let len = (x - target).abs();
            x = lerp(x, target, smooth(u));
            h = (u * std::f32::consts::PI).sin().max(0.) * (len / 50.).min(1.);
            tilt = h * (1. - s(0.3, 1., u));
        }
        x += travel(f);
    }
    let base = if rear { 116. } else { 0. };
    // The crossing follows the shallow diagonal of stage::fawn. Cancel
    // both components of the moving shoulder during every stance.
    let track = if adult { 0. } else { -0.17 * (x + 1.5) };
    let ankle = [
        base + x + 1.5 + 5. * tilt,
        side * (15.5 + h * 2.) + track,
        7. + h * 15.,
    ];
    root[1] += side * 12.5;
    let dx = ankle[0] - root[0];
    let thigh = [
        root[0]
            + if rear {
                -11. + dx * 0.39 - 6. * h
            } else {
                7. + dx * 0.28 - 7. * h
            },
        side * (14. + 2. * h),
        root[2] - if rear { 33. - 5. * h } else { 35. - 4. * h },
    ];
    let knee = [
        root[0]
            + if rear {
                12. + 0.74 * dx + 4. * h
            } else {
                dx * 0.63 - 15. * h
            },
        side * (15. + 1.2 * h),
        ankle[2] + if rear { 39. - 7. * h } else { 38. - 6. * h },
    ];
    r.put("d_hoof", ankle, -side * 0.07, 0., -0.93 * tilt, 1.);
    r.link("d_shank", ankle, knee, 38.);
    if rear {
        r.link("d_hock", knee, thigh, 46.);
        r.link("d_thigh", thigh, root, 38.);
    } else {
        r.link("d_carpus", knee, thigh, 40.);
        r.link("d_fore", thigh, root, 36.);
    }
}
/// Rest, turn toward the splash, step up and bend. Leave a small gap until
/// the actual touch frame so the first ring never outruns the muzzle.
struct Head {
    tip: P,
    down: f32,
    yaw: f32,
    roll: f32,
}
fn posture(f: f32, adult: bool) -> Head {
    if adult {
        let ear = s(245., 282., f) - s(405., 486., f);
        let watch = s(530., 640., f);
        return Head {
            tip: [
                -76. - 4. * watch,
                8. + 6. * ear,
                149. + 7. * ear - 7. * watch - 1.5 * (f * 0.048).sin(),
            ],
            yaw: -0.17 - 0.13 * ear,
            roll: 0.07 + 0.13 * ear - 0.13 * watch,
            down: 0.,
        };
    }
    let down = s(490., 574., f);
    let listen = s(207., 233., f) - s(263., 307., f);
    let walk = blip(f, 332., 17.)
        + blip(f, 356., 17.)
        + blip(f, 395., 17.)
        + blip(f, 418., 17.)
        + blip(f, 462., 17.);
    let lift = 6. * (1. - s(574., 588., f)) + 10. * s(788., 811., f);
    let lean = if down == 1. {
        0.
    } else {
        (std::f32::consts::PI * down).sin()
    };
    let tip = [
        lerp(-74. - 4. * walk, -108., down) - 26. * lean,
        (1. - down) * (6. + 9. * listen + 2. * (0.075 * f).sin()),
        lerp(148. + 7. * listen - 3. * walk - (0.053 * f).sin(), 0., down) + lift * down,
    ];
    Head {
        tip,
        down,
        yaw: -0.14 - 0.22 * listen + 0.085 * down,
        roll: lerp(0.07 + 0.06 * listen - 0.07 * walk, -0.705, down)
            + down * 0.009 * (0.1 * f).sin(),
    }
}
pub fn nose(f: f32) -> P {
    posture(f, false).tip
}
pub fn crown(f: f32) -> P {
    let a = posture(f, false);
    radial(a.tip, [36., 0., 30.], a.yaw, a.roll, 1.)
}
pub fn draw(r: &mut Rig, f: f32, adult: bool) {
    let head = posture(f, adult);
    let down = head.down;
    let bob = |x: f32| {
        if adult {
            0.
        } else {
            [332., 356., 395., 418., 462.]
                .iter()
                .map(|&hit| blip(x, hit + 2., 13.) * 2.35)
                .sum()
        }
    };
    let breath = (f * 0.065 + if adult { 0. } else { 2. }).sin();
    let sway = if adult {
        0.
    } else {
        1.95 * (f * 0.096).sin() * s(302., 340., f) * (1. - s(426., 465., f))
    };
    // Transfer weight onto the planted forelegs as the head descends.
    let front = [
        -18. * down,
        sway,
        119. - bob(f) - 19. * down - 0.85 * breath,
    ];
    let back = [
        116. - 17. * down,
        -sway,
        116. - bob(f + 11.) - 0.58 * breath - 3. * down,
    ];
    let roll = (front[2] - back[2]).atan2(back[0] - front[0]);
    let yaw = (back[1] - front[1]).atan2(back[0] - front[0]);
    let scale = (back[0] - front[0]) / 116.;
    r.put(
        if adult { "d_doe" } else { "d_fawn" },
        pt(front, back, 61. / 116.),
        yaw,
        0.,
        roll,
        scale,
    );
    let original = r.tint;
    for near in [false, true] {
        r.tint = if near {
            original
        } else {
            [
                original[0].saturating_sub(42),
                original[1].saturating_sub(38),
                original[2].saturating_sub(25),
            ]
        };
        leg(r, f, front, false, near, adult);
        leg(r, f, back, true, near, adult);
    }
    let flick = blip(f, 237., 16.) + blip(f, 506., 22.) + 0.5 * blip(f, 765., 19.);
    r.put(
        "d_flag",
        radial(back, [15., 0., 11.], yaw, roll, scale),
        0.,
        (f * 0.08).sin() * 0.16,
        2.38 - 0.93 * flick + 0.1 * (f * 0.06).sin(),
        1.,
    );
    let size = if adult { 1.07 } else { 1. };
    let local = |v: P| radial(head.tip, v, head.yaw, head.roll, size);
    let skull = local([42., 0., 14.]);
    let axis = (skull[0] - front[0]).atan2(skull[2] - front[2]);
    for i in 0..5 {
        let u = 0.1 + 0.20 * i as f32;
        let mut mid = pt(front, skull, u);
        mid[2] += down * 7. * (std::f32::consts::PI * u).sin();
        r.put("d_neck", mid, 0., 0., axis, 1.4 - 0.72 * u);
    }
    let times: &[f32] = if adult {
        &[183., 311., 540., 781.]
    } else {
        &[156., 251., 429., 512., 601., 760., 852.]
    };
    let lid = times.iter().map(|&t| blip(f, t, 5.)).fold(0., f32::max);
    let face = if lid > 0.75 {
        "d_lid"
    } else if lid > 0.18 {
        "d_blink"
    } else if !adult && f > 610. {
        "d_amber"
    } else {
        "d_head"
    };
    r.put(face, head.tip, head.yaw, 0., head.roll, size);
    let twitch = if adult {
        s(265., 281., f) - s(350., 428., f)
    } else {
        blip(f, 225., 10.) - blip(f, 241., 7.) + blip(f, 621., 14.) + blip(f, 835., 8.)
    };
    let quiver = (f * 0.078).sin() * 0.044;
    r.put(
        "d_ear",
        local([34., -8., 26.]),
        0.20 + head.yaw * 0.4,
        -0.52,
        -0.49 + down * 0.13 + quiver + 0.29 * twitch,
        0.94,
    );
    r.put(
        "d_ear",
        local([42., 8., 25.]),
        0.38 + head.yaw * 0.4,
        0.37,
        0.92 - 0.31 * down - quiver - (if adult { 0.56 } else { 0.23 }) * twitch,
        1.,
    );
}
