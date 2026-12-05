//! 真实Vertex/Fragment→RGBA32Float附件；2D隐式采样和3D显式LOD共享NonFiltering绑定。
mod oracle;
mod pipeline;
use super::super::shader_module::language_support as shared;
use super::{capture, fixture as f, report};
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget, scene::material_programs::ProgramCounter,
};
use serde_json::json;
use std::sync::{atomic::AtomicU64, Arc};
use xor_xsl::shader_module::ShaderModuleStage;

pub(super) fn run(language: &str, author: &str) {
    let program = super::compile(language, author);
    report::sources("graphics", language, author, &program);
    let entries = &program.reflection().entries;
    assert_eq!(entries.len(), 2);
    let vertex = entries
        .iter()
        .find(|e| e.stage == ShaderModuleStage::Vertex)
        .unwrap();
    let fragment = entries
        .iter()
        .find(|e| e.stage == ShaderModuleStage::Fragment)
        .unwrap();
    assert!(vertex.resources.is_empty());
    assert_eq!(fragment.resources.len(), 3);
    let context = shared::context();
    let counter = ProgramCounter::default();
    let capacity = counter.reserve(0, 1, 1).unwrap();
    let (budget, seed) = ResourceBudget::with_initial(1 << 20, 0);
    drop(seed);
    let volume = oracle::volume();
    let upload_2d = f::padded(&oracle::TWO_D, [2, 2, 1], 4);
    let upload_3d = f::padded(&volume, [2, 2, 3], 4);
    let sizes = [
        16,
        48,
        u64::from(oracle::WIDTH * oracle::HEIGHT * 16),
        upload_2d.len() as u64,
        upload_3d.len() as u64,
        f::readback_initial(oracle::HEIGHT).len() as u64,
    ];
    let leases = f::reserve(&budget, &sizes);
    let scope = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let (pipeline, layout) = pipeline::build(&context, &program, &vertex.name, &fragment.name);
    let textures = vec![
        f::texture(
            &context,
            wgpu::TextureFormat::Rgba8Unorm,
            [2, 2, 1],
            wgpu::TextureDimension::D2,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        ),
        f::texture(
            &context,
            wgpu::TextureFormat::Rgba8Unorm,
            [2, 2, 3],
            wgpu::TextureDimension::D3,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        ),
        f::texture(
            &context,
            wgpu::TextureFormat::Rgba32Float,
            [oracle::WIDTH, oracle::HEIGHT, 1],
            wgpu::TextureDimension::D2,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        ),
    ];
    let views = textures
        .iter()
        .map(|t| t.create_view(&Default::default()))
        .collect::<Vec<_>>();
    let sampler = context.device().create_sampler(&wgpu::SamplerDescriptor {
        label: Some("实际非过滤Nearest sampler"),
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let buffers = vec![
        f::buffer(&context, &upload_2d, wgpu::BufferUsages::COPY_SRC),
        f::buffer(&context, &upload_3d, wgpu::BufferUsages::COPY_SRC),
        f::readback(&context, oracle::HEIGHT),
    ];
    let group = context
        .device()
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("真实2D 3D图形资源"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
            ],
        });
    let owner = Arc::new(f::Owner {
        pipeline: f::Pipeline::Graphics(pipeline),
        textures,
        buffers,
        leases,
        capacity,
        context: Arc::clone(&context),
        submitted: AtomicU64::new(0),
    });
    assert_eq!(counter.live(), 1);
    assert_eq!(budget.used_bytes(), sizes.iter().sum::<u64>());
    let mut frame = context.create_frame_encoder(Some("作者资源图形同一共同帧"));
    capture::upload(&mut frame, &owner.buffers[0], &owner.textures[0], [2, 2, 1]);
    capture::upload(&mut frame, &owner.buffers[1], &owner.textures[1], [2, 2, 3]);
    {
        let mut pass = frame.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("真实Module图形附件"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &views[2],
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1.0,
                        g: 0.0,
                        b: 1.0,
                        a: 0.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let f::Pipeline::Graphics(pipeline) = &owner.pipeline else {
            panic!("真实图形PSO类型错误")
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    let (raw, actual, sequence) =
        capture::finish(&owner, frame, 2, [oracle::WIDTH, oracle::HEIGHT]);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "实际graphics验证失败：{error:?}");
    let expected = oracle::expected_bits();
    let mut facts = report::observe(&owner);
    facts["extent"] = json!([oracle::WIDTH, oracle::HEIGHT]);
    facts["source_2d_rgba8"] = json!(oracle::TWO_D);
    facts["source_3d_rgba8"] = json!(volume);
    facts["actual_texel_u32"] = json!(actual);
    facts["expected_texel_u32"] = json!(expected);
    facts["row_pitch_bytes"] = json!(f::ROW);
    facts["prefix_bytes"] = json!(f::PREFIX);
    facts["submission_sequence"] = json!(sequence);
    facts["encoded_draws"] = json!(1);
    facts["created_render_pipelines"] = json!(1);
    facts["created_shader_modules"] = json!(1);
    facts["pipeline_live_before_release"] = json!(counter.live());
    facts["resource_cost_basis"] =
        json!("buffer真实size与纹理逻辑texel bytes；非物理显存或全部driver对象内存");
    facts["sampler_binding"] = json!("NonFiltering; Nearest; Float sample filterable=false");
    facts["vertex_entry"] = json!(vertex.name);
    facts["fragment_entry"] = json!(fragment.name);
    facts["guard"] = json!(f::GUARD);
    facts["row_padding_compared_as_texels"] = json!(false);
    drop(group);
    drop(views);
    drop(sampler);
    drop(owner);
    facts["resource_bytes_after_release"] = json!(budget.used_bytes());
    facts["pipelines_after_release"] = json!(counter.live());
    report::write("graphics", language, author, &program, &raw, facts);
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(counter.live(), 0);
    assert_eq!(actual, expected, "完整附件逐f32位必须等于独立dyadic oracle");
}
