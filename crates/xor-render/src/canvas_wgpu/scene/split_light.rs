//! 表面光照拆成不受屏幕遮蔽影响的截距和随遮蔽线性变化的系数。
//! 两者保持线性 f32，只有最后合成时才限制 HDR 上界。
use super::{environment::EnvironmentPipelineFlavor, pipeline, targets, ScenePipelines};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    production::{ProductionRendererConfig, ScreenAoMode},
};
mod source;
mod visible;
pub(super) use source::{compose, move_lights};
pub(super) use visible::producer as visible_producer;
#[cfg(test)]
pub(super) use visible::receiver as visible_receiver;

#[cfg_attr(test, derive(Clone))]
pub(super) struct Program {
    pub(super) deferred: bool,
    pub(super) covered: bool,
    pub(super) final_receiver: bool,
    /// 同一设备只固定一种实验路径。对照仅写可见身份，实验组再按身份拒绝被遮片元。
    pub(super) wind_ids: bool,
    pub(super) filter_wind: bool,
    pub(super) count_wind: bool,
    pub(super) wind_inputs: Option<wgpu::BindGroupLayout>,
    pub(super) reuse_groups: bool,
    pub(super) lighting: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    pub(super) resolve: wgpu::RenderPipeline,
}

pub(super) fn active(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    p.split.is_some() && o.normal_roughness && o.motion_vectors && o.object_id && taa
}
pub(super) fn deferred(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    active(p, o, taa) && p.split.as_ref().is_some_and(|p| p.deferred)
}
impl Program {
    pub(super) fn new(
        device: &wgpu::Device,
        c: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
        view_layout: &wgpu::BindGroupLayout,
        source: &str,
    ) -> Option<Self> {
        let l = device.limits();
        let mode = std::env::var("XOR_RENDER_SPLIT_LIGHT");
        let covered = mode.as_deref() == Ok("covered");
        let reuse_groups = matches!(mode.as_deref(), Ok("vb-cpu" | "final-cpu"));
        let filter_wind = matches!(mode.as_deref(), Ok("vb" | "vb-cpu"));
        let count_wind = cfg!(debug_assertions)
            && filter_wind
            && std::env::var("XOR_RENDER_RASTER_STATS").as_deref() == Ok("1");
        let wind_ids = filter_wind || mode.as_deref() == Ok("vb-depth");
        if wind_ids
            && (!device.features().contains(wgpu::Features::PRIMITIVE_INDEX)
                || l.max_sampled_textures_per_shader_stage < 32)
        {
            return None;
        }
        let final_receiver = wind_ids || matches!(mode.as_deref(), Ok("final" | "final-cpu"));
        let deferred = match mode.as_deref() {
            Ok("1" | "covered") => false,
            Ok("visible" | "final" | "vb-depth" | "vb" | "vb-cpu" | "final-cpu")
                if l.max_color_attachments >= 8
                    && l.max_color_attachment_bytes_per_sample >= 88 =>
            {
                true
            }
            _ => return None,
        };
        if c.screen_ao != ScreenAoMode::Ssao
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
            entries: &(0..if deferred { 5 } else { 3 })
                .map(|binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                })
                .collect::<Vec<_>>(),
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor opaque radiance resolve"),
            source: wgpu::ShaderSource::Wgsl(if deferred {
                visible::receiver(source, &l, final_receiver).into()
            } else {
                concat!(
                    include_str!("shaders/hdr_units.wgsl"),
                    "\n",
                    include_str!("split_light/resolve.wgsl")
                )
                .into()
            }),
        });
        let full = [Some(view_layout), Some(&layout), Some(&lighting)];
        let short = [Some(&layout)];
        let pso = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor opaque radiance layout"),
            bind_group_layouts: if deferred { &full } else { &short },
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
            deferred,
            covered,
            final_receiver,
            wind_ids,
            filter_wind,
            count_wind,
            wind_inputs: filter_wind
                .then(|| super::surface_outputs::create_with_wind(device, count_wind)),
            reuse_groups,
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
        let extra = t.auxiliary.as_ref()?.deferred();
        assert_eq!(extra.is_some(), self.deferred);
        Some(
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor opaque radiance and filtered AO"),
                layout: &self.layout,
                entries: &[fixed, indirect, ao]
                    .into_iter()
                    .chain(extra.into_iter().flatten())
                    .enumerate()
                    .map(|(i, view)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: wgpu::BindingResource::TextureView(view),
                    })
                    .collect::<Vec<_>>(),
            }),
        )
    }
}
