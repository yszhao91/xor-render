//! 最近反向相机深度的显式解析；整数身份、法线与深度绝不独立平均。
use super::programs::ResolveProgram;
use crate::canvas::CanvasAuxiliaryOutputs;

pub(super) fn create(
    device: &wgpu::Device,
    outputs: CanvasAuxiliaryOutputs,
    samples: u32,
    temporal_aa: bool,
    direct_history: bool,
) -> ResolveProgram {
    // ID 直写时仍读取覆盖。保证反向深度恰为零的真实远面保留法线。
    let direct_id = direct_history && super::super::split_light::kernel::selected().id;
    let outputs = CanvasAuxiliaryOutputs {
        motion_vectors: outputs.motion_vectors && !direct_history,
        ..outputs
    };
    let temporal_aa = temporal_aa && !direct_history;
    let mut entries = vec![texture_entry(0, wgpu::TextureSampleType::Depth, samples)];
    if outputs.normal_roughness {
        entries.push(texture_entry(
            1,
            wgpu::TextureSampleType::Float { filterable: false },
            samples,
        ));
    }
    if outputs.object_id {
        entries.push(texture_entry(2, wgpu::TextureSampleType::Uint, samples));
    }
    if outputs.motion_vectors {
        entries.push(texture_entry(
            3,
            wgpu::TextureSampleType::Float { filterable: false },
            samples,
        ));
    }
    if temporal_aa {
        entries.push(texture_entry(
            4,
            wgpu::TextureSampleType::Float { filterable: false },
            samples,
        ));
    }
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor nearest surface resolve source layout"),
        entries: &entries,
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor nearest surface resolve layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor nearest surface sample resolve shader"),
        source: wgpu::ShaderSource::Wgsl(
            resolve_source(outputs, samples, temporal_aa, direct_id).into(),
        ),
    });
    let mut targets = vec![outputs
        .depth
        .then(|| super::raster::target(wgpu::TextureFormat::R32Float))];
    if outputs.normal_roughness || outputs.object_id || outputs.motion_vectors {
        targets.push(
            outputs
                .normal_roughness
                .then(|| super::raster::target(wgpu::TextureFormat::Rgba16Float)),
        );
    }
    if !direct_id && (outputs.object_id || outputs.motion_vectors) {
        targets.push(
            outputs
                .object_id
                .then(|| super::raster::target(wgpu::TextureFormat::R32Uint)),
        );
    }
    if outputs.motion_vectors {
        targets.push(Some(super::raster::target(
            wgpu::TextureFormat::Rgba16Float,
        )));
    }
    if temporal_aa {
        targets.push(Some(super::raster::target(wgpu::TextureFormat::R32Float)));
    }
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor nearest surface sample resolve pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_resolve"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_resolve"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    ResolveProgram { layout, pipeline }
}
fn texture_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    samples: u32,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: samples > 1,
        },
        count: None,
    }
}

#[cfg(test)]
pub(super) fn source_with_predicted(
    outputs: CanvasAuxiliaryOutputs,
    samples: u32,
    temporal_aa: bool,
) -> String {
    resolve_source(outputs, samples, temporal_aa, false)
}
fn resolve_source(
    outputs: CanvasAuxiliaryOutputs,
    samples: u32,
    temporal_aa: bool,
    direct_id: bool,
) -> String {
    let mut source = String::from(include_str!("resolve_vertex.wgsl"));
    let kind = if samples > 1 { "multisampled_2d" } else { "2d" };
    source.push_str(&format!(
        "@group(0) @binding(0) var source_depth: texture_depth_{kind};\n"
    ));
    if outputs.normal_roughness {
        source.push_str(&format!(
            "@group(0) @binding(1) var source_normal: texture_{kind}<f32>;\n"
        ));
    }
    if outputs.object_id {
        source.push_str(&format!(
            "@group(0) @binding(2) var source_id: texture_{kind}<u32>;\n"
        ));
    }
    if outputs.motion_vectors {
        source.push_str(&format!(
            "@group(0) @binding(3) var source_motion: texture_{kind}<f32>;\n"
        ));
    }
    if temporal_aa {
        source.push_str(&format!(
            "@group(0) @binding(4) var source_predicted: texture_{kind}<f32>;\n"
        ));
    }
    let mut fields = String::new();
    if outputs.depth {
        fields.push_str("@location(0) depth: f32,\n");
    }
    if outputs.normal_roughness {
        fields.push_str("@location(1) normal_roughness: vec4<f32>,\n");
    }
    if outputs.object_id && !direct_id {
        fields.push_str("@location(2) object_id: u32,\n");
    }
    if outputs.motion_vectors {
        fields.push_str("@location(3) motion_vectors: vec4<f32>,\n");
    }
    if temporal_aa {
        fields.push_str("@location(4) predicted_previous_depth: f32,\n");
    }
    source.push_str(&format!("struct ResolvedSurface {{ {fields} }}\n@fragment fn fs_resolve(@builtin(position) position: vec4<f32>) -> ResolvedSurface {{\nlet pixel = vec2<i32>(position.xy);\nvar nearest = 0.0;\nvar selected = 0i;\nvar found = false;\n"));
    // GreaterEqual允许真实远面depth=0；ID/法线承担覆盖判据，depth-only无法区分far0与背景。
    let sample = if samples > 1 { "sample" } else { "0i" };
    source.push_str(&format!("for (var sample = 0i; sample < {samples}i; sample++) {{ let depth = textureLoad(source_depth, pixel, {sample});\n"));
    if direct_id {
        source.push_str("let valid = textureLoad(source_id, pixel, 0i).x != 0u;\n");
    } else if outputs.object_id {
        source.push_str(&format!("let token = textureLoad(source_id, pixel, {sample}); let valid = (token.x | (token.y << 16u)) != 0u;\n"));
    } else if outputs.normal_roughness {
        source.push_str(&format!(
            "let valid = textureLoad(source_normal, pixel, {sample}).w != 0.0;\n"
        ));
    } else if outputs.motion_vectors {
        source.push_str(&format!(
            "let valid = textureLoad(source_motion, pixel, {sample}).w > 0.0;\n"
        ));
    } else {
        source.push_str("let valid = depth > 0.0;\n");
    }
    // 严格大于只替换更近样本；按升序遍历时等深度保留最低sample index。
    source.push_str("if valid && (!found || depth > nearest) { nearest = depth; selected = sample; found = true; }\n}\n");
    source.push_str("var result: ResolvedSurface;\n");
    if outputs.depth {
        source.push_str("result.depth = nearest;\n");
    }
    if outputs.normal_roughness {
        source.push_str(&format!("result.normal_roughness = vec4<f32>(0.0); if found {{ let marked = textureLoad(source_normal, pixel, {}); result.normal_roughness = vec4<f32>(marked.xyz, abs(marked.w)); }}\n", if samples > 1 { "selected" } else { "0i" }));
    }
    if outputs.object_id && !direct_id {
        source.push_str(&format!("result.object_id = 0u; if found {{ let token = textureLoad(source_id, pixel, {}); result.object_id = token.x | (token.y << 16u); }}\n", if samples > 1 { "selected" } else { "0i" }));
    }
    if outputs.motion_vectors {
        source.push_str(&format!("result.motion_vectors = vec4<f32>(0.0); if found {{ result.motion_vectors = textureLoad(source_motion, pixel, {}); }}\n", if samples > 1 { "selected" } else { "0i" }));
    }
    if temporal_aa {
        source.push_str(&format!("result.predicted_previous_depth = 0.0; if found {{ result.predicted_previous_depth = textureLoad(source_predicted, pixel, {}).r; }}\n", if samples > 1 { "selected" } else { "0i" }));
    }
    source.push_str("return result;\n}\n");
    source
}

#[cfg(test)]
pub(super) fn source(outputs: CanvasAuxiliaryOutputs, samples: u32) -> String {
    source_with_predicted(outputs, samples, false)
}
