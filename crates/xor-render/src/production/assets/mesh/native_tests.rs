//! 逻辑图元准入独立oracle：2V/1E/0F，空Surface仍是错误。
use super::*;
use crate::production::RenderPrimitiveBinding as Primitive;
fn line() -> RenderMeshAsset {
    RenderMeshAsset {
        key: "native".into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[0.0; 3], [0.0, 0.0, 1.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .into(),
        indices: Vec::<u32>::new().into(),
        submeshes: vec![RenderSubmesh {
            primitive: Primitive::AuthoredLinesNative,
            edge_indices: Some(vec![0, 1].into()),
            index_start: 0,
            index_count: 0,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    }
}
#[test]
fn authored_pair_accepts_no_triangle_but_empty_surface_and_points_are_explicit_errors() {
    let good = line();
    assert_eq!(good.validate(), Ok(()));
    assert_eq!((good.vertices.len(), good.indices.len()), (2, 0));
    let mut surface = good.clone();
    surface.submeshes[0].primitive = Primitive::Surface;
    assert_eq!(
        surface.validate(),
        Err(RenderMeshValidationError::InvalidTopology)
    );
    let mut points = good;
    points.submeshes[0].primitive = Primitive::PointMarkersUnsupported;
    assert_eq!(
        points.validate(),
        Err(RenderMeshValidationError::UnsupportedPrimitive)
    );
}
#[test]
fn malformed_empty_odd_out_of_range_and_zero_pair_are_rejected() {
    for edges in [
        None,
        Some(vec![]),
        Some(vec![0]),
        Some(vec![0, 2]),
        Some(vec![0, 0]),
    ] {
        let mut bad = line();
        bad.submeshes[0].edge_indices = edges.map(Into::into);
        assert!(bad.validate().is_err());
    }
    let mut bad = line();
    let mut vertices = bad.vertices.to_vec();
    vertices[1].position = vertices[0].position;
    bad.vertices = vertices.into();
    assert!(bad.validate().is_err());
    let mut valid = line();
    let mut vertices = valid.vertices.to_vec();
    vertices[1].position = [0.0, 0.0, 1e-30];
    valid.vertices = vertices.into();
    assert_eq!(valid.validate(), Ok(()));
}
#[test]
fn invalid_finite_or_mixed_triangle_addresses_do_not_become_line_fallbacks() {
    let mut bad = line();
    let mut vertices = bad.vertices.to_vec();
    vertices[0].position[0] = f32::NAN;
    bad.vertices = vertices.into();
    assert_eq!(
        bad.validate(),
        Err(RenderMeshValidationError::NonFiniteVertex)
    );
    let mut bad = line();
    bad.indices = vec![0, 1, 0].into();
    bad.submeshes[0].index_count = 3;
    assert!(bad.validate().is_err());
    let mut bad = line();
    bad.vertices = Vec::new().into();
    assert_eq!(
        bad.validate(),
        Err(RenderMeshValidationError::InvalidTopology)
    );
}

#[test]
fn unpublished_primitive_is_rejected_before_asset_package_encoding() {
    use crate::production::{
        RenderAssetPackageError, RenderAssetPackageLimits, RenderAssetSnapshot,
        RuntimeRenderOptions, encode_render_asset_package,
    };
    let assets = RenderAssetSnapshot {
        meshes: vec![line()],
        ..Default::default()
    };
    match encode_render_asset_package(
        &assets,
        &RuntimeRenderOptions::default(),
        RenderAssetPackageLimits::default(),
    ) {
        Err(RenderAssetPackageError::InvalidData {
            domain: "网格图元",
        ..
        }) => {}
        _ => panic!("尚无原生图元wire字段时必须显式拒绝，不能静默丢源"),
    }
}

#[test]
fn native_mixed_legacy_surface_empty_indices_keeps_original_error_and_other_primitive_policy() {
    let mut legacy = line();
    legacy.submeshes[0].primitive = Primitive::Surface;
    assert_eq!(
        legacy.validate(),
        Err(RenderMeshValidationError::InvalidTopology)
    );
    legacy.submeshes.clear();
    assert_eq!(
        legacy.validate(),
        Err(RenderMeshValidationError::InvalidTopology)
    );
    let native = line();
    assert_eq!(native.validate(), Ok(()));
    let mut point = native;
    point.submeshes[0].primitive = Primitive::PointMarkersUnsupported;
    assert_eq!(
        point.validate(),
        Err(RenderMeshValidationError::UnsupportedPrimitive)
    );
}
