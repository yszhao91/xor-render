use super::*;
use bytemuck::Zeroable;

#[test]
fn recovery_initial_rows_cannot_borrow_stable_old_capacity_or_content() {
    let limits = wgpu::Limits::default();
    let rows = vec![LocalLight::zeroed(); 33];
    let stable = plan_rows(&limits, 4096, &rows, rows.clone()).unwrap();
    assert_eq!(stable.capacity, 4096);
    assert!(stable.ranges.is_empty());
    assert_eq!(stable.staging_bytes, 0);
    let rebuilt = LightTable::plan_initial(&limits, rows).unwrap();
    assert_eq!(rebuilt.capacity, 4096);
    assert_range(&rebuilt.ranges, 0..33);
    assert_eq!(rebuilt.staging_bytes, 33 * 64 + 8);
}

#[test]
fn one_changed_row_keeps_normal_patch_but_recovery_rewrites_all_rows() {
    let limits = wgpu::Limits::default();
    let old = vec![LocalLight::zeroed(); 33];
    let mut rows = old.clone();
    rows[17].radiance_kind[0] = 0.25;
    let current = plan_rows(&limits, 4096, &old, rows.clone()).unwrap();
    assert_range(&current.ranges, 17..18);
    assert_eq!(current.staging_bytes, 72);
    let rebuilt = LightTable::plan_initial(&limits, rows).unwrap();
    assert_range(&rebuilt.ranges, 0..33);
    assert_eq!(rebuilt.staging_bytes, 2120);
    let smaller = LightTable::plan_initial(&limits, vec![LocalLight::zeroed()]).unwrap();
    assert_eq!(smaller.capacity, 64);
    assert_range(&smaller.ranges, 0..1);
}

#[test]
fn empty_seed_is_checked_and_non_power_of_two_device_limit_is_preserved() {
    let mut limits = wgpu::Limits {
        max_buffer_size: 63,
        ..Default::default()
    };
    assert!(matches!(
        LightTable::plan_initial(&limits, Vec::new()),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 64,
            max_bytes: 63,
            ..
        })
    ));
    limits.max_buffer_size = 4096;
    limits.max_storage_buffer_binding_size = 3000;
    let plan = LightTable::plan_initial(&limits, vec![LocalLight::zeroed(); 33]).unwrap();
    assert_eq!(plan.capacity, 3000);
    assert_eq!(plan.staging_bytes, 2120);
    limits.max_storage_buffer_binding_size = 63;
    assert!(LightTable::plan_initial(&limits, Vec::new()).is_err());
}

#[test]
fn odd_device_limit_rounds_capacity_down_without_truncating_any_light_row() {
    for (max_buffer_size, max_storage_buffer_binding_size) in [(3001, 4096), (4096, 3001)] {
        let limits = wgpu::Limits {
            max_buffer_size,
            max_storage_buffer_binding_size,
            ..Default::default()
        };
        let plan = LightTable::plan_initial(&limits, vec![LocalLight::zeroed(); 33]).unwrap();
        assert_eq!(plan.capacity, 3000);
        assert_eq!(plan.rows.len(), 33);
        assert_range(&plan.ranges, 0..33);
        assert_eq!(plan.staging_bytes, 2112 + 8);
    }
    let mut limits = wgpu::Limits {
        max_storage_buffer_binding_size: 2113,
        ..Default::default()
    };
    assert_eq!(
        LightTable::plan_initial(&limits, vec![LocalLight::zeroed(); 33])
            .unwrap()
            .capacity,
        2112
    );
    limits.max_storage_buffer_binding_size = 2111;
    assert!(matches!(
        LightTable::plan_initial(&limits, vec![LocalLight::zeroed(); 33]),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 2112,
            max_bytes: 2111,
            ..
        })
    ));
    assert!(matches!(
        plan_rows(&wgpu::Limits::default(), 3001, &[], Vec::new()),
        Err(CanvasRenderError::InvalidSceneLight { .. })
    ));
}

fn assert_range(actual: &[std::ops::Range<usize>], expected: std::ops::Range<usize>) {
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0], expected);
}
