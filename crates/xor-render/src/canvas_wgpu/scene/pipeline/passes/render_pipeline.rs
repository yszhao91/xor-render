//! 固定PSO的轻量装配；各调用者明确选择相机或Shadow深度域。
#[allow(clippy::too_many_arguments)]
pub(in crate::canvas_wgpu::scene) fn render_pipeline(
    device: &wgpu::Device,
    label: &str,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    vertex_entry: &str,
    fragment_entry: Option<&str>,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    color_format: Option<wgpu::TextureFormat>,
    depth_stencil: Option<wgpu::DepthStencilState>,
    primitive: wgpu::PrimitiveState,
    preview_ambient: Option<bool>,
    blend: Option<wgpu::BlendState>,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    render_pipeline_with_constants(
        device,
        label,
        shader,
        layout,
        vertex_entry,
        fragment_entry,
        buffers,
        color_format,
        depth_stencil,
        primitive,
        preview_ambient,
        blend,
        sample_count,
        &[],
    )
}

// 编译常量仍进入同一工厂，不建立第二条PSO创建路径。
#[allow(clippy::too_many_arguments)]
pub(in crate::canvas_wgpu::scene::pipeline) fn render_pipeline_with_constants(
    device: &wgpu::Device,
    label: &str,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    vertex_entry: &str,
    fragment_entry: Option<&str>,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    color_format: Option<wgpu::TextureFormat>,
    depth_stencil: Option<wgpu::DepthStencilState>,
    primitive: wgpu::PrimitiveState,
    preview_ambient: Option<bool>,
    blend: Option<wgpu::BlendState>,
    sample_count: u32,
    extra_constants: &[(&str, f64)],
) -> wgpu::RenderPipeline {
    let mut constants = preview_ambient
        .map(|value| vec![("PREVIEW_AMBIENT", if value { 1.0 } else { 0.0 })])
        .unwrap_or_default();
    constants.extend_from_slice(extra_constants);
    let targets = color_format.map(|format| {
        vec![Some(wgpu::ColorTargetState {
            format,
            blend,
            write_mask: if fragment_entry == Some("fs_cluster_depth")
                || (cfg!(debug_assertions)
                    && fragment_entry == Some("fs_scene")
                    && vertex_entry == "vs_scene_visible"
                    && std::env::var_os("XOR_RENDER_HDR_STUDY").is_some_and(|v| v == "depth"))
            {
                wgpu::ColorWrites::empty()
            } else {
                wgpu::ColorWrites::ALL
            },
        })]
    });
    // 测试进程遇到驱动原生异常时，保留最后一个实际PSO边界。
    #[cfg(test)]
    eprintln!("实际PSO开始：{label} VS={vertex_entry} FS={fragment_entry:?}");
    #[cfg(test)]
    let observation = crate::canvas_wgpu::scene::program_preparation::test_observation::begin_api(
        "pipeline",
        None,
        || {
            serde_json::json!({"consumer":"MainFactory","origin":"generic_factory_unclassified_until_shader_match","label":label,
            "shader":crate::canvas_wgpu::scene::program_preparation::test_observation::shader(shader),
            "vertex_entry":vertex_entry,"fragment_entry":fragment_entry,"samples":sample_count,
            "primitive":format!("{primitive:?}"),"target":format!("{color_format:?}"),
            "raster":super::super::raster::slot(primitive.cull_mode.is_none(),primitive.front_face==wgpu::FrontFace::Cw),
            "blend_enabled":blend.is_some(),
            "preview_ambient":preview_ambient})
        },
    );
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: extra_constants,
                ..Default::default()
            },
            buffers,
        },
        primitive,
        depth_stencil,
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: fragment_entry.map(|entry_point| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            targets: targets.as_deref().unwrap_or(&[]),
        }),
        multiview_mask: None,
        cache: None,
    });
    #[cfg(test)]
    crate::canvas_wgpu::scene::program_preparation::test_observation::finish(
        observation,
        true,
        || serde_json::Value::Null,
    );
    #[cfg(test)]
    eprintln!("实际PSO完成：{label}");
    pipeline
}
