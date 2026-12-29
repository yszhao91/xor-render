//! Texture/Buffer及收费凭证成对强持；取消和旧encoded读者都沿原账本退款。
use super::budget::GlassExtent;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct GlassView {
    pub rect: [u32; 4],
    pub extent_mips_flags: [u32; 4],
}
pub(super) struct UniformOwner {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
    pub stride: u64,
    pub bytes: Arc<[u8]>,
}
impl UniformOwner {
    pub(super) fn create(
        device: &wgpu::Device,
        stride: u64,
        bytes: Arc<[u8]>,
        lease: ResourceLease,
        label: &str,
    ) -> Arc<Self> {
        assert_eq!(bytes.len() as u64, lease.bytes());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .slice(..)
            .copy_from_slice(&bytes);
        buffer.unmap();
        Arc::new(Self {
            buffer,
            lease,
            stride,
            bytes,
        })
    }
}
pub(super) struct BackgroundOwner {
    pub extent: GlassExtent,
    pub color: wgpu::Texture,
    pub color_view: wgpu::TextureView,
    pub levels: Vec<wgpu::TextureView>,
    pyramid: std::sync::OnceLock<(wgpu::BindGroupLayout, Vec<wgpu::BindGroup>)>,
    pub depth_view: wgpu::TextureView,
    pub leases: [ResourceLease; 2],
}
impl BackgroundOwner {
    /// 只复用同一附件和布局的只读绑定。像素仍由当前帧逐级生成。
    pub(super) fn mip_sources(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) -> std::borrow::Cow<'_, [wgpu::BindGroup]> {
        let create = || {
            self.levels
                .iter()
                .take(self.levels.len().saturating_sub(1))
                .map(|view| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Xor previous rough mip only"),
                        layout,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
                        }],
                    })
                })
                .collect::<Vec<_>>()
        };
        let (owner, groups) = self.pyramid.get_or_init(|| (layout.clone(), create()));
        if owner == layout {
            std::borrow::Cow::Borrowed(groups)
        } else {
            // 切换管线布局但保留附件时不能沿用旧绑定。
            std::borrow::Cow::Owned(create())
        }
    }

    pub(super) fn create(
        device: &wgpu::Device,
        extent: GlassExtent,
        leases: [ResourceLease; 2],
    ) -> Arc<Self> {
        assert_eq!(
            [leases[0].bytes(), leases[1].bytes()],
            [extent.color_bytes, extent.depth_bytes]
        );
        let create = |format, mips, usage, label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: extent.width,
                    height: extent.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = create(
            wgpu::TextureFormat::Rgba16Float,
            extent.mip_count,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST,
            "Xor 同view opaque rough pyramid",
        );
        let color_view = color.create_view(&Default::default());
        let levels = (0..extent.mip_count)
            .map(|mip| {
                color.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let depth = create(
            wgpu::TextureFormat::R32Float,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            "Xor 单层opaque reverse depth",
        );
        let depth_view = depth.create_view(&Default::default());
        Arc::new(Self {
            extent,
            color,
            color_view,
            levels,
            pyramid: Default::default(),
            depth_view,
            leases,
        })
    }
}
pub(super) struct GlassViewOwner {
    pub slot: u32,
    pub packet: GlassView,
    pub background: Arc<BackgroundOwner>,
    pub bindings: [Option<wgpu::BindGroup>; 4],
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct GlassState {
    pub(super) views: Vec<GlassViewOwner>,
    pub(super) uniforms: Option<Arc<UniformOwner>>,
    pub(super) metric: Option<Arc<UniformOwner>>,
    pub(super) rows: Arc<std::collections::HashMap<(usize, u32), u32>>,
    pub(super) graph: Arc<crate::production::GlassGraphLayout>,
    pub(in crate::canvas_wgpu::scene) program: Option<Arc<super::programs::GlassBackgroundProgram>>,
    pub(in crate::canvas_wgpu::scene) active: bool,
}
