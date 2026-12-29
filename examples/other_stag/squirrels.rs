//! Two red squirrels built from voxel volumes. Each skeletal transform is live.
//! The contact frames are also the claw transients in the stereo track.
use super::{mix, Pack, Rig, P};
use std::f32::consts::{PI, TAU};

const CHESTNUT: u32 = 0xb34a25;
const COPPER: u32 = 0xd86428;
const LIGHT: u32 = 0xf38b35;
const IVORY: u32 = 0xffe6bf;
const MAROON: u32 = 0x61313a;

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn tween(a: P, b: P, t: f32) -> P {
    std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}
fn offset(a: P, d: P) -> P {
    [a[0] + d[0], a[1] + d[1], a[2] + d[2]]
}
fn rotate([x, y, z]: P, yaw: f32, pitch: f32, roll: f32) -> P {
    let (a, b) = roll.sin_cos();
    let (x, z) = (x * b + z * a, z * b - x * a);
    let (a, b) = pitch.sin_cos();
    let (y, z) = (y * b + z * a, z * b - y * a);
    let (a, b) = yaw.sin_cos();
    [x * b - y * a, x * a + y * b, z]
}

// Anchor, radius. The widening crescent curls almost back into the shoulders.
const BRUSH: [[f32; 4]; 12] = [
    [-12., 0., 4., 7.],
    [-27., -1., 5., 12.],
    [-44., -2., 11., 17.],
    [-57., -3., 24., 21.],
    [-62., -4., 41., 23.],
    [-59., -3., 57., 24.],
    [-51., -1., 70., 24.],
    [-37., 2., 77., 22.],
    [-21., 4., 79., 19.],
    [-9., 5., 74., 14.],
    [-1., 6., 66., 9.],
    [4., 5., 51., 0.75],
];
fn tuft(t: f32) -> [f32; 4] {
    let n = BRUSH.len() - 1;
    let i = (t as usize).min(n - 1);
    let u = (t - i as f32).clamp(0., 1.);
    std::array::from_fn(|j| {
        let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(n)].map(|id| BRUSH[id][j]);
        b + (c - b) * u * u * (3. - 2. * u)
            + 0.5 * u * (1. - u) * ((1. - u) * (c - a) - u * (d - b))
    })
}
fn strand(t: f32, theta: f32, depth: f32) -> P {
    let [x, y, z, r] = tuft(t);
    let [ax, _, az, _] = tuft(t - 0.1);
    let [bx, _, bz, _] = tuft(t + 0.1);
    let (dx, dz) = (bx - ax, bz - az);
    let (sn, cs) = theta.sin_cos();
    let k = cs * (r + depth) / dx.hypot(dz).max(0.01);
    [x - dz * k, y + (r + depth) * sn, z + dx * k]
}

pub fn bake(p: &mut Pack) {
    for (name, older) in [("sq_brush", true), ("sq_russet", false)] {
        p.add(name, 1.52, |v| {
            let base = if older { 0x92311f } else { 0x702637 };
            let bright = if older { 0xfa8f35 } else { 0xc25328 };
            // Fill the volume before laying in overlapping, tapered locks of hair.
            for i in 0..33 {
                let [x, y, z, r] = tuft(i as f32 / 3.);
                let [u, w, k, s] = tuft((i + 1) as f32 / 3.);
                v.tube(
                    [x, y, z],
                    [u, w, k],
                    r,
                    s,
                    mix(base, bright, 0.65 * i as f32 / 33.),
                );
            }
            for band in 0..15 {
                for strand_no in 0..22 {
                    let phase = (band * 13 + strand_no * 37) as f32;
                    let jitter = (phase * 0.8157).sin();
                    let t = 0.25 + band as f32 * 0.66 + jitter * 0.26;
                    let a =
                        TAU * (strand_no as f32 + 0.52 * jitter + 0.41 * (band % 2) as f32) / 22.;
                    let root = strand(t, a, -2.8);
                    let middle = strand(t + 0.55, a + jitter * 0.066, -0.5);
                    let end = strand(
                        t + 1.23 + jitter * 0.32,
                        a + jitter * 0.14,
                        2.84 + 3.07 * (phase * 1.14).cos(),
                    );
                    let k = (0.02 + t * 0.071 + a.cos() * 0.18 + 0.17 * jitter).clamp(0., 1.);
                    let col = mix(base, bright, k);
                    let coat = if t < 3. {
                        mix(0x782d2d, col, 0.64)
                    } else {
                        col
                    };
                    let size = (tuft(t)[3] * 0.22).clamp(1.7, 4.7);
                    v.tube(root, middle, size, size * 0.66, coat);
                    v.tube(middle, end, size * 0.67, 0.78, coat);
                    if (band + 2 * strand_no) % 6 == 0 {
                        v.tube(middle, end, 1.24, 0.8, mix(coat, 0xffbf5c, 0.50));
                    }
                }
            }
        });
    }
    p.add("sq_torso", 1.33, |v| {
        v.oval([2., 0., 4.], [28., 20., 24.5], 0xbe5024);
        v.oval([22., 0., 7.], [30., 19., 21.5], COPPER);
        v.oval([42., 0., 7.], [21., 17., 19.5], COPPER);
        v.tube([43., 0., 11.], [58., 0., 18.], 17., 13.5, 0xd66a31);
        v.oval([28., 0., -4.], [27., 15.6, 12.9], 0xf4c383);
        v.oval([39., 0., -3.], [20., 15., 12.6], IVORY);
        v.tube([42., 0., -4.], [60., 0., 10.], 10.9, 11.3, IVORY);
        for side in [-1., 1.] {
            let d = |x: f32, y: f32, z: f32| [x, y * side, z];
            v.tube(d(36., 12., 16.), d(19., 11., 22.), 3.8, 1.9, 0xdc6324);
            v.tube(d(20., 8., 25.), d(4., 8., 26.), 2.7, 1.1, 0xe57129);
            v.tube(d(32., 10., -3.), d(51., 12., 4.), 4.3, 6.2, 0xffd69a);
            v.tube(d(9., 10., 23.), d(-6., 11., 19.), 3., 1., 0xef7e2c);
            v.tube(d(42., 12., 18.), d(21., 14., 21.), 2.9, 1., 0xf18a32);
            v.tube(d(30., 16., 12.), d(14., 17., 12.), 2.8, 1., 0xc55623);
            v.tube(d(33., 15., 14.), d(24., 18., 12.), 1.8, 1., 0xe97c2d);
            v.tube(d(51., 9., 8.), d(45., 13., 2.), 4., 1., IVORY);
            v.tube(d(50., 9., 9.), d(32., 17., 7.), 2.5, 1.2, 0xeb883c);
        }
    });
    for (name, shut) in [("sq_head", false), ("sq_blink", true)] {
        p.add(name, 0.86, |v| {
            v.oval([-3., 0., 1.], [22., 18.5, 19.5], COPPER);
            v.oval([3., 0., 0.], [17., 17., 16.8], 0xe7772d);
            v.tube([5., 0., 2.], [23., 0., -5.], 14., 6.2, 0xe77a36);
            v.oval([6., 0., -9.], [17., 14., 9.4], 0xe9a869);
            v.oval([13., 0., -10.], [13., 11.4, 6.45], IVORY);
            v.tube([23., 0., -11.], [14., 0., -12.4], 2.65, 4.5, 0x522737);
            for side in [-1., 1.] {
                let d = |x: f32, y: f32, z: f32| [x, side * y, z];
                // Sideburns, throat, full cheeks and pale muzzle.
                v.oval(d(-2., 8., -6.), [14., 10., 9.4], 0xdf7130);
                v.tube(d(2., 11., -8.), d(-16., 16., -11.), 6., 0.85, 0xf6984c);
                v.tube(d(-2., 15., -3.), d(-16., 16., -8.), 4.1, 0.7, CHESTNUT);
                v.tube(d(4., 15., -5.), d(-10., 18., -7.), 2., 0.7, 0xf6a24f);
                v.tube(d(15., 6., -9.), d(-6., 12., -13.), 7.1, 4., IVORY);
                v.tube(d(21., 3.8, -6.8), d(11., 9.5, -9.5), 5.45, 6.8, IVORY);
                v.tube(d(17., 8., -3.7), d(5., 15.5, -8.), 3.8, 2.4, 0xffdf9e);
                v.tube(d(22., 6., -11.), d(15., 12., -12.), 0.86, 0.81, MAROON);
                v.tube(d(5., 13., 11.), d(-11., 14., 9.), 2.5, 1., 0xf7a046);
                v.tube(d(4., 14., 10.), d(15., 11., 5.), 2.3, 1.2, 0xffb95a);
                v.tube(d(-2., 14., 3.), d(-12., 18., -1.), 3., 1.2, 0xbb5427);
                if shut {
                    v.tube(d(2., 17., 1.), d(8., 16., -0.5), 1.25, 1.82, 0x321727);
                    v.tube(d(8., 16., -0.5), d(14., 13., 1.), 1.82, 1., 0x321727);
                } else {
                    v.oval(d(7.7, 15.2, 1.7), [8.3, 4.7, 7.8], 0xffc364);
                    v.oval(d(7.8, 15.9, 2.15), [7.25, 4.95, 6.95], 0x592126);
                    v.oval(d(8.3, 16.3, 2.1), [6.1, 5.25, 6.2], 0x1f1423);
                    v.oval(d(9., 17., 2.25), [5.5, 4.9, 5.55], 0x0d1020);
                    v.oval(d(10., 21.55, 4.6), [1.8, 1.5, 1.72], 0xffffff);
                    v.oval(d(6.5, 21., -0.6), [1.05, 1., 0.96], 0xffba70);
                }
                for k in 0..3 {
                    let j = k as f32;
                    let p = d(17.5 + 1.6 * j, 10.7 - 0.7 * j, -9.4 + 1.2 * j);
                    v.oval(p, [0.84, 0.79, 0.83], MAROON);
                    v.tube(
                        p,
                        d(24. + 4. * j, 29. - 1.9 * j, -12.5 + 4.1 * j),
                        0.72,
                        0.57,
                        0xeab577,
                    );
                }
            }
            v.oval([26., 0., -4.3], [3.75, 5.15, 3.54], 0x2a1726);
            v.oval([27.1, 0., -1.6], [1.6, 2.3, 1.1], 0xb87062);
        });
    }
    for (name, q) in [("sq_ear_l", 1.), ("sq_ear_r", -1.)] {
        p.add(name, 0.94, |v| {
            let d = |x: f32, y: f32, z: f32| [x, y * q, z];
            v.oval(d(-2., 0., 7.5), [7.6, 5.7, 11.5], 0xcc5b26);
            v.tube(d(-2., 0., 9.), d(-4., -0.9, 22.5), 6.4, 2., 0xd8632c);
            v.tube(d(-5., 0., 12.), d(-9., 0., 30.), 3.85, 0.66, 0xa54228);
            v.tube(d(-3., 0., 16.), d(-3., 1., 27.), 2.94, 0.68, 0xb64c2e);
            v.tube(d(2., 0., 10.), d(0., 1., 22.6), 3.7, 1., 0xf69746);
            v.tube(d(0., 4.6, 5.), d(-3., 3., 18.), 4., 1.9, 0x792833);
            v.tube(d(-0.2, 6.9, 4.), d(-1.3, 5.9, 13.), 2.5, 0.85, 0xec946b);
            v.tube(d(2., 4.7, 0.), d(5., 6., 5.), 2.5, 0.95, LIGHT);
        });
    }
    p.add("sq_hip", 1.32, |v| {
        v.oval([0., 0., 0.], [23., 13., 19.5], CHESTNUT);
        v.oval([-4., 0., 2.], [19., 14., 16.9], 0xcc5928);
        v.tube([-12., 0., 11.], [8., 0., 11.], 8., 5.2, 0xd86527);
        for side in [-1., 1.] {
            v.tube(
                [4., 11.5 * side, 7.],
                [-13., 11.2 * side, 4.],
                3.7,
                1.35,
                0xe36e2a,
            );
            v.tube(
                [2., 11. * side, 10.],
                [-7., 12. * side, 8.],
                2.1,
                1.1,
                LIGHT,
            );
            v.tube(
                [4., 10. * side, -7.],
                [-8., 11.9 * side, -4.],
                3.1,
                0.85,
                0xb24823,
            );
        }
    });
    p.add("sq_fore", 1.13, |v| {
        v.tube([0., 0., 0.], [0., 0., 18.], 6.1, 4.7, 0xb44928);
        v.tube([1.2, 0., 2.], [1.9, 0., 14.], 5.5, 3.9, COPPER);
    });
    p.add("sq_shin", 1.07, |v| {
        v.tube([0., 0., 0.], [0., 0., 18.], 4.7, 3.25, 0xaa4324);
        v.tube([1., 0., 1.], [1., 0., 16.], 4.35, 2.87, 0xe36c2e);
    });
    p.add("sq_digits", 0.9, |v| {
        v.oval([-8., 0., 3.7], [7.4, 4.8, 3.5], CHESTNUT);
        for i in -1..=1 {
            let a = i as f32;
            v.tube(
                [-6., 2.7 * a, 3.6],
                [-1.2 - a.abs(), 3.6 * a, 2.55],
                2.15,
                1.58,
                LIGHT,
            );
            v.tube(
                [-1.2 - a.abs(), 3.6 * a, 2.55],
                [1.4 - a.abs(), 4.1 * a, 0.36],
                1.2,
                0.75,
                0x462030,
            );
        }
    });
}

fn run(f: f32, lead: bool) -> f32 {
    let (a, b, dx, start) = if lead {
        (14., 72., 231., -325.)
    } else {
        (79., 138., 244., -541.)
    };
    let t = ((f - a) / (b - a)).clamp(0., 1.);
    let p = if t < 0.14 {
        t * t / 0.28
    } else if t > 0.86 {
        0.86 - (1. - t).powi(2) / 0.28
    } else {
        t - 0.07
    };
    start + dx * p / 0.86
}
const FRONT_A: [f32; 4] = [21., 37., 50., 63.];
const FRONT_B: [f32; 4] = [86., 97., 111., 128.];
const REAR_A: [f32; 4] = [25., 41., 53., 66.];
const REAR_B: [f32; 4] = [89., 102., 115., 132.];

/// Contact targets are world-space. The mass moves above each planted foot.
fn paw(f: f32, lead: bool, front: bool, q: f32, s: f32) -> P {
    let keys = match (lead, front) {
        (true, true) => FRONT_A,
        (true, false) => REAR_A,
        (false, true) => FRONT_B,
        (false, false) => REAR_B,
    };
    let dx = if q > 0. { 0. } else { 6. };
    let y = q * s * (if front { 12. } else { 14.9 });
    let rest = if front {
        if lead {
            43.
        } else {
            55.
        }
    } else {
        13.
    };
    let step = if front { 65. } else { 20. };
    let t = f - if q > 0. { 0. } else { 1.4 };
    let mut last = [run(0., lead) + (rest + dx) * s, y, 0.];
    let mut end = keys[0] - 10.;
    for (i, key) in keys.into_iter().enumerate() {
        let x = if i == 3 {
            run(159., lead) + s * (rest + dx)
        } else {
            run(key, lead) + s * (step + dx)
        };
        let next = [x, y, 0.];
        if t < end {
            return last;
        }
        if t < key {
            let u = ((t - end) / (key - end)).clamp(0., 1.);
            let lift = (PI * u).sin() * s;
            let p = tween(last, next, ease(if front { 0.18 } else { 0.34 }, 0.96, u));
            return offset(
                p,
                [
                    -lift * if front { 4. } else { 20. },
                    q * lift * 1.6,
                    lift * if front { 15. } else { 14. },
                ],
            );
        }
        last = next;
        end = key + 3.6;
    }
    last
}
// Overlapping tapered segments let a leg extend without inflating the wrist.
fn segment(r: &mut Rig, name: &'static str, a: P, b: P, s: f32) {
    let d = (b[0] - a[0])
        .hypot(b[1] - a[1])
        .hypot(b[2] - a[2])
        .max(0.001);
    let coverage = (18. * s / d).clamp(0.37, 1.42);
    let n = if coverage < 0.6 {
        3
    } else if coverage < 0.84 {
        2
    } else {
        1
    };
    for i in 0..n {
        let t = if n == 1 {
            0.5
        } else {
            i as f32 / (n - 1) as f32
        };
        let start = (1. - coverage) * t;
        r.link(name, tween(a, b, start), tween(a, b, start + coverage), 18.);
    }
}
fn limb(r: &mut Rig, joint: P, toe: P, front: bool, q: f32, s: f32, reach: f32) {
    let yaw = if front {
        0.07 * q - 0.2 * reach * q
    } else {
        0.17 * q
    };
    let roll = reach * 0.68 + 0.38 * ease(3., 16., toe[2]);
    let palm = offset(toe, rotate([-9. * s, 0., 4.1 * s], yaw, 0., roll));
    let dx = palm[0] - joint[0];
    let dz = palm[2] - joint[2];
    let distance = dx.hypot(dz).max(0.001);
    let len = if front { 17.2 } else { 16.9 };
    let bend = ((s * len).powi(2) - (distance * 0.5).powi(2))
        .max(0.)
        .sqrt()
        .min(11. * s);
    let elbow = offset(
        tween(joint, palm, 0.5),
        [
            bend * dz / distance,
            q * (2.7 + 4.6 * reach) * s,
            -bend * dx / distance,
        ],
    );
    segment(r, "sq_fore", joint, elbow, s);
    segment(r, "sq_shin", elbow, palm, s);
    r.put("sq_digits", toe, yaw, 0., roll, s);
}
fn animal(r: &mut Rig, f: f32, lead: bool) -> P {
    let front = if lead { FRONT_A } else { FRONT_B };
    let rear = if lead { REAR_A } else { REAR_B };
    let s = if lead { 1. } else { 0.9 };
    let x = run(f, lead);
    let mut jump = 0.;
    let mut tip = 0.;
    for i in 0..4 {
        let pre = if i == 0 {
            front[0] - 9.
        } else {
            rear[i - 1] + 0.8
        };
        let u = ((f - pre) / (front[i] - pre)).clamp(0., 1.);
        let wave = 4. * u * (1. - u);
        jump += wave * (if i == 0 { 5. } else { 12. });
        tip += wave * (u - 0.45) * 0.46;
        jump -= 3. * (1. - ease(0., 4., (f - rear[i]).abs()));
    }
    let lean = if lead {
        0.28 * ease(67., 83., f) + 0.72 * ease(95., 142., f) + 0.21 * ease(147., 155., f)
            - 0.34 * ease(155., 181., f)
    } else {
        0.15 * ease(140., 156., f)
    };
    let reach = if lead { ease(72., 118., f) } else { 0. };
    let z = (27.5 + jump + 3.1 * lean + 0.75 * (f * 0.112 + s * 38.).sin()) * s;
    let base = [x, 0., z];
    let lift = (run(f + 6., lead) - run(f - 4., lead)) / 46.;
    let wave = (0.116 * f + s * 63.).sin() * 0.055 + 0.032 * (f * 0.24).sin();
    let sweep = -0.335 * lift + wave + lean * 0.15 - if lead { 0. } else { 0.069 };
    let flag = 0.1 * (f * 0.071 + s * 12.).sin() + 0.065 * (f * 0.29).sin() + 0.08 * lean;
    r.put(
        if lead { "sq_brush" } else { "sq_russet" },
        offset(base, [1. * s, 0., 3.7 * s]),
        -flag * 0.42,
        flag,
        sweep,
        s * (1. - 0.1 * lift),
    );
    let body_roll = 0.39 * lean + tip;
    let body_yaw = 0.033 * (f * 0.147).sin() + 0.034 * lean;
    let posture = |local: P| offset(base, rotate(local.map(|v| v * s), body_yaw, 0., body_roll));
    r.put("sq_torso", base, body_yaw, 0., body_roll, s);
    let look = if lead {
        0.11
    } else {
        -0.05 + 0.16 * ease(36., 57., f) - 0.07 * ease(69., 88., f)
    } + 0.32 * ease(139., 164., f);
    let head = posture([61. + 4.2 * lean, 0., 18. + 6.2 * lean]);
    let yaw = if lead {
        0.15 * (1. - ease(3., 23., f)) + 0.12 * ease(67., 91., f) - 0.15 * ease(96., 129., f)
    } else {
        0.18 + 0.1 * (0.1 * f).sin() - 0.15 * lift
    };
    let roll = body_roll + look + 0.27 * lean + 0.047 * (f * 0.129).sin() - 0.48 * tip;
    let tilt = 0.075 * (f * 0.093 + s * 18.).sin();
    let face = |p: P| offset(head, rotate(p.map(|v| v * s), yaw, tilt, roll));
    let blink = if lead {
        (f - 88.).abs().min((f - 155.).abs())
    } else {
        (f - 39.).abs().min((f - 173.).abs())
    };
    r.put(
        if blink < 1.6 { "sq_blink" } else { "sq_head" },
        head,
        yaw,
        tilt,
        roll,
        s,
    );
    let grip = tween(face([27., 0., -19.]), [-7., 0., -2.], ease(104., 138., f));
    let nut = tween(grip, [0., 0., -16.], ease(138., 147., f));
    for q in [-1., 1.] {
        let ear = f - 116. - q * 3.;
        let twitch = 0.087 * (f * 0.205 + q * 2.).sin() - 0.32 * (1. - ease(0., 6., ear.abs()));
        let atan = roll - 0.1 - 0.34 * lift + twitch - 0.17 * q;
        r.put(
            if q > 0. { "sq_ear_l" } else { "sq_ear_r" },
            face([-8., q * 9., 12.]),
            yaw + 0.31 * q,
            tilt + q * (0.25 + twitch),
            atan,
            s,
        );
        let hind = paw(f, lead, false, q, s);
        let hip = offset(
            base,
            [(hind[0] - x - 10. * s) * 0.16, q * 11.8 * s, -1.7 * s],
        );
        r.put(
            "sq_hip",
            hip,
            q * 0.05,
            0.,
            tip + (hind[0] - x - 10. * s) * 0.007,
            s,
        );
        limb(
            r,
            offset(hip, [7. * s, q * 2. * s, -3. * s]),
            hind,
            false,
            q,
            s,
            0.,
        );
        let extra = ease(145., 155., f) * (1. - ease(157., 190., f));
        let end = offset(
            nut,
            [
                if q > 0. { -6. - 8. * extra } else { 1. + extra },
                q * (6.9 + extra * 3.),
                0.5 - 9. * extra,
            ],
        );
        let toe = tween(paw(f, lead, true, q, s), end, reach);
        limb(r, posture([40., q * 15.3, 3.]), toe, true, q, s, reach);
    }
    nut
}

pub fn draw(r: &mut Rig, f: f32) -> P {
    animal(r, f, false);
    animal(r, f, true)
}
