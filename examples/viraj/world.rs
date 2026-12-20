use crate::{game::*, physics::*, track::*, VIEW};
use snowdrop::{
    app,
    assets::Assets,
    effects::Effects,
    render::{Renderer, SPRITE_BLOB},
    scene::{Camera, Scene, Sky, Sprite},
    ui::Ui,
};
pub const ANGLE: f32 = -0.68;
// Keep the 800 px road tiles an integer number of screen pixels wide.
const RACE_ZOOM: f32 = 0.9;

// Leave space for the whole viewport, camera shake and tile snapping.
// The car can go farther onto the verge than the camera centre.
const CAMERA_MARGIN: f32 = 11.;
fn stage_focus(road: &Road, focus: V) -> V {
    let h = road.nearest(focus);
    let delta = focus - h.p;
    if delta.dot(delta) > CAMERA_MARGIN * CAMERA_MARGIN {
        h.p + delta * (CAMERA_MARGIN / delta.len())
    } else {
        focus
    }
}

fn stage_tiles(route: usize) -> &'static [(i32, i32)] {
    static MAPS: std::sync::OnceLock<Vec<Vec<(i32, i32)>>> = std::sync::OnceLock::new();
    &MAPS.get_or_init(|| serde_json::from_str(include_str!("art/tiles.json")).unwrap())[route]
}
fn put(s: &mut Scene, a: &Assets, id: &str, pos: [f32; 2], turn: f32, scale: f32, alt: f32) {
    let mut sprite = Sprite::new(a.sprites.sheet(id).unwrap(), 0, pos, turn);
    sprite.scale = scale * PX / 12.;
    sprite.alt = alt;
    s.sprites.push(sprite);
}
fn empty(a: &Assets) -> Scene {
    Scene::new(
        vec![],
        [500. * PX, 340. * PX],
        None,
        Effects::new(&a.sprites),
    )
}
pub fn forest(a: &Assets, road: &Road) -> Scene {
    let mut s = empty(a);
    let mut seed = 67489u32 + road.route as u32 * 4171;
    let mut rnd = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    for k in 0..(road.length / 1.98) as usize {
        let h = road.at(k as f32 * 1.98);
        let ang = h.dir.angle();
        for sign in [-1., 1.] {
            let side = h.dir.right() * sign;
            let at = |d: f32| (h.p + side * d).px();
            let gate =
                (h.s / (road.length / SECTORS as f32)).fract() * (road.length / SECTORS as f32);
            let jump = road
                .crests
                .iter()
                .any(|&(center, _, _)| (road.along(h.s) - center).abs() < 28.);
            let crowd = jump || gate < 17. || gate > road.length / SECTORS as f32 - 15.;
            let outer = (road.at(h.s + 13.).dir - h.dir).dot(side) < -0.29;
            // Small spectator groups along the longer paved stretches.
            let turnout =
                road.asphalt() && !outer && !crowd && (k + if sign > 0. { 0 } else { 39 }) % 81 < 4;
            if crowd || outer || turnout {
                put(
                    &mut s,
                    a,
                    if crowd || turnout { "tape" } else { "wall" },
                    at(6.6),
                    ang,
                    1.,
                    0.,
                );
            } else if k % 4 == 0 {
                put(&mut s, a, "post", at(6.45), ang, 1., 0.);
            }
            if crowd || turnout {
                if k % 6 == 0 {
                    // The opening spectator group always flies the host flag.
                    let flag = (k / 6 + usize::from(sign > 0.) + 4) % 5;
                    put(&mut s, a, &format!("banner{flag}"), at(9.4), ang, 1., 0.);
                }
                let rows = if jump {
                    4
                } else if turnout {
                    2
                } else {
                    3
                };
                for row in 0..rows {
                    for j in 0..3 {
                        if row > 0 && rnd() < 0.20 {
                            continue;
                        }
                        let d = 7.1 + row as f32 * 0.79 + 0.29 * rnd();
                        let x = j as f32 * 0.66 + rnd() * 0.32;
                        let mut p = h.p + side * d + h.dir * x;
                        // Place the front row on dry land even on the narrow coves.
                        if crate::crowd::water(road, p, false) {
                            p = h.p + side * 7.1 + h.dir * x;
                            if crate::crowd::water(road, p, false) {
                                // Preserve the deterministic scenery stream.
                                (rnd(), rnd(), rnd());
                                continue;
                            }
                        }
                        put(
                            &mut s,
                            a,
                            &format!("fan{}", (rnd() * 12.) as usize),
                            p.px(),
                            ang - sign * std::f32::consts::FRAC_PI_2 + (rnd() - 0.5) * 0.7,
                            0.74 + rnd() * 0.17,
                            0.,
                        );
                    }
                }
            }
            for _ in 0..if road.asphalt() { 6 } else { 9 } {
                let d = if crowd || turnout { 16.8 } else { 7.5 } + rnd().powf(1.45) * 31.;
                let p = h.p + side * d + h.dir * (rnd() * 2.);
                if (road.route == 6 && p.1 < 43.)
                    || (road.route <= 1 && p.1 < if road.route == 1 { 43. } else { 39. })
                    || road.nearest(p).d.abs() < 7.6
                {
                    continue;
                }
                let roll = (rnd() * 12.) as u32;
                let id = match road.route {
                    6 if roll < 7 => "brush1",
                    7 if roll < 8 && d > 10. => ["pine0", "pine1", "pine2"][k % 3],
                    8 if roll < 6 => "stone",
                    8 if roll < 10 => "brush0",
                    1 if roll < 5 => "brush1",
                    2 if roll < 7 && d > 9.5 => ["pine0", "pine1", "pine2"][(rnd() * 3.) as usize],
                    4 if roll < 2 && d > 14. => "stoneSpire",
                    4 if roll < 6 => "stone",
                    4 => "brush1",
                    5 if d > 10. && roll < 8 => {
                        if roll < 4 {
                            "pineSnow0"
                        } else {
                            "pineSnow1"
                        }
                    }
                    5 => "stone",
                    3 if roll < 6 => "stone",
                    3 if roll < 10 => "brush0",
                    _ => match roll {
                        0..=3 if d > 9.5 => ["pine0", "pine1", "pine2"][(rnd() * 3.) as usize],
                        5 | 6 => "stone",
                        7 | 8 => "brush1",
                        _ => "brush0",
                    },
                };
                put(&mut s, a, id, p.px(), rnd() * 6.28, 0.52 + rnd() * 0.75, 0.);
            }
        }
    }
    for &s0 in &road.pits {
        let h = road.at(s0);
        let bay = h.p + h.dir.right() * 8.65;
        s.sprites.retain(|sprite| {
            let p = V(sprite.pos[0], sprite.pos[1]) * (1. / PX);
            (p - bay).len() > 4.2
        });
        put(&mut s, a, "service", bay.px(), h.dir.angle(), 1., 0.);
        for station in [s0 - PIT_RADIUS, s0 + PIT_RADIUS] {
            let end = road.at(station);
            for sign in [-1., 1.] {
                put(
                    &mut s,
                    a,
                    "pitboard",
                    (end.p + end.dir.right() * (6.1 * sign)).px(),
                    end.dir.angle(),
                    1.,
                    0.,
                );
            }
        }
    }
    for k in 0..=SECTORS {
        let h = road.at(k as f32 * road.length / SECTORS as f32);
        for sign in [-1., 1.] {
            put(
                &mut s,
                a,
                "tower",
                (h.p + h.dir.right() * (6.55 * sign)).px(),
                h.dir.angle(),
                if k == 0 || k == SECTORS { 1. } else { 0.64 },
                0.,
            );
        }
    }
    for (center, half, _) in
        road.crests
            .iter()
            .copied()
            .chain([(road.bumps[0], road.bumps[1], road.bumps[2])])
    {
        for at in [center - half, center + half] {
            let h = road.at(road.along(at));
            for side in [-1., 1.] {
                put(
                    &mut s,
                    a,
                    "hazard",
                    (h.p + h.dir.right() * (side * 6.02)).px(),
                    h.dir.angle(),
                    1.,
                    0.,
                );
            }
        }
    }
    if road.route == 4 {
        s.grade = Some(Sky {
            mul: [1.02, 0.87, 0.86],
            add: [3., 2., 9.],
            dark: 0.,
        });
    }
    if road.route == 5 {
        s.weather.fog = 0.07;
        s.grade = Some(Sky {
            mul: [0.9, 0.98, 1.04],
            add: [4., 6., 10.],
            dark: 0.,
        });
    }
    if road.route == 3 {
        s.grade = Some(Sky {
            mul: [1.04, 0.88, 0.78],
            add: [8., 3., 5.],
            dark: 0.,
        });
    }
    if road.wet {
        s.weather.rain = 0.63;
        s.weather.fog = 0.09;
        s.grade = Some(Sky {
            mul: [0.64, 0.78, 0.91],
            add: [3., 6., 13.],
            dark: 0.,
        });
    }
    s
}
#[derive(Default)]
pub struct RoadTiles {
    rgba: Vec<u8>,
    slots: [Option<usize>; 16],
}

pub fn paint(r: &mut Renderer, g: &Game, a: &Assets, view: Option<&wgpu::TextureView>) {
    render_scene(r, g, a, view, true);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn paint_clean(r: &mut Renderer, g: &Game, a: &Assets) {
    render_scene(r, g, a, None, false);
}

fn render_scene(
    r: &mut Renderer,
    g: &Game,
    a: &Assets,
    view: Option<&wgpu::TextureView>,
    show_hud: bool,
) {
    let garage = g.mode == Mode::Garage;
    let squash = if garage { 1. } else { app::tilted(35.264).0 };
    let angle = if garage { 0. } else { ANGLE };
    let b = g.car.ride.impact;
    let shock = g.car.damage.impact;
    let focus = stage_focus(&g.road, if g.turn_demo { g.car.pos } else { g.camera });
    let cam = Camera {
        center: if garage { [0., 0.] } else { focus.px() },
        view: VIEW,
        angle,
        squash,
        shake: if garage {
            [0.; 2]
        } else {
            [
                (g.clock * 92.).cos() * shock * 6.,
                (g.clock * 65.).sin() * (b * 2.8 + shock * 7.),
            ]
        },
    };
    let mut ui = Ui::default();
    let cars = empty(a);
    let mut fx = vec![];
    let mut sprites = vec![];
    let mut globals = app::globals(a, if garage { &cars } else { &g.scene }, &cam, false, false);
    globals.bg = [128., 79., 51., 0.];
    if garage {
        globals.ground[0] = 1.;
        let mut sky = crate::race_art::pic(
            [-640., -360.],
            crate::race_art::frame(a, "paddock"),
            [0, 0],
            2.,
        );
        sky.lss[3] = -0.95;
        if g.selected < PAGE {
            sky.tint = [229, 239, 255, 255];
        }
        sprites.push(sky);
        crate::race_art::garage(a, &mut sprites, g.selected);
    } else {
        globals.ground = [
            0.,
            0.,
            g.road.length,
            (g.road.wet || g.road.route == 5) as u8 as f32,
        ];
        globals.blink[126] = [g.car.damage.impact, g.clock, 0., 0.];
        // Cull in world units, then project sprites into the fixed HUD viewport.
        let zoom = if !show_hud || g.turn_demo {
            1.
        } else {
            RACE_ZOOM
        };
        let wide = Camera {
            view: VIEW.map(|size| size / zoom),
            shake: cam.shake.map(|offset| offset / zoom),
            ..cam
        };
        let velocity = g.car.vel.rot(angle) * (PX * zoom);
        globals.blink[124] = [velocity.0, velocity.1 * squash, g.car.vel.len(), PX * zoom];
        // the `_with` call and `set_extras` are what let a sprite be see-through
        let mut extras = susuki::render::Extras::default();
        g.scene.emit_sprites_with(a, &wide, &mut sprites, &mut fx, &mut extras);
        r.set_extras(&extras);
        // Overlapping canopies can share a rounded ground line one frame
        // and split the next. Preserve their unsnapped relative depth so a
        // camera pan never swaps entire tree crowns by submission order.
        let pine_cells = ["pine0", "pine1", "pine2", "pineSnow0", "pineSnow1"]
            .map(|name| crate::race_art::frame(a, name));
        let fan_frame = crate::race_art::frame(a, "fan0");
        for sprite in &mut sprites {
            // Fans hop while running. Keep their lighting
            // material stable and apply the same depth tie-break as trees.
            let fan = sprite.misc[3] & SPRITE_BLOB == 0
                && sprite.rect[2..] == fan_frame[2..]
                && (31..=34).contains(&sprite.misc[2]);
            if fan {
                sprite.misc[2] = 31;
            }
            if pine_cells.contains(&sprite.rect) || fan {
                let x = sprite.anchor[0] * zoom - cam.center[0] * zoom;
                let y = sprite.anchor[1] * zoom - cam.center[1] * zoom;
                let projected = (x * globals.cam[3] + y * globals.cam[2]) * squash + VIEW[1] * 0.5;
                sprite.lss[3] += (projected + 0.5).rem_euclid(1.);
            }
        }
        let particles = fx.len();
        if g.night {
            // Recover the pose from the already culled fan. Allocation depends
            // on the unchanging jacket and scale, never camera or crowd order.
            let hands = [1, 3, 5, 7, 9, 11]
                .map(|i| a.sprites.sheets[a.sprites.sheet(&format!("fan{i}")).unwrap()].at);
            let fire = &a.sprites.sheets[a.sprites.sheet("torch").unwrap()];
            let lamp = &a.sprites.sheets[a.sprites.sheet("lantern").unwrap()];
            for fan in &sprites {
                if fan.misc[2] != 31 || fan.rect[2..] != fan_frame[2..] {
                    continue;
                }
                let [u, v, w, h] = fan.rect.map(u32::from);
                let Some(style) = hands
                    .iter()
                    .position(|&[x, y]| u >= x && u < x + 3 * w && v >= y && v < y + 8 * h)
                else {
                    continue;
                };
                let seed = fan.lss[1].to_bits().wrapping_mul(2654435761);
                if seed % 10 >= 4 {
                    continue;
                }
                let frame = (u - hands[style][0]) / w;
                let dir = (v - hands[style][1]) / h;
                let (sn, cs) = (dir as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                // Reproduce the hand projection in art.js, including the two running poses.
                let (hand_x, hand_z) = match frame {
                    0 => (4., 25.),
                    1 => (2.27, 19.8),
                    _ => (8.27, 19.8),
                };
                let hand = V(
                    hand_x * cs - 8. * sn,
                    (hand_x * sn + 8. * cs) * 0.57735 - hand_z * 0.8165,
                )
                .rot(fan.lss[2]);
                let dx = hand.0.round() as i16;
                let dy = hand.1.round() as i16;
                let flame = style == 1 || style == 4 || style == 5;
                let rect = if flame {
                    fire.cell(0, 0, ((g.clock * 9.) as u32 + seed % 6) % 6)
                } else {
                    lamp.cell(0, 0, 0)
                };
                let mut light =
                    crate::race_art::pic(fan.anchor, rect, [32 - dx, 32 - dy], fan.lss[1]);
                light.lss[0] = fan.lss[0];
                light.lss[3] = fan.lss[3] + 3.;
                light.misc[3] = snowdrop::render::SPRITE_ADDITIVE | snowdrop::render::SPRITE_GLOW;
                fx.push(light);
            }
        }
        // A brief flash from one visible spectator. Select from the culled
        // crowd, keeping flashes off the racing line and out of the HUD.
        let phase = (g.clock * 3.1).fract();
        if !g.night && phase < 0.19 && g.car.vel.len() > 10. {
            let fans = &a.sprites.sheets[a.sprites.sheet("fan2").unwrap()];
            let [x, y] = fans.at;
            let tick = (g.clock * 3.1).floor() as u32;
            let candidate = sprites
                .iter()
                .filter(|v| {
                    let [u, w, _, _] = v.rect.map(u32::from);
                    u >= x
                        && u < x + fans.frame[0] * 3
                        && w >= y
                        && w < y + fans.frame[1] * 8
                        && (V(v.anchor[0], v.anchor[1]) - g.car.pos * PX).len() < PX * 15.
                })
                .min_by_key(|v| {
                    (v.anchor[0].to_bits() ^ v.anchor[1].to_bits() ^ tick).wrapping_mul(2654435761)
                });
            if let Some(fan) = candidate {
                let mut flash = crate::race_art::pic(
                    fan.anchor,
                    crate::race_art::frame(a, "glint"),
                    [9, 9],
                    2.3 - phase * 7.,
                );
                flash.lss[0] = 15. * fan.lss[1];
                flash.lss[3] = 18.;
                sprites.push(flash);
            }
        }
        let tiles = &a.sprites.sheets[a.sprites.sheet("road").unwrap()];
        let c = focus.rot(angle) * PX;
        let coords = stage_tiles(g.road.route);
        let mut cache = g.road.tiles.borrow_mut();
        if cache.rgba.is_empty() {
            let (rgba, w, h) = crate::race_data::load(&format!("route{}", g.road.route));
            assert_eq!(w, 4000);
            assert_eq!(h, coords.len().div_ceil(25) as u32 * 160);
            cache.rgba = rgba;
        }
        let [reach_x, reach_y] = wide.view.map(|size| size * 0.5 + 400. + 16.);
        // At most four successive coordinates on each axis share the viewport.
        debug_assert!(reach_x < 1600. && reach_y < 1600.);
        // Snap the shared tile origin once at the projected pixel scale.
        let snap = |p: f32| (p * zoom).round() / zoom;
        for (i, &(x, y)) in coords.iter().enumerate() {
            let u = (x * 800) as f32;
            let v = (y * 800) as f32;
            if (u + 400. - c.0).abs() > reach_x || (v + 400. - c.1 * squash).abs() > reach_y {
                continue;
            }
            let p = V(u - snap(c.0) + c.0, (v - snap(c.1 * squash)) / squash + c.1).rot(-angle);
            let (col, row) = (x.rem_euclid(4) as u32, y.rem_euclid(4) as u32);
            let slot = (row * 4 + col) as usize;
            let cell = tiles.cell(0, row, col);
            if cache.slots[slot] != Some(i) {
                let offset = (i / 25 * 160 * 4000 + i % 25 * 160) * 4;
                r.write_sprite_cell(cell, &cache.rgba[offset..], 4000 * 4);
                cache.slots[slot] = Some(i);
            }
            let mut tile = crate::race_art::pic([p.0, p.1], cell, [0, 0], 5.);
            tile.lss[3] = -0.95;
            tile.misc[2] = 0;
            sprites.push(tile);
        }
        let mut visible = vec![(g.selected, &g.car)];
        for r in &g.rivals {
            if (r.car.pos - focus).len() < 40. / zoom {
                visible.push((r.id, &r.car));
            }
        }
        // A following driver must be able to see through several overlapping
        // wakes. Thin only cloud sprites projected across the cars, keeping
        // the full trail beyond them. Do not attenuate lamps or impact debris.
        if visible.len() > 1 {
            let plume = crate::race_art::frame(a, "plume");
            for puff in &mut fx[..particles] {
                if puff.rect != plume {
                    continue;
                }
                let mut opacity = 1f32;
                for &(_, car) in &visible {
                    let rel = (V(puff.anchor[0], puff.anchor[1]) - car.pos * PX).rot(angle);
                    let dy = rel.1 * squash - puff.lss[0] + car.ride.z * PX + 20.;
                    let radius = 47. + puff.lss[1] * 18.;
                    let t = ((rel.0.hypot(dy * 1.14) - radius * 0.55) / radius).clamp(0., 1.);
                    let floor = if std::ptr::eq(car, &g.car) {
                        0.09
                    } else {
                        0.25
                    };
                    opacity = opacity.min(floor + (1. - floor) * t * t * (3. - 2. * t));
                }
                puff.tint[3] = (puff.tint[3] as f32 * opacity).round() as u8;
            }
        }
        visible.sort_by(|a, b| a.1.pos.rot(angle).1.total_cmp(&b.1.pos.rot(angle).1));
        // Slots 80..95 describe paired lights and their ground footprint.
        // Store screen pixels after the same camera snap as the body.
        globals.blink[96] = [0.; 4];
        globals.blink[97] = [0.; 4];
        if g.night {
            // A stable pool of work light around the nearest service canopy.
            globals.blink[98] = [0.; 4];
            for &s in &g.road.pits {
                let h = g.road.at(s);
                let delta = h.p + h.dir.right() * 8.65 - focus;
                if delta.len() < 55. {
                    let p = delta.rot(angle) * (PX * zoom);
                    globals.blink[98] = [
                        VIEW[0] * 0.5 + p.0 + globals.shake[0],
                        VIEW[1] * 0.5 + p.1 * squash - 30. * zoom + globals.shake[1],
                        zoom,
                        1.,
                    ];
                    break;
                }
            }
            globals.blink[96] = [visible.len() as f32, zoom, squash, g.road.wet as u8 as f32];
            let plume = crate::race_art::frame(a, "plume");
            for fx in &mut fx[..particles] {
                if fx.rect == plume {
                    fx.tint[3] = (fx.tint[3] as f32 * 0.68) as u8;
                }
                fx.tint[0] = (fx.tint[0] as f32 * 0.39) as u8;
                fx.tint[1] = (fx.tint[1] as f32 * 0.49) as u8;
                fx.tint[2] = (fx.tint[2] as f32 * 0.67) as u8;
            }
        }
        for (slot, (id, car)) in visible.into_iter().enumerate() {
            let first = sprites.len();
            let h = g.road.nearest(car.pos);
            crate::race_art::race(r, a, &mut sprites, id, car, g.road.height(h.s, h.d));
            let player = std::ptr::eq(car, &g.car);
            if !(player && show_hud) && !g.night && car.damage.total() == 0. {
                continue;
            }
            // One player plus the three grid slots. Mirror the engine's
            // pixel snap, heading quantisation and suspension projection.
            let (_, yaw, q) = crate::race_art::heading(car.yaw + angle, false);
            let (sn, cs) = yaw.sin_cos();
            let up = (1. - q * q).sqrt();
            let rel = (car.pos - focus).rot(angle) * (PX * zoom);
            let x = VIEW[0] * 0.5 + rel.0.round() + globals.shake[0];
            let y = VIEW[1] * 0.5 + (rel.1 * q).round() + globals.shake[1]
                - (car.ride.z * PX * up * zoom).round();
            if player && show_hud {
                globals.blink[97] = [x, y - 28. * zoom, cs, sn * q];
            }
            if g.night {
                let k = 80 + slot * 4;
                // Lens centre on the baked skin after the rounded nose
                // offset: longitudinal, lateral, height and rear overhang.
                let [nose, half, lamp_z, tail] = [
                    [31.3, 6.56, 7.3, 33.],
                    [37.6, 8.0, 10.2, 38.],
                    [36.5, 8.3, 9.7, 37.],
                    [34.5, 9.36, 11.0, 38.],
                    [34.97, 9.72, 12.45, 36.],
                    [34.6, 10.21, 10.06, 34.],
                    [36.42, 9.96, 9.24, 37.],
                    [36.6, 9.65, 9.8, 36.],
                    [32.5, 8.28, 10., 32.],
                    [34.6, 10.72, 10.1, 34.],
                    [31.7, 9.26, 10.6, 34.],
                    [30.61, 9.5, 10.35, 30.],
                    [33.16, 9.14, 11., 34.],
                    [35.34, 8.35, 10.17, 34.],
                    [33.35, 9.39, 13.56, 34.],
                    [34.48, 9.48, 10.66, 33.],
                    [32.27, 10.47, 7.49, 33.],
                    [33.46, 8.45, 10.35, 34.],
                    [37.68, 8.4, 10.5, 38.],
                    [36.64, 8.1, 10.23, 37.],
                    [35.62, 8., 11.23, 35.],
                    [35.65, 7.3, 10.2, 35.],
                    [36.53, 7.5, 10.62, 37.],
                    [33.63, 9.04, 10.67, 33.],
                    [36.53, 10.78, 10.64, 37.],
                    [35.42, 9.72, 12.32, 36.],
                ][id];
                let base_y = VIEW[1] * 0.5 + (rel.1 * q).round() + globals.shake[1];
                let tilt = up * (car.ride.pitch * cs - car.ride.roll * sn).clamp(-0.4, 0.4);
                let reach = if player && g.high_beams { 690. } else { 403. };
                globals.blink[k] = [x, y, cs, sn];
                globals.blink[k + 1] = [2. * nose, 2. * tail - 1., base_y, tilt];
                let braking = if player {
                    g.braking
                } else {
                    g.rivals.iter().any(|r| r.id == id && r.braking)
                };
                globals.blink[k + 2] = [
                    reach * (1. + car.ride.pitch.clamp(-0.18, 0.18)),
                    if player { 1. } else { 0.73 },
                    braking as u8 as f32,
                    if id >= 12 && id < 18 { 1. } else { 0. },
                ];
                let [rear_half, rear_z] = crate::race_art::REAR_LAMPS[id];
                globals.blink[112 + slot] = [2. * half, 2. * rear_half, 0., 0.];
                globals.blink[k + 3] = [
                    car.damage.panels[0],
                    car.damage.panels[1],
                    2. * up * rear_z,
                    2. * up * lamp_z,
                ];
            }
            if car.damage.total() == 0. {
                continue;
            }
            let idx = 100 + 3 * slot;
            globals.blink[idx] = [x, y, cs, sn];
            globals.blink[idx + 1] = car.damage.panels;
            globals.blink[idx + 2] = [
                zoom,
                up * (car.ride.pitch * cs - car.ride.roll * sn).clamp(-0.4, 0.4),
                q,
                0.,
            ];
            for strip in &mut sprites[first..] {
                if strip.misc[2] == 220 {
                    strip.misc[2] += slot as i16;
                }
            }
        }
        // The engine snaps anchors in picture pixels. Scale the camera and
        // all world layers together before that snap, including airborne FX.
        globals.cam[0] *= zoom;
        globals.cam[1] *= zoom;
        for sprite in sprites.iter_mut().chain(&mut fx) {
            sprite.anchor = sprite.anchor.map(|p| p * zoom);
            sprite.lss[0] *= zoom;
            sprite.lss[1] *= zoom;
            if sprite.misc[3] & SPRITE_BLOB != 0 {
                for radius in &mut sprite.misc[..2] {
                    *radius = (*radius as f32 * zoom).round().max(1.) as i16;
                }
            }
        }
    }
    if show_hud {
        let mut hud = crate::hud::draw(g);
        for q in &mut hud.quads {
            for v in &mut q.rect {
                *v *= 2.;
            }
        }
        ui.quads.extend(hud.quads);
    }
    r.set_ui(&ui.quads);
    r.draw(&globals, &[], &sprites, &fx, view.map(|v| (v, false)));
}

#[test]
#[ignore = "requires a GPU"]
fn passing_under_a_pine_preserves_the_canopy() {
    let a = snowdrop::assets::load(&crate::art(), None).unwrap();
    let (adapter, device, queue) =
        pollster::block_on(snowdrop::render::open_gpu(&crate::gpu(), None)).unwrap();
    let mut r = crate::renderer(&a, &adapter, device, queue, None);
    let mut g = Game::new(&a);
    g.traffic = false;
    g.start(&a);
    g.scene.sprites.clear();
    g.camera = g.car.pos;
    let trunk = (g.camera + V(0., 6.).rot(-ANGLE)).px();
    put(&mut g.scene, &a, "pine0", trunk, 0., 1.24, 0.);
    // The camera is fixed. Drive across the old +/-83 px hide threshold.
    // The canopy below the tires must not change with the player's X.
    let mut reference = Vec::new();
    for x in [-180., -84., -82., 0., 82., 84., 180.] {
        g.car.pos = g.camera + V(x / PX, 0.).rot(-ANGLE);
        paint_clean(&mut r, &g, &a);
        r.wait();
        let pixels = r.read_picture();
        let band = &pixels[406 * 1280 * 4..440 * 1280 * 4];
        if reference.is_empty() {
            reference.extend_from_slice(band);
        }
        assert!(reference == band, "canopy changed at {x}");
    }

    // With a fixed camera, a snow-covered pine in front of the centre
    // of the car must hide the cabin. Compare against the same pine
    // with the car parked off to one side. Check wheels and damage too.
    g.scene.sprites.clear();
    g.selected = 24;
    g.car.yaw = -ANGLE;
    g.car.damage.panels[0] = 0.67;
    let centre = g.camera;
    let mut crop = |g: &mut Game, x: f32| {
        g.car.pos = centre + V(x, 0.).rot(-ANGLE);
        paint_clean(&mut r, g, &a);
        r.wait();
        let pixels = r.read_picture();
        let mut crop = Vec::new();
        for row in 322..369 {
            let at = (row * 1280 + 620) * 4;
            crop.extend_from_slice(&pixels[at..at + 40 * 4]);
        }
        crop
    };
    let changes =
        |a: Vec<u8>, b: Vec<u8>| a.iter().zip(b).filter(|(x, y)| x.abs_diff(*y) > 6).count();
    let open = changes(crop(&mut g, 0.), crop(&mut g, 12.));
    put(&mut g.scene, &a, "pineSnow0", trunk, 0., 1.24, 0.);
    let hidden = changes(crop(&mut g, 0.), crop(&mut g, 12.));
    assert!(
        open > 1800 && hidden < open / 5,
        "car over canopy: {hidden} vs {open}"
    );
    g.car.pos = centre;
    paint(&mut r, &g, &a, None);
    r.wait();
    let pixels = r.read_picture();
    let marker = |pixels: &[u8]| {
        (322..350)
            .flat_map(|y| (625..655).map(move |x| (y * 1280 + x) * 4))
            .filter(|&p| {
                pixels[p] > 245 && pixels[p + 1].abs_diff(194) < 6 && pixels[p + 2].abs_diff(61) < 6
            })
            .count()
    };
    assert!(
        marker(&pixels) > 40,
        "missing direction marker under snow canopy"
    );
    g.scene.sprites.clear();
    paint(&mut r, &g, &a, None);
    r.wait();
    assert!(marker(&r.read_picture()) < 40, "marker over uncovered car");
    g.car.damage = Default::default();

    // A close pair used to alternate between a depth tie and an entire
    // pixel of separation. Draw the nearer tree first to catch a tie that
    // favours the last draw. Only the rear tree crosses a pixel boundary.
    let origin = g.camera;
    g.car.pos = origin + V(-12., 0.).rot(-ANGLE);
    for (near, far) in [("pine0", "pine2"), ("pineSnow0", "pineSnow1")] {
        g.scene.sprites.clear();
        let offset = V(0., 0.36 / (PX * app::tilted(35.264).0)).rot(-ANGLE);
        put(&mut g.scene, &a, near, origin.px(), 0., 1.24, 0.);
        put(&mut g.scene, &a, far, (origin - offset).px(), 0., 1.24, 0.);
        reference.clear();
        for step in [0., 0.65, 0.12, 0.85] {
            g.camera = origin + offset * step;
            paint_clean(&mut r, &g, &a);
            r.wait();
            let pixels = r.read_picture();
            let mut core = vec![];
            for y in 248..280 {
                let start = (y * 1280 + 635) * 4;
                core.extend_from_slice(&pixels[start..start + 40]);
            }
            if reference.is_empty() {
                reference = core.clone();
            }
            assert!(
                reference == core,
                "canopy swap for {near} on subpixel pan {step}"
            );
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn beams_follow_the_car_and_switch_range() {
    let a = snowdrop::assets::load(&crate::art(), None).unwrap();
    let (adapter, device, queue) =
        pollster::block_on(snowdrop::render::open_gpu(&crate::gpu(), None)).unwrap();
    let mut r = crate::renderer(&a, &adapter, device, queue, None);
    let mut g = Game::new(&a);
    g.traffic = false;
    g.start(&a);
    g.scene.sprites.clear();
    g.camera = g.car.pos;
    let mut sample = |night, high, yaw| {
        g.night = night;
        g.high_beams = high;
        g.car.yaw = yaw;
        paint_clean(&mut r, &g, &a);
        r.wait();
        let pixels = r.read_picture();
        [160, 1120].map(|x: usize| {
            let mut total = 0;
            for row in 350..370 {
                for col in x - 10..x + 10 {
                    let index = (row * 1280 + col) * 4;
                    total += pixels[index + 1] as u32;
                }
            }
            total / 400
        })
    };
    let low = sample(true, false, -ANGLE);
    let right = sample(true, true, -ANGLE);
    let left = sample(true, true, std::f32::consts::PI - ANGLE);
    let day = sample(false, false, -ANGLE);
    assert!(
        right[1] > low[1] + 12 && left[0] > low[0] + 12,
        "beam range {low:?} {right:?} {left:?}"
    );
    assert!(
        right[0].abs_diff(low[0]) < 3 && left[1].abs_diff(low[1]) < 3,
        "light behind the car"
    );
    assert!(day[0] > low[0] && day[1] > low[1], "night ambient");
}

#[test]
#[ignore = "requires a GPU"]
fn night_fan_keeps_the_same_lighting_while_running() {
    let a = snowdrop::assets::load(&crate::art(), None).unwrap();
    let (adapter, device, queue) =
        pollster::block_on(snowdrop::render::open_gpu(&crate::gpu(), None)).unwrap();
    let mut r = crate::renderer(&a, &adapter, device, queue, None);
    let mut g = Game::new(&a);
    g.traffic = false;
    g.start(&a);
    g.scene.sprites.clear();
    g.night = true;
    g.car.yaw = -ANGLE;
    g.car.vel = V::dir(-ANGLE) * 20.;
    g.camera = g.car.pos;
    let pos = (g.camera + V(-6., 0.).rot(-ANGLE)).px();
    put(&mut g.scene, &a, "fan2", pos, 0., 1., 0.);
    // The head and torso move up one pixel per frame. Compare the same
    // texels at the old 31/32/33 material boundary and across a flash tick.
    let mut sums = Vec::new();
    for h in [0, 1, 2, 1, 0] {
        g.scene.sprites[0].alt = h as f32;
        g.clock = sums.len() as f32 * 0.1;
        paint_clean(&mut r, &g, &a);
        r.wait();
        let pixels = r.read_picture();
        let mut sum = 0;
        for y in 309..333 {
            for x in 448..460 {
                let k = ((y - h) * 1280 + x) * 4;
                sum += pixels[k + 1] as i32;
            }
        }
        sums.push(sum);
    }
    assert!(
        sums[0] > 500 && sums.iter().all(|s| (s - sums[0]).abs() < sums[0] / 10),
        "{sums:?}"
    );
}

#[test]
fn stage_edges_keep_every_visible_tile() {
    let squash = app::tilted(35.264).0;
    // Allow half a metre between samples in addition to shake and rounding.
    let sx = VIEW[0] * 0.5 / RACE_ZOOM + 16. + (CAMERA_MARGIN + 0.51) * PX;
    let sy = VIEW[1] * 0.5 / RACE_ZOOM + 16. + (CAMERA_MARGIN + 0.51) * PX * squash;
    for stage in 0..STAGES.len() {
        let road = Road::stage(stage);
        let tiles: std::collections::HashSet<_> = stage_tiles(road.route).iter().copied().collect();
        for n in -16..=road.length.ceil() as i32 + 28 {
            let p = road.at(n as f32).p.rot(ANGLE) * PX;
            for x in ((p.0 - sx) / 800.).floor() as i32..=((p.0 + sx) / 800.).floor() as i32 {
                for y in ((p.1 * squash - sy) / 800.).floor() as i32
                    ..=((p.1 * squash + sy) / 800.).floor() as i32
                {
                    assert!(
                        tiles.contains(&(x, y)),
                        "Missing tile {x},{y} on {} at {n}m",
                        STAGES[stage]
                    );
                }
            }
        }
        let h = road.at(0.);
        let focus = stage_focus(&road, h.p + h.dir.right() * 28.);
        assert!(road.nearest(focus).d.abs() <= CAMERA_MARGIN + 0.01);
    }
}
