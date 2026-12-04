//! 每视图独立当前Depth32和完整R32金字塔；只计逻辑容量，不代表驱动VRAM。
use super::{catalog_gpu::initialized, layout::PyramidLayout, recipes::RecipePlan};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

pub(super) struct PyramidResources {
    pub(super) slot: u32,
    pub(super) layout: PyramidLayout,
    pub(super) recipes: RecipePlan,
    pub(super) _depth: wgpu::Texture,
    pub(super) depth_view: wgpu::TextureView,
    pub(super) _hzb: wgpu::Texture,
    pub(super) _mip_views: Vec<wgpu::TextureView>,
    pub(super) _params: wgpu::Buffer,
    pub(super) groups: Vec<wgpu::BindGroup>,
    // BG/Texture/View/Buffer所有缓存owner先释放，最后移交票据的Drop才扣账。
    pub(super) leases: [ResourceLease; 3],
}

impl PyramidResources {
    pub(super) fn new(
        device: &wgpu::Device,
        slot: u32,
        layout: PyramidLayout,
        recipes: RecipePlan,
        leases: [ResourceLease; 3],
        pipelines: &super::pipeline::ProducerPipelines,
    ) -> Self {
        let depth = texture(device, "HZB独立当前帧真实遮挡深度", &layout, false);
        let hzb = texture(device, "HZB Reverse-Z NPOT逐级min", &layout, true);
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let mip_views: Vec<_> = (0..layout.mips.len())
            .map(|level| {
                hzb.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("HZB单mip作用域"),
                    base_mip_level: level as u32,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let params = initialized(
            device,
            "HZB不可变recipe slab",
            &recipes.packed(),
            wgpu::BufferUsages::UNIFORM,
        );
        let groups = (0..layout.mips.len())
            .map(|level| {
                let source = if level == 0 {
                    &depth_view
                } else {
                    &mip_views[level - 1]
                };
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("HZB实际相邻mip输入输出"),
                    layout: if level == 0 {
                        &pipelines.base_layout
                    } else {
                        &pipelines.reduce_layout
                    },
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&mip_views[level]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &params,
                                offset: 0,
                                size: wgpu::BufferSize::new(32),
                            }),
                        },
                    ],
                })
            })
            .collect();
        Self {
            slot,
            layout,
            recipes,
            _depth: depth,
            depth_view,
            _hzb: hzb,
            _mip_views: mip_views,
            _params: params,
            leases,
            groups,
        }
    }

    pub(super) fn logical_bytes(&self) -> u64 {
        self.leases.iter().map(ResourceLease::bytes).sum()
    }

    pub(super) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}

fn texture(device: &wgpu::Device, label: &str, layout: &PyramidLayout, hzb: bool) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: layout.extent[0],
            height: layout.extent[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: if hzb { layout.mips.len() as u32 } else { 1 },
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if hzb {
            wgpu::TextureFormat::R32Float
        } else {
            wgpu::TextureFormat::Depth32Float
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | if hzb {
                wgpu::TextureUsages::STORAGE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            }
            | if cfg!(test) {
                wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::empty()
            },
        view_formats: &[],
    })
}
