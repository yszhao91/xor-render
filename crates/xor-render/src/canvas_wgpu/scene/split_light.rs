//! 表面光照拆成不受屏幕遮蔽影响的截距和随遮蔽线性变化的系数。
//! 两者保持线性 f32，只有最后合成时才限制 HDR 上界。
use super::{environment::EnvironmentPipelineFlavor, pipeline, targets, ScenePipelines};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    production::{ProductionRendererConfig, ScreenAoMode},
};
mod source;
pub(super) use source::{compose, move_lights};

#[cfg_attr(test, derive(Clone))]
pub(super) struct Program {
    pub(super) lighting: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    pub(super) resolve: wgpu::RenderPipeline,
}

pub(super) fn active(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    p.split.is_some() && o.normal_roughness && o.motion_vectors && o.object_id && taa
}
impl Program {
    pub(super) fn new(
        device: &wgpu::Device,
        c: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
    ) -> Option<Self> {
        let l = device.limits();
        if std::env::var_os("XOR_RENDER_SPLIT_LIGHT").is_none_or(|v| v != "1")
            || c.screen_ao != ScreenAoMode::Ssao
            || c.scene_msaa.sample_count() != 1
            || flavor != EnvironmentPipelineFlavor::FullBindings
            || !super::instance_binding::storage_instances(device)
            || !super::surface_memo::capable(&l)
            || super::surface_memo::supported(&l)
            || l.max_bind_groups < 5
            || l.max_dynamic_uniform_buffers_per_pipeline_layout < 5
        {
            return None;
        }
        let lighting = pipeline::lighting_layout::lighting_layout_with_effects(
            device,
            flavor,
            c.uses_shadow_cascades(),
            false,
            true,
        );
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor opaque radiance inputs"),
            entries: &[0, 1, 2].map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }),
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor opaque radiance resolve"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shaders/hdr_units.wgsl"),
                    "\n",
                    include_str!("split_light/resolve.wgsl")
                )
                .into(),
            ),
        });
        let pso = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor opaque radiance layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let mut depth = pipeline::passes::camera_depth_state(true);
        depth.depth_compare = Some(wgpu::CompareFunction::Always);
        let resolve = pipeline::passes::render_pipeline(
            device,
            "Xor opaque radiance resolve",
            &module,
            &pso,
            "vs_resolve",
            Some("fs_resolve"),
            &[],
            Some(targets::HDR_FORMAT),
            Some(depth),
            Default::default(),
            None,
            None,
            1,
        );
        Some(Self {
            lighting,
            layout,
            resolve,
        })
    }

    pub(super) fn bind(
        &self,
        d: &wgpu::Device,
        t: &targets::FrameTargets,
    ) -> Option<wgpu::BindGroup> {
        let [fixed, indirect] = t.auxiliary.as_ref()?.split()?;
        let ao = t
            .screen_ao_allocation(targets::AttachmentRole::ScreenAoFiltered)?
            .view();
        Some(d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor opaque radiance and filtered AO"),
            layout: &self.layout,
            entries: &[(0, fixed), (1, indirect), (2, ao)].map(|(binding, view)| {
                wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                }
            }),
        }))
    }
}
