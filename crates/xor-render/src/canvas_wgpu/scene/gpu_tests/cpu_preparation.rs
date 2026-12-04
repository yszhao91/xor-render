//! 实际Context工厂→原worker候选→原Atomic GPU事务；不用新Renderer/银行代替成功owner。
#[path = "world_cpu_preparation.rs"]
mod world_cpu_preparation;
use super::*;
use crate::{
    canvas_scene::CanvasGizmoMode,
    canvas_wgpu::{CanvasRenderError, SceneCpuProfile},
};
use std::{
    sync::{atomic::AtomicBool, Arc},
    thread,
};
#[test]
#[ignore = "真实GPU：后台候选/原主图一致、Pending、同几何实例与纹理更新、旧Scene联合容量/来源拒绝"]
fn scene_cpu_preparation_actual_worker_commit_keeps_original_image_and_old_owner() {
    let context = super::scene_msaa::fixture::context();
    let config =
        super::scene_msaa::fixture::config(crate::production::SceneMsaaMode::Disabled, 256 << 20);
    let (scene, assets) = super::scene_msaa::fixture::triangle();
    let profile = SceneCpuProfile::from_context(
        &context,
        config,
        CanvasGizmoMode::Hidden,
        Default::default(),
    )
    .unwrap();
    let (s, a, p) = (scene.clone(), assets.clone(), profile.clone());
    let prepared = thread::spawn(move || p.prepare(&s, &a, &AtomicBool::new(false)))
        .join()
        .unwrap()
        .unwrap();
    let receipt = prepared.receipt();
    assert!(
        receipt.total_cpu_ns >= receipt.geometry_cpu_ns
            && receipt.geometry_cpu_ns >= receipt.geometry_paging_cpu_ns
    );
    assert!(receipt.geometry_paging_cpu_ns > 0);
    let mut actual =
        WgpuCanvasRenderer::try_with_context_and_cpu_profile(&context, FORMAT, 1, config, &profile)
            .unwrap();
    actual.set_scene(&scene);
    actual.set_assets(&assets);
    let requests = [super::scene_msaa::fixture::request(
        "worker",
        PhysicalCanvasRect::new(0, 0, 64, 32),
        RenderCanvasProfile::Game,
    )];
    assert!(matches!(
        super::scene_msaa::fixture::encode(
            &mut actual,
            &context,
            [64, 32],
            &requests,
            1,
            true,
            false
        ),
        Err(CanvasRenderError::ScenePreparationPending)
    ));
    actual
        .install_prepared_scene_cpu_with_sources(prepared, &scene, &assets)
        .unwrap();
    {
        let shared = actual
            .scene
            .reuse_cpu_asset_sources(&assets, false)
            .unwrap()
            .expect("同实际候选来源资格可交原Asset计划");
        assert!(Arc::ptr_eq(
            &shared.directories.meshes[&assets.meshes[0].key].vertices,
            &assets.meshes[0].vertices
        ));
        assert!(
            actual
                .scene
                .reuse_cpu_asset_sources(&assets, true)
                .unwrap()
                .is_none(),
            "AuthoritativeRebuild不借普通候选编码资格"
        );
        let mut changed = assets.clone();
        changed.meshes[0].revision += 1;
        assert!(
            actual
                .scene
                .reuse_cpu_asset_sources(&changed, false)
                .unwrap()
                .is_none(),
            "变化输入回原严格验证，不能借bool跳过"
        );
    }
    let first = super::scene_msaa::fixture::encode(
        &mut actual,
        &context,
        [64, 32],
        &requests,
        1,
        true,
        false,
    )
    .unwrap()
    .submit(&context);
    let mut reference = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    reference.set_gizmo_mode(CanvasGizmoMode::Hidden);
    reference.set_scene(&scene);
    reference.set_assets(&assets);
    let baseline = super::scene_msaa::fixture::encode(
        &mut reference,
        &context,
        [64, 32],
        &requests,
        1,
        true,
        false,
    )
    .unwrap()
    .submit(&context);
    assert_eq!(first.output, baseline.output);
    let diagnostics = &actual.diagnostics().preparation;
    assert_eq!(diagnostics.scene_cpu_worker_receipt, Some(receipt));
    assert_eq!(diagnostics.geometry_paging_cpu_ns, 0);
    assert_eq!(diagnostics.full_scene_domain_overrun_cpu_ns, 0);
    let old_vertex = actual.scene.mesh.vertices.as_ptr();
    let old_page = actual.scene.mesh.geometry_pages[0].vertices.as_ptr();
    let old_cpu_charge = profile.owner.budget.used_bytes();
    let mut moved = scene.clone();
    moved.objects[0].position[0] += 0.25;
    assert!(actual.scene_cpu_geometry_compatible(&moved, &assets, CanvasGizmoMode::Hidden));
    actual.set_scene(&moved);
    super::scene_msaa::fixture::encode(&mut actual, &context, [64, 32], &requests, 1, true, false)
        .unwrap()
        .submit(&context);
    assert_eq!(actual.scene.mesh.vertices.as_ptr(), old_vertex);
    assert_eq!(
        actual.scene.mesh.geometry_pages[0].vertices.as_ptr(),
        old_page
    );
    assert_eq!(
        profile.owner.budget.used_bytes(),
        old_cpu_charge,
        "实例变化不新增几何候选lease"
    );
    let quota = profile.owner.budget.clone();
    let used = quota.used_bytes();
    let mut held = quota.reserve(quota.limit_bytes() - used).unwrap();
    let all = held.lease(held.remaining_bytes()).unwrap();
    drop(held);
    assert!(profile
        .prepare(&scene, &assets, &AtomicBool::new(false))
        .is_err());
    assert_eq!(actual.scene_snapshot, moved);
    drop(all);
    let mut malformed = assets.clone();
    malformed.meshes[0].indices = Arc::from([u32::MAX; 3]);
    assert!(
        profile
            .prepare(&scene, &malformed, &AtomicBool::new(false))
            .is_err(),
        "完整原validator仍拒绝坏实际mesh，不因派生目录优化静默过滤"
    );
    let mut changed = assets.clone();
    changed.meshes[0].revision += 1;
    let stale = profile
        .prepare(&scene, &assets, &AtomicBool::new(false))
        .unwrap();
    assert!(actual
        .install_prepared_scene_cpu_with_sources(stale, &scene, &changed)
        .is_err());
    assert_eq!(actual.scene_snapshot, moved);
    assert_eq!(actual.asset_snapshot, assets);
    let wrong_scope = SceneCpuProfile::from_context(
        &context,
        config,
        CanvasGizmoMode::Hidden,
        Default::default(),
    )
    .unwrap();
    let wrong = wrong_scope
        .prepare(&scene, &assets, &AtomicBool::new(false))
        .unwrap();
    assert!(actual
        .install_prepared_scene_cpu_with_sources(wrong, &scene, &assets)
        .is_err());
    assert_eq!(actual.scene_snapshot, moved);
    let mut textures = assets.clone();
    textures
        .textures
        .push(crate::production::RenderTextureAsset {
            key: "unused-real-texture".into(),
            revision: 1,
            srgb: true,
            mip_provenance: None,
            cooked_bc7: None,
            mips: vec![crate::production::RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([255; 4]),
            }],
        });
    assert!(actual.scene_cpu_geometry_compatible(&moved, &textures, CanvasGizmoMode::Hidden));
    actual.set_assets(&textures);
    super::scene_msaa::fixture::encode(&mut actual, &context, [64, 32], &requests, 1, true, false)
        .unwrap()
        .submit(&context);
    assert_eq!(actual.scene_snapshot, moved);
    // 一次真实热替换在原额度内同时持旧/新候选；提交才退休旧CPU租约。
    let mut next_scene = scene.clone();
    next_scene.objects.push(CanvasSceneObject::new(
        "new-geometry",
        CanvasSceneShape::Cube,
    ));
    let next = profile
        .prepare(&next_scene, &textures, &AtomicBool::new(false))
        .unwrap();
    let next_receipt = next.receipt();
    let new_bytes = next.geometry_lease.bytes();
    assert_ne!(next_receipt.allocation_id, receipt.allocation_id);
    actual
        .install_prepared_scene_cpu_with_sources(next, &next_scene, &textures)
        .unwrap();
    super::scene_msaa::fixture::encode(&mut actual, &context, [64, 32], &requests, 1, true, false)
        .unwrap()
        .submit(&context);
    assert_eq!(
        profile.owner.budget.used_bytes(),
        profile.owner._primitive_lease.bytes()
            + new_bytes
            + actual
                .scene
                .cpu_preparation
                .source_directory_lease
                .as_ref()
                .map_or(0, |l| l.bytes()),
        "旧CPU几何租约只在实际GPU提交成功后退休"
    );
    assert_eq!(
        actual.diagnostics().preparation.scene_cpu_worker_receipt,
        Some(next_receipt)
    );
    // 已提交资产目录仍真实存活；Pending不能释放该租约或重复计费。
    let committed_charge = profile.owner.budget.used_bytes();
    let directory_id = actual
        .scene
        .cpu_preparation
        .source_directory_lease
        .as_ref()
        .unwrap()
        .id();
    // 新Full没有第二份候选不能偷偷跑builder；下一次实际源变化保留旧成功owner。
    let mut structural = next_scene.clone();
    structural.objects.push(CanvasSceneObject::new(
        "requires-candidate",
        CanvasSceneShape::Cube,
    ));
    actual.set_scene(&structural);
    assert!(matches!(
        super::scene_msaa::fixture::encode(
            &mut actual,
            &context,
            [64, 32],
            &requests,
            1,
            true,
            false
        ),
        Err(CanvasRenderError::ScenePreparationPending)
    ));
    assert_eq!(profile.owner.budget.used_bytes(), committed_charge);
    assert_eq!(
        actual
            .scene
            .cpu_preparation
            .source_directory_lease
            .as_ref()
            .unwrap()
            .id(),
        directory_id
    );
    // 销毁成功owner才释放源目录和几何；最终profile也释放后额度归零。
    drop(actual);
    assert_eq!(quota.used_bytes(), profile.owner._primitive_lease.bytes());
    drop(profile);
    assert_eq!(quota.used_bytes(), 0);
}
