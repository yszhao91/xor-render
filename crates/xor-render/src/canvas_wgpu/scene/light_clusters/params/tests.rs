use super::*;

fn identity() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn plan(depth: bool) -> ClusterPlan {
    ClusterPlan::new_depth(&wgpu::Limits::default(), 64, 64, 33, u64::MAX, depth).unwrap()
}

#[test]
fn depth_compute_abi_keeps_xy_prefix_and_exact_160_byte_uniform() {
    assert_eq!(std::mem::size_of::<ClusterParams>(), 160);
    assert_eq!(std::mem::offset_of!(ClusterParams, view_projection), 0);
    assert_eq!(std::mem::offset_of!(ClusterParams, grid), 64);
    assert_eq!(std::mem::offset_of!(ClusterParams, dispatch), 80);
    assert_eq!(std::mem::offset_of!(ClusterParams, depth), 96);
    let plan = plan(false);
    let validated =
        ValidatedClusterParams::new(&wgpu::Limits::default(), plan, 4096, identity(), None)
            .unwrap();
    assert_eq!(validated.bytes().len(), 160);
    assert_eq!(validated.params.grid, [2, 2, 2, 33]);
    assert_eq!(validated.params.depth, DepthParams::zeroed());
}

#[test]
fn actual_padded_light_capacity_is_checked_before_view_creation() {
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 3000,
        ..Default::default()
    };
    let plan = ClusterPlan::new(&limits, 64, 64, 33, u64::MAX).unwrap();
    // 有效行2112B可绑定，并不代表缓存实际4096B也能作为whole binding。
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), None,),
        Err(ClusterError::Capacity)
    ));
    assert!(ValidatedClusterParams::new(&limits, plan, 3000, identity(), None).is_ok());
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 2111, identity(), None,),
        Err(ClusterError::LightBufferTooSmall)
    ));
}

#[test]
fn uniform_and_mask_actual_limits_are_pure_preflight() {
    let mut limits = wgpu::Limits {
        max_uniform_buffer_binding_size: 159,
        ..Default::default()
    };
    let plan = plan(false);
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), None,),
        Err(ClusterError::Capacity)
    ));
    limits.max_uniform_buffer_binding_size = 160;
    limits.max_buffer_size = 4095;
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), None,),
        Err(ClusterError::Capacity)
    ));
    limits.max_buffer_size = 4096;
    let mut too_large = plan;
    too_large.mask_bytes = 4097;
    assert!(matches!(
        ValidatedClusterParams::new(&limits, too_large, 4096, identity(), None,),
        Err(ClusterError::Capacity)
    ));
}

#[test]
fn invalid_projection_and_depth_offsets_reject_before_any_write() {
    let limits = wgpu::Limits::default();
    for value in [f32::NAN, f32::INFINITY, 1.0e16] {
        let mut matrix = identity();
        matrix[2][3] = value;
        assert!(matches!(
            ValidatedClusterParams::new(&limits, plan(false), 4096, matrix, None,),
            Err(ClusterError::InvalidProjection)
        ));
    }
    let plan = plan(true);
    let depth = DepthParams::new(
        [0.0; 3],
        [0.0, 0.0, -1.0],
        0.1,
        100.0,
        false,
        plan.z_first_word,
    )
    .unwrap();
    assert!(ValidatedClusterParams::new(&limits, plan, 4096, identity(), Some(depth)).is_ok());
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), None,),
        Err(ClusterError::InvalidDepth)
    ));
    let mut wrong = depth;
    wrong.grid[1] += 1;
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), Some(wrong),),
        Err(ClusterError::InvalidDepth)
    ));
    let mut wrong = depth;
    wrong.grid[0] = 31;
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 4096, identity(), Some(wrong),),
        Err(ClusterError::InvalidDepth)
    ));
}

#[test]
fn odd_actual_storage_capacity_is_rejected_before_gpu_binding_creation() {
    let limits = wgpu::Limits::default();
    let plan = plan(false);
    assert!(matches!(
        ValidatedClusterParams::new(&limits, plan, 2113, identity(), None),
        Err(ClusterError::Capacity)
    ));
    let mut wrong_mask = plan;
    wrong_mask.mask_bytes += 1;
    assert!(matches!(
        ValidatedClusterParams::new(&limits, wrong_mask, 4096, identity(), None),
        Err(ClusterError::Capacity)
    ));
    assert!(ValidatedClusterParams::new(&limits, plan, 2112, identity(), None).is_ok());
}
