//! 基线表计划与逐写暂存算术的 CPU 合同。
use super::*;

#[test]
fn zero_valued_new_rows_are_uploaded_and_growth_is_clamped_to_device_limit() {
    let limits = wgpu::Limits {
        max_buffer_size: 30,
        max_storage_buffer_binding_size: 30,
        ..Default::default()
    };
    let base = TableBase::<u32>::initial("测试表");
    assert_eq!(base.capacity, 4);
    assert!(base.values.is_empty());
    let one = base.plan(&limits, vec![0]).unwrap();
    assert_eq!(one.ranges, vec![0..1]);
    assert_eq!(one.upload.new_capacity, None);
    assert_eq!(
        one.staging_bytes().unwrap(),
        12,
        "default零值不能被空CPU行误当已上传"
    );
    let larger = base.plan(&limits, vec![0; 7]).unwrap();
    assert_eq!(larger.upload.new_capacity, Some(28));
    assert_eq!(larger.ranges, vec![0..7]);
    assert!(base.plan(&limits, vec![0; 8]).is_err());
    let old = [0; 7];
    let retained = TableBase {
        capacity: 28,
        values: &old,
        label: "当前表",
    };
    assert_eq!(
        retained
            .plan(&limits, old.to_vec())
            .unwrap()
            .staging_bytes()
            .unwrap(),
        0
    );
}

#[test]
fn odd_storage_limits_round_capacity_down_without_truncating_required_rows() {
    for binding in [false, true] {
        let limits = if binding {
            wgpu::Limits {
                max_storage_buffer_binding_size: 3001,
                ..Default::default()
            }
        } else {
            wgpu::Limits {
                max_buffer_size: 3001,
                ..Default::default()
            }
        };
        let base = TableBase::<u32>::initial("奇数Storage上限");
        let plan = base.plan(&limits, vec![7; 750]).unwrap();
        assert_eq!(plan.upload.required, 3000);
        assert_eq!(plan.upload.new_capacity, Some(3000));
        assert!(matches!(
            base.plan(&limits, vec![7; 751]),
            Err(CanvasRenderError::SceneBufferCapacityExceeded {
                required_bytes: 3004,
                max_bytes: 3000,
                ..
            })
        ));
    }
}

#[test]
fn range_staging_checks_multiplication_addition_and_skips_empty_writes() {
    assert_eq!(
        checked_range_bytes(std::slice::from_ref(&(0..0)), u64::MAX).unwrap(),
        0
    );
    assert_eq!(checked_range_bytes(&[0..2, 4..7], 16).unwrap(), 96);
    assert!(checked_range_bytes(std::slice::from_ref(&(0..2)), u64::MAX).is_err());
    assert!(checked_range_bytes(std::slice::from_ref(&(0..1)), u64::MAX - 7).is_err());
    assert!(checked_range_bytes(&[0..1, 2..3], u64::MAX / 2).is_err());
}

#[test]
fn uploaded_objects_match_all_three_table_masks() {
    // 每张表取 5 个槽的任意子集。独立按位或覆盖 32³ 个组合。
    let rows: Vec<Vec<_>> = (0_u32..32)
        .map(|mask| {
            (0..5)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| i..i + 1)
                .collect()
        })
        .collect();
    for (a, transforms) in rows.iter().enumerate() {
        for (b, appearances) in rows.iter().enumerate() {
            for (c, metadata) in rows.iter().enumerate() {
                assert_eq!(
                    updated_objects([transforms, appearances, metadata]),
                    (a | b | c).count_ones() as usize
                );
            }
        }
    }
    // 交错、嵌套、相邻、空段与末尾空洞。
    assert_eq!(
        updated_objects([&[0..5, 10..12], &[1..3, 4..8], &[0..0, 8..9]]),
        11
    );
}
