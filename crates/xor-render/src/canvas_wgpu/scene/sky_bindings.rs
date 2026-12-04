//! 原Cube背景BG与actual资源票据共同持有；参数COW按实际allocation失效。
use super::{SceneRenderer, environment::EnvironmentSkyBindingSnapshot};
use crate::canvas_wgpu::uploads::FrameUploads;

pub(in crate::canvas_wgpu::scene) struct SkyBindings {
    gpu: wgpu::BindGroup,
    resources: EnvironmentSkyBindingSnapshot,
}

impl SceneRenderer {
    /// 环境业务获准提交后才安装BG；稳定版本不创建新BG或重复收纹理费用。
    pub(in crate::canvas_wgpu) fn ensure_sky_bindings(&mut self, device: &wgpu::Device) -> u32 {
        let Some(layout) = &self.pipelines.sky_environment_layout else {
            return 0;
        };
        let resources = self
            .environment
            .sky_binding_snapshot()
            .expect("Full环境bank已准入");
        if self
            .sky_bindings
            .as_ref()
            .is_some_and(|current| current.resources.same_resources(&resources))
        {
            return 0;
        }
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor owned original Cube sky bindings"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resources.source.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&resources.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &resources.params.buffer,
                        offset: 0,
                        size: std::num::NonZeroU64::new(64),
                    }),
                },
            ],
        });
        self.sky_bindings = Some(SkyBindings { gpu, resources });
        1
    }
}

impl SkyBindings {
    pub(super) fn bind(&self, pass: &mut wgpu::RenderPass<'_>, uploads: &mut FrameUploads<'_>) {
        pass.set_bind_group(1, &self.gpu, &[]);
        self.resources.retain_read(uploads);
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_resources(
        &self,
    ) -> (wgpu::BindGroup, EnvironmentSkyBindingSnapshot) {
        (self.gpu.clone(), self.resources.clone())
    }
}
