//! 先冻结的手写RGBA和几何黄金；不调用Importer、滤波或变换算法生成expected。
use super::*;
pub(super) const KEY: &str = "e56-model";
pub(super) const POSITIONS: [[f32; 3]; 3] =
    [[-0.25, -0.125, 0.0], [0.25, -0.125, 0.0], [0.0, 0.125, 0.0]];
pub(super) const UV: [[f32; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
pub(super) fn recipe(image: usize) -> TextureMipRecipe {
    match image {
        0 => TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::Independent,
        },
        1 => TextureMipRecipe::LinearData,
        _ => TextureMipRecipe::TangentNormal {
            source_y: TextureNormalY::Positive,
        },
    }
}
pub(super) fn key(image: usize) -> String {
    format!(
        "{KEY}#image:{image}:{}",
        recipe(image).metadata_value().unwrap()
    )
}
pub(super) fn source_png(image: usize) -> &'static [u8] {
    match image {
        0 => include_bytes!("source/color.png"),
        1 => include_bytes!("source/data.png"),
        _ => include_bytes!("source/normal.png"),
    }
}
pub(super) fn mips(image: usize) -> Vec<RenderTextureMip> {
    let (head, tail) = match image {
        0 => (
            vec![
                255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255,
            ],
            vec![188, 188, 188, 128],
        ),
        1 => ([255, 64, 128, 255].repeat(4), vec![255, 64, 128, 255]),
        _ => ([218, 128, 218, 255].repeat(4), vec![218, 128, 218, 255]),
    };
    vec![
        RenderTextureMip {
            width: 2,
            height: 2,
            rgba8: head.into(),
        },
        RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: tail.into(),
        },
    ]
}
pub(super) fn textures() -> Vec<RenderTextureAsset> {
    (0..3)
        .map(|image| RenderTextureAsset {
            key: key(image),
            revision: 1,
            srgb: image == 0,
            mip_provenance: Some(TextureMipProvenance::v1(recipe(image)).unwrap()),
            cooked_bc7: None,
            mips: mips(image),
        })
        .collect()
}
pub(super) fn material(slot: u32) -> RenderMaterialAsset {
    let key = if slot == 2 {
        format!("{KEY}#material:default")
    } else {
        format!("{KEY}#material:{slot}")
    };
    if slot == 2 {
        return RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key,
            revision: 1,
            label: "Default".into(),
            surface: RenderMaterialSurface {
                metallic: 1.0,
                roughness: 1.0,
                emissive_color: [0.0; 3],
                ..Default::default()
            },
            textures: Default::default(),
        };
    }
    RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key,
        revision: 1,
        label: format!("material-{slot}"),
        surface: RenderMaterialSurface {
            base_color: [0.8, 0.6, 0.4, 1.0],
            metallic: 0.2,
            roughness: if slot == 0 { 0.0 } else { 0.5 },
            emissive_color: [0.05, 0.1, 0.15],
            emissive_strength: 1.0,
            normal_scale: if slot == 0 { -2.0 } else { 0.0 },
            occlusion_strength: if slot == 0 { 0.35 } else { 0.8 },
            double_sided: true,
            alpha_mode: RenderAlphaMode::Mask,
            alpha_cutoff: 0.45,
            ..Default::default()
        },
        textures: RenderMaterialTextures {
            anisotropy: None,
            sheen: None,
            transmission: None,
            volume: None,
            specular: None,

            coordinates: Default::default(),
            samplers: Default::default(),
            base_color: Some(self::key(0)),
            normal: Some(self::key(2)),
            metallic_roughness: Some(self::key(1)),
            occlusion: Some(self::key(1)),
            emissive: Some(self::key(0)),
            clearcoat: None,
        },
    }
}
pub(super) fn mesh() -> RenderMeshAsset {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut submeshes = Vec::new();
    for (node, x, sx, sy) in [(0, -0.625, 1.0, 1.0), (1, 0.625, -1.0, 2.0)] {
        for slot in 0..3 {
            let vertex_base = vertices.len() as u32;
            let start = indices.len() as u32;
            for i in 0..3 {
                vertices.push(RenderMeshVertex {
                    position: [
                        x + sx * POSITIONS[i][0],
                        sy * (POSITIONS[i][1] + (slot as f32 - 1.0) * 0.375),
                        0.0,
                    ],
                    normal: [0.0, 0.0, 1.0],
                    uv: UV[i],
                    tangent: [sx, 0.0, 0.0, sx],
                });
            }
            indices.extend(if node == 0 {
                [vertex_base, vertex_base + 1, vertex_base + 2]
            } else {
                [vertex_base, vertex_base + 2, vertex_base + 1]
            });
            submeshes.push(RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: start,
                index_count: 3,
                material_slot: slot,
                default_material: Some(material(slot).key),
            });
        }
    }
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: KEY.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes,
    }
}
pub(super) fn assets() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        meshes: vec![mesh()],
        materials: (0..3).map(material).collect(),
        textures: textures(),
        ..Default::default()
    }
}
