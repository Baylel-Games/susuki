//! Camera and articulated placements in Susuki world coordinates.
//! XY lies on the ground, +Y faces the audience at zero yaw, +Z is up.
use super::{deer, grove, lerp, pond, squirrels, P};
use susuki::{
    assets::Assets,
    scene::{Object, SLICE_THICK},
};
pub const SURFACE: f32 = 228.;
#[derive(Copy, Clone)]
pub struct Camera {
    pub at: P,
    pub yaw: f32,
    pub tilt: f32,
    pub zoom: f32,
}
impl Camera {
    pub fn path(f: f32, width: f32) -> Self {
        // Frame, aim X Y Z, horizontal field, azimuth and elevation, in degrees.
        const RAIL: &[[f32; 7]] = &[
            [0., -450., 0., 278., 563., -26., 34.],
            [20., -406., 0., 270., 584., -19., 32.],
            [75., -289., 0., 264., 710., 3., 21.],
            [116., -220., 0., 264., 636., 18., 17.],
            [144., -152., 0., 236., 516., 24., 18.],
            [167., -41., -26., 132., 390., 26., 29.],
            [192., 48., -40., 48., 389., 23., 38.],
            [218., 125., -6., 25., 487., 16., 34.],
            [259., 255., -30., 53., 721., 4., 25.],
            [308., 378., -41., 83., 732., -8., 20.],
            [359., 386., -39., 87., 670., -17., 19.],
            [423., 322., -14., 93., 525., -24., 22.],
            [488., 280., -7., 85., 463., -17., 25.],
            [523., 234., -4., 69., 397., -6., 27.],
            [575., 213., -2., 32., 332., -1., 23.],
            [610., 199., 0., 10., 303., -12., 21.],
            [688., 190., 0., -18., 344., -36., 29.],
            [785., 194., 0., -21., 354., -46., 36.],
            [899., 197., 0., -24., 364., -52., 40.],
        ];
        let i = RAIL
            .partition_point(|k| k[0] <= f)
            .saturating_sub(1)
            .min(RAIL.len() - 2);
        let [p, a, b, q] = [
            RAIL[i.saturating_sub(1)],
            RAIL[i],
            RAIL[i + 1],
            RAIL[(i + 2).min(RAIL.len() - 1)],
        ];
        let dt = b[0] - a[0];
        let t = ((f - a[0]) / dt).clamp(0., 1.);
        let at = |k: usize| {
            let m = (b[k] - p[k]) / (b[0] - p[0]) * dt;
            let n = if i + 2 == RAIL.len() {
                0.
            } else {
                (q[k] - a[k]) / (q[0] - a[0]) * dt
            };
            lerp(a[k], b[k], t * t * (3. - 2. * t)) + t * (1. - t) * ((1. - t) * m - t * n)
        };
        Self {
            at: [at(1), at(2), at(3)],
            yaw: at(5).to_radians(),
            tilt: at(6),
            zoom: width / at(4),
        }
    }
    pub fn rise(self) -> f32 {
        self.tilt.to_radians().cos()
    }
    // Susuki's orthographic lens looks at a point on z=0. Intersect the
    // ray through the target with that plane, reserving room under the pool.
    pub fn centre(self) -> [f32; 2] {
        let d = (SURFACE + self.at[2]) / self.tilt.to_radians().tan();
        let (s, c) = self.yaw.sin_cos();
        [
            (self.at[0] - s * d) * self.zoom,
            (self.at[1] - c * d) * self.zoom,
        ]
    }
    pub fn project(self, p: P) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        let x = p[0] - self.at[0];
        let y = p[1] - self.at[1];
        [
            (c * x - s * y) * self.zoom,
            ((s * x + c * y) * self.tilt.to_radians().sin() - (p[2] - self.at[2]) * self.rise())
                * self.zoom,
        ]
    }
}
pub struct Rig<'a> {
    assets: &'a Assets,
    pub camera: Camera,
    pub objects: Vec<Object>,
    origin: P,
    yaw: f32,
    scale: f32,
    pub mirror: bool,
    pub tint: [u8; 3],
}
impl<'a> Rig<'a> {
    pub fn new(assets: &'a Assets, camera: Camera) -> Self {
        Self {
            assets,
            camera,
            objects: Vec::with_capacity(740),
            origin: [0.; 3],
            yaw: 0.,
            scale: 1.,
            mirror: false,
            tint: [255; 3],
        }
    }
    pub fn base(&mut self, origin: P, yaw: f32, scale: f32, reflect: bool) {
        self.origin = origin;
        self.yaw = yaw;
        self.scale = scale;
        self.mirror = reflect;
        self.tint = [255; 3];
    }
    pub fn world(&self, p: P) -> P {
        let (s, c) = self.yaw.sin_cos();
        [
            self.origin[0] + (p[0] * c - p[1] * s) * self.scale,
            self.origin[1] + (p[1] * c + p[0] * s) * self.scale,
            self.origin[2] + p[2] * self.scale,
        ]
    }
    pub fn put(&mut self, id: &str, p: P, yaw: f32, pitch: f32, roll: f32, scale: f32) {
        let xyz = self.world(p);
        self.instance(id, xyz, yaw, pitch, roll, scale, false);
        if self.mirror && xyz[2] < SURFACE + 80. {
            self.instance(
                &format!("pool-{id}"),
                [xyz[0], xyz[1], -xyz[2]],
                yaw,
                -pitch,
                -roll,
                scale,
                true,
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn instance(
        &mut self,
        id: &str,
        xyz: P,
        yaw: f32,
        pitch: f32,
        roll: f32,
        scale: f32,
        mirror: bool,
    ) {
        let def = self
            .assets
            .def(id)
            .unwrap_or_else(|| panic!("missing {id}, rebuild with --bake-art"));
        let d = &self.assets.defs[def];
        let [unit, first] = d.pos;
        let size = unit * scale * self.scale * self.camera.zoom;
        let tilted = pitch != 0. || roll != 0.;
        let first = first + if tilted { 0.5 } else { -0.5 };
        let alt = ((SURFACE + xyz[2]) * self.camera.zoom + first * size * SLICE_THICK)
            * self.camera.rise();
        // Reserve one step of the hit channel to identify reflected pieces even when
        // a tilted slab straddles the water line. The lighting pass reads its raw texel.
        let mut o = Object {
            flash: if mirror
                || xyz[2] < -15. && matches!(id, "ember" | "beam" | "tine" | "twig" | "thread")
            {
                1. / 63.
            } else {
                0.
            },
            def,
            pos: [xyz[0] * self.camera.zoom, xyz[1] * self.camera.zoom],
            turn: yaw + self.yaw,
            alt,
            tilt_at: -first,
            scale: size,
            pitch,
            roll,
            tint: self.tint,
            ..Default::default()
        };
        if !mirror
            && matches!(
                id,
                "oak" | "beech" | "sapling" | "reed" | "fern" | "grass" | "canopy"
            )
        {
            o.sway = Some(if matches!(id, "oak" | "beech") {
                0.024
            } else {
                0.13
            });
        }
        self.objects.push(o);
    }
    pub fn link(&mut self, id: &str, a: P, b: P, length: f32) {
        let [x, y, z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = x.hypot(y.hypot(z));
        if len < 0.02 {
            return;
        }
        self.put(id, a, 0., y.atan2(z), x.atan2(y.hypot(z)), len / length);
    }
}
pub fn fawn(f: f32) -> P {
    let t = 170. - deer::travel(f);
    [297. + t, -t * 0.17, 0.]
}
pub fn cast(assets: &Assets, cam: Camera, f: f32) -> Vec<Object> {
    let mut r = Rig::new(assets, cam);
    grove::place(&mut r, f);
    r.base([0., 0., 220.], 0., 1., false);
    let mut acorn = [0., 0., 204.];
    if f < 450. {
        let local = squirrels::draw(&mut r, f);
        acorn = r.world(local);
    }
    r.base([565., -111., 0.], -0.18, 1.065, true);
    deer::draw(&mut r, f, true);
    r.base(fawn(f), 0., 1., true);
    deer::draw(&mut r, f, false);
    pond::place(&mut r, f, acorn);
    r.objects
}
