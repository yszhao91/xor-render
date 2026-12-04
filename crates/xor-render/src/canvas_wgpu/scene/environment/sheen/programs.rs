//! 两个惰性程序只在Root的真实Device checked scope内准备，发布与资源提交分离。
use super::super::state::EnvironmentState;
#[cfg(test)]
use super::plan::{Action, SheenEnvironmentPlan};
use super::recipes::SheenRecipeKind;
use std::{num::NonZeroU64, sync::Arc};

#[derive(Debug)]
pub(super) struct SheenPrograms {
    pub cube_layout: wgpu::BindGroupLayout,
    pub energy_layout: wgpu::BindGroupLayout,
    pub cube: wgpu::ComputePipeline,
    pub energy: wgpu::ComputePipeline,
}
pub(in crate::canvas_wgpu) struct SheenProgramStage;
pub(in crate::canvas_wgpu) struct PreparedSheenPrograms(Arc<SheenPrograms>);

pub(super) fn shader_source(kind: SheenRecipeKind) -> String {
    [
        include_str!("../shaders/common.wgsl"),
        include_str!("../../shaders/sheen_brdf.wgsl"),
        include_str!("shaders/sampling.wgsl"),
        match kind {
            SheenRecipeKind::Cube => include_str!("shaders/prefilter.wgsl"),
            SheenRecipeKind::Energy => include_str!("shaders/energy.wgsl"),
        },
    ]
    .join("\n")
}

fn layout(device: &wgpu::Device, cube: bool) -> wgpu::BindGroupLayout {
    let mut entries = Vec::new();
    if cube {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        });
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        });
    }
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 2,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: if cube {
                wgpu::TextureViewDimension::D2Array
            } else {
                wgpu::TextureViewDimension::D2
            },
        },
        count: None,
    });
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 3,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(64),
        },
        count: None,
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor finite Charlie environment layout"),
        entries: &entries,
    })
}

fn pipeline(
    device: &wgpu::Device,
    binding: &wgpu::BindGroupLayout,
    kind: SheenRecipeKind,
) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor finite Charlie kernel"),
        source: wgpu::ShaderSource::Wgsl(shader_source(kind).into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor finite Charlie pipeline"),
        bind_group_layouts: &[Some(binding)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Xor finite Charlie pipeline"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl SheenProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        2
    }
    pub(in crate::canvas_wgpu) fn prepare(self, device: &wgpu::Device) -> PreparedSheenPrograms {
        let cube_layout = layout(device, true);
        let energy_layout = layout(device, false);
        PreparedSheenPrograms(Arc::new(SheenPrograms {
            cube: pipeline(device, &cube_layout, SheenRecipeKind::Cube),
            energy: pipeline(device, &energy_layout, SheenRecipeKind::Energy),
            cube_layout,
            energy_layout,
        }))
    }
}
impl EnvironmentState {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn stage_sheen_programs(
        &self,
        plan: &SheenEnvironmentPlan,
    ) -> Option<SheenProgramStage> {
        self.stage_sheen_programs_for_demand(matches!(
            &plan.action,
            Action::New(_) | Action::EnergyNew(_)
        ))
    }
    /// 整帧未来计划已确定实际Cook需求；这里纯计数，真正创建只在checked Scope内。
    pub(in crate::canvas_wgpu) fn stage_sheen_programs_for_demand(
        &self,
        requested: bool,
    ) -> Option<SheenProgramStage> {
        (requested && self.sheen.programs.is_none()).then_some(SheenProgramStage)
    }
    pub(in crate::canvas_wgpu) fn publish_sheen_programs(
        &mut self,
        prepared: PreparedSheenPrograms,
    ) {
        self.sheen.programs = Some(prepared.0);
    }
    pub(in crate::canvas_wgpu) fn sheen_prepared_pipeline_count(&self) -> u32 {
        if self.sheen.programs.is_some() { 2 } else { 0 }
    }
}
