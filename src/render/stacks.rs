//! Rebuild the visible model table in draw order. Compare the packed layers
//! with the resident GPU table so changes to assets, tilt or order are safe.
use super::{Instance, Pod, Zeroable};
use crate::assets::{Assets, ATLAS_PAGE_ROWS, ATLAS_W};
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use wgpu::util::DeviceExt;

// Keep common 17–20 layer grass stacks in a single placement.
const BLOCK: u32 = 20;
/// Runs of shared scenery in one frame. Each costs a draw call, so a scene that mixes its objects finely stops here
/// and draws the rest the ordinary way.
pub(crate) const MAX_RUNS: usize = 256;

/// Looks up three small numbers for every object in view, where the standard hasher's safety against chosen keys is wasted.
#[derive(Default)]
pub(crate) struct ModelHasher(u64);
impl std::hash::Hasher for ModelHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_usize(b as usize));
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

/// Shared scenery with no ordinary slice in between.
#[derive(Clone, Copy)]
struct Run {
    /// How many ordinary slices are drawn before it.
    before: u32,
    /// Its first placement; it goes on to the next run's.
    first: u32,
    /// Omit trailing quads unused by every placement in this run.
    quads: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Layer {
    ltd: [f32; 4],
    rect: [u32; 4],
    misc: [i32; 4],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Placement {
    pos: [f32; 2],
    turn: [f32; 2],
    time: f32,
    first: u32,
    count: u32,
}

#[derive(Default)]
pub(crate) struct Batch {
    models: HashMap<(usize, usize, usize), (u32, u32), BuildHasherDefault<ModelHasher>>,
    layers: Vec<Layer>,
    placements: Vec<Placement>,
    runs: Vec<Run>,
    pub slices: usize,
    /// The first object that could have been shared but came after the last run there was room for: an index into
    /// `Scene::objects`.
    pub ended: Option<usize>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.models.clear();
        self.layers.clear();
        self.placements.clear();
        self.runs.clear();
        self.slices = 0;
        self.ended = None;
    }
    /// Whether an object that comes after `before` ordinary slices can still be shared.
    pub fn has_room(&self, before: usize) -> bool {
        self.runs.len() < MAX_RUNS || self.runs.last().is_some_and(|r| r.before as usize == before)
    }
    pub fn runs(&self) -> usize {
        self.runs.len()
    }
    /// `before`: how many ordinary slices were written before this object. They are drawn first, so that slices at
    /// equal depth stay in the order their objects are stored.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        before: usize,
        model: (usize, usize, usize),
        pos: [f32; 2],
        angle: f32,
        time: f32,
        scratch: &mut Vec<Instance>,
        emit: impl FnOnce(&mut Vec<Instance>),
    ) {
        if self.runs.last().is_none_or(|r| r.before as usize != before) {
            self.runs.push(Run { before: before as u32, first: self.placements.len() as u32, quads: 0 });
        }
        let (mut first, mut count) = *self.models.entry(model).or_insert_with(|| {
            let start = self.layers.len() as u32;
            scratch.clear();
            emit(scratch);
            self.layers.extend(scratch.iter().map(|s| Layer {
                // Time comes from Placement, even for animated sheets.
                ltd: [s.ltd[0], 0.0, s.ltd[2], s.ltd[3]],
                rect: s.rect.map(u32::from),
                misc: s.misc.map(i32::from),
            }));
            (start, scratch.len() as u32)
        });
        let (s, c) = (angle as f64).sin_cos();
        let run = self.runs.last_mut().unwrap();
        run.quads = run.quads.max(count.min(BLOCK));
        self.slices += count as usize;
        while count != 0 {
            let n = count.min(BLOCK);
            self.placements.push(Placement {
                pos,
                turn: [c as f32, s as f32],
                time,
                first,
                count: n,
            });
            first += n;
            count -= n;
        }
    }
    // Reconstruct the vertex inputs of vs_stack, with the ordinary slices drawn between the runs, for comparison
    // with Scene::emit.
    #[cfg(test)]
    pub(crate) fn expand(&self, ordinary: &[Instance]) -> Vec<Instance> {
        let mut out = Vec::new();
        let (mut done, mut runs) = (0, self.runs.iter().peekable());
        for (n, p) in self.placements.iter().enumerate() {
            if let Some(run) = runs.next_if(|r| r.first as usize == n) {
                out.extend_from_slice(&ordinary[done..run.before as usize]);
                done = run.before as usize;
            }
            assert!(p.count <= BLOCK);
            let [c, s] = p.turn;
            for i in p.first..p.first + p.count {
                let layer = self.layers[i as usize];
                let mut ltd = layer.ltd;
                ltd[1] = p.time;
                out.push(Instance {
                    anchor: p.pos,
                    part: [0.0; 2],
                    rot: [c, s, c, s],
                    ltd,
                    rect: layer.rect.map(|n| n as u16),
                    misc: layer.misc.map(|n| n as i16),
                });
            }
        }
        out.extend_from_slice(&ordinary[done..]);
        out
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of_val(self.layers.as_slice())
            + std::mem::size_of_val(self.placements.as_slice())
    }
}

/// From original slice rectangle to its decoded RGBA origin. Only the shared
/// model table uses these addresses. Ordinary draws and release packs are unchanged.
pub(super) type Direct = HashMap<[u32; 4], [u32; 2]>;

/// Integrated GPUs can sample the common tufts with one fetch instead of
/// looking up a row span, an index and a palette colour for every fragment.
pub(super) fn ground_cover(assets: &Assets, room: u32) -> (Direct, Vec<u8>) {
    // At most 1 MiB, appended to a single page. Bound packing work even for
    // games with large rosters, and leave all other slices in their original form.
    let rows = room.min(ATLAS_PAGE_ROWS.saturating_sub(assets.atlas_h)).min(32);
    if rows == 0 || assets.atlas_layers() != 1 {
        return Default::default();
    }
    let mut rects = Direct::new();
    let mut slices = Vec::new();
    'models: for def in &assets.defs {
        if def.sway <= 0.5 || def.solid.is_some() || !def.parts.is_empty() || def.bob.is_some() {
            continue;
        }
        for s in def.paints.iter().flat_map(|p| &p.frames).flat_map(|f| &f.slices) {
            if s.w == 0 || s.h == 0 || s.x & 0x8000 == 0 || u32::from(s.h) > rows {
                continue;
            }
            let key = [s.x, s.y, s.w, s.h].map(u32::from);
            if rects.insert(key, [0; 2]).is_none() {
                slices.push((key, s));
            }
            if slices.len() == 1024 { break 'models; }
        }
    }
    let sizes: Vec<_> = slices.iter().map(|(r, _)| [r[2], r[3]]).collect();
    let Ok((places, used)) = crate::assets::pack(&sizes, ATLAS_W) else { return Default::default() };
    let mut bytes = vec![0; (ATLAS_W * used.min(rows) * 4) as usize];
    for ((key, slice), [x, y]) in slices.into_iter().zip(places) {
        if y + key[3] > rows {
            rects.remove(&key);
            continue;
        }
        rects.insert(key, [x, assets.atlas_h + y]);
        for j in 0..slice.h {
            for i in 0..slice.w {
                let Some(pixel) = assets.slice_pixel(slice, i, j) else { return Default::default() };
                let at = (((y + u32::from(j)) * ATLAS_W + x + u32::from(i)) * 4) as usize;
                bytes[at..at + 4].copy_from_slice(&pixel);
            }
        }
    }
    (rects, bytes)
}

#[cfg(test)]
#[test]
fn ground_cover_matches_the_packed_pixels_and_fits_the_upload_budget() {
    let mut assets = crate::assets::load(std::path::Path::new("assets"), None).unwrap();
    assert_eq!(ground_cover(&assets, 0), Default::default());
    for room in [1, 32, 8192] {
        let (map, data) = ground_cover(&assets, room);
        assert!(data.len() <= (room.min(32) * ATLAS_W * 4) as usize);
        assert_eq!(data.len() % (ATLAS_W as usize * 4), 0);
        if room >= 32 {
            let grass = &assets.defs[assets.def("grass").unwrap()];
            for s in &grass.paints[0].frames[0].slices {
                if s.w > 0 && s.x & 0x8000 != 0 {
                    assert!(map.contains_key(&[s.x, s.y, s.w, s.h].map(u32::from)));
                }
            }
            assert!(!map.is_empty());
        }
        for ([x, y, w, h], [u, v]) in map {
            let s = crate::assets::Slice { x: x as u16, y: y as u16, w: w as u16, h: h as u16, ..Default::default() };
            assert!(u + w <= ATLAS_W && v >= assets.atlas_h);
            for j in 0..h {
                for i in 0..w {
                    let at = (((v - assets.atlas_h + j) * ATLAS_W + u + i) * 4) as usize;
                    assert_eq!(&data[at..at + 4], &assets.slice_pixel(&s, i as u16, j as u16).unwrap());
                }
            }
        }
    }
    // Keep the 192 MiB page cap and never change layer boundaries.
    assets.atlas_h = ATLAS_PAGE_ROWS;
    assert_eq!(ground_cover(&assets, 8192), Default::default());
    assets.atlas_h = 8192;
    assert_eq!(ground_cover(&assets, 8192), Default::default());
}

pub(super) struct Gpu {
    indices: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    data: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    placements: Option<wgpu::Buffer>,
    count: u32,
    runs: Vec<Run>,
    resident: Vec<u8>,
    upload: Vec<Layer>,
    pub uploaded: usize,
}
impl Gpu {
    pub fn new(device: &wgpu::Device, slices: &wgpu::BindGroupLayout) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stack layers"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shared stacks"),
            bind_group_layouts: &[Some(slices), Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shared stacks"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../shaders/slices.wgsl"),
                    "\n",
                    include_str!("../shaders/stacks.wgsl")
                )
                .into(),
            ),
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32, 4 => Uint32];
        let pipeline = super::slice_pipeline(
            device,
            &pl,
            &module,
            "vs_stack",
            wgpu::PrimitiveTopology::TriangleList,
            std::mem::size_of::<Placement>() as u64,
            &attrs,
        );
        // All placements share these quad indices. Keeping a partial block
        // padded in the vertex shader lets one draw preserve scene order.
        let indices: Vec<u16> = (0..BLOCK as u16)
            .flat_map(|i| [0, 1, 2, 2, 1, 3].map(|v| 4 * i + v))
            .collect();
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stack indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            indices,
            pipeline,
            layout,
            data: None,
            placements: None,
            count: 0,
            runs: Vec::new(),
            resident: Vec::new(),
            upload: Vec::new(),
            uploaded: 0,
        }
    }
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, batch: &Batch, direct: &Direct) {
        self.uploaded = 0;
        self.count = batch.placements.len() as u32;
        self.runs.clone_from(&batch.runs);
        if self.count == 0 {
            return;
        }
        let layers = bytemuck::cast_slice(&batch.layers);
        let placements = bytemuck::cast_slice(&batch.placements);
        let buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                size: size.next_power_of_two() as u64,
                mapped_at_creation: false,
            })
        };
        if self
            .data
            .as_ref()
            .is_none_or(|(b, _)| b.size() < layers.len() as u64)
        {
            let b = buffer("stack layers", layers.len(), wgpu::BufferUsages::STORAGE);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("stack layers"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: b.as_entire_binding(),
                }],
            });
            self.data = Some((b, bind));
        }
        if self
            .placements
            .as_ref()
            .is_none_or(|b| b.size() < placements.len() as u64)
        {
            self.placements = Some(buffer(
                "stack placements",
                placements.len(),
                wgpu::BufferUsages::VERTEX,
            ));
        }
        // The only writer of this buffer is prepare. A larger allocation
        // necessarily misses, since the resident bytes fit the old buffer.
        if self.resident != layers {
            let buffer = &self.data.as_ref().unwrap().0;
            if direct.is_empty() {
                queue.write_buffer(buffer, 0, layers);
            } else {
                // Remap the model table only when it changes, never per placement.
                self.upload.clone_from(&batch.layers);
                for layer in &mut self.upload {
                    if let Some(at) = direct.get(&layer.rect) {
                        layer.rect[..2].copy_from_slice(at);
                    }
                }
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.upload));
            }
            self.resident.clear();
            self.resident.extend_from_slice(layers);
            self.uploaded += layers.len();
        }
        self.uploaded += placements.len();
        queue.write_buffer(self.placements.as_ref().unwrap(), 0, placements);
    }
    /// Draws the runs, and with `ordinary(pass, from, to)` the ordinary slices that go between and after them.
    /// What was prepared is used up: a frame that prepares nothing draws none.
    pub fn draw(&mut self, pass: &mut wgpu::RenderPass, atlas: &wgpu::BindGroup, slices: u32, ordinary: impl Fn(&mut wgpu::RenderPass, u32, u32)) {
        let mut done = 0;
        for (n, run) in self.runs.iter().enumerate() {
            // a game may have taken slices out of the list since (`Play::frame`)
            let before = run.before.min(slices);
            ordinary(pass, done, before);
            done = before;
            let end = self.runs.get(n + 1).map_or(self.count, |next| next.first);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, atlas, &[]);
            pass.set_bind_group(1, &self.data.as_ref().unwrap().1, &[]);
            pass.set_vertex_buffer(0, self.placements.as_ref().unwrap().slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..6 * run.quads, 0, run.first..end);
        }
        ordinary(pass, done, slices);
        self.runs.clear();
        self.count = 0;
    }
}
