//! 只验证真实句柄复用、替换和旧命令寿命；不以创建次数宣称帧时间收益。
use super::*;
use crate::canvas_wgpu::scene::{
    gpu_tests::{image, runtime_support::device as gpu_device},
    visibility::lod::{
        LodBinInput, LodCatalogInput, LodError, LodPhase, LodResourcePlan, LodSource, LodViewParams,
    },
};

#[test]
#[ignore = "真实GPU：LOD稳态缓存命中、四表换Buffer、管线/设备身份和拒绝不修改当前缓存"]
fn current_bindings_reuse_real_handles_and_invalidate_every_external_input() {
    let (device, queue) = gpu_device(false);
    let mut lod = plan(&device, u64::MAX).unwrap().create(&device);
    let pipelines = LodPipelines::new(&device);
    let mut buffers = std::array::from_fn::<_, 4, _>(|_| input_buffer(&device));
    let mut leases = input_leases();
    let first = lod.bind_inputs(&pipelines, input(&buffers, &leases));
    let phase_ptr = lod.phases().as_ptr();
    let same_scope = pipelines.clone();
    let mut observations = Vec::new();
    for round in 0..4 {
        let reused = lod.bind_inputs(&same_scope, input(&buffers, &leases));
        observations.push(serde_json::json!({"stage": "steady", "round": round,
            "bindings": comparison(&first, &reused),
            "owner_same": std::sync::Arc::ptr_eq(&pipelines.device_owner, &same_scope.device_owner)}));
        assert_same(&first, &reused);
        assert_eq!(phase_ptr, lod.phases().as_ptr());
    }
    queue.write_buffer(&buffers[0], 0, &[0; 16]);
    assert_same(
        &first,
        &lod.bind_inputs(&pipelines, input(&buffers, &leases)),
    );
    // 第二个Instance按相同顺序创建真实目录/PSO/四表，覆盖原生局部Eq碰撞。
    // 不把foreign Device与旧PSO拼装后尝试创建绑定；私有入口已经不能传入裸Device。
    let (other_device, _) = gpu_device(false);
    let other_lod = plan(&other_device, u64::MAX).unwrap().create(&other_device);
    let other_pipelines = LodPipelines::new(&other_device);
    let other_buffers = std::array::from_fn::<_, 4, _>(|_| input_buffer(&other_device));
    let other_leases = input_leases();
    let foreign_match = lod.binding_cache.as_ref().unwrap().matches(
        &other_pipelines,
        input(&other_buffers, &other_leases),
        &other_lod,
        None,
    );
    observations.push(serde_json::json!({"stage": "foreign_instance_device",
        "public_device_eq": device == other_device,
        "owner_same": std::sync::Arc::ptr_eq(&pipelines.device_owner, &other_pipelines.device_owner),
        "cache_match": foreign_match}));
    assert!(!foreign_match);
    drop((other_lod, other_pipelines, other_buffers, other_device));
    let mut previous = first;
    for index in 0..buffers.len() {
        buffers[index] = input_buffer(&device);
        leases[index] = input_leases()[index].clone();
        let current = lod.bind_inputs(&pipelines, input(&buffers, &leases));
        observations.push(serde_json::json!({"stage": "replace_input", "slot": index,
            "bindings": comparison(&previous, &current)}));
        assert_different(&previous, &current);
        assert_same(
            &current,
            &lod.bind_inputs(&pipelines, input(&buffers, &leases)),
        );
        previous = current;
    }
    // 纯预检失败不进入bind_inputs；既有缓存不能被未来资源计划污染。
    assert!(plan(&device, 0).is_err());
    assert_same(
        &previous,
        &lod.bind_inputs(&pipelines, input(&buffers, &leases)),
    );
    let replacement = LodPipelines::new(&device);
    let replacement_match = lod.binding_cache.as_ref().unwrap().matches(
        &replacement,
        input(&buffers, &leases),
        &lod,
        None,
    );
    let current = lod.bind_inputs(&replacement, input(&buffers, &leases));
    observations.push(serde_json::json!({"stage": "replace_pso_scope",
        "owner_same": std::sync::Arc::ptr_eq(&pipelines.device_owner, &replacement.device_owner),
        "cache_match_before_replace": replacement_match,
        "bindings": comparison(&previous, &current)}));
    assert!(!replacement_match);
    assert_different(&previous, &current);
    // 不提交的编码器退出不使绑定失效，下一次沿用仍有效的资源句柄。
    let mut cancelled = device.create_command_encoder(&Default::default());
    lod.encode_phase(
        &mut cancelled,
        &replacement,
        &current,
        0,
        LodPhase::Arguments,
        device.limits().max_compute_workgroups_per_dimension,
    );
    drop(cancelled);
    assert_same(
        &current,
        &lod.bind_inputs(&replacement, input(&buffers, &leases)),
    );
    image::save(
        "lod-binding-owner-observations",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({"schema_version": 1,
            "scope": "private_scene_renderer_device_owner", "observations": observations}))
        .unwrap(),
    );
}

#[test]
#[ignore = "真实GPU：缓存和目录替换并退出全部CPU owner后，旧CommandBuffer仍读取原目录"]
fn encoded_commands_keep_retired_bindings_and_directory_until_submission() {
    let (device, queue) = gpu_device(false);
    let mut lod = plan(&device, u64::MAX).unwrap().create(&device);
    let pipelines = LodPipelines::new(&device);
    let mut buffers = std::array::from_fn::<_, 4, _>(|_| input_buffer(&device));
    let mut leases = input_leases();
    let old = lod.bind_inputs(&pipelines, input(&buffers, &leases));
    let params = LodViewParams::for_current(&lod, 0, identity(), [64, 64], 1.0).unwrap();
    // 测试直接写参数，生产仍只由已获准FrameUploads复制同ABI。
    queue.write_buffer(&lod.params, 0, bytemuck::bytes_of(&params));
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("LOD retired binding args readback"),
        size: 40,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    lod.encode_phase(
        &mut encoder,
        &pipelines,
        &old,
        0,
        LodPhase::Arguments,
        device.limits().max_compute_workgroups_per_dimension,
    );
    encoder.copy_buffer_to_buffer(&lod.args, 0, &readback, 0, 40);
    let command = encoder.finish();
    buffers[0] = input_buffer(&device);
    leases[0] = input_leases()[0].clone();
    let newer = lod.bind_inputs(&pipelines, input(&buffers, &leases));
    assert_different(&old, &newer);
    let mut replacement = plan(&device, u64::MAX).unwrap().create(&device);
    assert_different(
        &newer,
        &replacement.bind_inputs(&pipelines, input(&buffers, &leases)),
    );
    drop((old, newer, lod, replacement, pipelines, buffers, leases));
    queue.submit([command]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .unwrap()
        .unwrap();
    let range = readback.slice(..).get_mapped_range();
    let words = range
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .collect::<Vec<_>>();
    let expected = [3, 0, 7, 0, 0, 2, 0, 11, 0, 0];
    image::save("lod-retired-command-args", "u32le", &range);
    image::save(
        "lod-retired-command-args",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({"schema_version": 1,
            "byte_order": "little_endian", "expected_words": expected, "actual_words": words,
            "cpu_owners_dropped_before_submit": true}))
        .unwrap(),
    );
    assert_eq!(words, expected);
    drop(range);
    readback.unmap();
}

pub(super) fn input_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("LOD cache input identity"),
        size: 512,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn input<'a>(
    buffers: &'a [wgpu::Buffer; 4],
    leases: &'a [ResourceLease; 4],
) -> LodInputBuffers<'a> {
    LodInputBuffers {
        models: &buffers[0],
        references: &buffers[1],
        metadata: &buffers[2],
        bounds: &buffers[3],
        leases: leases.each_ref(),
    }
}

fn plan(
    device: &wgpu::Device,
    budget: u64,
) -> Result<LodResourcePlan, crate::canvas_wgpu::CanvasRenderError> {
    LodResourcePlan::new(
        &device.limits(),
        LodCatalogInput {
            terrain_choices: &[],
            sources: &[LodSource {
                levels: [0, 1, 1, 0],
                ..Default::default()
            }],
            errors: &[LodError::default()],
            bins: &[LodBinInput {
                base_batch: 0,
                level: 0,
                sources: 0..1,
                geometry: crate::canvas_wgpu::scene::mesh::GeometryDrawAddress {
                    page: crate::canvas_wgpu::scene::mesh::GeometryPageSlot(0),
                    triangles: 7..10,
                    edges: 11..13,
                },
            }],
            pages: &[crate::canvas_wgpu::scene::mesh::GeometryPageExtent {
                vertices: 3,
                indices: 160,
            }],
        },
        &crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(budget, 0).0,
    )
}

fn input_leases() -> [ResourceLease; 4] {
    crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial_parts(u64::MAX, [512; 4]).1
}

pub(super) fn identity() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn assert_same(a: &LodFrameBindings, b: &LodFrameBindings) {
    assert_eq!(a.select, b.select);
    assert_eq!(a.count, b.count);
}

fn assert_different(a: &LodFrameBindings, b: &LodFrameBindings) {
    assert_ne!(a.select, b.select);
    assert_ne!(a.count, b.count);
}

fn comparison(a: &LodFrameBindings, b: &LodFrameBindings) -> serde_json::Value {
    serde_json::json!({"select_same": a.select == b.select, "count_same": a.count == b.count})
}
