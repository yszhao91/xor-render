use super::*;

fn signature() -> ShadowCacheSignature {
    ShadowCacheSignature {
        scene_revision: 1,
        asset_revision: 2,
        texture_revision: 3,
        texture_residency_revision: 14,
        world_origin: [4, 5, 6],
        family_key: ShadowFamilyKey::View(Arc::from("main")),
        family_slot: 0,
        target_allocation: 7,
        resolution: 1024,
        cascade_count: 2,
        shadow_depth_bias: 2,
        view_id: "main".into(),
        view_slot: 0,
        view_rect: [0, 0, 800, 600],
        camera_cut_revision: 8,
        camera_mask: 9,
        camera_view_projection: [10; 16],
        lod_active: false,
        hlod_cut: [11; 32],
        layers: vec![ShadowLayerSignature {
            receiver: [0; 4],
            footprint: None,
            wind: None,
            matrix: Some([12; 16]),
            caster_mask: 13,
            camera_mask: 9,
        }],
    }
}

fn assert_invalidates(change: impl FnOnce(&mut ShadowCacheSignature)) {
    let original = signature();
    let mut changed = original.clone();
    change(&mut changed);
    assert_ne!(original, changed);
}

#[test]
fn every_shadow_source_domain_changes_the_exact_signature() {
    // 场景修订代表遮挡物增删/位姿/投影标志和光源作者变化。
    assert_invalidates(|value| value.scene_revision += 1);
    // 几何/材质/LOD/HLOD作者资源修订覆盖Alpha模式和网格源变化。
    assert_invalidates(|value| value.asset_revision += 1);
    assert_invalidates(|value| value.texture_revision += 1);
    assert_invalidates(|value| value.texture_residency_revision += 1);
    assert_invalidates(|value| value.world_origin[0] += 1);
    assert_invalidates(|value| value.camera_view_projection[0] += 1);
    assert_invalidates(|value| value.camera_cut_revision += 1);
    assert_invalidates(|value| value.camera_mask ^= 1);
    assert_invalidates(|value| value.lod_active = true);
    assert_invalidates(|value| value.hlod_cut[0] ^= 1);
    assert_invalidates(|value| value.layers[0].matrix.as_mut().unwrap()[0] += 1);
    assert_invalidates(|value| value.layers[0].caster_mask ^= 1);
    assert_invalidates(|value| value.target_allocation += 1);
    assert_invalidates(|value| value.resolution += 1);
    assert_invalidates(|value| value.shadow_depth_bias += 1);
    assert_invalidates(|value| value.view_rect[2] += 1);
}

#[test]
fn dropping_an_unsubmitted_candidate_does_not_publish_cache_state() {
    let owner = Arc::new(ShadowCacheOwner::default());
    let candidate = ShadowCacheCandidate {
        signatures: vec![signature()],
        stats: ShadowCacheStats {
            misses: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    drop(owner.participant(candidate));
    assert_eq!(
        owner.snapshot(),
        (Vec::new(), None, ShadowCacheStats::default())
    );
}

#[test]
fn cancelled_texture_residency_revision_stays_dirty_for_retry() {
    let owner = Arc::new(ShadowCacheOwner::default());
    owner.invalidate_texture_state();
    let before = owner.texture_state();
    assert!(before.1);
    let candidate = ShadowCacheCandidate {
        texture_epoch_to_clear: Some(before.0),
        ..Default::default()
    };
    drop(owner.participant(candidate));
    assert_eq!(owner.texture_state(), before);
}

#[test]
fn wind_invalidates_only_affected_cascades_and_never_crosses_an_allocation() {
    let mut old = signature();
    old.layers.push(old.layers[0].clone());
    let pose = |phase: f32, x: f32| layers::WindPose {
        entries: Arc::from([([3; 7], phase)]),
        direction: Some([x.to_bits(), 0]),
    };
    old.layers[1].wind = Some(pose(0.25, 1.));
    let mut new = old.clone();
    new.layers[1].wind = Some(pose(0.25, 1.));
    assert_eq!(new.matching_layers(&old), 3);
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
    new.layers[1].wind = Some(pose(0.26, 1.));
    assert_eq!(new.reuse_plan(&old).wind_only, 2);
    new.layers[1].caster_mask ^= 1;
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
    new.layers[1].caster_mask ^= 1;
    assert_eq!(new.matching_layers(&old), 1);
    new.layers[1].wind = Some(pose(0.25, -1.));
    assert_eq!(new.matching_layers(&old), 1);
    new.layers[1].wind = None;
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
    assert_eq!(new.matching_layers(&old), 1);
    new.layers[1] = old.layers[1].clone();
    new.layers[0].matrix = None;
    assert_eq!(new.matching_layers(&old), 2);
    new.target_allocation += 1;
    assert_eq!(new.matching_layers(&old), 0);
}

#[test]
fn dirty_recipe_summary_preserves_phase_bits_direction_and_large_directories() {
    let mut old = signature();
    let mut rows = vec![([1; 7], 0.0f32); 130];
    let make = |rows: &[([u32; 7], f32)]| {
        Some(layers::WindPose {
            direction: None,
            entries: Arc::from(rows),
        })
    };
    old.layers[0].wind = make(&rows);
    let mut new = old.clone();
    rows[129].1 = -0.0;
    rows[63].1 = 0.5;
    new.layers[0].wind = make(&rows);
    let plan = new.reuse_plan(&old);
    let mut a = old.clone();
    let mut b = new.clone();
    a.layers.push(a.layers[0].clone());
    b.layers.push(a.layers[0].clone());
    b.layers[1].wind.as_mut().unwrap().direction = Some([7, 9]);
    let split = b.reuse_plan(&a);
    assert_eq!(split.wind_only, 3);
    assert_eq!(split.changed_recipes[0], 2 | (1u64 << 63));
    assert_eq!(split.changed_recipes[1], u64::MAX);
    assert_eq!(plan.wind_only, 1);
    new.layers[0].footprint = Some([1, 1, 100, 100]);
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
    new.layers[0].footprint = None;
    new.layers[0].receiver[1] = 123;
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
    new.layers[0].receiver = [0; 4];
    assert_eq!(plan.changed_recipes[0], 2 | (1u64 << 63));
    new.layers[0].wind.as_mut().unwrap().direction = Some([1, 0]);
    assert_eq!(new.reuse_plan(&old).changed_recipes[0], u64::MAX);
    rows[0].0[3] += 1;
    new.layers[0].wind = make(&rows);
    assert_eq!(new.reuse_plan(&old).wind_only, 0);
}
