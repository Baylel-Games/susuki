//! Sparse ground cover. Only large, uninterrupted runs of plain, trampleable
//! models at half-height projection use this path. All other runs draw as usual.
use super::{Batch, Direct, HashMap, Layer, ATLAS_W};
use crate::render::{target, Globals, COLOUR, DEPTH, INFO};
use wgpu::util::DeviceExt;

pub(crate) type Sources = HashMap<[u32; 4], Vec<[u32; 2]>>;

pub(crate) fn sources(direct: &Direct, extra: &[u8], base: u32) -> Sources {
    let mut sources = Sources::new();
    'rect: for (&rect, &[x, y]) in direct {
        if rect[2] > 32 || rect[3] > 32 {
            continue;
        }
        let mut pixels = Vec::new();
        for j in 0..rect[3] {
            for i in 0..rect[2] {
                let at = (((y - base + j) * ATLAS_W + x + i) * 4) as usize;
                let colour = u32::from_le_bytes(extra[at..at + 4].try_into().unwrap());
                match colour >> 24 {
                    0 => continue,
                    255 => pixels.push([i | (j << 8), colour]),
                    _ => continue 'rect, // Lamps and blinking pixels use the general shader.
                }
            }
        }
        sources.insert(rect, pixels);
    }
    sources
}

// Each model header points to its nonempty texels. Six bits of the visibility
// key store height + 1 (shadow = 1), 16 the placement, 10 the texel in the model.
fn model(layers: &[Layer], sources: &Sources, out: &mut Vec<[u32; 4]>) -> Option<()> {
    let start = out.len();
    for l in layers {
        let [ox, oy, h, flags] = l.misc;
        let shadow = flags & 256 != 0;
        if flags & !511 != 0 || !(-64..64).contains(&ox) || !(-64..64).contains(&oy) {
            return None;
        }
        if shadow {
            if h != 0 || l.ltd[0] != 3.0 {
                return None;
            }
        } else if !(1..=62).contains(&h) || l.ltd[3] >= 0.0 || l.ltd[0] != (h - 1) as f32 {
            return None;
        }
        let pixels = sources.get(&l.rect)?;
        if out.len() - start + pixels.len() > 1024 {
            return None;
        }
        let bits =
            (ox + 128) as u32 | (((oy + 128) as u32) << 8) | ((h as u32) << 16) | (((flags as u32 >> 6) & 3) << 22);
        for &[xy, colour] in pixels {
            out.push([
                bits + xy,
                if shadow { 0 } else { colour },
                l.ltd[3].abs().to_bits(),
                l.ltd[2].to_bits(),
            ]);
        }
    }
    Some(())
}

#[derive(Default)]
pub(super) struct Cover {
    table: Vec<[u32; 4]>,
    samples: Option<wgpu::Buffer>,
    screen: Option<wgpu::Buffer>,
    motion: Option<wgpu::Buffer>,
    pipelines: Option<(wgpu::ComputePipeline, wgpu::RenderPipeline, wgpu::ComputePipeline)>,
    resolve: Option<wgpu::BindGroup>,
    range: std::ops::Range<u32>,
}

impl Cover {
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batch: &Batch,
        sources: &Sources,
        changed: bool,
    ) -> usize {
        self.range = 0..0;
        self.resolve = None;
        const MIN: usize = 2048;
        if sources.is_empty() || !(MIN..=65535).contains(&batch.placements.len()) || batch.layers.len() > 4096 {
            self.table.clear();
            return 0;
        }
        if changed || self.table.is_empty() {
            self.table.clear();
            self.table.resize(batch.layers.len() + 1, [0; 4]);
            for &(first, count) in batch.models.values() {
                let start = self.table.len();
                if count == 0 || count > super::BLOCK || start > 131072 {
                    continue;
                }
                let layers = &batch.layers[first as usize..(first + count) as usize];
                if model(layers, sources, &mut self.table).is_some() {
                    self.table[1 + first as usize] = [start as u32, (self.table.len() - start) as u32, count, 0];
                } else {
                    self.table.truncate(start);
                }
            }
            self.samples = None;
        }
        // Select the longest contiguous eligible part of one shared run. Do
        // not reorder anything across a depth tie or an ordinary draw.
        for (n, run) in batch.runs.iter().enumerate() {
            let end = batch
                .runs
                .get(n + 1)
                .map_or(batch.placements.len(), |r| r.first as usize);
            let mut first = run.first as usize;
            if end - first < MIN {
                continue;
            }
            for i in first..end {
                let p = &batch.placements[i];
                if self.table[p.first as usize + 1][2] != p.count {
                    first = i + 1;
                } else if i + 1 - first > self.range.len() {
                    self.range = first as u32..i as u32 + 1;
                }
            }
        }
        if self.range.len() < MIN {
            self.range = 0..0;
            return 0;
        }
        let first = self.range.start;
        if let Some(buffer) = &self.samples {
            if [first, self.range.end] != self.table[0][..2] {
                self.table[0][..2].copy_from_slice(&[first, self.range.end]);
                queue.write_buffer(buffer, 0, bytemuck::bytes_of(&self.table[0]));
                return std::mem::size_of_val(&self.table[0]);
            }
            0
        } else {
            self.table[0][0] = first;
            self.table[0][1] = self.range.end;
            self.samples = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("foliage samples"),
                contents: bytemuck::cast_slice(&self.table),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            }));
            std::mem::size_of_val(self.table.as_slice())
        }
    }

    fn pipelines(device: &wgpu::Device) -> (wgpu::ComputePipeline, wgpu::RenderPipeline, wgpu::ComputePipeline) {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sparse foliage"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../../shaders/slices.wgsl"),
                    "\n",
                    include_str!("../../shaders/cover.wgsl")
                )
                .into(),
            ),
        });
        let compute = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("project foliage"),
            layout: None,
            module: &module,
            entry_point: Some("cs_cover"),
            compilation_options: Default::default(),
            cache: None,
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("resolve foliage"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_cover"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_cover"),
                compilation_options: Default::default(),
                targets: &[target(COLOUR), target(INFO)],
            }),
            multiview_mask: None,
            cache: None,
        });
        let wind = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("foliage wind"),
            layout: None,
            module: &module,
            entry_point: Some("cs_wind"),
            compilation_options: Default::default(),
            cache: None,
        });
        (compute, render, wind)
    }

    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        globals: &Globals,
        uniform: &wgpu::Buffer,
        placements: &wgpu::Buffer,
        timing: Option<&wgpu::QuerySet>,
    ) -> bool {
        let [w, h, squash, _] = globals.view;
        if self.range.len() * 256 < (w * h) as usize
            || self.range.is_empty()
            || squash != 0.5
            || globals.shake[0].fract() != 0.
            || globals.shake[1].fract() != 0.
        {
            return false;
        }
        let bytes = 4 * w as u64 * h as u64;
        if bytes > 64 << 20 {
            return false;
        }
        let (compute, render, wind) = self.pipelines.get_or_insert_with(|| Self::pipelines(device));
        if self.screen.as_ref().is_none_or(|b| b.size() < bytes) {
            self.screen = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("foliage visibility"),
                size: bytes.next_power_of_two(),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let screen = self.screen.as_ref().unwrap();
        encoder.clear_buffer(screen, 0, Some(bytes));
        // A separate read-only binding avoids thousands of lanes contending
        // on emulated atomic loads for the same wind vector on D3D12.
        let motion = self.motion.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("foliage wind"),
                size: 65536 * 24,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let bind = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("foliage"),
                layout,
                entries,
            })
        };
        fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }
        }
        let data = self.samples.as_ref().unwrap();
        let gather = bind(
            &compute.get_bind_group_layout(0),
            &[
                entry(0, uniform),
                entry(2, placements),
                entry(3, data),
                entry(4, screen),
                entry(7, motion),
            ],
        );
        let wind_bind = bind(
            &wind.get_bind_group_layout(0),
            &[
                entry(0, uniform),
                entry(2, placements),
                entry(3, data),
                entry(6, motion),
            ],
        );
        self.resolve = Some(bind(
            &render.get_bind_group_layout(0),
            &[entry(0, uniform), entry(3, data), entry(5, screen), entry(7, motion)],
        ));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("project foliage"),
            timestamp_writes: timing.map(|query_set| wgpu::ComputePassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(0),
                end_of_pass_write_index: None,
            }),
        });
        pass.set_pipeline(wind);
        pass.set_bind_group(0, &wind_bind, &[]);
        pass.dispatch_workgroups((self.range.len() as u32).div_ceil(64), 1, 1);
        pass.set_pipeline(compute);
        pass.set_bind_group(0, &gather, &[]);
        pass.dispatch_workgroups(self.range.len() as u32, 1, 1);
        true
    }

    pub fn range(&self, first: u32, end: u32) -> Option<std::ops::Range<u32>> {
        (self.resolve.is_some() && self.range.start >= first && self.range.end <= end).then(|| self.range.clone())
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipelines.as_ref().unwrap().1);
        pass.set_bind_group(0, self.resolve.as_ref().unwrap(), &[]);
        pass.draw(0..3, 0..1);
    }
}
