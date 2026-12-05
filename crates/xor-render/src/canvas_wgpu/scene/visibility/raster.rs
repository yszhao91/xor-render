//! 主图间接绘制专用入口；与直接路径共享 PBR、几何和材质参数 ABI。
use super::super::pipeline;
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use std::num::NonZeroU64;
mod ranges;

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct VisiblePipelines {
    pub(in crate::canvas_wgpu::scene) surface: Option<pipeline::raster::SurfacePipelines>,
    pub(in crate::canvas_wgpu::scene) surface_layout: wgpu::PipelineLayout,
    pub(in crate::canvas_wgpu::scene) edges: wgpu::RenderPipeline,
    pub(in crate::canvas_wgpu::scene) highlight_edges: wgpu::RenderPipeline,
}

pub(in crate::canvas_wgpu::scene) fn draw_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor visible-index draw layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(4),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(16),
                },
                count: None,
            },
        ],
    })
}

impl VisiblePipelines {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        base_layouts: [&wgpu::BindGroupLayout; 3],
        _legacy: bool,
        sample_count: u32,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let [uniforms, materials, shadow] = base_layouts;
        let draw = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "visible_draw_layout",
            || draw_layout(device),
        );
        let layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "visible_pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor indirect PBR pipeline layout"),
                    bind_group_layouts: &[
                        Some(uniforms),
                        Some(materials),
                        Some(shadow),
                        Some(&draw),
                    ],
                    immediate_size: 0,
                })
            },
        );
        // 保持原临时draw布局句柄的释放边界；原PipelineLayout继续持有实际GPU依赖。
        drop(draw);
        Self {
            edges: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "visible_edges",
                || {
                    pipeline::passes::edge_pipeline(
                        device,
                        shader,
                        &layout,
                        "Xor GPU-visible ordered edges",
                        "fs_edge",
                        true,
                        sample_count,
                    )
                },
            ),
            highlight_edges: CreationTiming::pipeline(
                timing,
                "raster_factory",
                "visible_highlight",
                || {
                    pipeline::passes::edge_pipeline(
                        device,
                        shader,
                        &layout,
                        "Xor GPU-visible highlight edges",
                        "fs_highlight_edge",
                        true,
                        sample_count,
                    )
                },
            ),
            // 能力与边线仍存在，基础surface只由原M1按需同批发布。
            surface: None,
            surface_layout: layout,
        }
    }
}

impl super::VisibilityScene {
    /// 模式来自目录创建时的实际PSO合同，不能从Adapter可选能力临时推导。
    pub(in crate::canvas_wgpu::scene) fn index_mode(&self) -> super::IndirectIndexMode {
        self.index_mode
    }

    /// 由实际indexed-indirect调用前保留：visible、BG内bases与args，覆盖直接HDR专项。
    pub(in crate::canvas_wgpu::scene) fn retain_draw_resources(
        &self,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        self.leases.retain_draw(uploads);
    }

    pub(in crate::canvas_wgpu::scene) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bin: usize,
    ) {
        self.draw_kind(pass, view, bin, false);
    }

    pub(in crate::canvas_wgpu::scene) fn draw_edges(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bin: usize,
    ) {
        self.draw_kind(pass, view, bin, true);
    }

    fn draw_kind(&self, pass: &mut wgpu::RenderPass<'_>, view: usize, bin: usize, edges: bool) {
        let slot = view as u64 * u64::from(self.bins) + bin as u64;
        pass.set_bind_group(
            3,
            &self.draw_bindings,
            &[self.index_mode.base_offset(slot, self.draw_stride)],
        );
        let arg_slot = view as u64 * u64::from(self.bins) * 2
            + bin as u64
            + u64::from(edges) * u64::from(self.bins);
        pass.draw_indexed_indirect(&self.args, arg_slot * 20);
    }
}
