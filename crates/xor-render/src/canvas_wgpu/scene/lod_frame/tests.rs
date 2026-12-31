//! 共同准入的索引域及whole binding边界，不以shader的arrayLength来掩盖缺失表。
use super::{super::resources::PlannedSceneCapacityView, validation};
use crate::production::ProductionRendererConfig;

fn input() -> PlannedSceneCapacityView {
    // 一个真实对象可对应三个子网格source；models不要求复制三份。
    PlannedSceneCapacityView {
        transforms: 112,
        references: 48,
        metadata: 48,
        bounds: 32,
        lod_rows: [1, 3, 1],
        ..Default::default()
    }
}

#[test]
fn multiple_sources_share_one_real_object_slot_without_invented_model_rows() {
    assert!(validation::inputs(&wgpu::Limits::default(), input(), 3).is_ok());
}

#[test]
fn metadata_includes_coverage_seed_for_each_slot_and_the_empty_binding() {
    let limits = wgpu::Limits::default();
    for objects in [0_u64, 1, 3] {
        let rows = objects.max(1);
        let mut view = PlannedSceneCapacityView {
            lod_rows: [objects, objects, objects],
            transforms: rows * 112,
            references: rows * 16,
            metadata: rows * 48,
            bounds: rows * 32,
            ..Default::default()
        };
        let sources = objects as usize;
        assert!(validation::inputs(&limits, view, sources).is_ok());
        // 旧步长与只缺末尾一个 u32 的缓冲都对齐，均须在编码前拒绝。
        for bytes in [rows * 32, rows * 48 - 4] {
            view.metadata = bytes;
            assert!(validation::inputs(&limits, view, sources).is_err());
        }
    }
}

#[test]
fn whole_buffer_overbinding_is_rejected_even_when_used_rows_fit() {
    let future = PlannedSceneCapacityView {
        transforms: 129,
        ..input()
    };
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 128,
        ..Default::default()
    };
    assert!(validation::inputs(&limits, future, 3).is_err());
    let future = PlannedSceneCapacityView {
        transforms: 132,
        ..input()
    };
    assert!(validation::inputs(&limits, future, 3).is_err());
}

#[test]
fn mismatched_source_and_missing_world_bounds_reject_before_scope() {
    assert!(validation::inputs(&wgpu::Limits::default(), input(), 2).is_err());
    for future in [
        PlannedSceneCapacityView {
            bounds: 0,
            ..input()
        },
        PlannedSceneCapacityView {
            lod_rows: [1, 3, 0],
            ..input()
        },
        PlannedSceneCapacityView {
            references: 44,
            ..input()
        },
    ] {
        assert!(validation::inputs(&wgpu::Limits::default(), future, 3).is_err());
    }
}

#[test]
fn requested_lod_rejects_zero_nan_and_simultaneous_seed_producer() {
    let config = ProductionRendererConfig {
        gpu_mesh_lod: true,
        ..Default::default()
    };
    assert!(validation::config(config).is_ok());
    for error in [0.0, -1.0, f32::NAN, f32::INFINITY, 1_000_001.0] {
        assert!(validation::config(ProductionRendererConfig {
            mesh_lod_screen_error_pixels: error,
            ..config
        })
        .is_err());
    }
    assert!(validation::config(ProductionRendererConfig {
        gpu_occlusion_producer: true,
        ..config
    })
    .is_err());
}
