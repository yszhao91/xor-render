//! 实际requested设备生成不足仍保留完整采样；拒绝必须发生在任何环境创建前。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};

#[test]
#[ignore = "真实GPU：requested storageTextures=1，Full Preview/Disabled合法，HDR创建前原子拒绝"]
fn one_storage_texture_preserves_sampling_and_rejects_hdr_atomically() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_textures_per_shader_stage: 1,
            ..Default::default()
        }),
    );
    assert_eq!(device.limits().max_storage_textures_per_shader_stage, 1);
    assert!(device.limits().max_sampled_textures_per_shader_stage >= 9);
    assert!(device.limits().max_uniform_buffers_per_shader_stage >= 3);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    let config = support::config();
    let mut cold = support::renderer_unforced(&device, &scene, &assets, config);
    let cold_account = cold.scene.environment.test_budget();
    for _ in 0..2 {
        let before_dirty = dirty(&cold);
        let revision = cold.scene_revision;
        assert_reject(&mut cold, &device, &queue);
        assert_eq!(dirty(&cold), before_dirty);
        assert_eq!(cold.scene_revision, revision);
        assert_eq!(cold.scene_snapshot, scene);
        assert!(cold.scene.environment.test_outputs().is_none());
        assert!(cold.scene.environment.test_bank().is_none());
        assert_eq!(cold_account.used_bytes(), 0);
        assert_eq!(cold.upload_pool.test_pending_transfer_count(), 0);
    }
    drop(cold);
    assert_eq!(cold_account.used_bytes(), 0);
    scene.environment = CanvasSceneEnvironment::default();
    let mut renderer = support::renderer_unforced(&device, &scene, &assets, config);
    let account = renderer.scene.environment.test_budget();
    for mode in [EnvironmentMode::Preview, EnvironmentMode::Disabled] {
        scene.environment.mode = mode;
        renderer.set_scene(&scene);
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        let expected = state::fresh_unforced(&device, &queue, &scene, &assets, config);
        let label = format!("e36-v2-storage1-{mode:?}");
        support::save_frame(&label, &actual);
        support::save_frame(&format!("{label}-fresh"), &expected);
        assert_eq!(actual, expected);
        if mode == EnvironmentMode::Disabled {
            assert_eq!(support::center(&actual), [0.0; 3]);
        }
        let diag = &renderer.diagnostics().environment;
        assert!(diag.supported_sampling && !diag.supported_cook);
        assert!(!diag.cook_required && !diag.dfg_cook_required);
        assert_eq!(diag.cook_algorithm_revision, None);
        state::settle(&mut renderer, &device, &queue);
        assert_eq!(
            account.used_bytes(),
            120,
            "完整采样布局实际创建immutable银行"
        );
    }
    let cached_scene = scene.clone();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(asset.asset_key().clone());
    renderer.set_scene(&scene);
    let frozen = BankState::new(&renderer, &cached_scene);
    for _ in 0..2 {
        assert_reject(&mut renderer, &device, &queue);
        frozen.assert_unchanged(&renderer, &cached_scene);
        assert_eq!(account.used_bytes(), 120);
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    }
    drop(frozen);
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::Disabled,
        ..Default::default()
    };
    renderer.set_scene(&scene);
    let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let expected = state::fresh_unforced(&device, &queue, &scene, &assets, config);
    support::save_frame("e36-v2-storage1-disabled-retry", &actual);
    support::save_frame("e36-v2-storage1-disabled-retry-fresh", &expected);
    assert_eq!(actual, expected);
    drop(renderer);
    assert_eq!(account.used_bytes(), 0);
    support::save_report(
        "e36-v2-storage1-admission",
        serde_json::json!({
            "requested_storage_textures":1, "sampling_supported":true, "cook_supported":false,
            "initial_hdr_refund_bytes":0, "preview_disabled_bank_bytes":120,
            "later_hdr_preserves_handles_dirty_cache":true, "hdr_attempts":4,
            "logical_capacity_not_vram":true,
            "test_mode_forced":false,"cooperative_cook_not_evaluated":true,
        }),
    );
}

fn assert_reject(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) {
    let error = match support::frame::encode(renderer, device, queue, [64, 64]) {
        Err(error) => error,
        Ok(_) => panic!("一个storageTexture不能合法创建双输出Projection"),
    };
    assert!(matches!(
        error,
        CanvasRenderError::UnsupportedGpuEnvironment { .. }
    ));
}

fn dirty(renderer: &WgpuCanvasRenderer) -> [bool; 6] {
    [
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.assets_dirty,
        renderer.environment_source_dirty,
        renderer.environment_params_dirty,
        renderer.scene.environment.authoritative_rebuild_required(),
    ]
}

fn cache(renderer: &WgpuCanvasRenderer, scene: &CanvasSceneSnapshot) -> Option<[usize; 3]> {
    renderer
        .scene
        .instance_cache
        .plan(scene, renderer.gizmo_mode)
        .map(|plan| {
            [
                plan.writes.len(),
                plan.materials.len(),
                plan.transforms.len(),
            ]
        })
}

/// 真实bank与group2都带原凭证；其余CPU镜像/布局/账本观察不创建额外GPUowner。
struct BankState {
    bank: crate::canvas_wgpu::scene::environment::EnvironmentBindingSnapshot,
    group: wgpu::BindGroup,
    leases: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    scene: CanvasSceneSnapshot,
    revision: u64,
    cursor: Option<(crate::canvas_scene::CanvasSceneCursor, u64)>,
    indices: std::collections::HashMap<String, usize>,
    pending: std::collections::HashSet<usize>,
    dirty: [bool; 6],
    cache: Option<[usize; 3]>,
    capacities: [u64; 3],
    budgets: [u64; 4],
    memory: crate::production::EnvironmentMemory,
    mode: EnvironmentMode,
}

impl BankState {
    fn new(renderer: &WgpuCanvasRenderer, cached: &CanvasSceneSnapshot) -> Self {
        let (group, leases) = renderer.scene.test_lighting_binding_resources();
        let stats = renderer.scene.environment.stats();
        assert!(renderer.scene.environment.test_outputs().is_none());
        assert!(cache(renderer, cached).is_some());
        Self {
            bank: renderer.scene.environment.test_bank().unwrap(),
            group,
            leases,
            scene: renderer.scene_snapshot.clone(),
            revision: renderer.scene_revision,
            cursor: renderer.source_cursor,
            indices: renderer.object_indices.clone(),
            pending: renderer.pending_instances.clone(),
            dirty: dirty(renderer),
            cache: cache(renderer, cached),
            capacities: [
                renderer.scene.bounds.capacity_bytes(),
                renderer.scene.instance_cache.capacity_bytes(),
                renderer.scene.instance_buffers.cpu_table_capacity_bytes(),
            ],
            budgets: [
                renderer.scene.environment.test_budget().used_bytes(),
                renderer.scene.target_budget.used_bytes(),
                renderer.scene.resident_texture_budget.used_bytes(),
                renderer.scene.local_lighting.budget.used_bytes(),
            ],
            memory: stats.memory,
            mode: renderer.scene.environment.mode(),
        }
    }

    fn assert_unchanged(&self, renderer: &WgpuCanvasRenderer, cached: &CanvasSceneSnapshot) {
        let other = Self::new(renderer, cached);
        assert_eq!(self.group, other.group);
        assert_eq!(self.leases.len(), other.leases.len());
        for (a, b) in self.leases.iter().zip(&other.leases) {
            assert!(a.same_allocation(b));
        }
        assert!(self.bank.same_resources(&other.bank));
        assert_eq!(self.bank.diffuse.texture, other.bank.diffuse.texture);
        assert_eq!(self.bank.dfg.texture, other.bank.dfg.texture);
        assert_eq!(self.bank.params.buffer, other.bank.params.buffer);
        assert_eq!(self.scene, other.scene);
        assert_eq!(self.revision, other.revision);
        assert_eq!(self.cursor, other.cursor);
        assert_eq!(self.indices, other.indices);
        assert_eq!(self.pending, other.pending);
        assert_eq!(self.dirty, other.dirty);
        assert_eq!(self.cache, other.cache);
        assert_eq!(self.capacities, other.capacities);
        assert_eq!(self.budgets, other.budgets);
        assert_eq!(self.memory, other.memory);
        assert_eq!(self.mode, other.mode);
    }
}
