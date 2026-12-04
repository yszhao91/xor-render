//! 深度目录地址、映射系数与异常相机预检；真实目录/FS另由GPU专项验证。
use super::{ClusterError, ClusterPlan, DepthParams, MAX_TILE_ATOMIC_WRITES};

#[test]
fn depth_masks_append_32_words_per_source_word_without_replicating_xy_cells() {
    let limits = wgpu::Limits::default();
    for count in [0, 1, 31, 32, 33, 1024, 4096] {
        let xy = ClusterPlan::new(&limits, 1920, 1080, count, u64::MAX).unwrap();
        let xyz = ClusterPlan::new_depth(&limits, 1920, 1080, count, u64::MAX, true).unwrap();
        assert_eq!(xyz.z_slices, 32);
        assert_eq!(xyz.z_first_word, 2040 * xyz.words);
        assert_eq!(
            xyz.mask_bytes,
            (u64::from(2040_u32 + 32) * u64::from(xyz.words) * 4).max(4)
        );
        assert_eq!(
            xyz.worst_case_writes,
            xy.worst_case_writes + u64::from(count) * 32
        );
        assert_eq!(xyz.resident_bytes, xyz.mask_bytes + 160);
        assert_eq!(xyz.tiles_x, xy.tiles_x);
        assert_eq!(xyz.dispatch, xy.dispatch);
    }
}

#[test]
fn depth_plan_accounts_suffix_in_memory_integer_and_work_budget() {
    let limits = wgpu::Limits::default();
    let plan = ClusterPlan::new_depth(&limits, 1920, 1080, 1024, u64::MAX, true).unwrap();
    assert_eq!(plan.mask_bytes, 265216);
    assert_eq!(
        ClusterPlan::new_depth(&limits, 1920, 1080, 1024, plan.resident_bytes - 1, true),
        Err(ClusterError::Budget)
    );
    assert_eq!(
        ClusterPlan::new_depth(&limits, 1920, 1080, 1024, plan.resident_bytes, true),
        Ok(plan)
    );
    let limit = wgpu::Limits {
        max_storage_buffer_binding_size: 261120,
        ..limits.clone()
    };
    assert!(ClusterPlan::new(&limit, 1920, 1080, 1024, u64::MAX).is_ok());
    assert_eq!(
        ClusterPlan::new_depth(&limit, 1920, 1080, 1024, u64::MAX, true),
        Err(ClusterError::Capacity)
    );
    assert!(ClusterPlan::new(&limits, 4096, 4096, 4096, u64::MAX).is_ok());
    assert_eq!(
        ClusterPlan::new_depth(&limits, 4096, 4096, 4096, u64::MAX, true),
        Err(ClusterError::WorkBudget)
    );
    let allowed = (MAX_TILE_ATOMIC_WRITES / (16384 + 32)) as u32;
    assert!(ClusterPlan::new_depth(&limits, 4096, 4096, allowed, u64::MAX, true).is_ok());
    assert_eq!(
        ClusterPlan::new_depth(&limits, u32::MAX, u32::MAX, u32::MAX, u64::MAX, true),
        Err(ClusterError::Capacity)
    );
}

#[test]
fn depth_parameters_match_reference_coefficients_for_large_far_and_both_projections() {
    assert_eq!(std::mem::size_of::<DepthParams>(), 64);
    assert_eq!(std::mem::offset_of!(DepthParams, eye), 0);
    assert_eq!(std::mem::offset_of!(DepthParams, forward), 16);
    assert_eq!(std::mem::offset_of!(DepthParams, slice), 32);
    assert_eq!(std::mem::offset_of!(DepthParams, grid), 48);
    let plan =
        ClusterPlan::new_depth(&wgpu::Limits::default(), 64, 64, 33, u64::MAX, true).unwrap();
    for orthographic in [false, true] {
        let depth = DepthParams::new(
            [1.0, 2.0, 3.0],
            [0.0, 0.6, 0.8],
            0.1,
            100000.0,
            orthographic,
            plan.z_first_word,
        )
        .unwrap();
        assert_eq!(
            depth.grid,
            [32, plan.z_first_word, if orthographic { 2 } else { 1 }, 0]
        );
        let near = f64::from(depth.slice[0]);
        let far = f64::from(depth.slice[1]);
        let reference = if orthographic {
            32.0 / (far - near)
        } else {
            32.0 / (far.log2() - near.log2())
        };
        assert_eq!(depth.slice[2], reference as f32);
        depth.validate(plan).unwrap();
        let mut bad_offset = depth;
        bad_offset.grid[1] += 1;
        assert_eq!(bad_offset.validate(plan), Err(ClusterError::InvalidDepth));
        let mut bad_scale = depth;
        bad_scale.slice[2] *= 2.0;
        assert_eq!(bad_scale.validate(plan), Err(ClusterError::InvalidDepth));
        assert_eq!(
            depth.validate(
                ClusterPlan::new(&wgpu::Limits::default(), 64, 64, 33, u64::MAX).unwrap()
            ),
            Err(ClusterError::InvalidDepth)
        );
    }
}

#[test]
fn depth_invalid_camera_is_rejected_before_gpu_state_changes() {
    for (eye, forward, near, far) in [
        ([f32::NAN, 0.0, 0.0], [0.0, 0.0, -1.0], 0.1, 100.0),
        ([1.0e13, 0.0, 0.0], [0.0, 0.0, -1.0], 0.1, 100.0),
        ([0.0; 3], [0.0; 3], 0.1, 100.0),
        ([0.0; 3], [0.0, 0.0, -2.0], 0.1, 100.0),
        ([0.0; 3], [0.0, 0.0, f32::INFINITY], 0.1, 100.0),
        ([0.0; 3], [0.0, 0.0, -1.0], 0.0, 100.0),
        ([0.0; 3], [0.0, 0.0, -1.0], 1.0, 1.0),
        ([0.0; 3], [0.0, 0.0, -1.0], 0.1, 1.0e13),
        ([0.0; 3], [0.0, 0.0, -1.0], 0.1, f32::NAN),
    ] {
        assert_eq!(
            DepthParams::new(eye, forward, near, far, false, 0),
            Err(ClusterError::InvalidDepth)
        );
    }
    assert!(DepthParams::new([0.0; 3], [0.0, 0.0, -1.0], 1.0, 1.00001, false, 0).is_ok());
}

#[test]
fn depth_support_requires_the_complete_compute_and_scene_binding_sizes() {
    for limits in [
        wgpu::Limits {
            max_bind_groups: 2,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffers_per_shader_stage: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_storage_buffer_binding_size: 63,
            ..Default::default()
        },
        wgpu::Limits {
            max_buffer_size: 159,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: super::super::SCENE_PARAMS_SIZE - 1,
            ..Default::default()
        },
    ] {
        assert_eq!(
            ClusterPlan::new_depth(&limits, 64, 64, 5, u64::MAX, true),
            Err(ClusterError::Unsupported)
        );
    }
}
