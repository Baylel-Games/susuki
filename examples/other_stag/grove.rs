//! Sculpt the branch, its roots and the hand props in the same model space as the cast.
use super::{forest, Pack, Rig, Rng};
pub fn bake(p: &mut Pack) {
    p.add("bough", 2.4, |v| {
        let mut g = Rng(9012);
        let mut last = [-165., 0., -27.];
        for i in 1..=11 {
            let x = i as f32 * 30. - 165.;
            let next = [x, 4. * (x * 0.032).sin(), -27. + (x * 0.026).sin() * 3.];
            v.tube(last, next, 26., 24., 0x463338);
            for j in 0..15 {
                let (s, c) = (j as f32 * 0.43).sin_cos();
                let mut a = last;
                let mut b = next;
                a[1] += 24. * c;
                a[2] += 21. * s;
                b[1] += 24. * c;
                b[2] += 21. * s;
                v.tube(
                    a,
                    b,
                    3.8,
                    2.1,
                    [0x302b34, 0x704336, 0x593331, 0x362b34, 0x86513b][(g.unit() * 4.99) as usize],
                );
            }
            last = next;
        }
        v.oval([0., 0., -6.], [178., 25., 6.], 0x526d41);
        for _ in 0..216 {
            let x = g.range(-165., 165.);
            let y = g.range(-22., 22.);
            let z = -4.5 - 0.007 * y * y;
            v.oval(
                [x, y, z],
                [g.range(4., 16.), g.range(4., 10.), g.range(3., 7.)],
                [0x436847, 0x6a8439, 0x9ca84b, 0x42673a][(g.unit() * 3.99) as usize],
            );
            if g.unit() < 0.12 {
                let b = [x + g.range(-5., 5.), y * 1.1, z + g.range(3., 11.)];
                v.tube([x, y, z], b, 1.8, 0.6, 0xb4be62)
            }
        }
    });
    p.add("root", 1.35, |v| {
        let path = [
            ([-110., -14., 0.], 35.),
            ([-60., 0., 28.], 28.),
            ([-10., 0., 31.], 20.),
            ([20., 0., 35.], 15.),
            ([48., 0., 27.], 10.),
            ([61., 0., -6.], 6.),
        ];
        for w in path.windows(2) {
            let [(a, ra), (b, rb)] = [w[0], w[1]];
            v.tube(a, b, ra, rb, 0x623936);
            for i in -4..6 {
                let (s, c) = (0.44 * i as f32).sin_cos();
                let ridge = |p: [f32; 3], d: f32| [p[0], p[1] + d * c, p[2] + d * s];
                v.tube(
                    ridge(a, ra),
                    ridge(b, rb),
                    2.9,
                    1.5,
                    if i % 3 == 0 { 0x976043 } else { 0x493038 },
                );
            }
            if a[0] < 0. {
                v.oval(
                    [a[0], a[1], a[2] + ra * 0.85],
                    [28., ra * 0.74, 7.],
                    0x617c45,
                );
            }
        }
        let mut g = Rng(41883);
        for _ in 0..195 {
            let x = g.range(-105., 4.);
            let y = g.range(-15., 16.);
            let z = 49. + (1. + x * 0.009) * 5. - ((x + 44.) * 0.11).powi(2) * 0.45 - 0.026 * y * y;
            v.oval(
                [x, y, z],
                [g.range(3., 10.), g.range(2., 6.), g.range(1.6, 4.1)],
                [0x476042, 0x829444, 0x69874d, 0x5c773a][(g.unit() * 3.999) as usize],
            );
        }
    });
    p.add("rock", 1.2, |v| {
        v.oval([0., 0., 1.], [25., 17., 15.], 0x404552);
        v.oval([-3., 1., 7.], [21., 13., 12.], 0x596573);
        v.oval([-8., -5., 15.], [15., 9., 5.], 0x758277);
        v.oval([-10., -6., 17.], [11., 7., 4.], 0x70834a);
    });
    p.add("acorn", 0.48, |v| {
        v.oval([0., 0., -0.4], [6.7, 6.6, 8.2], 0xe68c34);
        v.tube([0., 0., -6.], [0.2, 0., -9.], 3.7, 0.7, 0x9e4923);
        v.oval([0., 0., 4.], [7.2, 7.2, 4.7], 0x6e3526);
        for j in 0..18 {
            let (s, c) = (j as f32 * 0.349).sin_cos();
            v.oval([6.7 * s, 6.7 * c, 3.], [1., 1., 1.5], 0xb9682b);
        }
        v.tube([0., 0., 7.], [2., -0.5, 11.], 1.3, 0.74, 0x9b6236);
        v.oval([2., 5.8, -1.], [1.3, 0.72, 1.9], 0xffe6a1);
    });
    for (name, d) in [
        ("beam", 2.05),
        ("tine", 1.32),
        ("twig", 0.88),
        ("thread", 0.56),
    ] {
        p.add(name, 0.38, |v| {
            v.tube([0.; 3], [0., 0., 12.], d, d * 0.79, 0xffee8e)
        });
    }
    p.add("ember", 0.45, |v| v.oval([0.; 3], [1.2; 3], 0xffee8e));
    p.add("spray", 0.54, |v| {
        v.oval([0.; 3], [1.1, 1.1, 2.2], 0xc2ffff)
    });
    p.add("leaf", 0.85, |v| {
        v.oval([0.; 3], [6.4, 3., 0.85], 0xee873a);
        v.tube([-7., 0., 0.], [5., 0., 1.], 0.65, 0.4, 0xffc867)
    });
}
pub fn place(r: &mut Rig, f: f32) {
    forest::place(r, f);
    r.base([0.; 3], 0., 1., false);
    if f < 400. {
        for x in [-674., -438., -199.] {
            r.put("bough", [x, 0., 220.], 0., 0., 0., 1.);
        }
        for (x, y, s) in [
            (-657., -13., 0.7),
            (-520., 18., 0.36),
            (-383., -17., 0.5),
            (-293., -18., 0.29),
            (-204., 19., 0.33),
            (-84., -20., 0.45),
        ] {
            r.put("fern", [x, y, 216.], x, 0., 0., s);
            r.put("flowers", [x + 16., y, 217.], x, 0., 0., s * 1.15);
        }
    }
    r.base([0., -54., 0.], 0., 1., true);
    r.put("root", [0.; 3], 0., 0., 0., 1.);
    r.mirror = false;
    r.put("root", [-41., 0., -10.], 1.1, 0., 0., 1.2);
    r.put("rock", [-12., 66., 0.], 0.63, 0., 0., 0.82);
    r.put("fern", [-21., 64., 4.], 0.76, 0., 0., 0.61);
    for (x, y, z, s) in [
        (-24., -13., 48., 0.78),
        (-69., -70., 45., 1.08),
        (-99., 9., 40., 1.13),
        (-39., 15., 49., 0.44),
        (-110., -23., 32., 0.87),
        (-30., -89., 44., 1.1),
    ] {
        r.put("fern", [x, y, z], x, 0., 0., s);
        r.put("flowers", [x + 7., y, z + 3.], y, 0., 0., s);
    }
    for (x, y, s) in [
        (-67., 33., 1.3),
        (-82., 20., 1.7),
        (-113., 24., 1.9),
        (-130., -40., 1.6),
        (-3., -36., 0.7),
        (-106., 35., 2.2),
    ] {
        r.put("rock", [x, y, 1.], y, 0., 0., s);
        r.put("bush", [x - 24., y - 10., 0.], x, 0., 0., s * 0.76);
    }
}
