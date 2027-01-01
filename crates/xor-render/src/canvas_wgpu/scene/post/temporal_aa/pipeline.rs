//! 十张时序纹理及可选的法线粗糙度加256B动态lateUniform；不借含对象表的Scene BG做全屏Resolve。
use crate::canvas_wgpu::CanvasRenderError;
mod footprint;
mod neighbors;
mod paired;
use std::num::NonZeroU64;

pub(super) struct TemporalAaProgram {
    pub(super) clouds: super::clouds::CloudPrograms,
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) pipeline: wgpu::RenderPipeline,
}
pub(super) fn validate(limits: &wgpu::Limits, ssil: bool) -> Result<(), CanvasRenderError> {
    for (limit, required, available) in [
        (
            "max_sampled_textures_per_shader_stage",
            10 + u64::from(ssil),
            u64::from(limits.max_sampled_textures_per_shader_stage),
        ),
        (
            "max_bindings_per_bind_group",
            11 + u64::from(ssil),
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_uniform_buffer_binding_size",
            256,
            limits.max_uniform_buffer_binding_size,
        ),
        (
            "max_dynamic_uniform_buffers_per_pipeline_layout",
            1,
            u64::from(limits.max_dynamic_uniform_buffers_per_pipeline_layout),
        ),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedTemporalAa {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}
pub(super) fn source(ssil: bool) -> String {
    // 普通时序路径不声明或绑定法线，保留原设备门槛。
    let indirect = if ssil {
        include_str!("indirect.wgsl")
    } else {
        "fn bounce(pixel: vec2<i32>, direct: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }\n"
    };
    let source = [
        include_str!("../../shaders/hdr_units.wgsl"),
        include_str!("input.wgsl"),
        include_str!("sampling.wgsl"),
        include_str!("sky.wgsl"),
        indirect,
        include_str!("resolve.wgsl"),
    ]
    .concat();
    // 仅独立 GPU 试验进程能关闭移动轮廓重验，比较相同设备上相同输入的前后差异。
    #[cfg(test)]
    if std::env::var_os("XOR_TEST_STRICT_FOOTPRINT").is_some() {
        assert!(source.contains("return mask==3u;"));
        return source.replace("return mask==3u;", "return false;");
    }
    source
}
pub(super) fn create(
    device: &wgpu::Device,
    ssil: bool,
    pipelines: &super::ScenePipelines,
) -> TemporalAaProgram {
    let mut entries: Vec<_> = (0..10)
        .chain(ssil.then_some(11))
        .map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: if binding == 2 || binding == 7 {
                    wgpu::TextureSampleType::Uint
                } else {
                    wgpu::TextureSampleType::Float { filterable: false }
                },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        })
        .collect();
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 10,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(256),
        },
        count: None,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor HDR temporal AA input layout"),
        entries: &entries,
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor HDR temporal AA pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let mut code = source(ssil);
    // 小型 HDR 回读夹具没有四附件。测试进程可独立验证采样调度，不改变产品准入。
    let paired = ssil
        && (pipelines.split.as_ref().is_some_and(|p| p.paired_indirect)
            || (cfg!(test) && std::env::var_os("XOR_TEST_PAIRED_SSIL").is_some()));
    if ssil && pipelines.split.is_none() && !paired {
        code = paired::forward(&code);
    } else if paired
        || pipelines
            .split
            .as_ref()
            .is_some_and(|p| p.covered || p.final_receiver)
    {
        code = footprint::specialize(&code);
        if paired {
            code = if pipelines.split.as_ref().is_some_and(|p| p.wet_receiver) {
                let code = paired::schedule(&code, 4);
                if crate::canvas_wgpu::scene::split_light::kernel::selected().tile {
                    neighbors::specialize(code)
                } else {
                    code
                }
            } else {
                let code = paired::specialize(&code);
                if std::env::var("XOR_RENDER_TAA_TAPS").as_deref() == Ok("1") {
                    neighbors::specialize(code)
                } else {
                    code
                }
            };
        }
    }
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor HDR temporal AA shader"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor HDR temporal AA resolve"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_temporal_aa"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_temporal_aa"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    TemporalAaProgram {
        layout,
        pipeline,
        clouds: super::clouds::CloudPrograms::new(device, pipelines),
    }
}
