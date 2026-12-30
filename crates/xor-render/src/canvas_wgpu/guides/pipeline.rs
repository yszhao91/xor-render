//! 编辑器独有 PSO。深度沿用主图采样数，混合目标沿用宿主采样数。
use super::*;
use wgpu::util::DeviceExt;
pub(super) struct Programs {
    key: (wgpu::TextureFormat, u32, bool),
    grid: wgpu::RenderPipeline,
    ink: wgpu::RenderPipeline,
}
fn buffer(device: &wgpu::Device, usage: wgpu::BufferUsages, contents: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Editor guide snapshot"),
        contents,
        usage,
    })
}
impl Programs {
    pub(super) fn prepare<'a>(
        slot: &'a mut Option<Self>,
        target: &WgpuCanvasTarget<'_>,
        ms: bool,
    ) -> &'a Self {
        let key = (target.format, target.sample_count, ms);
        if slot.as_ref().map(|p| p.key) != Some(key) {
            let mut source =
                concat!(include_str!("grid.wgsl"), include_str!("ink.wgsl")).to_string();
            if ms {
                source=source.replace("texture_depth_2d","texture_depth_multisampled_2d")
                    .replace("textureLoad(depth,coord,0)","max(max(textureLoad(depth,coord,0),textureLoad(depth,coord,1)),max(textureLoad(depth,coord,2),textureLoad(depth,coord,3)))");
            }
            let shader = target
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Editor guides"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                });
            let pipeline = |vs, fs, buffers: &[wgpu::VertexBufferLayout<'_>]| {
                target
                    .device
                    .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("Editor guides"),
                        layout: None,
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: Some(vs),
                            buffers,
                            compilation_options: Default::default(),
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState {
                            count: target.sample_count,
                            ..Default::default()
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: Some(fs),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: target.format,
                                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                                write_mask: wgpu::ColorWrites::COLOR,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    })
            };
            let grid = pipeline("vertex", "grid", &[]);
            let ink = pipeline(
                "vs",
                "ink",
                &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ink::Stroke>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4],
                }],
            );
            *slot = Some(Self { key, grid, ink });
        }
        slot.as_ref().unwrap()
    }
    pub(super) fn draw(
        &self,
        target: &mut WgpuCanvasTarget<'_>,
        view: FrameView,
        depth: &wgpu::TextureView,
        draw_grid: bool,
        world: [f64; 3],
        drawing: &ink::Drawing,
    ) {
        let r = view.rect;
        let cam = view.camera;
        let [w, h] = [r.width as f32, r.height as f32];
        let mut data = [[0f32; 4]; 30];
        for (j, m) in [cam.inverse_view_projection(), cam.view_projection()]
            .into_iter()
            .enumerate()
        {
            data[j * 4..j * 4 + 4].copy_from_slice(&[
                m.x_axis.to_array(),
                m.y_axis.to_array(),
                m.z_axis.to_array(),
                m.w_axis.to_array(),
            ]);
        }
        let (eye, _, [_, far]) = cam.light_depth_camera();
        data[8] = [eye[0], eye[1], eye[2], 0.];
        data[9] = [target.format.is_srgb() as u32 as f32, far, w, h];
        // 先用 f64 求每一档的格内相位。局部浮动原点切换时网格不跟着挪动。
        data[10] = [world[0] as f32, world[1] as f32, world[2] as f32, 0.];
        for (i, row) in data[11..].iter_mut().enumerate() {
            let size = 10f64.powi(i as i32 - 7);
            *row = [
                world[0].rem_euclid(size) as f32,
                world[2].rem_euclid(size) as f32,
                size as f32,
                0.,
            ];
        }
        let device = target.device;
        let uniform = buffer(
            device,
            wgpu::BufferUsages::UNIFORM,
            bytemuck::cast_slice(&data),
        );
        let mut pass = target
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Editor guides"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.color_view,
                    resolve_target: target.resolve_target,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        pass.set_viewport(r.x as f32, r.y as f32, w, h, 0., 1.);
        pass.set_scissor_rect(r.x, r.y, r.width, r.height);
        let bindings = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(depth),
            },
        ];
        let group = |p: &wgpu::RenderPipeline, n| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Editor guide view"),
                layout: &p.get_bind_group_layout(0),
                entries: &bindings[..n],
            })
        };
        if draw_grid {
            pass.set_pipeline(&self.grid);
            pass.set_bind_group(0, &group(&self.grid, 2), &[]);
            pass.draw(0..3, 0..1);
        }
        if !drawing.0.is_empty() {
            let strokes = buffer(
                device,
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&drawing.0),
            );
            pass.set_pipeline(&self.ink);
            pass.set_bind_group(0, &group(&self.ink, 1), &[]);
            pass.set_vertex_buffer(0, strokes.slice(..));
            let n = drawing.0.len() as u32;
            pass.draw(6..12, 0..n);
            pass.draw(0..6, 0..n);
        }
    }
}
