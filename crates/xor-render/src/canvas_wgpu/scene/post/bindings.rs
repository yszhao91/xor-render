//! 后处理缓存绑定依赖实际附件；AA关闭不建立采样回退或额外纹理。
use super::super::targets::FrameTargets;
use super::{PostBindings, PostParams, PostProcessor};
use crate::canvas_wgpu::uploads::FrameUploads;

impl PostBindings {
    pub(super) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.uniform_lease.clone());
        if let Some(color) = &self.author_color {
            uploads.retain_frame_resource(color.lease().clone());
        }
        if let Some(color) = &self.temporal_color {
            color.retain_read(uploads);
        }
    }
}

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn bindings(
        &self,
        device: &wgpu::Device,
        targets: &FrameTargets,
    ) -> PostBindings {
        self.bindings_with_color(device, targets, None)
    }

    /// 实际TAA候选替代Bloom/Tone的HDR来源；默认路径仍绑定原HDR。
    pub(in crate::canvas_wgpu::scene) fn bindings_with_color(
        &self,
        device: &wgpu::Device,
        targets: &FrameTargets,
        color: Option<&super::super::temporal::TemporalColorBindingsSnapshot>,
    ) -> PostBindings {
        let hdr = color.map_or(&targets.hdr, |color| color.candidate_color().1);
        self.bindings_with_source(device, targets, hdr, color.cloned(), None)
    }
    pub(in crate::canvas_wgpu::scene) fn bindings_with_author_color(
        &self,
        device: &wgpu::Device,
        targets: &FrameTargets,
        color: &std::sync::Arc<super::super::targets::AttachmentAllocation>,
    ) -> PostBindings {
        self.bindings_with_source(device, targets, color.view(), None, Some(color.clone()))
    }
    fn bindings_with_source(
        &self,
        device: &wgpu::Device,
        targets: &FrameTargets,
        hdr: &wgpu::TextureView,
        temporal_color: Option<super::super::temporal::TemporalColorBindingsSnapshot>,
        author_color: Option<std::sync::Arc<super::super::targets::AttachmentAllocation>>,
    ) -> PostBindings {
        PostBindings {
            extract: self.bind_group(device, hdr, &targets.bloom_b, "extract"),
            horizontal: self.bind_group(device, &targets.bloom_a, hdr, "horizontal"),
            vertical: self.bind_group(device, &targets.bloom_b, hdr, "vertical"),
            tonemap: self.bind_group(device, hdr, &targets.bloom_a, "tonemap"),
            aa: targets
                .perceptual
                .as_ref()
                .map(|view| self.bind_group(device, view, view, "spatial AA")),
            perceptual: targets.perceptual.clone(),
            uniform_lease: self.uniform_lease.clone(),
            temporal_color,
            author_color,
        }
    }

    fn bind_group(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        bloom: &wgpu::TextureView,
        suffix: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("Xor production post {suffix} bindings")),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(bloom),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.uniform,
                        offset: 0,
                        size: std::num::NonZeroU64::new(std::mem::size_of::<PostParams>() as u64),
                    }),
                },
            ],
        })
    }
}
