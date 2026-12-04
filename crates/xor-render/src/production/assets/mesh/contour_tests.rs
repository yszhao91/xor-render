//! 私有角点合同不是作者拓扑变化；坏mask/角点排列不能落到普通Surface。
use super::*;
use crate::production::RenderPrimitiveBinding as Primitive;

fn contour() -> RenderMeshAsset {
    RenderMeshAsset {
        key: "true-boundary".into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .into(),
        indices: vec![0, 1, 2].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Primitive::SurfaceContours { side_mask: 5 },
            edge_indices: Some(vec![0, 1, 1, 2].into()),
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    }
}

#[test]
fn true_surface_contour_masks_accept_only_explicit_one_to_seven() {
    let mut asset = contour();
    for side_mask in 1..=7 {
        asset.submeshes[0].primitive = Primitive::SurfaceContours { side_mask };
        assert_eq!(asset.validate(), Ok(()));
    }
    for side_mask in [0, 8, 255] {
        asset.submeshes[0].primitive = Primitive::SurfaceContours { side_mask };
        assert_eq!(
            asset.validate(),
            Err(RenderMeshValidationError::UnsupportedPrimitive)
        );
    }
}

#[test]
fn contour_private_corners_reject_wrong_order_without_changing_plain_surface_contract() {
    for indices in [[0, 2, 1], [1, 2, 0], [0, 1, 0]] {
        let mut asset = contour();
        asset.indices = indices.into();
        assert_eq!(
            asset.validate(),
            Err(RenderMeshValidationError::UnsupportedPrimitive)
        );
        asset.submeshes[0].primitive = Primitive::Surface;
        assert_eq!(asset.validate(), Ok(()));
    }
}
