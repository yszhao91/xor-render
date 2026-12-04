//! 实际绑定别名与参数Copy重放合同；纯Read不因后续无绘制命令永久保留。
use super::{
    gpu_tests::{identity, input, input_buffer},
    *,
};
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::{
        gpu_tests::{image, runtime_support::device},
        visibility::lod::{
            LodBinInput, LodCatalogInput, LodError, LodPhase, LodResourcePlan, LodSource,
            LodViewParams,
        },
    },
    uploads::FrameUploadPool,
};

fn directory(device: &wgpu::Device, budget: &ResourceBudget) -> LodVisibility {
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
        budget,
    )
    .unwrap()
    .create(device)
}

#[test]
#[ignore = "真实GPU：LOD缓存四表别名与返回绑定同持原分配票据，稳定Arc不分配Vec"]
fn mesh_lod_cached_inputs_charge_until_last_real_binding_owner() {
    let (device, _) = device(false);
    let directory_budget = ResourceBudget::with_initial(u64::MAX, 0).0;
    let mut lod = directory(&device, &directory_budget);
    let pipelines = LodPipelines::new(&device);
    let (budget, leases) = ResourceBudget::with_initial_parts(4096, [512; 4]);
    let buffers = std::array::from_fn(|_| input_buffer(&device));
    let first = lod.bind_inputs(&pipelines, input(&buffers, &leases));
    let stable = lod.bind_inputs(&pipelines, input(&buffers, &leases));
    assert!(Arc::ptr_eq(&first.resources, &stable.resources));
    assert_eq!(first.resources.len(), 14);
    let steady_shared_arc = Arc::ptr_eq(&first.resources, &stable.resources);
    drop(stable);
    drop((leases, buffers));
    assert_eq!(budget.used_bytes(), 2048, "旧缓存和返回绑定持有原四表分配");
    let mut reservation = budget.reserve(2048).unwrap();
    let newer_leases = std::array::from_fn(|_| reservation.lease(512).unwrap());
    drop(reservation);
    let newer_buffers = std::array::from_fn(|_| input_buffer(&device));
    let current = lod.bind_inputs(&pipelines, input(&newer_buffers, &newer_leases));
    assert_ne!(first.select, current.select);
    assert_eq!(budget.used_bytes(), 4096);
    drop(first);
    assert_eq!(budget.used_bytes(), 2048, "旧版本最后绑定退出才退款");
    let last_old_owner_released = budget.used_bytes();
    drop((newer_buffers, newer_leases, current, lod));
    assert_eq!(budget.used_bytes(), 0);
    assert_eq!(directory_budget.used_bytes(), 0);
    image::save(
        "mesh-lod-cache-allocation-owners",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({"steady_shared_arc":steady_shared_arc,
            "binding_resource_count":14, "after_old_last_owner":last_old_owner_released,
            "after_all_input_owners":budget.used_bytes(),
            "after_directory_owner":directory_budget.used_bytes()}))
        .unwrap(),
    );
}

#[test]
#[ignore = "真实GPU：取消LOD命令后纯Read退出，实际params Copy重放直到提交完成或全取消才退款"]
fn mesh_lod_parameter_replay_retains_only_copy_after_original_read_is_cancelled() {
    let (device, queue) = device(false);
    let mut observations = Vec::new();
    for submitted in [false, true] {
        let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
        let mut lod = directory(&device, &budget);
        let sizes = lod.actual_buffer_sizes();
        let (inputs_budget, leases) = ResourceBudget::with_initial_parts(2048, [512; 4]);
        let buffers = std::array::from_fn(|_| input_buffer(&device));
        let pipelines = LodPipelines::new(&device);
        let bindings = lod.bind_inputs(&pipelines, input(&buffers, &leases));
        let params = LodViewParams::for_current(&lod, 0, identity(), [64, 64], 1.0).unwrap();
        let mut pool = FrameUploadPool::new(&device, 262144, 8);
        let mut earlier = device.create_command_encoder(&Default::default());
        let mut first = pool.begin(&device).unwrap();
        first.prepare(&device, 232).unwrap();
        lod.write_params(&mut earlier, &mut first, &params);
        bindings.retain_resources(&mut first);
        lod.encode_phase(
            &mut earlier,
            &pipelines,
            &bindings,
            0,
            LodPhase::Arguments,
            device.limits().max_compute_workgroups_per_dimension,
        );
        first.finish(&mut earlier);
        drop(first);
        let earlier = earlier.finish();
        let mut later = device.create_command_encoder(&Default::default());
        let mut replay = pool.begin(&device).unwrap();
        replay.replay_pending(&mut later);
        assert!(replay.replayed_bytes > 0, "必须编码实际参数Copy重放");
        replay.finish(&mut later);
        drop(replay);
        let later = later.finish();
        drop((lod, bindings, pipelines, buffers, leases));
        assert_eq!(inputs_budget.used_bytes(), 2048);
        assert_eq!(
            budget.used_bytes(),
            sizes.into_iter().sum::<u64>() - sizes[6],
            "本合同没有实际Raster读，bases不应被Compute十表错误保留"
        );
        drop(earlier);
        drop(pool.begin(&device).unwrap());
        assert_eq!(
            inputs_budget.used_bytes(),
            0,
            "后续纯Copy不能继承旧四表Read"
        );
        assert_eq!(
            budget.used_bytes(),
            sizes[7],
            "仅params实际Copy/replay仍持原分配"
        );
        observations.push(serde_json::json!({"later_submitted":submitted,
            "eleven_actual_sizes":sizes, "after_cancel_live":budget.used_bytes(),
            "old_input_live":inputs_budget.used_bytes()}));
        if submitted {
            queue.submit([later]);
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(std::time::Duration::from_secs(30)),
                })
                .unwrap();
        } else {
            drop(later);
        }
        drop(pool.begin(&device).unwrap());
        assert_eq!(budget.used_bytes(), 0);
    }
    image::save(
        "mesh-lod-copy-read-retirement",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({"observations":observations})).unwrap(),
    );
}
