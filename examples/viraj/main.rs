extern crate susuki as snowdrop;
#[cfg(target_arch = "wasm32")]
mod web;
use snowdrop::{
    assets::{self, Assets},
    render::{self, Renderer},
};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::{collections::HashSet, sync::Arc};
use web_time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
#[cfg(not(target_arch = "wasm32"))]
mod bench;
mod contact;
mod crowd;
mod game;
mod hud;
#[cfg(test)]
mod livery;
mod navigator;
mod physics;
mod race_art;
mod race_data;
#[cfg(not(target_arch = "wasm32"))]
mod reel;
mod sound;
#[cfg(test)]
mod sprite_baker;
mod swim;
#[cfg(test)]
mod tile_baker;
mod track;
mod world;
use game::{Game, Mode};
use physics::Input;
use world::paint;
const SIZE: (u32, u32) = (1280, 720);
const VIEW: [f32; 2] = [SIZE.0 as f32, SIZE.1 as f32];
#[cfg(not(target_arch = "wasm32"))]
fn art() -> PathBuf {
    let local = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("../Resources/art");
    if local.is_dir() {
        local
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/viraj/art")
    }
}
fn gpu() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}
fn renderer(
    a: &Assets,
    adapter: &wgpu::Adapter,
    d: wgpu::Device,
    q: wgpu::Queue,
    f: Option<wgpu::TextureFormat>,
) -> Renderer {
    Renderer::with_lighting(adapter, d, q, a, f, SIZE, include_str!("rally.wgsl")).unwrap()
}
struct Display {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    r: Renderer,
}
impl Display {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(el: &ActiveEventLoop, a: &Assets) -> Self {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Aegean Rally")
                    .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
                    .with_min_inner_size(winit::dpi::LogicalSize::new(SIZE.0, SIZE.1)),
            )
            .unwrap(),
        );
        pollster::block_on(Self::init(window, a))
    }
    async fn init(window: Arc<Window>, a: &Assets) -> Self {
        let instance = gpu();
        let surface = instance.create_surface(window.clone()).unwrap();
        let (adapter, device, queue) = render::open_gpu(&instance, Some(&surface)).await.unwrap();
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .unwrap();
        config.format = render::window_format(&surface.get_capabilities(&adapter).formats).unwrap_or(config.format);
        config.present_mode = wgpu::PresentMode::AutoVsync;
        let r = renderer(a, &adapter, device, queue, Some(config.format));
        let mut display = Self {
            window,
            surface,
            config,
            r,
        };
        display.resize();
        display
    }
    fn resize(&mut self) {
        let s = self.window.inner_size();
        let c = &mut self.config;
        c.width = s.width.max(1);
        c.height = s.height.max(1);
        self.surface.configure(&self.r.device, c);
        let (w, h) = (c.width as f32, c.height as f32);
        let scale = (w / VIEW[0]).min(h / VIEW[1]);
        self.r.blit_area = Some([
            ((w - VIEW[0] * scale) * 0.5).max(0.),
            ((h - VIEW[1] * scale) * 0.5).max(0.),
            VIEW[0] * scale,
            VIEW[1] * scale,
        ]);
    }
}
struct App {
    #[cfg(not(target_arch = "wasm32"))]
    audio: Option<sound::Output>,
    nav: navigator::Navigator,
    pads: snowdrop::pad::Pads,
    axis: i8,
    pointer: Option<[f32; 2]>,
    drag: Option<(Mode, hud::Fader)>,
    #[cfg(not(target_arch = "wasm32"))]
    smoke: bool,
    assets: std::rc::Rc<Assets>,
    #[cfg(target_arch = "wasm32")]
    pending: web::Pending,
    g: Game,
    display: Option<Display>,
    held: HashSet<KeyCode>,
    last: Instant,
}
impl App {
    fn new(a: Assets, g: Game) -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            audio: sound::Output::new(),
            nav: Default::default(),
            pads: Default::default(),
            axis: 0,
            pointer: None,
            drag: None,
            #[cfg(not(target_arch = "wasm32"))]
            smoke: std::env::args().any(|arg| arg == "--smoke"),
            assets: std::rc::Rc::new(a),
            #[cfg(target_arch = "wasm32")]
            pending: Default::default(),
            g,
            held: HashSet::new(),
            display: None,
            last: Instant::now(),
        }
    }
}
#[cfg(target_arch = "wasm32")]
fn main() {}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        if self.display.is_none() {
            web::start(self, el);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.display = Some(Display::new(el, &self.assets));
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        #[cfg(target_arch = "wasm32")]
        if let Some(display) = self.pending.borrow_mut().take() {
            self.display = Some(display);
            web::ready();
        }
        let Some(d) = &mut self.display else { return };
        use KeyCode::*;
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(_) => d.resize(),
            WindowEvent::Focused(false) => {
                #[cfg(not(target_arch = "wasm32"))]
                if self.smoke {
                    return;
                }
                navigator::speak("");
                self.held.clear();
                self.drag = None;
                if !self.g.turn_demo && matches!(self.g.mode, Mode::Start | Mode::Race) {
                    self.g.pause_row = 0;
                    self.g.show_controls = false;
                    self.g.mode = Mode::Pause;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some([x, y, w, h]) = d.r.blit_area {
                    self.pointer = Some([
                        (position.x as f32 - x) * 640. / w,
                        (position.y as f32 - y) * 360. / h,
                    ]);
                    if let (Some((mode, fader)), Some([x, _])) = (self.drag, self.pointer) {
                        if mode == self.g.mode && hud::faders_visible(&self.g) {
                            fader.drag(&mut self.g, x);
                        } else {
                            self.drag = None;
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            }
            | WindowEvent::CursorLeft { .. } => self.drag = None,
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } if matches!(self.g.mode, Mode::Garage | Mode::Pause) && !self.g.turn_demo => {
                if let Some([x, y]) = self.pointer {
                    if let Some(fader) = hud::fader_hit(&self.g, x, y) {
                        self.drag = Some((self.g.mode, fader));
                        fader.drag(&mut self.g, x);
                        return;
                    }
                    if let Some(key) = hud::menu_key(&self.g, x, y) {
                        self.g.key(key, &self.assets);
                        return;
                    }
                    if self.g.mode != Mode::Garage {
                        return;
                    }
                    if (245.0..320.).contains(&y) && (15.0..625.).contains(&x) {
                        self.g.selected = if self.g.selected >= physics::LEGENDS {
                            physics::LEGENDS + ((x - 15.) / 306.) as usize
                        } else {
                            self.g.selected / physics::PAGE * physics::PAGE
                                + ((x - 15.) / 102.) as usize
                        };
                    } else if (317.0..392.).contains(&x) && (218.0..236.).contains(&y) {
                        self.g.key(KeyL, &self.assets);
                    } else if x >= 421. && (10.0..39.).contains(&y) {
                        self.g.key(KeyB, &self.assets);
                    } else if x >= 440. && x <= 622. && (326.0..348.).contains(&y) {
                        self.g.key(Enter, &self.assets);
                    } else if x >= 420. && (165.0..230.).contains(&y) {
                        self.g.key(KeyS, &self.assets);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else {
                    return;
                };
                if event.state == ElementState::Released {
                    self.held.remove(&k);
                    return;
                }
                if event.repeat {
                    return;
                }
                self.held.insert(k);
                if k == KeyF {
                    use winit::window::Fullscreen;
                    d.window.set_fullscreen(if d.window.fullscreen().is_none() {
                        Some(Fullscreen::Borderless(None))
                    } else {
                        None
                    });
                }
                self.g.key(k, &self.assets);
                #[cfg(target_arch = "wasm32")]
                web::zoom(self.g.turn_demo);
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
                self.last = now;
                let down = |k| self.held.contains(&k) as u8 as f32;
                let pad = self.pads.poll();
                let axis = if pad.mv[0].abs() > 0.6 {
                    pad.mv[0].signum() as i8
                } else {
                    0
                };
                if self.g.mode == Mode::Garage {
                    if axis != 0 && self.axis == 0 {
                        self.g.key(if axis > 0 { KeyD } else { KeyA }, &self.assets);
                    }
                    if pad.up || pad.down {
                        self.g.key(if pad.up { KeyW } else { KeyS }, &self.assets);
                    }
                }
                if self.g.mode == Mode::Pause && !self.g.turn_demo {
                    if pad.up || pad.down {
                        self.g
                            .key(if pad.up { ArrowUp } else { ArrowDown }, &self.assets);
                    }
                    if axis != 0 && self.axis == 0 {
                        self.g
                            .key(if axis > 0 { ArrowRight } else { ArrowLeft }, &self.assets);
                    }
                }
                self.axis = axis;
                if pad.restart {
                    self.g.key(Escape, &self.assets);
                }
                if pad.primary {
                    self.g.key(Enter, &self.assets);
                    #[cfg(target_arch = "wasm32")]
                    web::zoom(self.g.turn_demo);
                }
                if pad.secondary && self.g.mode != Mode::Race {
                    self.g.key(KeyG, &self.assets);
                }
                // Keep the countdown and simulation frozen while a new grid downloads.
                #[cfg(target_arch = "wasm32")]
                if !web::grid_ready(&self.g) {
                    return;
                }
                self.g.service.held =
                    down(KeyE) > 0. && self.g.mode == Mode::Race && !self.g.turn_demo;
                self.g.tick(
                    dt,
                    Input {
                        gas: down(KeyW).max(down(ArrowUp)).max(-pad.mv[1]),
                        brake: down(KeyS).max(down(ArrowDown)).max(pad.mv[1]),
                        steer: (down(KeyD).max(down(ArrowRight)) - down(KeyA).max(down(ArrowLeft))
                            + pad.mv[0])
                            .clamp(-1., 1.),
                        hand: down(Space) > 0. || pad.secondary,
                    },
                );
                if let Some(line) = self.nav.update(&self.g) {
                    navigator::speak(&line);
                }
                if self.g.turn_demo && self.g.mode == Mode::Finish {
                    self.g.start_turns(&self.assets, self.g.selected);
                }
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(audio) = &mut self.audio {
                    let progress = audio.update(
                        sound::parameters(&self.g),
                        sound::music_gain(&self.g),
                        self.g.copilot_gain(),
                        (self.g.radio_errors < sound::SONGS.len())
                            .then_some(self.g.playlist.current()),
                    );
                    if self.g.radio_errors < sound::SONGS.len() {
                        self.g.radio_progress(progress);
                    }
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let (file, _, trim) = sound::SONGS[self.g.playlist.current()];
                    let progress = web::audio(
                        &sound::parameters(&self.g),
                        sound::music_gain(&self.g),
                        self.g.copilot_gain(),
                        file,
                        trim,
                        sound::SONGS[self.g.playlist.next()].0,
                    );
                    if self.g.radio_errors < sound::SONGS.len() {
                        self.g.radio_progress(progress);
                    }
                }
                match d.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                        paint(
                            &mut d.r,
                            &self.g,
                            &self.assets,
                            Some(&t.texture.create_view(&Default::default())),
                        );
                        d.r.queue.present(t);
                        #[cfg(not(target_arch = "wasm32"))]
                        if self.smoke {
                            if self.g.mode == Mode::Garage {
                                self.g.key(Enter, &self.assets);
                                self.g.time = 0.;
                                self.g.muted = true;
                                self.held.insert(KeyW);
                            } else if self.g.time > 0.45 {
                                println!("Window OK, speed {:.1} m/s", self.g.car.vel.len());
                                println!("Audio output available: {}", self.audio.is_some());
                                el.exit();
                            }
                        }
                    }
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        d.resize()
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(d) = &self.display {
            d.window.request_redraw();
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut a = assets::load(&art(), None).unwrap();
    swim::install(&mut a.sprites);
    let mut g = Game::new(&a);
    match std::env::args().nth(1).as_deref() {
        Some("--preview") => {
            let out = PathBuf::from("out/viraj");
            std::fs::create_dir_all(&out).unwrap();
            race_art::lineup(&a, &out);
            let (adapter, device, queue) =
                pollster::block_on(render::open_gpu(&gpu(), None)).unwrap();
            let mut r = renderer(&a, &adapter, device, queue, None);
            if std::env::args().nth(2).as_deref() == Some("--turns") {
                return reel::turns(&a, &mut g, &mut r);
            }
            if std::env::args().nth(2).as_deref() == Some("--motion") {
                return reel::motion(&a, &mut g, &mut r);
            }
            match std::env::args().nth(2).as_deref() {
                Some("--reel") => return reel::record(&a, &mut g, &mut r, false),
                Some("--short") => return reel::short(&a, &mut g, &mut r),
                Some("--modern") => return reel::record(&a, &mut g, &mut r, true),
                _ => {}
            }
            let mut save = |g: &Game, id: &str| {
                paint(&mut r, g, &a, None);
                r.wait();
                snowdrop::app::save_shot(
                    &out.join(format!("{id}.png")),
                    &r.read_picture(),
                    SIZE.0,
                    SIZE.1,
                    1,
                )
                .unwrap()
            };
            if std::env::args().nth(2).as_deref() == Some("--service") {
                g.start(&a);
                g.mode = Mode::Race;
                g.time = 24.;
                g.progress = g.road.pits[0];
                g.sector = (g.progress * track::SECTORS as f32 / g.road.length) as usize;
                g.car = g.road.start(g.progress);
                g.car.damage.panels[0] = 0.58;
                g.camera = g.car.pos;
                save(&g, "pit-entry");
                g.service.held = true;
                for _ in 0..87 {
                    g.tick(1. / 60., Input::default());
                }
                save(&g, "pit-stop");
                g.night = true;
                save(&g, "pit-night");
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--radio") {
                for (id, name) in [
                    (5, "classics"),
                    (7, "group-b"),
                    (12, "modern"),
                    (18, "2000s"),
                    (25, "legends"),
                ] {
                    g.selected = id;
                    save(&g, &format!("garage-{name}"));
                }
                g.selected = 9;
                g.road = track::Road::stage(7);
                save(&g, "radio");
                while g.playlist.current() != 4 {
                    g.playlist.step(false);
                }
                g.song_progress = 0.41;
                save(&g, "radio-alt");
                g.start(&a);
                save(&g, "flags");
                g.mode = Mode::Pause;
                g.car.damage.panels = [0.53, 0., 0.1, 0.];
                g.time = 74.26;
                g.progress = 2300.;
                save(&g, "pause");
                g.show_controls = true;
                save(&g, "pause-controls");
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--field") {
                for (id, stage) in [(9, 0), (5, 7), (13, 8), (24, 9)] {
                    g.selected = id;
                    g.road = track::Road::stage(stage);
                    g.mode = Mode::Garage;
                    g.traffic = true;
                    g.night = false;
                    save(&g, &format!("team-{stage}"));
                    g.start(&a);
                    g.time = 0.;
                    g.mode = Mode::Race;
                    g.night = true;
                    save(&g, &format!("crowd-{stage}"));
                    g.night = false;
                    for tick in 1..=310 {
                        g.tick(
                            1. / 60.,
                            Input {
                                gas: 1.,
                                ..Default::default()
                            },
                        );
                        if tick == 126 {
                            save(&g, &format!("field-{stage}"));
                        }
                    }
                    save(&g, &format!("road-{stage}"));
                }
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--dust") {
                for (id, stage, traffic) in [
                    (7, 0, false),
                    (4, 5, false),
                    (18, 1, false),
                    (25, 6, false),
                    (24, 0, true),
                ] {
                    g.selected = id;
                    g.traffic = traffic;
                    g.road = track::Road::stage(stage);
                    g.start(&a);
                    g.time = 0.;
                    g.mode = Mode::Race;
                    let mut slide = false;
                    let mut front = false;
                    for frame in 0..4000 {
                        g.tick(1. / 60., g.pilot());
                        if frame == 224 {
                            save(&g, &format!("trail-{id}"));
                        }
                        if frame > 200 && !slide && g.car.slip > 2.65 && g.car.ride.air == 0. {
                            save(&g, &format!("slide-{id}"));
                            slide = true;
                        }
                        if !front
                            && (g.car.yaw + world::ANGLE).sin() > 0.58
                            && g.car.vel.len() > 14.
                        {
                            save(&g, &format!("approach-{id}"));
                            g.night = true;
                            save(&g, &format!("beam-{id}"));
                            g.night = false;
                            front = true;
                        }
                        if (frame >= 224 && slide && front) || g.mode == Mode::Finish {
                            break;
                        }
                    }
                }
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--notes") {
                g.selected = 24;
                save(&g, "memo");
                g.traffic = true;
                g.road = track::Road::stage(0);
                g.start(&a);
                g.time = 0.;
                g.mode = Mode::Race;
                for _ in 0..230 {
                    g.tick(1. / 60., g.pilot());
                }
                g.night = true;
                save(&g, "night-grid");
                g.night = false;
                g.car.damage.panels = [0.58, 0.12, 0., 0.04];
                g.car.damage.last = 0;
                save(&g, "damage-map");
                g.traffic = false;
                for stage in [0, 6] {
                    g.road = track::Road::stage(stage);
                    g.start(&a);
                    g.mode = Mode::Race;
                    g.time = 0.;
                    let mut single = false;
                    let mut linked = false;
                    for _ in 0..16000 {
                        g.tick(1. / 60., g.pilot());
                        if g.mode == Mode::Finish || (single && linked) {
                            break;
                        }
                        if let Some((_, next)) = g.road.pace_notes(g.progress, g.car.vel.len()) {
                            if !single && next.is_none() {
                                save(&g, &format!("note-{stage}"));
                                single = true;
                            }
                            if !linked && next.is_some() {
                                save(&g, &format!("into-{stage}"));
                                linked = true;
                            }
                        }
                    }
                }
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--legends") {
                for id in physics::LEGENDS..physics::CARS.len() {
                    g.selected = id;
                    g.mode = Mode::Garage;
                    g.night = false;
                    g.road = track::Road::stage(if id == 24 { 6 } else { 4 });
                    save(&g, &format!("garage-{id}"));
                    g.traffic = true;
                    g.start(&a);
                    g.mode = Mode::Race;
                    g.time = 0.;
                    for _ in 0..247 {
                        g.tick(1. / 60., g.pilot());
                    }
                    save(&g, &format!("race-{id}"));
                    g.night = true;
                    save(&g, &format!("lights-{id}"));
                }
                g.selected = 24;
                g.night = false;
                g.traffic = false;
                g.road = track::Road::stage(6);
                g.start(&a);
                g.mode = Mode::Race;
                g.time = 4.;
                g.car = g.road.start(60.);
                let h = g.road.at(60.);
                let side = h.dir.right();
                g.car.pos = h.p + side * 7.1;
                g.camera = g.car.pos;
                g.car.damage.panels[0] = 0.58;
                save(&g, "treeline");
                g.car.pos = h.p + side * 9.5;
                g.camera = g.car.pos;
                save(&g, "canopy");
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--night") {
                for id in 18..24 {
                    g.selected = id;
                    g.mode = Mode::Garage;
                    g.night = true;
                    save(&g, &format!("garage-{id}"));
                }
                for (id, stage) in [(5, 0), (18, 0), (19, 3), (20, 6), (21, 5), (22, 1), (23, 4)] {
                    g.selected = id;
                    g.traffic = id == 19;
                    g.road = track::Road::stage(stage);
                    g.start(&a);
                    g.mode = Mode::Race;
                    g.time = 0.;
                    for _ in 0..162 {
                        g.tick(1. / 60., g.pilot());
                    }
                    g.night = true;
                    save(&g, &format!("night-{id}"));
                    if id == 18 {
                        g.high_beams = false;
                        save(&g, "dipped");
                        g.high_beams = true;
                    }
                    g.night = false;
                    save(&g, &format!("day-{id}"));
                    if id == 5 || id == 18 {
                        g.camera = g.car.pos;
                        g.car.yaw = -std::f32::consts::FRAC_PI_2 - world::ANGLE;
                        save(&g, &format!("rear-{id}"));
                        g.night = true;
                        g.car.yaw += std::f32::consts::PI;
                        save(&g, &format!("lamps-{id}"));
                    }
                }
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--launch") {
                g.selected = 5;
                g.traffic = false;
                g.start(&a);
                let full = Input {
                    gas: 1.,
                    ..Default::default()
                };
                for i in 0..196 {
                    g.tick(1. / 60., if i < 144 { Input::default() } else { full });
                    if i == 177 {
                        save(&g, "grid");
                    }
                }
                save(&g, "boost");
                for id in [5, 9] {
                    g.selected = id;
                    g.start(&a);
                    g.mode = Mode::Race;
                    g.time = 4.;
                    g.camera = g.car.pos;
                    g.car.yaw = -std::f32::consts::FRAC_PI_2 - world::ANGLE;
                    save(&g, &format!("hatch-{id}"));
                }
                g.selected = 9;
                g.start(&a);
                g.time = 2.;
                // Aim at a real outside barrier, not a random gap or a tape.
                let wall = a.sprites.sheet("wall").unwrap();
                let hit = g
                    .scene
                    .sprites
                    .iter()
                    .filter(|o| o.sheet == wall)
                    .map(|o| {
                        g.road
                            .nearest(physics::V(o.pos[0], o.pos[1]) * (1. / physics::PX))
                    })
                    .find(|h| (h.dir.right() * h.d).rot(world::ANGLE).1 > 2.)
                    .unwrap();
                g.progress = hit.s;
                g.sector = (hit.s / g.road.length * track::SECTORS as f32) as usize;
                g.camera = hit.p;
                g.car = g.road.start(hit.s);
                g.car.yaw = (hit.dir.right() * hit.d).angle();
                g.car.vel = physics::V::dir(g.car.yaw) * 24.;
                let mut frames = 0;
                for _ in 0..110 {
                    g.tick(1. / 60., Input::default());
                    if g.car.damage.total() > 0. {
                        frames += 1;
                        if matches!(frames, 4 | 14 | 32 | 68) {
                            save(&g, &format!("strike-{frames}"));
                        }
                    }
                }
                assert!(frames >= 68);
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--stages") {
                for stage in 0..track::STAGES.len() {
                    g.road = track::Road::stage(stage);
                    g.selected = [4, 5, 7, 2, 9, 12, 13, 5, 13, 19][stage];
                    g.mode = Mode::Garage;
                    g.traffic = false;
                    save(&g, &format!("select-{stage}"));
                    g.start(&a);
                    g.time = 0.;
                    let mut saved = 0;
                    let mut jump = false;
                    for _ in 0..24000 {
                        g.tick(1. / 60., g.pilot());
                        if stage >= 5 && !jump && g.car.ride.air > 0.37 {
                            save(&g, &format!("jump-{stage}"));
                            jump = true;
                        }
                        if saved == 0 && g.progress > if stage == 2 { 760. } else { 125. } {
                            save(&g, &format!("route-{stage}"));
                            saved = 1;
                        }
                        if saved == 1 && g.progress > g.road.length - 13. {
                            save(&g, &format!("gate-{stage}"));
                            saved = 2;
                        }
                        if g.mode == Mode::Finish {
                            break;
                        }
                    }
                    assert_eq!(g.mode, Mode::Finish);
                    save(&g, &format!("result-{stage}"));
                }
                return;
            }
            if std::env::args().nth(2).as_deref() == Some("--dakar") {
                g.selected = 4;
                g.traffic = false;
                g.start(&a);
                g.mode = Mode::Race;
                g.time = 1.6;
                g.car = g.road.start(12.);
                g.camera = g.car.pos;
                for (id, angle) in [
                    ("rear", -0.68),
                    ("front", 2.46),
                    ("nose", 1.571),
                    ("side", 0.),
                    ("tail", -1.571),
                    ("opposite", 0.79),
                ] {
                    g.car.yaw = angle - world::ANGLE;
                    save(&g, &format!("dakar-{id}"));
                }
                return;
            }
            g.selected = 4;
            reel::overtake(&mut g, &a);
            for tick in 0..340 {
                g.tick(
                    1. / 60.,
                    Input {
                        gas: 1.,
                        ..Default::default()
                    },
                );
                if tick == 120 {
                    save(&g, "rivals");
                }
                if g.car.damage.total() > 0. {
                    for _ in 0..5 {
                        g.tick(1. / 60., Input::default());
                    }
                    save(&g, "contact");
                    break;
                }
            }
            reel::verge(&mut g, &a);
            for tick in 0..65 {
                g.tick(1. / 60., Input::default());
                if tick == 29 {
                    save(&g, "escape");
                }
            }
            save(&g, "ribbon");
            g.mode = Mode::Garage;
            g.traffic = true;
            for i in 0..physics::CARS.len() {
                g.selected = i;
                save(&g, &format!("garage{i}"));
            }
            g.traffic = false;
            for i in 0..physics::CARS.len() {
                g.selected = i;
                g.start(&a);
                g.time = 0.;
                for _ in 0..[147, 285, 405, 510, 165, 325][i % physics::PAGE] {
                    g.tick(1. / 60., g.pilot());
                }
                save(&g, &format!("stage{i}"));
            }
            // Capture a real barrier strike using the normal fixed-step solver.
            g.selected = 7;
            g.start(&a);
            g.time = 0.;
            for frame in 0..540 {
                g.tick(
                    1. / 60.,
                    Input {
                        gas: 1.,
                        ..Default::default()
                    },
                );
                if frame == 255 {
                    save(&g, "quattro");
                }
                if g.car.damage.total() > 0. {
                    save(&g, "impact");
                    for _ in 0..22 {
                        g.tick(1. / 60., Input::default());
                    }
                    save(&g, "damage");
                    break;
                }
            }
            // Start the stress shot on a straight facing the right barrier.
            g.start(&a);
            g.time = 2.;
            let hit = g.road.at(20.);
            g.progress = hit.s;
            g.camera = hit.p;
            g.car = g.road.start(hit.s);
            g.car.yaw = hit.dir.angle() + 1.29;
            g.car.vel = physics::V::dir(g.car.yaw) * 23.;
            for _ in 0..35 {
                g.tick(1. / 60., Input::default());
            }
            save(&g, "front-damage");
            g.mode = Mode::Pause;
            save(&g, "pause");
            g.selected = 6;

            g.start(&a);
            g.time = 0.;
            for (at, name) in [
                (16., "approach"),
                (37., "bumps"),
                (64., "crest"),
                (78., "jump"),
            ] {
                for _ in 0..900 {
                    if g.progress >= at {
                        break;
                    }
                    g.tick(1. / 60., g.pilot());
                }
                save(&g, name);
            }
            for _ in 0..60 {
                g.tick(1. / 60., g.pilot());
                if g.car.ride.air > 0.14 {
                    save(&g, "group-b-jump");
                    break;
                }
            }
            for _ in 0..5200 {
                g.tick(1. / 60., g.pilot());
                if g.progress > 661. {
                    save(&g, "spectators");
                    break;
                }
            }
            g.mode = Mode::Garage;
            g.selected = 5;
            g.start(&a);
            save(&g, "start");
            g.time = 0.;
            for i in 0..18000 {
                g.tick(1. / 60., g.pilot());
                if [149, 225, 314, 525, 1330].contains(&i) {
                    save(&g, &format!("race{i}"));
                }
                if !g.diag && g.car.ride.air > 0.18 {
                    g.diag = true;
                    save(&g, "air");
                }
                if g.mode == Mode::Finish {
                    save(&g, "finish");
                    break;
                }
            }
            g.road = track::Road::new(true);
            g.start(&a);
            g.time = 0.;
            g.diag = false;
            for _ in 0..280 {
                g.tick(1. / 60., g.pilot());
            }
            save(&g, "rain");
            for _ in 0..8000 {
                g.tick(1. / 60., g.pilot());
                if g.progress > g.road.along(track::BUMPS[0]) - 6. {
                    save(&g, "wet-bumps");
                    break;
                }
            }
        }
        Some("--bench") => {
            if !bench::run(&a, &mut g) {
                std::process::exit(1);
            }
        }
        // Only these open a window.
        None | Some("--smoke") => EventLoop::new()
            .unwrap()
            .run_app(&mut App::new(a, g))
            .unwrap(),
        Some(other) => {
            let help = matches!(other, "--help" | "-h");
            if !help {
                eprintln!("There is no {other}.");
            }
            println!("{}", bench::HELP);
            std::process::exit(if help { 0 } else { 2 });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_launch() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.traffic = false;
        let mut run = |at: usize, brake: bool| {
            g.start(&a);
            assert_eq!(g.car.launch, 0.);
            let start = g.car.pos;
            let idle = sound::parameters(&g)[0];
            for i in 0..240 {
                g.tick(
                    1. / 60.,
                    Input {
                        gas: if i >= at { 1. } else { 0. },
                        hand: brake && i < 182,
                        ..Default::default()
                    },
                );
                if i == 176 {
                    assert_eq!((g.car.pos - start).len(), 0.);
                    assert_eq!(g.car.vel.len(), 0.);
                    if at <= 144 {
                        assert!(sound::parameters(&g)[0] > idle + 70.);
                    }
                    let rpm = g.car.engine(g.spec());
                    g.key(KeyCode::Escape, &a);
                    g.tick(0.25, Input::default());
                    assert_eq!(g.car.engine(g.spec()), rpm);
                    g.key(KeyCode::Escape, &a);
                }
            }
            let speed = g.car.vel.len();
            let boost = g.car.launch > 0.;
            for _ in 0..36 {
                g.tick(1. / 60., Input::default());
            }
            assert_eq!(g.car.launch, 0.);
            (speed, boost)
        };
        let early = run(0, false);
        let hit = run(144, false);
        let late = run(173, false);
        println!("Launch speed after 1s: early {early:?}, yellow {hit:?}, late {late:?}");
        assert!(!early.1 && hit.1 && !late.1 && !run(144, true).1);
        assert!(hit.0 > early.0 * 1.15 && hit.0 > late.0 * 1.15);
    }
    #[test]
    fn rivals_run_to_the_finish() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.traffic = true;
        g.selected = 24;
        for stage in 0..track::STAGES.len() {
            g.road = track::Road::stage(stage);
            g.start(&a);
            g.time = 0.;
            g.mode = Mode::Race;
            let mut peaks = [0f32; 3];
            let mut order = Vec::new();
            for frame in 0..(g.road.length * 5.5) as usize {
                g.tick(1. / 60., Input::default());
                assert!((1..=4).contains(&g.place()));
                if frame == 480 {
                    for (i, r) in g.rivals.iter().enumerate() {
                        assert!(
                            r.progress > 76.,
                            "{stage} rival {i} too slow {}",
                            r.progress
                        );
                    }
                }
                for r in &g.rivals {
                    let k = [25, 4, 5].iter().position(|&id| r.id == id).unwrap();
                    peaks[k] = peaks[k].max(r.car.vel.len() * 3.6);
                }
                while order.len() < g.rivals_home {
                    order.push(frame / 60);
                }
                if g.rivals.is_empty() {
                    break;
                }
            }
            println!("stage {stage} finish {order:?} peak {peaks:?}");
            assert_eq!(
                g.rivals_home,
                3,
                "stage {stage}, progress {:?}",
                g.rivals.iter().map(|r| r.progress).collect::<Vec<_>>()
            );
            assert!(peaks.iter().all(|v| *v > 85.));
        }
    }
    #[test]
    fn sprites_and_contacts() {
        let a = assets::load(&art(), None).unwrap();
        assert_eq!(a.slice_count, 0);
        println!(
            "Sprite atlas {} by {}",
            a.sprites.atlas_w, a.sprites.atlas_h
        );
        assert!(a.sprites.atlas_h <= 8192);
        let mut g = Game::new(&a);
        g.selected = 4;
        reel::overtake(&mut g, &a);
        // Force a rear-end impact independent of the rivals' racing pace.
        g.rivals.truncate(1);
        g.car.vel = physics::V::dir(g.car.yaw) * 31.;
        assert!(g.scene.objects.is_empty());
        for _ in 0..340 {
            g.tick(
                1. / 60.,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
            );
            if g.car.damage.total() > 0. {
                break;
            }
        }
        let other = &g.rivals[0].car;
        assert!(g.car.damage.panels[0] > 0. && other.damage.panels[1] > 0.);
        assert!(other.vel.len() > 13.);
        assert!(other.spin.abs() + g.car.spin.abs() > 0.05);
        reel::verge(&mut g, &a);
        let fans: Vec<_> = g
            .scene
            .sprites
            .iter()
            .enumerate()
            .filter(|(_, s)| a.sprites.sheets[s.sheet].id.starts_with("fan"))
            .map(|(i, s)| (i, s.pos))
            .collect();
        for _ in 0..65 {
            g.tick(1. / 60., Input::default());
        }
        let moved = fans
            .iter()
            .filter(|&&(i, p)| {
                let s = &g.scene.sprites[i];
                (p[0] - s.pos[0]).hypot(p[1] - s.pos[1]) > physics::PX
            })
            .count();
        assert!(moved > 10);
        assert!(g
            .scene
            .sprites
            .iter()
            .any(|s| a.sprites.sheets[s.sheet].id == "fallen"));
        g.start(&a);
        assert!(g.rivals.is_empty());
        assert!(!g
            .scene
            .sprites
            .iter()
            .any(|s| a.sprites.sheets[s.sheet].id == "fallen"));
    }
    #[test]
    fn pause_and_radio() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        use KeyCode::*;
        let first = g.playlist.current();
        let second = g.playlist.next();
        assert!(sound::SONGS[0].0.ends_with("arcade-rally.mp3"));
        for (file, title, _) in sound::SONGS {
            assert!(art().join(file).is_file());
            assert!(snowdrop::ui::width(title, 1.) <= 144.);
        }
        assert_eq!(hud::menu_key(&g, 289., 226.), Some(KeyP));
        g.key(KeyO, &a);
        assert_ne!(g.playlist.current(), first);
        g.radio_progress(1.);
        assert_eq!(g.playlist.current(), first);
        g.key(Enter, &a);
        let flag = g
            .scene
            .sprites
            .iter()
            .position(|s| a.sprites.sheets[s.sheet].id == "banner4")
            .unwrap();
        let tr = &a.sprites.sheets[g.scene.sprites[flag].sheet];
        for i in 0..4 {
            let other = &a.sprites.sheets[a.sprites.sheet(&format!("banner{i}")).unwrap()];
            assert_eq!(tr.frame, other.frame);
            assert_eq!(tr.pivot, other.pivot);
            assert_eq!(tr.anims[0].dirs, other.anims[0].dirs);
        }
        g.key(Escape, &a);
        let t = g.time;
        assert_eq!(hud::menu_key(&g, 200., 117.), Some(Escape));
        assert_eq!(hud::menu_key(&g, 360., 170.), Some(KeyJ));
        g.key(ArrowUp, &a);
        g.key(Enter, &a);
        assert!(g.show_controls);
        assert_eq!(hud::menu_key(&g, 402., 170.), None);
        g.key(ArrowRight, &a);
        g.radio_progress(0.52);
        g.tick(0.1, Input::default());
        assert_eq!(
            (g.mode, g.time, g.playlist.current(), g.song_progress),
            (Mode::Pause, t, second, 0.52)
        );
        g.key(ArrowDown, &a);
        g.key(Enter, &a);
        assert_eq!(g.mode, Mode::Start);
        assert_eq!(g.playlist.current(), second);
        let third = g.playlist.next();
        g.radio_progress(-1.);
        assert_eq!(g.playlist.current(), third);
        g.radio_progress(0.2);
        assert_eq!(g.radio_errors, 0);
    }
    #[test]
    fn controls() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        use KeyCode::*;
        assert_eq!(g.selected, physics::PAGE);
        assert!(sound::music_gain(&g) > 0.);
        g.key(KeyJ, &a);
        assert_eq!(sound::music_gain(&g), 0.);
        g.key(KeyJ, &a);
        g.key(KeyM, &a);
        assert_eq!(sound::music_gain(&g), 0.);
        g.key(KeyM, &a);
        g.key(KeyB, &a);
        assert_eq!(g.selected, 2 * physics::PAGE);
        g.key(KeyB, &a);
        assert_eq!(g.selected, 3 * physics::PAGE);
        g.key(KeyB, &a);
        assert_eq!(g.selected, physics::LEGENDS);
        g.key(KeyB, &a);
        assert_eq!(g.selected, 0);
        g.key(KeyL, &a);
        assert!(g.night && g.high_beams);
        g.key(KeyH, &a);
        assert!(!g.high_beams);
        g.key(KeyA, &a);
        assert_eq!(g.selected, physics::CARS.len() - 1);
        g.key(KeyS, &a);
        assert!(g.road.wet);
        g.key(Enter, &a);
        g.key(KeyK, &a);
        assert!(sound::music_gain(&g) > 0.);
        assert_eq!(&sound::parameters(&g)[1..5], &[0.; 4]);
        assert!(sound::parameters(&g)[6..].iter().any(|&v| v > 0.));
        g.key(KeyK, &a);
        assert!(sound::parameters(&g)[0] > 0.);
        for _ in 0..220 {
            g.tick(
                1. / 60.,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
            );
        }
        assert!(g.car.vel.len() > 1.);
        g.key(Escape, &a);
        let t = g.time;
        g.tick(1., Input::default());
        assert_eq!(g.time, t);
        g.key(Escape, &a);
        g.key(KeyR, &a);
        assert_eq!(g.time, t);
        assert_eq!(g.recovery, 0.);
        for _ in 0..360 {
            g.tick(
                1. / 60.,
                Input {
                    hand: true,
                    ..Default::default()
                },
            );
        }
        let stopped = g.time;
        assert_eq!(g.car.vel.len(), 0.);
        g.key(KeyR, &a);
        assert_eq!(g.time, stopped + 2.);
        g.key(Escape, &a);
        g.key(KeyG, &a);
        assert_eq!(g.mode, Mode::Garage);
    }
    #[test]
    fn barrier_and_recovery() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.traffic = false;
        g.selected = 7;
        g.start(&a);
        g.time = 0.;
        for _ in 0..540 {
            g.tick(
                1. / 60.,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
            );
            if g.car.damage.total() > 0. {
                break;
            }
        }
        let panels = g.car.damage.panels;
        println!("Barrier hit {:?}, {:.1} metres", panels, g.progress);
        assert!(g.car.damage.total() > 0.);
        g.key(KeyCode::KeyR, &a);
        assert_eq!(panels, g.car.damage.panels);
        g.start(&a);
        assert_eq!(g.car.damage.total(), 0.);
    }
    #[test]
    fn fragments_on_both_sides() {
        use physics::*;
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.traffic = false;
        g.start(&a);
        let roadside = contact::Roadside::new(&a, &g.scene);
        let mut p = Car::default();
        p.vel = V(27., 0.);
        let mut other = Car::default();
        other.pos = V(4., 0.);
        roadside.cars(&mut p, 5, &mut other, 9, &mut g.scene);
        for id in ["bumper", "lens", "glass"] {
            let part = a.sprites.sheet(id).unwrap();
            for side in [-1., 1.] {
                assert!(g.scene.effects.particles.iter().any(|d| d.kind == part
                    && d.vel[1] * side > 0.
                    && d.vel[2] > 0.
                    && d.spin.abs() > 0.));
            }
        }
        let panels = p.damage.panels;
        for _ in 0..180 {
            g.scene.effects.update(1. / 60.);
        }
        assert!(g.scene.effects.particles.is_empty());
        assert!(panels[0] > 0.5 && other.damage.panels[1] > 0.5);
    }
    #[test]
    fn panel_damage() {
        use physics::*;
        for (i, direction) in [V(1., 0.), V(-1., 0.), V(0., -1.), V(0., 1.)]
            .into_iter()
            .enumerate()
        {
            let mut d = Damage::default();
            d.hit(direction, 1.);
            assert_eq!(d.total(), 0.);
            d.hit(direction, 6.);
            assert!(d.panels[i] > 0.);
            let scrape = d.total();
            d.hit(direction, 24.);
            assert_eq!(scrape, d.total());
            d.impact = 0.;
            d.hit(direction, 24.);
            assert!(d.panels[i] > scrape * 2.);
        }
        let mut healthy = Car::default();
        let mut hit = Car::default();
        hit.damage.hit(V(1., 0.), 21.);
        let input = Input {
            gas: 1.,
            ..Default::default()
        };
        for _ in 0..1200 {
            for car in [&mut healthy, &mut hit] {
                car.step(&CARS[7], input, [0.; 4], [1.; 4]);
            }
        }
        assert!(hit.vel.len() < healthy.vel.len() * 0.9);
    }
    #[test]
    fn high_speed_peugeot_lands_after_cappadocia_crest() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.road = track::Road::stage(5);
        g.selected = 8;
        g.traffic = false;
        g.start(&a);
        g.time = 0.;
        g.progress = g.road.crests[0].0 - 27.;
        g.car = g.road.start(g.progress);
        g.car.vel = physics::V::dir(g.car.yaw) * 37.;
        let mut apex = 0_f32;
        for _ in 0..184 {
            g.tick(
                1. / 60.,
                Input {
                    gas: 1.,
                    ..Default::default()
                },
            );
            apex = apex.max(g.car.ride.z);
            assert!(g.car.ride.pitch.abs() < 0.4);
        }
        assert!(apex > 3. && g.longest_jump > 40.);
        assert_eq!(g.car.damage.total(), 0.);
        assert!(g.car.ride.z.abs() < 0.3);
    }

    #[test]
    fn stage() {
        check_runs(0..7);
    }
    #[test]
    fn asphalt_runs() {
        check_runs(7..track::STAGES.len());
    }
    fn check_runs(stages: std::ops::Range<usize>) {
        let a = assets::load(&art(), None).unwrap();
        for stage in stages {
            for i in 0..physics::CARS.len() {
                let mut g = Game::new(&a);
                g.traffic = false;
                g.road = track::Road::stage(stage);
                let wet = g.road.wet;
                g.selected = i;
                g.start(&a);
                assert!(sound::parameters(&g)[0] > 0.);
                let mut air = 0f32;
                let mut jumps = vec![false; g.road.crests.len()];
                let mut excursion = 0f32;
                let mut peak = 0f32;

                for _ in 0..24000 {
                    g.tick(1. / 60., g.pilot());
                    if g.mode == Mode::Finish {
                        break;
                    }
                    peak = peak.max(g.car.vel.len() * 3.6);
                    assert!(
                        g.recovery == 0.,
                        "stage {stage} car {i} at {} max offset {excursion}",
                        g.progress
                    );
                    air = air.max(g.car.ride.air);
                    if g.car.ride.air > 0.22 {
                        for (jump, &(s, _, _)) in jumps.iter_mut().zip(&g.road.crests) {
                            *jump |= (g.progress - g.road.along(s)).abs() < 18.;
                        }
                    }
                    let offset = g.road.nearest(g.car.pos).d.abs();
                    excursion = excursion.max(offset);
                }
                println!("{} wet={wet} s={:.1}/{:.1} time={:.2} peak={peak:.1} max_air={air:.2} excursion={excursion:.1}",g.spec().name,g.progress,g.road.length,g.time);
                assert_eq!(g.mode, Mode::Finish);
                assert!(excursion < track::WIDTH);
                assert_eq!(g.car.damage.total(), 0.);
                assert!(peak > if wet { 90. } else { 105. });
                assert!(air > 0.15);
                if g.road.asphalt() {
                    assert!(g.road.length > 4800. && jumps.len() >= 5);
                    assert!(peak > 110.);
                } else if stage >= 5 {
                    assert!(g.road.length > 3500. && jumps.len() >= 15);
                    assert!(
                        jumps.iter().all(|v| *v),
                        "{} {} {jumps:?}",
                        stage,
                        g.spec().model
                    );
                    assert!(g.longest_jump > 12. && air > 0.55);
                }
            }
        }
    }

    #[test]
    fn point_to_point_stages() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.traffic = false;
        g.key(KeyCode::KeyW, &a);
        assert_eq!(g.road.stage, track::STAGES.len() - 1);
        g.key(KeyCode::KeyS, &a);
        g.start(&a);
        for id in 0..track::STAGES.len() {
            assert_eq!(g.road.stage, id);
            let len = g.road.length;
            let start = g.road.at(0.);
            let finish = g.road.at(len);
            assert!((finish.p - start.p).len() > 100.);
            for d in [-5., len + 8.] {
                assert!((g.road.nearest(g.road.at(d).p).s - d).abs() < 0.01);
            }
            // Reversing past the start apron must not become a completed lap.
            g.time = 0.;
            g.progress = -12.1;
            g.car = g.road.start(g.progress);
            g.tick(1. / 60., Input::default());
            assert!(g.progress < -12.);
            assert_eq!(g.recovery, 0.);
            assert_eq!(g.sector, 0);
            // Missing a gate leaves the car in place until the driver chooses recovery.
            g.progress = len / track::SECTORS as f32 + 1.2;
            g.car = g.road.start(g.progress);
            g.tick(1. / 60., Input::default());
            assert_eq!(g.sector, 0);
            assert!(g.missed_gate && g.recovery == 0.);
            assert!(g.road.nearest(g.car.pos).s > len / track::SECTORS as f32);
            g.key(KeyCode::KeyR, &a);
            assert!(g.progress < len / track::SECTORS as f32);
            assert!(g.recovery > 0.);
            // Cross the last timing line from the approach.
            g.sector = track::SECTORS - 1;
            g.time = 60. + id as f32;
            g.progress = len - 0.1;
            g.car = g.road.start(g.progress);
            g.car.vel = finish.dir * 14.;
            g.tick(1. / 30., Input::default());
            assert_eq!(g.mode, Mode::Finish);
            assert_eq!(g.best[id], g.time);
            g.key(KeyCode::KeyN, &a);
        }
        assert_eq!(g.mode, Mode::Finish);
        assert!(g.best.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn porsche_turns() {
        let a = assets::load(&art(), None).unwrap();
        let mut g = Game::new(&a);
        g.start_turns(&a, 4);
        assert!(g.turn_demo && g.selected == 4 && g.rivals.is_empty());
        assert_eq!(g.mode, Mode::Race);
        let yaw = g.car.yaw;
        g.key(KeyCode::Space, &a);
        g.tick(0.1, Input::default());
        assert_eq!(g.car.yaw, yaw);
        g.key(KeyCode::Space, &a);
        for _ in 0..240 {
            g.tick(1. / 60., Input::default());
        }
        assert!((g.car.yaw - yaw).abs() > 0.3);
        for _ in 0..4000 {
            g.tick(1. / 60., Input::default());
        }
        assert_eq!(g.mode, Mode::Finish);
        assert_eq!(g.best, [0.; track::STAGES.len()]);
        g.key(KeyCode::Enter, &a);
        assert!(!g.turn_demo && g.rivals.is_empty() && g.selected == 4);
        assert_eq!(g.mode, Mode::Start);
    }
}
