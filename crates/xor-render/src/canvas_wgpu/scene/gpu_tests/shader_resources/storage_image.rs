//! 过量Dispatch仍仅写合法输入域；外围输出纹素与Buffer guard完整保留。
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
    report::sources("storage-image", language, author, &program);
    let entries = &program.reflection().entries;
    let [entry] = entries.as_slice() else {
        panic!("资源Compute须保真实唯一入口")
    };
    assert_eq!(entry.stage, ShaderModuleStage::Compute);
    assert_eq!(entry.workgroup_size, [4, 1, 1]);
    assert_eq!(entry.resources.len(), 2);
    let context = shared::context();
    let counter = ProgramCounter::default();
    let capacity = counter.reserve(0, 1, 1).unwrap();
    let (budget, seed) = ResourceBudget::with_initial(1 << 20, 0);
    drop(seed);
    let input = oracle::input_words();
    let initial = vec![f::GUARD; (oracle::OUTPUT[0] * oracle::OUTPUT[1] * 4) as usize];
    let upload_input = f::padded(&oracle::bytes(&input), oracle::INPUT, 16);
    let upload_output = f::padded(&oracle::bytes(&initial), oracle::OUTPUT, 16);
    let sizes = [
        u64::from(oracle::INPUT[0] * oracle::INPUT[1] * 16),
        u64::from(oracle::OUTPUT[0] * oracle::OUTPUT[1] * 16),
        upload_input.len() as u64,
        upload_output.len() as u64,
        f::readback_initial(oracle::OUTPUT[1]).len() as u64,
    ];
    let leases = f::reserve(&budget, &sizes);
    let scope = context
        .device()
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let (pipeline, layout) = pipeline::build(&context, &program, &entry.name);
    let textures = vec![
        f::texture(
            &context,
            wgpu::TextureFormat::Rgba32Uint,
            oracle::INPUT,
            wgpu::TextureDimension::D2,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        ),
        f::texture(
            &context,
            wgpu::TextureFormat::Rgba32Uint,
            oracle::OUTPUT,
            wgpu::TextureDimension::D2,
            wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        ),
    ];
    let views = textures
        .iter()
        .map(|t| t.create_view(&Default::default()))
        .collect::<Vec<_>>();
    let buffers = vec![
        f::buffer(&context, &upload_input, wgpu::BufferUsages::COPY_SRC),
        f::buffer(&context, &upload_output, wgpu::BufferUsages::COPY_SRC),
        f::readback(&context, oracle::OUTPUT[1]),
    ];
    let group = context
        .device()
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("实际Typed Uint/StorageImage group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
            ],
        });
    let owner = Arc::new(f::Owner {
        pipeline: f::Pipeline::Compute(pipeline),
        textures,
        buffers,
        leases,
        capacity,
        context: Arc::clone(&context),
        submitted: AtomicU64::new(0),
    });
    assert_eq!(counter.live(), 1);
    assert_eq!(budget.used_bytes(), sizes.iter().sum::<u64>());
    let mut frame = context.create_frame_encoder(Some("作者StorageImage同一共同帧"));
    capture::upload(
        &mut frame,
        &owner.buffers[0],
        &owner.textures[0],
        oracle::INPUT,
    );
    capture::upload(
        &mut frame,
        &owner.buffers[1],
        &owner.textures[1],
        oracle::OUTPUT,
    );
    {
        let mut pass = frame.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        let f::Pipeline::Compute(pipeline) = &owner.pipeline else {
            panic!("真实Compute PSO类型错误")
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(
            oracle::DISPATCH[0],
            oracle::DISPATCH[1],
            oracle::DISPATCH[2],
        );
    }
    let (raw, actual, sequence) =
        capture::finish(&owner, frame, 1, [oracle::OUTPUT[0], oracle::OUTPUT[1]]);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "实际StorageImage验证失败：{error:?}");
    let expected = oracle::expected(&input);
    let mut facts = report::observe(&owner);
    facts["extent"] = json!(oracle::OUTPUT);
    facts["input_extent"] = json!(oracle::INPUT);
    facts["dispatch"] = json!(oracle::DISPATCH);
    facts["encoded_dispatches"] = json!(1);
    facts["input_u32"] = json!(input);
    facts["initial_output_u32"] = json!(initial);
    facts["actual_texel_u32"] = json!(actual);
    facts["expected_texel_u32"] = json!(expected);
    facts["addends"] = json!([3, 5, 7, 11]);
    facts["guard"] = json!(f::GUARD);
    facts["row_pitch_bytes"] = json!(f::ROW);
    facts["prefix_bytes"] = json!(f::PREFIX);
    facts["row_padding_compared_as_texels"] = json!(false);
    facts["selected_entry"] = json!(entry.name);
    facts["submission_sequence"] = json!(sequence);
    facts["created_compute_pipelines"] = json!(1);
    facts["created_shader_modules"] = json!(1);
    facts["pipeline_live_before_release"] = json!(counter.live());
    facts["resource_cost_basis"] =
        json!("buffer真实size与纹理逻辑texel bytes；非物理显存或全部driver对象内存");
    facts["all_loads_inside_explicit_input_extent_guard"] = json!(true);
    drop(group);
    drop(views);
    drop(owner);
    facts["resource_bytes_after_release"] = json!(budget.used_bytes());
    facts["pipelines_after_release"] = json!(counter.live());
    report::write("storage-image", language, author, &program, &raw, facts);
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(counter.live(), 0);
    assert_eq!(
        actual, expected,
        "所有整数纹素及未写外围须等于独立wrapping oracle"
    );
}
