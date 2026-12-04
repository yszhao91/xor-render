use super::*;
use std::sync::Arc;

#[test]
fn texture_payload_rejects_broken_mip_chain() {
    let texture = RenderTextureAsset {
        key: "albedo".into(),
        revision: 1,
        srgb: true,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![
            RenderTextureMip {
                width: 4,
                height: 4,
                rgba8: vec![255; 64].into(),
            },
            RenderTextureMip {
                width: 3,
                height: 2,
                rgba8: vec![255; 24].into(),
            },
        ],
    };
    assert_eq!(
        texture.validate(),
        Err(RenderTextureValidationError::InvalidMipExtent(1))
    );
}

#[test]
fn texture_payload_accepts_npot_rectangular_and_partial_chains() {
    for dimensions in [
        vec![(7, 3), (3, 1), (1, 1)],
        vec![(1, 9), (1, 4)],
        vec![(1, 1)],
    ] {
        let texture = texture_with_mips(&dimensions);
        assert_eq!(texture.validate(), Ok(()));
    }
}

#[test]
fn texture_payload_rejects_repeated_final_mip_and_zero_extent() {
    assert_eq!(
        texture_with_mips(&[(1, 1), (1, 1)]).validate(),
        Err(RenderTextureValidationError::InvalidMipExtent(1))
    );
    assert_eq!(
        texture_with_mips(&[(7, 3), (3, 1), (1, 1), (1, 1)]).validate(),
        Err(RenderTextureValidationError::InvalidMipExtent(3))
    );
    assert_eq!(
        texture_with_mips(&[(0, 1)]).validate(),
        Err(RenderTextureValidationError::ZeroExtent(0))
    );
}

#[test]
fn texture_payload_rejects_rgba_byte_overflow_without_allocating_image() {
    let texture = RenderTextureAsset {
        key: "overflow".into(),
        revision: 1,
        srgb: false,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![RenderTextureMip {
            width: u32::MAX,
            height: u32::MAX,
            rgba8: Arc::from([]),
        }],
    };
    assert_eq!(
        texture.validate(),
        Err(RenderTextureValidationError::InvalidByteLength(0))
    );
    let mut short = texture_with_mips(&[(2, 1)]);
    short.mips[0].rgba8 = Arc::from([0; 4]);
    assert_eq!(
        short.validate(),
        Err(RenderTextureValidationError::InvalidByteLength(0))
    );
}

fn texture_with_mips(dimensions: &[(u32, u32)]) -> RenderTextureAsset {
    RenderTextureAsset {
        key: "mips".into(),
        revision: 1,
        srgb: true,
        cooked_bc7: None,
        mip_provenance: None,
        mips: dimensions
            .iter()
            .map(|&(width, height)| RenderTextureMip {
                width,
                height,
                rgba8: vec![255; width as usize * height as usize * 4].into(),
            })
            .collect(),
    }
}

#[test]
fn mesh_payload_rejects_out_of_bounds_indices() {
    let vertex = test_vertex();
    let mesh = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "broken".into(),
        revision: 1,
        vertices: vec![vertex; 3].into(),
        indices: vec![0, 1, 4].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,

            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: None,
        }],
    };
    assert_eq!(
        mesh.validate(),
        Err(RenderMeshValidationError::IndexOutOfBounds)
    );
}

#[test]
fn mesh_payload_rejects_submesh_gaps_that_would_hide_triangles() {
    let vertex = test_vertex();
    let mesh = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "gap".into(),
        revision: 1,
        vertices: vec![vertex; 4].into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,

            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 3,
            index_count: 3,
            material_slot: 0,
            default_material: None,
        }],
    };
    assert_eq!(
        mesh.validate(),
        Err(RenderMeshValidationError::InvalidSubmesh)
    );
}

fn test_vertex() -> RenderMeshVertex {
    RenderMeshVertex {
        position: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        uv: [0.0; 2],
        tangent: [1.0, 0.0, 0.0, 1.0],
    }
}
