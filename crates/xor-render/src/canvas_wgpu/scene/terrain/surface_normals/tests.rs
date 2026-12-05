//! 真实矩形源fine normal保持原bits；预算失败不发布任何GPU或作者状态。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use crate::production::{RenderTerrainGridAsset, TerrainGridSettings};
use std::sync::Arc;
use xor_asset::{HeightfieldLimits, HeightfieldPayload};
#[path = "tests/substrate_gpu.rs"]
mod substrate_gpu;

fn grid() -> (crate::production::RenderMeshAsset, RenderTerrainGridAsset) {
    let heights = (0..153)
        .map(|i| ((i * 17 % 31) as f32 - 15.) / 30.)
        .collect::<Arc<[f32]>>();
    let source = Arc::new(
        HeightfieldPayload::from_heights(17, 9, heights, HeightfieldLimits::default()).unwrap(),
    );
    RenderTerrainGridAsset::from_heightfield(
        "rectangular".into(),
        1,
        source,
        [16., 6., 8.],
        TerrainGridSettings {
            chunk_cells: 8,
            ..Default::default()
        },
        4 * 1024 * 1024,
    )
    .unwrap()
}
#[test]
fn original_rectangular_fine_normal_and_height_bits_are_the_only_payload() {
    let (mesh, _) = grid();
    let bytes = source::payload(&mesh, [17, 9], 2448).unwrap();
    assert_eq!(bytes.len(), 2448);
    for (vertex, texel) in mesh.vertices.iter().zip(bytes.as_chunks::<16>().0) {
        for (axis, value) in vertex.normal.iter().enumerate() {
            assert_eq!(&texel[axis * 4..axis * 4 + 4], &value.to_le_bytes());
        }
        assert_eq!(&texel[12..16], &vertex.position[1].to_le_bytes());
    }
    assert!(source::payload(&mesh, [9, 17], 2447).is_err());
    assert!(source::payload(&mesh, [17, 10], 2720).is_err());
}
#[test]
fn joint_admission_rejects_before_allocation_and_restores_held_budget() {
    let (mesh, pair) = grid();
    let key = NormalBindingKey {
        object: "terrain".into(),
        scene_index: 0,
        source: NormalSourceKey {
            surface_version: SURFACE_VERSION,
            mesh: mesh.key.clone(),
            revision: 1,
            digest: pair.source().source_digest(),
            size: pair.size().map(f32::to_bits),
        },
    };
    let object = crate::canvas_scene::CanvasSceneObject::new(
        "terrain",
        crate::canvas_scene::CanvasSceneShape::Plane,
    );
    let request = || NormalRequest {
        key: key.clone(),
        dimensions: [17, 9],
        mesh: &mesh,
        transform: transform(&object, pair.size()),
        ready: None,
    };
    let (budget, _) = ResourceBudget::with_initial(2591, 0);
    assert!(
        NormalPlan::plan(
            vec![request()],
            &budget,
            &budget,
            &wgpu::Limits::default(),
            2448
        )
        .is_err()
    );
    assert_eq!(budget.used_bytes(), 0);
    let (budget, _) = ResourceBudget::with_initial(2592, 0);
    let plan = NormalPlan::plan(
        vec![request(), request()],
        &budget,
        &budget,
        &wgpu::Limits::default(),
        2448,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 2592);
    assert!(plan.staging_bytes() >= 512 * 9);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    assert!(
        NormalPlan::plan(
            vec![request()],
            &budget,
            &budget,
            &wgpu::Limits::default(),
            2447
        )
        .is_err()
    );
    assert_eq!(budget.used_bytes(), 0);
    let mut obsolete = request();
    obsolete.key.source.surface_version = 1;
    assert!(
        NormalPlan::plan(
            vec![obsolete],
            &budget,
            &budget,
            &wgpu::Limits::default(),
            2448
        )
        .is_err()
    );
    assert_eq!(budget.used_bytes(), 0);
}
#[test]
fn derived_surface_matrix_keeps_normal_bits_and_original_general_trs() {
    use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape};
    let mut object = CanvasSceneObject::new("terrain", CanvasSceneShape::Plane);
    object.rotation_degrees = [13., 27., -8.];
    object.scale = [2., 3., 4.];
    let original = transform(&object, [16., 6., 8.]);
    object.position = [1200., -30., 400.];
    let moved = transform(&object, [16., 6., 8.]);
    assert_eq!(&original[..4], &moved[..4]);
    assert!(!planning::same_transform(&original, &moved));
    assert_eq!(
        std::mem::size_of::<SurfaceTransform>() as u64,
        SURFACE_UNIFORM_BYTES
    );
    let matrix = crate::canvas_wgpu::object_transform(&object)
        .inverse()
        .transpose();
    let source = rcmg_game::Vec3::new(-0.3, 1., 0.7);
    let vector = rcmg_game::Vec4::new(source.x, source.y, source.z, 0.);
    let reference = matrix * vector;
    let reference = rcmg_game::Vec3::new(reference.x, reference.y, reference.z).normalize();
    let columns = transform(&object, [16., 6., 8.]);
    let column = |v: [f32; 4]| rcmg_game::Vec4::new(v[0], v[1], v[2], v[3]);
    let reconstructed = rcmg_core::Mat4::from_cols(
        column(columns[0]),
        column(columns[1]),
        column(columns[2]),
        column(columns[3]),
    );
    let actual = reconstructed * vector;
    let actual = rcmg_game::Vec3::new(actual.x, actual.y, actual.z).normalize();
    assert_eq!(reference, actual);
    let model = rcmg_core::Mat4::from_cols(
        column(columns[4]),
        column(columns[5]),
        column(columns[6]),
        column(columns[7]),
    );
    let fine_local = rcmg_game::Vec4::new(-3.5, 1.2, 2.7, 1.);
    assert_eq!(
        model * fine_local,
        crate::canvas_wgpu::object_transform(&object) * fine_local
    );
    assert_eq!(columns[8], [16., 0., 8., 0.]);

    object.scale[0] = 4.;
    assert!(!planning::same_transform(
        &original,
        &transform(&object, [16., 6., 8.])
    ));
}

#[test]
fn actual_fragment_limits_include_sparse_binding_and_unfilterable_texture() {
    let limits = wgpu::Limits {
        max_bindings_per_bind_group: 52,
        max_sampled_textures_per_shader_stage: 7,
        max_uniform_buffers_per_shader_stage: 3,
        ..wgpu::Limits::downlevel_defaults()
    };
    limits::validate(&limits, true, false, false, false).unwrap();
    for weaker in [
        wgpu::Limits {
            max_uniform_buffer_binding_size: 143,
            ..limits.clone()
        },
        wgpu::Limits {
            max_buffer_size: 143,
            ..limits.clone()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 51,
            ..limits.clone()
        },
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 6,
            ..limits.clone()
        },
        wgpu::Limits {
            max_uniform_buffers_per_shader_stage: 2,
            ..limits.clone()
        },
    ] {
        assert!(limits::validate(&weaker, true, false, false, false).is_err());
    }
    assert!(limits::validate(&limits, false, false, false, false).is_err());
    assert!(limits::validate(&limits, true, true, false, false).is_err());
}
