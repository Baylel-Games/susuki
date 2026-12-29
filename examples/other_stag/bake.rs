//! Model authoring only. Emit Susuki's native horizontal RGBA sheets. The game loads
//! the baked pack exactly like signed-off art and never runs this step at playback.
use super::{lerp, mix, P};
use serde_json::{json, Value};
use std::path::Path;
use susuki::scene::SLICE_THICK;
struct Stroke {
    a: P,
    b: P,
    r: P,
    end: f32,
    color: u32,
}
#[derive(Default)]
pub struct Voxel(Vec<Stroke>);
impl Voxel {
    pub fn oval(&mut self, a: P, r: P, color: u32) {
        self.0.push(Stroke {
            a,
            b: a,
            r,
            end: r[0],
            color,
        })
    }
    pub fn tube(&mut self, a: P, b: P, start: f32, end: f32, color: u32) {
        self.0.push(Stroke {
            a,
            b,
            r: [start; 3],
            end,
            color,
        })
    }
}
fn diff(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
struct Model {
    w: usize,
    h: usize,
    n: usize,
    base: i32,
    vox: Vec<u32>,
}
impl Model {
    fn sculpt(shape: Voxel, pitch: f32) -> Self {
        let d = [pitch, pitch, pitch * SLICE_THICK];
        let mut ext = [0.; 3];
        let mut low = 0f32;
        for s in &shape.0 {
            for (j, bound) in ext.iter_mut().enumerate() {
                let rad = if s.a == s.b {
                    s.r[j]
                } else {
                    s.r[0].max(s.end)
                };
                let extent = s.a[j].abs().max(s.b[j].abs()) + rad;
                *bound = extent.max(*bound);
                if j == 2 {
                    low = low.min(s.a[j].min(s.b[j]) - rad)
                }
            }
        }
        let w = 2 * (ext[0] / pitch + 1.).ceil() as usize;
        let h = 2 * (ext[1] / pitch + 1.).ceil() as usize;
        let base = (low / d[2]).floor() as i32;
        let n = ((ext[2] / d[2]).ceil() as i32 - base + 1) as usize;
        let offset = [w as f32 * 0.5 - 0.5, h as f32 * 0.5 - 0.5, -base as f32];
        let mut vox = vec![0; w * h * n];
        for s in shape.0 {
            let ab = diff(s.b, s.a);
            let len = dot(ab, ab);
            let rounded = s.r.map(|v| v.max(pitch * 0.67));
            let bounds = |i: usize, limit: usize| {
                let pad = if len == 0. {
                    rounded[i]
                } else {
                    s.r[0].max(s.end).max(pitch)
                };
                let l = (s.a[i].min(s.b[i]) - pad) / d[i] + offset[i];
                let r = (s.a[i].max(s.b[i]) + pad) / d[i] + offset[i];
                (l.floor() as usize)..((r.ceil() as usize) + 1).min(limit)
            };
            let (xs, ys, zs) = (bounds(0, w), bounds(1, h), bounds(2, n));
            for z in zs {
                for y in ys.clone() {
                    for x in xs.clone() {
                        let p = [
                            (x as f32 - offset[0]) * d[0],
                            (y as f32 - offset[1]) * d[1],
                            (z as f32 - offset[2]) * d[2],
                        ];
                        let ap = diff(p, s.a);
                        let inside = if len < 1e-6 {
                            let v = [
                                ap[0] / rounded[0],
                                ap[1] / rounded[1],
                                ap[2] / rounded[2].max(d[2] * 0.55),
                            ];
                            dot(v, v) <= 1.
                        } else {
                            let t = (dot(ab, ap) / len).clamp(0., 1.);
                            let q = diff(ap, ab.map(|e| e * t));
                            dot(q, q) <= lerp(s.r[0], s.end, t).max(d[2] * 0.52).powi(2)
                        };
                        if inside {
                            vox[(z * h + y) * w + x] = s.color;
                        }
                    }
                }
            }
        }
        let plane = w * h;
        let a = vox
            .chunks(plane)
            .position(|v| v.iter().any(|&p| p != 0))
            .expect("empty sculpt");
        let b = vox
            .chunks(plane)
            .rposition(|v| v.iter().any(|&p| p != 0))
            .unwrap()
            + 1;
        vox.truncate(plane * b);
        vox.drain(..plane * a);
        Self {
            w,
            h,
            n: b - a,
            base: base + a as i32,
            vox,
        }
    }
    fn shade(&self, x: usize, y: usize, z: usize, base: u32) -> u32 {
        if base == 0xffffff || base == 0xffee8e {
            return base;
        }
        let (ix, iy, iz) = (x as i32, y as i32, z as i32);
        let occupied = |a: i32, b: i32, c: i32| {
            let (u, v, w) = ((ix + a) as usize, (iy + b) as usize, (iz + c) as usize);
            if u < self.w
                && v < self.h
                && w < self.n
                && self.vox[(w * self.h + v) * self.w + u] != 0
            {
                1.0f32
            } else {
                0.
            }
        };
        let mut normal = [0.0f32; 3];
        let mut cover = 0.;
        for (u, v, w) in [
            (1, 0, 0),
            (0, 1, 0),
            (0, 0, 1),
            (1, 1, 0),
            (1, -1, 0),
            (1, 0, 1),
            (-1, 0, 1),
            (0, 1, 1),
            (0, -1, 1),
        ] {
            let delta = occupied(-u, -v, -w) - occupied(u, v, w);
            for (i, c) in [u, v, w].iter().enumerate() {
                normal[i] += *c as f32 * delta;
            }
            if w == 1 {
                cover += occupied(u * 3, v * 3, 2);
            }
        }
        let n = dot(normal, normal).sqrt().max(1.);
        let sun = dot(normal, [0.44, -0.46, 0.78]) / n;
        let hash = ((x as u32 * 37 + y as u32 * 181 + z as u32 * 13).wrapping_mul(2654435761) >> 27)
            as f32
            / 32.;
        let t = 0.92 + 0.27 * sun + 0.11 * normal[1] / n + 0.085 * (hash - 0.5) - 0.028 * cover;
        let value = (t * 8. + 0.5).floor() / 8.;
        let shade = if value < 1. {
            mix(base, 0x141d35, (1. - value) * 0.81)
        } else {
            mix(base, 0xffdb94, (value - 1.) * 0.96)
        };
        if sun > 0.63 && cover < 1. && base >> 16 > 65 {
            mix(shade, 0xffedb2, 0.20)
        } else {
            shade
        }
    }
}
pub struct Pack {
    objects: Vec<Value>,
    folder: std::path::PathBuf,
}
impl Pack {
    pub fn add(&mut self, id: &str, pitch: f32, build: impl FnOnce(&mut Voxel)) {
        let mut v = Voxel::default();
        build(&mut v);
        let m = Model::sculpt(v, pitch);
        let (w, h, n) = (m.w, m.h, m.n);
        let mut buf = vec![0u8; w * h * n * 4];
        for z in 0..n {
            for y in 0..h {
                for x in 0..w {
                    let col = m.vox[(z * h + y) * w + x];
                    if col == 0 {
                        continue;
                    }
                    let rgb = m.shade(x, y, z, col);
                    let at = ((y * n + z) * w + x) * 4;
                    buf[at..at + 4].copy_from_slice(&[
                        (rgb >> 16) as u8,
                        (rgb >> 8) as u8,
                        rgb as u8,
                        255,
                    ]);
                }
            }
        }
        let mirror = id.starts_with("d_")
            || matches!(
                id,
                "acorn" | "oak" | "beech" | "rock" | "root" | "reed" | "bush"
            );
        for flipped in [false, true] {
            if flipped && !mirror {
                break;
            }
            let key = if flipped {
                format!("pool-{id}")
            } else {
                id.to_string()
            };
            let name = format!("sheets/{key}.png");
            let mut out = png::Encoder::new(
                std::io::BufWriter::new(std::fs::File::create(self.folder.join(&name)).unwrap()),
                (w * n) as u32,
                h as u32,
            );
            out.set_color(png::ColorType::Rgba);
            out.set_depth(png::BitDepth::Eight);
            if flipped {
                for row in buf.chunks_exact_mut(w * n * 4) {
                    for i in 0..n / 2 {
                        let (l, r) = row.split_at_mut((n - i - 1) * w * 4);
                        l[i * w * 4..(i + 1) * w * 4].swap_with_slice(&mut r[..w * 4])
                    }
                }
            }
            out.write_header().unwrap().write_image_data(&buf).unwrap();
            let start = if flipped {
                1 - m.base - n as i32
            } else {
                m.base
            };
            // For this pack pos is the local placement calibration: world units per
            // texel and the first layer's signed height relative to its joint.
            self.objects.push(json!({"id":key,"w":w,"h":h,"count":n,"pos":[pitch,start],"view":w.max(h),"shadowSlice":0,"lightScale":1,"loop":1,"fps":1,"rate":1,"parts":[],"paints":[{"frames":[name],"emissive":[],"blink":[],"parts":[]}]}))
        }
    }
}
pub fn all(dir: &str) {
    let folder = Path::new(dir).to_path_buf();
    std::fs::create_dir_all(folder.join("sheets")).unwrap();
    let mut p = Pack {
        folder,
        objects: vec![],
    };
    super::deer::bake(&mut p);
    super::squirrels::bake(&mut p);
    super::woods::bake(&mut p);
    super::grove::bake(&mut p);
    println!("Built {} native stack sheets", p.objects.len());
    let json = json!({"refs":[],"background":[13,37,62],"objects":p.objects});
    std::fs::write(
        p.folder.join("objects.json"),
        serde_json::to_vec_pretty(&json).unwrap(),
    )
    .unwrap();
}
