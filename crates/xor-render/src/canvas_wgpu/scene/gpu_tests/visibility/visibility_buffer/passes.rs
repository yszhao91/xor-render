//! 每条路径都计入可见性生成。统计专帧另跑，避免把查询开销混入时间。
use super::resources::*;
use wgpu::*;

pub(super) struct Pass {
    pipeline: RenderPipeline,
    group: BindGroup,
    depth: Option<bool>,
    name: &'static str,
}
impl Pass {
    pub(super) fn new(
        device: &Device,
        mesh: &Resources,
        module: &ShaderModule,
        name: &'static str,
    ) -> Self {
        type PassLayout<'a> = (Option<bool>, &'a [TextureFormat], &'a [u32]);
        let (depth, formats, bindings): PassLayout = match name {
            "depth" => (Some(true), &[], &[0]),
            "write_inputs" => (Some(true), &[HDR; 3], &[0]),
            "shade_pixels" => (None, &[RESULT], &[2, 3, 5, 6, 7]),
            "inline_once" => (Some(true), &[RESULT], &[0, 2, 3]),
            "identity" => (Some(true), &[IDS], &[0]),
            "write_four" => (Some(false), &[HDR; 4], &[0, 2, 3]),
            "read_four" => (None, &[RESULT], &[5, 6, 7, 8]),
            "direct" => (Some(false), &[RESULT], &[0, 2, 3]),
            "reconstruct" => (None, &[RESULT], &[0, 1, 2, 3, 4]),
            _ => unreachable!(),
        };
        let targets: Vec<_> = formats.iter().map(|&f| Some(f.into())).collect();
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(name),
            layout: None,
            vertex: VertexState {
                module,
                entry_point: Some(if depth.is_some() {
                    "raster"
                } else {
                    "fullscreen"
                }),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
            fragment: (name != "depth").then_some(FragmentState {
                module,
                entry_point: Some(name),
                targets: &targets,
                compilation_options: Default::default(),
            }),
            depth_stencil: depth.map(|write| DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(write),
                depth_compare: Some(if write {
                    CompareFunction::GreaterEqual
                } else {
                    CompareFunction::Equal
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
        });
        Self {
            group: mesh.bind(device, &pipeline, bindings),
            pipeline,
            depth,
            name,
        }
    }

    pub(super) fn encode(
        &self,
        enc: &mut CommandEncoder,
        r: &Resources,
        stats: Option<&QuerySet>,
        i: u32,
        instances: u32,
    ) {
        let views: &[TextureView] = match self.name {
            "depth" => &[],
            "identity" => std::slice::from_ref(&r.ids),
            "write_four" => &r.four,
            "write_inputs" => &r.four[..3],
            _ => std::slice::from_ref(&r.output),
        };
        let colors: Vec<_> = views
            .iter()
            .map(|view| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
            label: Some(self.name),
            color_attachments: &colors,
            depth_stencil_attachment: self.depth.map(|write| RenderPassDepthStencilAttachment {
                view: &r.depth,
                depth_ops: Some(Operations {
                    load: if write {
                        LoadOp::Clear(0.0)
                    } else {
                        LoadOp::Load
                    },
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        if let Some(q) = stats {
            pass.begin_pipeline_statistics_query(q, i);
        }
        if self.depth.is_some() {
            pass.set_index_buffer(r.indices.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..r.count, 0, 0..instances);
        } else {
            pass.draw(0..3, 0..1);
        }
        if stats.is_some() {
            pass.end_pipeline_statistics_query();
        }
    }
}
