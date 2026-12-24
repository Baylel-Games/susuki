//! One screen-space mask of rigid casters per renderer. A hit copies only
//! the mask into the info attachment before the ordinary depth-tested draw.
use super::{Globals, Instance, Renderer, INFO};

pub(super) struct Shadows {
    pipeline: wgpu::RenderPipeline,
    mask: wgpu::Texture,
    casters: Vec<Instance>,
    buffer: wgpu::Buffer,
    key: Option<[f32; 9]>,
    pending: bool,
    #[cfg(test)]
    generations: usize,
}

impl Shadows {
    pub fn new(renderer: &Renderer) -> Self {
        let device = &renderer.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("projected shadows"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../shaders/slices.wgsl"),
                    "\n",
                    include_str!("../shaders/project.wgsl")
                )
                .into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("projected shadows"),
            bind_group_layouts: &[Some(&renderer.slices_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("projected shadows"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("project"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &super::SLICE_ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("mask"),
                compilation_options: Default::default(),
                targets: &[super::target(INFO)],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            mask: Self::texture(device, renderer.size()),
            casters: Vec::new(),
            buffer: Renderer::instance_buffer(device, 1),
            key: None,
            pending: false,
            #[cfg(test)]
            generations: 0,
        }
    }

    fn texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cached ground shadows"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: INFO,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, casters: &[Instance]) {
        self.pending = !casters.is_empty();
        if self.pending
            && bytemuck::cast_slice::<_, u8>(casters)
                != bytemuck::cast_slice::<_, u8>(&self.casters)
        {
            if std::mem::size_of_val(casters) as u64 > self.buffer.size() {
                self.buffer = Renderer::instance_buffer(device, casters.len().next_power_of_two());
            }
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(casters));
            self.casters.clear();
            self.casters.extend_from_slice(casters);
            self.key = None;
        }
    }

    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        device: &wgpu::Device,
        atlas: &wgpu::BindGroup,
        info: &wgpu::Texture,
        g: &Globals,
    ) -> bool {
        if !std::mem::take(&mut self.pending) {
            return false;
        }
        if self.mask.size() != info.size() {
            self.mask = Self::texture(device, (info.width(), info.height()));
            self.key = None;
        }
        let [x, y, c, s] = g.cam;
        let key = [
            x, y, c, s, g.view[2], g.shake[0], g.shake[1], g.light[0], g.light[1],
        ];
        if self.key != Some(key) {
            let view = self.mask.create_view(&Default::default());
            let mut pass = super::colour_pass(encoder, &view, &None, 0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, atlas, &[]);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..4, 0..self.casters.len() as u32);
            self.key = Some(key);
            #[cfg(test)]
            {
                self.generations += 1;
            }
        }
        encoder.copy_texture_to_texture(
            self.mask.as_image_copy(),
            info.as_image_copy(),
            info.size(),
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{app, assets, effects::Effects, render::Extras, scene::*};

    #[test]
    #[ignore = "needs a GPU"]
    fn projected_shadow_pixels_follow_light_and_clear_on_empty_frames() {
        let a = assets::load(std::path::Path::new("assets"), None).unwrap();
        let mut r = app::headless(&a, (320, 180)).unwrap();
        let cam = Camera {
            center: [160., 90.],
            angle: 0.,
            view: [320., 180.],
            squash: 0.75,
            shake: [0.; 2],
        };
        let opts = Options {
            spacing: 1.,
            top_first: true,
        };
        let mut scene = Scene::new(
            vec![Object {
                def: a.def("pine").unwrap(),
                pos: cam.center,
                sway: Some(0.),
                ..Object::default()
            }],
            cam.view,
            None,
            Effects::default(),
        );
        scene.project_shadows = true;
        let mut g = app::globals(&a, &scene, &cam, true, true);
        let (mut out, mut extras) = (Vec::new(), Extras::default());
        scene.emit_with(&a, &cam, &opts, &mut out, &mut extras);
        assert!(!extras.casters.is_empty());
        // Draw just the shadow, so changes in body lighting cannot satisfy the test.
        let mut draw = |casters: bool, x| {
            g.light[0] = x;
            if casters {
                r.set_extras(&extras);
            }
            r.draw(&g, &[], &[], &[], None);
            r.read_picture()
        };
        let empty = draw(false, 1.);
        let left = draw(true, 1.);
        assert!(left != empty);
        assert!(left == draw(true, 1.));
        assert!(left != draw(true, -1.));
        assert!(empty == draw(false, 1.));
        assert_eq!(r.shadows.as_ref().unwrap().generations, 2);
        for caster in &mut extras.casters {
            caster.anchor[0] += 32.;
        }
        r.set_extras(&extras);
        r.draw(&g, &[], &[], &[], None);
        assert_eq!(r.shadows.as_ref().unwrap().generations, 3);
        assert!(left != r.read_picture());
        r.resize((240, 160));
        g.view[..2].copy_from_slice(&[240., 160.]);
        r.set_extras(&extras);
        r.draw(&g, &[], &[], &[], None);
        assert_eq!(r.shadows.as_ref().unwrap().generations, 4);
        assert_eq!(r.read_picture().len(), 240 * 160 * 4);
    }
}
