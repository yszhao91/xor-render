//! 已准入后创建五种类型布局与六个真实计算管线。
use super::{dispatch::DiffuseDispatch, recipes::RecipeKind};
use std::num::NonZeroU64;

pub(in crate::canvas_wgpu) struct CookPipelines {
    pub(super) _capacity:
        Option<crate::canvas_wgpu::scene::material_programs::ProgramCapacityLease>,
    pub(super) diffuse_dispatch: DiffuseDispatch,
    pub pano_layout: wgpu::BindGroupLayout,
    pub cube_layout: wgpu::BindGroupLayout,
    pub projection_layout: wgpu::BindGroupLayout,
    pub diffuse_layout: wgpu::BindGroupLayout,
    pub dfg_layout: wgpu::BindGroupLayout,
    convert: wgpu::ComputePipeline,
    mips: wgpu::ComputePipeline,
    projection: wgpu::ComputePipeline,
    diffuse: wgpu::ComputePipeline,
    prefilter: wgpu::ComputePipeline,
    dfg: wgpu::ComputePipeline,
}

#[cfg(test)]
pub(super) fn shader_source(kind: RecipeKind) -> String {
    shader_source_with_dispatch(kind, DiffuseDispatch::SerialPixels)
}

/// 只替换Diffuse kernel；另外五种和全部绑定ABI与原生产定义相同。
pub(super) fn shader_source_with_dispatch(kind: RecipeKind, dispatch: DiffuseDispatch) -> String {
    let kernel = match kind {
        RecipeKind::Convert => include_str!("shaders/convert.wgsl"),
        RecipeKind::Mips => include_str!("shaders/mips.wgsl"),
        RecipeKind::Projection => include_str!("shaders/projection.wgsl"),
        RecipeKind::Diffuse => match dispatch {
            DiffuseDispatch::SerialPixels => include_str!("shaders/diffuse.wgsl"),
            DiffuseDispatch::Workgroup64 => include_str!("shaders/diffuse_cooperative.wgsl"),
        },
        RecipeKind::Prefilter => include_str!("shaders/prefilter.wgsl"),
        RecipeKind::Dfg => include_str!("shaders/dfg.wgsl"),
    };
    [include_str!("shaders/common.wgsl"), kernel].join("\n")
}

fn layout(
    device: &wgpu::Device,
    source_dimension: Option<wgpu::TextureViewDimension>,
    storage_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayout {
    let mut entries = vec![];
    if let Some(view_dimension) = source_dimension {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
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
            view_dimension: storage_dimension,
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
        label: Some("Xor environment Cook layout"),
        entries: &entries,
    })
}

fn pipeline(
    device: &wgpu::Device,
    bind_layout: &wgpu::BindGroupLayout,
    kind: RecipeKind,
    dispatch: DiffuseDispatch,
) -> wgpu::ComputePipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(kind.label()),
        bind_group_layouts: &[Some(bind_layout)],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(kind.label()),
        source: wgpu::ShaderSource::Wgsl(shader_source_with_dispatch(kind, dispatch).into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(kind.label()),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// Projection写两个float32 storage，Diffuse无sampler地读取两个非过滤grid。
fn grid_layout(device: &wgpu::Device, projection: bool) -> wgpu::BindGroupLayout {
    let sampled = || wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let storage = |format| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension: wgpu::TextureViewDimension::D2Array,
    };
    let types = [
        sampled(),
        if projection {
            storage(wgpu::TextureFormat::Rgba32Float)
        } else {
            sampled()
        },
        storage(if projection {
            wgpu::TextureFormat::Rgba32Float
        } else {
            wgpu::TextureFormat::Rgba16Float
        }),
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(64),
        },
    ];
    let entries: Vec<_> = types
        .into_iter()
        .enumerate()
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(if projection {
            "Xor source32 projection layout"
        } else {
            "Xor normalized diffuse grid layout"
        }),
        entries: &entries,
    })
}

impl std::fmt::Debug for CookPipelines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CookPipelines").finish_non_exhaustive()
    }
}
impl CookPipelines {
    pub(super) fn new_with_dispatch(device: &wgpu::Device, dispatch: DiffuseDispatch) -> Self {
        let pano_layout = layout(
            device,
            Some(wgpu::TextureViewDimension::D2),
            wgpu::TextureViewDimension::D2Array,
        );
        let cube_layout = layout(
            device,
            Some(wgpu::TextureViewDimension::Cube),
            wgpu::TextureViewDimension::D2Array,
        );
        let dfg_layout = layout(device, None, wgpu::TextureViewDimension::D2);
        let projection_layout = grid_layout(device, true);
        let diffuse_layout = grid_layout(device, false);
        Self {
            _capacity: None,
            diffuse_dispatch: dispatch,
            convert: pipeline(device, &pano_layout, RecipeKind::Convert, dispatch),
            mips: pipeline(device, &cube_layout, RecipeKind::Mips, dispatch),
            projection: pipeline(device, &projection_layout, RecipeKind::Projection, dispatch),
            diffuse: pipeline(device, &diffuse_layout, RecipeKind::Diffuse, dispatch),
            prefilter: pipeline(device, &cube_layout, RecipeKind::Prefilter, dispatch),
            dfg: pipeline(device, &dfg_layout, RecipeKind::Dfg, dispatch),
            pano_layout,
            cube_layout,
            projection_layout,
            diffuse_layout,
            dfg_layout,
        }
    }

    pub(super) fn get(&self, kind: RecipeKind) -> &wgpu::ComputePipeline {
        match kind {
            RecipeKind::Convert => &self.convert,
            RecipeKind::Mips => &self.mips,
            RecipeKind::Projection => &self.projection,
            RecipeKind::Diffuse => &self.diffuse,
            RecipeKind::Prefilter => &self.prefilter,
            RecipeKind::Dfg => &self.dfg,
        }
    }
}
