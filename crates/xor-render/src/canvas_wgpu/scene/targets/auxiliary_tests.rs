//! 合并检查需求并集、描述隔离与未创建计划退款；CPU不冒充实际Texture复用。
use super::*;
use crate::{
    canvas::CanvasAuxiliaryOutputs, canvas_wgpu::resource_budget::ResourceBudget,
    production::SceneMsaaMode,
};

#[test]
fn screen_ao_pays_for_one_native_depth_and_retains_resolved_outputs() {
    for mode in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        for taa in [false, true] {
            let base = FrameTargetLayout::new_with_sampling(
                &wgpu::Limits::default(),
                [53, 21],
                false,
                true,
                mode,
            )
            .unwrap()
            .with_auxiliary(CanvasAuxiliaryOutputs {
                depth: true,
                normal_roughness: true,
                object_id: taa,
                motion_vectors: taa,
            })
            .unwrap()
            .with_temporal_aa(taa)
            .unwrap();
            let shared = base.with_screen_ao(true).unwrap();
            let requests = requests::requests(shared);
            let count = |role| requests.iter().filter(|r| r.role == role).count();
            assert_eq!(count(AttachmentRole::Depth), 1);
            assert_eq!(count(AttachmentRole::AuxiliaryDepthSource), 0);
            assert_eq!(count(AttachmentRole::AuxiliaryDepth), 1);
            assert_eq!(requests.len(), shared.resource_count() as usize);
            let bytes: u64 = requests
                .iter()
                .map(|r| r.key.logical_bytes().unwrap())
                .sum();
            assert_eq!(bytes, shared.logical_bytes());
            assert_eq!(
                bytes + 53 * 21 * 4 * u64::from(mode.sample_count()),
                base.logical_bytes() + 53 * 21 * 2
            );
            assert_eq!(shared.with_screen_ao(false).unwrap(), base);
        }
    }
}

#[test]
fn auxiliary_atlas_fees_match_independent_pixel_formula_for_requested_roles() {
    let extent = [37, 19];
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        for bits in 0u8..16 {
            let outputs = CanvasAuxiliaryOutputs {
                depth: bits & 1 != 0,
                normal_roughness: bits & 2 != 0,
                object_id: bits & 4 != 0,
                motion_vectors: bits & 8 != 0,
            };
            let base = FrameTargetLayout::new_with_sampling(
                &wgpu::Limits::default(),
                extent,
                false,
                false,
                samples,
            )
            .unwrap();
            let layout = base.with_auxiliary(outputs).unwrap();
            let source = if bits == 0 {
                0
            } else {
                4 + if bits & 2 != 0 { 8 } else { 0 }
                    + if bits & 4 != 0 { 4 } else { 0 }
                    + if bits & 8 != 0 { 8 } else { 0 }
            };
            let output = if bits & 1 != 0 { 4 } else { 0 }
                + if bits & 2 != 0 { 8 } else { 0 }
                + if bits & 4 != 0 { 4 } else { 0 }
                + if bits & 8 != 0 { 8 } else { 0 };
            let expected = u128::from(extent[0])
                * u128::from(extent[1])
                * (source * u128::from(samples.sample_count()) + output);
            assert_eq!(
                u128::from(layout.logical_bytes() - base.logical_bytes()),
                expected
            );
            let requests = requests::requests(layout);
            assert_eq!(requests.len(), layout.resource_count() as usize);
            assert_eq!(
                requests
                    .iter()
                    .map(|r| r.key.logical_bytes().unwrap())
                    .sum::<u64>(),
                layout.logical_bytes()
            );
        }
    }
}

#[test]
fn attachment_descriptor_separates_samples_usages_and_source_resolve_allocations() {
    let key = AttachmentKey::d2(
        [37, 19],
        HDR_FORMAT,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let mut changed = key;
    changed.sample_count = 4;
    assert_ne!(changed, key);
    changed = key;
    changed.usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    assert_ne!(changed, key);
    changed = key;
    changed.extent[0] = 19;
    assert_ne!(changed, key);
    let outputs = CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: true,
    };
    let layout = FrameTargetLayout::new(&wgpu::Limits::default(), [37, 19], false)
        .unwrap()
        .with_auxiliary(outputs)
        .unwrap();
    let requests = requests::requests(layout);
    for request in &requests {
        if matches!(
            request.role,
            AttachmentRole::AuxiliaryDepth
                | AttachmentRole::AuxiliaryNormal
                | AttachmentRole::AuxiliaryId
                | AttachmentRole::AuxiliaryMotion
        ) {
            assert!(request.key.usage.contains(wgpu::TextureUsages::COPY_SRC));
            assert_eq!(request.key.sample_count, 1);
        }
    }
    assert!(
        requests
            .iter()
            .find(|r| r.role == AttachmentRole::BloomA)
            .unwrap()
            .immutable_zero
    );
    assert!(
        !requests
            .iter()
            .find(|r| r.role == AttachmentRole::Hdr)
            .unwrap()
            .immutable_zero
    );
}

#[test]
fn admitted_auxiliary_identity_is_real_before_create_and_abort_refunds_without_hits() {
    let layout = FrameTargetLayout::new(&wgpu::Limits::default(), [37, 19], false)
        .unwrap()
        .with_auxiliary(CanvasAuxiliaryOutputs {
            depth: true,
            ..Default::default()
        })
        .unwrap();
    let budget = ResourceBudget::with_initial(layout.logical_bytes(), 0).0;
    let mut pool = AttachmentPool::default();
    let plan = AdmittedTargetAllocations::plan(&mut pool, &budget, layout).unwrap();
    let source = plan
        .get(AttachmentRole::AuxiliaryDepthSource)
        .unwrap()
        .lease();
    let resolved = plan.get(AttachmentRole::AuxiliaryDepth).unwrap().lease();
    assert!(!source.same_allocation(resolved));
    assert_eq!(source.bytes(), 37 * 19 * 4);
    assert_eq!(resolved.bytes(), 37 * 19 * 4);
    let reader = resolved.clone();
    drop(plan);
    assert_eq!(budget.used_bytes(), reader.bytes());
    assert_eq!(
        (
            pool.snapshot().created_textures,
            pool.snapshot().reused_textures
        ),
        (0, 0)
    );
    drop(reader);
    assert_eq!(budget.used_bytes(), 0);
    let too_small = ResourceBudget::with_initial(layout.logical_bytes() - 1, 0).0;
    assert!(AdmittedTargetAllocations::plan(&mut pool, &too_small, layout).is_err());
    assert_eq!(too_small.used_bytes(), 0);
}

#[test]
fn full_float_memo_matches_real_requests_and_releases_the_whole_bundle() {
    let layout = FrameTargetLayout::new_with_sampling(
        &wgpu::Limits::default(),
        [53, 21],
        false,
        false,
        SceneMsaaMode::Disabled,
    )
    .unwrap()
    .with_auxiliary(CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: true,
    })
    .unwrap()
    .with_temporal_aa(true)
    .unwrap()
    .with_screen_ao(true)
    .unwrap();
    let split = layout.with_split(true).unwrap();
    let actual = requests::requests(split);
    assert_eq!(actual.len(), split.resource_count() as usize);
    assert_eq!(
        actual
            .iter()
            .map(|r| r.key.logical_bytes().unwrap())
            .sum::<u64>(),
        layout.logical_bytes() + 53 * 21 * 32
    );
    assert_eq!(split.logical_bytes(), layout.logical_bytes() + 53 * 21 * 32);
    assert_eq!(split.with_split(false).unwrap(), layout);
    let deferred = split.with_deferred(true).unwrap();
    let outputs = requests::requests(deferred);
    assert_eq!(outputs.len(), deferred.resource_count() as usize);
    assert_eq!(
        deferred.logical_bytes(),
        layout.logical_bytes() + 53 * 21 * 64
    );
    assert_eq!(
        outputs
            .iter()
            .map(|e| e.key.logical_bytes().unwrap())
            .sum::<u64>(),
        deferred.logical_bytes()
    );
    let direct = deferred.with_direct_history(true).unwrap();
    let list = requests::requests(direct);
    assert_eq!(list.len() + 2, outputs.len());
    assert_eq!(list.len(), direct.resource_count() as usize);
    assert_eq!(
        direct.logical_bytes() + 53 * 21 * 12,
        deferred.logical_bytes()
    );
    assert_eq!(
        list.iter()
            .map(|r| r.key.logical_bytes().unwrap())
            .sum::<u64>(),
        direct.logical_bytes()
    );
    let compact = direct.with_direct_id(true).unwrap();
    assert_eq!(compact.resource_count() + 1, direct.resource_count());
    assert_eq!(
        compact.logical_bytes() + 4 * u64::from(direct.width) * u64::from(direct.height),
        direct.logical_bytes()
    );
    assert_eq!(compact.with_direct_id(false).unwrap(), direct);
    assert_eq!(direct.with_direct_history(false).unwrap(), deferred);
    let ids = deferred.with_wind_ids(true).unwrap();
    let list = requests::requests(ids);
    assert_eq!(list.len(), ids.resource_count() as usize);
    assert_eq!(ids.logical_bytes(), deferred.logical_bytes() + 53 * 21 * 8);
    assert_eq!(
        list.iter()
            .map(|e| e.key.logical_bytes().unwrap())
            .sum::<u64>(),
        ids.logical_bytes()
    );
    assert_eq!(ids.with_wind_ids(false).unwrap(), deferred);
    assert_eq!(deferred.with_deferred(false).unwrap(), split);
    let with = layout.with_surface_memo(true).unwrap();
    let entries = requests::requests(with);
    assert_eq!(entries.len(), with.resource_count() as usize);
    assert_eq!(
        entries
            .iter()
            .map(|e| e.key.logical_bytes().unwrap())
            .sum::<u64>(),
        layout.logical_bytes() + 53 * 21 * 48
    );
    assert_eq!(with.logical_bytes(), layout.logical_bytes() + 53 * 21 * 48);
    assert_eq!(with.with_surface_memo(false).unwrap(), layout);
}
