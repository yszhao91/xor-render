//! 现有材质纹理银行向同一HDR背景Pass提供月面2D资源。无显式作者时不建程序。
use super::super::SceneRenderer;
use super::{bindings, passes, ScenePipelines};
use crate::canvas_scene::CanvasMoonTextures;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct MoonPipeline {
    pub(in crate::canvas_wgpu::scene) gpu: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}
pub(in crate::canvas_wgpu::scene) struct MoonBindings {
    keys: CanvasMoonTextures,
    gpu: wgpu::BindGroup,
    leases: [ResourceLease; 2],
}
impl MoonBindings {
    pub(in crate::canvas_wgpu::scene) fn bind(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) {
        pass.set_bind_group(1, &self.gpu, &[]);
        for owner in &self.leases {
            uploads.retain_frame_resource(owner.clone());
        }
    }
}

fn source() -> String {
    [
        include_str!("../shaders/scene_uniform.wgsl"),
        include_str!("../shaders/hdr_units.wgsl"),
        include_str!("../shaders/cloud_field.wgsl"),
        include_str!("../shaders/atmosphere.wgsl"),
        include_str!("../shaders/sky.wgsl"),
        include_str!("../shaders/moon_textured.wgsl"),
    ]
    .join("\n")
}
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn create_moon_program(
        &self,
        device: &wgpu::Device,
    ) -> MoonPipeline {
        let sample_count = self.surface_sample_count();
        {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Xor owned lunar images"),
                entries: &[
                    bindings::texture_layout_entry(0),
                    bindings::texture_layout_entry(1),
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let pipeline_layout = bindings::layout(
                device,
                "Xor textured moon sky layout",
                &[&self.uniform_layout, &layout],
            );
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Xor textured moon sky shader"),
                source: wgpu::ShaderSource::Wgsl(
                    super::super::cloud_volume::compose(source(), &device.limits()).into(),
                ),
            });
            let gpu = passes::background_pipeline(
                device,
                &module,
                &pipeline_layout,
                "Xor textured moon sky",
                "fs_textured_sky",
                sample_count,
            );
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Xor clamped lunar discs"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            MoonPipeline {
                gpu,
                layout,
                sampler,
            }
        }
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn moon_demand(
        environment: &crate::canvas_scene::CanvasSceneEnvironment,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
    ) -> bool {
        environment.active_moon_textures().is_some()
            && views
                .views()
                .iter()
                .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad)
    }
    pub(in crate::canvas_wgpu) fn same_moon_keys(&self, keys: &CanvasMoonTextures) -> bool {
        self.moon_bindings.as_ref().is_some_and(|b| b.keys == *keys)
    }
    pub(in crate::canvas_wgpu::scene) fn prepare_moon(
        &mut self,
        device: &wgpu::Device,
        keys: Option<&CanvasMoonTextures>,
    ) {
        let Some(keys) = keys else {
            self.moon_bindings = None;
            return;
        };
        let textures = self
            .materials
            .as_ref()
            .expect("已提交的纹理银行")
            .moon_textures(keys);
        if self.moon_bindings.as_ref().is_some_and(|b| {
            b.keys == *keys
                && textures
                    .iter()
                    .zip(&b.leases)
                    .all(|(a, b)| a.lease.same_allocation(b))
        }) {
            return;
        }
        let program = self
            .pipelines
            .moon
            .as_ref()
            .expect("月面程序须由联合预算和校验事务提前发布");
        let gpu = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor lunar texture leases"),
            layout: &program.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(textures[0].view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(textures[1].view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&program.sampler),
                },
            ],
        });
        self.moon_bindings = Some(MoonBindings {
            keys: keys.clone(),
            gpu,
            leases: textures.map(|t| t.lease.clone()),
        });
    }
}
