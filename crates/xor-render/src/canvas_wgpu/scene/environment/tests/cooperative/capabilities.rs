use super::support::*;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
fn cooperative_requested_storage_and_dispatch_boundaries_do_not_restrict_serial() {
    for storage in [1023, 1024] {
        for groups in [31, 32] {
            let caps = capabilities(wgpu::Limits {
                max_compute_workgroup_storage_size: storage,
                max_compute_workgroups_per_dimension: groups,
                ..Default::default()
            });
            let supported = storage >= 1024 && groups >= 32;
            assert_eq!(caps.cooperative_diffuse_supported(), supported);
            assert!(caps.sampling_supported && caps.cook_supported);
            caps.require_cook().unwrap();
            let layout = layout(&caps, 1024);
            let old = RecipePlan::new(&layout, &caps, true, DEFAULT_MAX_EVALUATIONS).unwrap();
            assert_eq!(old.diffuse_dispatch, DiffuseDispatch::SerialPixels);
            assert_eq!(old.evaluations, 92_804_600);
            let forced = RecipePlan::new_with_dispatch(
                &layout,
                &caps,
                true,
                DEFAULT_MAX_EVALUATIONS,
                DiffuseDispatch::Workgroup64,
            );
            if supported {
                assert_eq!(
                    forced.unwrap().diffuse_dispatch,
                    DiffuseDispatch::Workgroup64
                );
            } else {
                assert!(matches!(
                    forced,
                    Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
                ));
            }
        }
    }
}

#[test]
fn cooperative_shared_memory_cannot_replace_original_cook_and_sampling_requirements() {
    // 64路仍是8×8工作组；无需X=64或subgroup feature，不能越过原布局限制。
    let minimal = wgpu::Limits {
        max_compute_workgroup_storage_size: 1024,
        max_compute_workgroups_per_dimension: 32,
        max_compute_workgroup_size_x: 8,
        max_compute_workgroup_size_y: 8,
        max_compute_workgroup_size_z: 1,
        max_compute_invocations_per_workgroup: 64,
        ..Default::default()
    };
    assert!(capabilities(minimal.clone()).cooperative_diffuse_supported());
    for limits in [
        wgpu::Limits {
            max_compute_workgroup_size_x: 7,
            ..minimal.clone()
        },
        wgpu::Limits {
            max_compute_workgroup_size_y: 7,
            ..minimal.clone()
        },
        wgpu::Limits {
            max_compute_workgroup_size_z: 0,
            ..minimal.clone()
        },
        wgpu::Limits {
            max_compute_invocations_per_workgroup: 63,
            ..minimal.clone()
        },
        wgpu::Limits {
            max_storage_textures_per_shader_stage: 1,
            ..minimal.clone()
        },
        wgpu::Limits {
            max_bind_groups: 3,
            ..minimal
        },
    ] {
        let caps = capabilities(limits);
        assert!(!caps.cooperative_diffuse_supported());
        assert!(matches!(
            caps.require_cook(),
            Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
        ));
    }
}
