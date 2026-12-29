//! The falling acorn and its echo under the pool.
use super::{deer, ease, lerp, Rig, Rng, P};
use std::f32::consts::{PI, TAU};

pub fn bounce(f: f32) -> P {
    for (a, b, x, y, z, w, h) in [
        (147., 177., 0., 20., 204., 60., 39.),
        (177., 192., 20., 48., 60., 47., 14.),
        (192., 218., 48., 100., 47., 1., 18.),
    ] {
        if f <= b {
            let t = ((f - a) / (b - a)).clamp(0., 1.);
            let depth = if a == 147. {
                -54. * t
            } else if b == 218. {
                -54. * (1. - t)
            } else {
                -54.
            };
            return [lerp(x, y, t), depth, lerp(z, w, t) + 4. * t * (1. - t) * h];
        }
    }
    let d = f - 218.;
    let t = ease(f, 218., 584.);
    [
        100. + 81. * t - 31. * ease(f, 588., 705.),
        -4. * (PI * t).sin(),
        1. + 4.5 * ease(d, 0., 30.) - 5. * (-d * 0.058).exp() * (0.29 * d).sin()
            + 0.75 * (0.064 * d).sin(),
    ]
}
fn crown(r: &mut Rig, f: f32) {
    let [a, b, z] = deer::crown(f);
    // Growth delay, span, thickness and control points from the brow.
    type Branch = (f32, f32, f32, &'static [(f32, f32)]);
    let branches: &[Branch] = &[
        (
            0.,
            112.,
            3.8,
            &[
                (5., -4.),
                (14., 6.),
                (28., 10.),
                (45., 11.),
                (59., 17.),
                (72., 28.),
                (82., 42.),
                (85., 58.),
            ],
        ),
        (
            43.,
            66.,
            2.8,
            &[(25., 9.), (33., 21.), (33., 36.), (41., 49.), (54., 55.)],
        ),
        (
            57.,
            48.,
            1.95,
            &[(33., 25.), (25., 34.), (24., 46.), (29., 56.)],
        ),
        (
            66.,
            64.,
            2.25,
            &[(52., 14.), (54., 27.), (61., 39.), (62., 51.), (60., 62.)],
        ),
        (
            72.,
            60.,
            2.15,
            &[(62., 19.), (75., 21.), (91., 17.), (99., 10.)],
        ),
        (
            95.,
            61.,
            1.8,
            &[(78., 37.), (93., 38.), (103., 45.), (108., 52.)],
        ),
        (104., 58., 1.75, &[(83., 47.), (78., 55.), (79., 66.)]),
        (89., 46., 1.55, &[(57., 33.), (49., 37.), (45., 44.)]),
        (42., 47., 1.65, &[(42., 11.), (49., 7.), (55., 0.)]),
    ];

    for side in [-1., 1.] {
        let d = f - if side < 0. { 601. } else { 616. };
        if d < 0. {
            continue;
        }
        let pt = |(u, v): (f32, f32)| {
            let w = side * u;
            // The near brow curves forward from the forehead, clear of the ear.
            let brow = if side > 0. {
                (1. - ease(u, 12., 55.)) * 11.
            } else {
                0.
            };
            [
                297. + a + 0.63 * w - 0.09 * v - 0.76 * brow,
                b + 0.78 * w + 0.07 * v + 0.65 * brow,
                -z - v * 0.94 + 0.44 * brow,
            ]
        };
        for &(start, span, thick, pts) in branches {
            let progress = ((d - start) / span).clamp(0., 1.) * (pts.len() - 1) as f32;
            for (i, pair) in pts.windows(2).enumerate() {
                let t = (progress - i as f32).clamp(0., 1.);
                if t <= 0. {
                    break;
                }
                let u = i as f32 / (pts.len() - 1) as f32;
                let radius = thick * (1. - u * 0.85);
                let name = if radius > 2.4 {
                    "beam"
                } else if radius > 1.45 {
                    "tine"
                } else if radius > 0.84 {
                    "twig"
                } else {
                    "thread"
                };
                let p = pt(pair[0]);
                let q = pt(pair[1]);
                let end = std::array::from_fn(|j| lerp(p[j], q[j], t));
                r.link(name, p, end, 12.);
                if t < 1. || i + 2 == pts.len() {
                    let size = if t < 1. {
                        1.65
                    } else {
                        0.78 + 0.28 * (f * 0.14 + start).cos()
                    };
                    r.put("ember", end, 0., 0., 0., size);
                }
            }
        }
        if d < 28. {
            // A glint just ahead of the brow marks each of the two chimes.
            let mut glint = pt((7., -4.));
            glint[0] -= 4.;
            glint[1] += 9.;
            glint[2] += 8.;
            r.put("ember", glint, 0., 0., 0., 1.97 * (1. - ease(d, 3., 28.)));
        }
        let mut g = Rng(if side > 0. { 40588 } else { 54321 });
        for i in 0..103 {
            let s = g.range(5., 114.);
            let h = g.range(-18., 76.);
            let life = (g.unit() + d * 0.009).fract();
            let size = (PI * life).sin().powi(3) * ease(d, s * 0.71, s * 0.71 + 34.);
            if size > 0.17 {
                let p = pt((s + 4. * (life * PI + i as f32).sin(), h - life * 20.));
                r.put("ember", p, 0., 0., 0., size * 0.78)
            }
        }
    }
}
pub fn place(r: &mut Rig, f: f32, grip: P) {
    r.base([0.; 3], 0., 1., f >= 178.);
    let nut = if f < 147. { grip } else { bounce(f) };
    let angle = if f < 147. {
        -0.44
    } else if f < 218. {
        -0.44 + (f - 147.) * 0.112
    } else {
        1.229 + 0.11 * ((f - 218.) * 0.078).sin()
    };
    r.put("acorn", nut, 0., 0.19, angle, 1.);
    r.mirror = false;
    let mut g = Rng(89457);
    for (hit, x, z, scale) in [
        (177., 20., 51., 0.42),
        (192., 48., 38., 0.31),
        (218., 100., 0., 1.),
        (588., 189., 0., 0.23),
        (825., 189., 0., 0.45),
    ] {
        for _ in 0..if z > 0. { 8 } else { 31 } {
            let a = g.range(0., TAU);
            let h = g.range(5., 43.) * scale;
            let t = (f - hit - g.range(0., 4.)) / (5.6 * h.sqrt());
            let rad = g.range(9., 68.) * scale * t;
            if t > 0. && t < 1. {
                r.put(
                    if z > 0. { "leaf" } else { "spray" },
                    [
                        x + rad * a.cos(),
                        rad * a.sin() - if z > 0. { 54. } else { 0. },
                        z + 4. * t * (1. - t) * h,
                    ],
                    a,
                    0.,
                    t * 3. - 1.5,
                    scale.sqrt() * (1.1 - t * 0.47),
                );
            }
        }
    }
    for i in 0..272 {
        let a = i as f32 + f * 0.018;
        let x = g.range(-780., 700.) + 17. * a.cos();
        let y = g.range(-390., 170.);
        let z = g.range(6., 388.) + 14. * (a * 0.61).sin();
        let size = (0.73 + 0.59 * (i as f32 + f * 0.035).sin()) * (1. - ease(f, 480., 610.));
        if size > 0.17 {
            r.put("ember", [x, y, z], 0., 0., 0., size)
        }
    }
    for i in 0..44 {
        let x = g.range(57., 202.);
        let y = g.range(-195., 240.);
        if (x - 189.).abs() < 81. && y > -13. || y < -85. && x > 90. && i % 2 == 0 {
            continue;
        }
        let a = i as f32 + f * 0.011;
        r.put(
            "leaf",
            [x - 0.29 * y + 5. * a.cos(), y + 2. * a.sin(), 0.89],
            a * 0.22,
            0.,
            0.,
            g.range(0.5, 1.3),
        );
    }
    if f >= 601. {
        crown(r, f)
    }
    if f > 795. && f < 825. {
        let s = ease(f, 795., 814.);
        let h = deer::nose(f)[2] - 1.2 * s;
        r.put(
            "ember",
            [189., 0., h * (1. - ((f - 815.) * 0.1).max(0.).powi(2))],
            0.,
            0.,
            0.,
            1.24 * s,
        );
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn hits() {
        for (f, x, y, z) in [
            (147., 0., 0., 204.),
            (177., 20., -54., 60.),
            (192., 48., -54., 47.),
            (218., 100., 0., 1.),
        ] {
            assert_eq!(super::bounce(f), [x, y, z]);
        }
    }
}
