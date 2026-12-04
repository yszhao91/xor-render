//! 实际分支解析后才验证用途；未使用inline/default不进入新依赖闭包。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape},
    production::*,
};
use std::sync::Arc;
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe, TextureNormalY};

fn texture(key: &str, recipe: TextureMipRecipe, srgb: bool) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        mip_provenance: Some(TextureMipProvenance::v1(recipe).unwrap()),
        cooked_bc7: None,
        mips: vec![RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: Arc::from([128, 128, 255, 255]),
        }],
    }
}

#[test]
fn e55_resolved_material_usage_checks_inheritance_overrides_and_inline_sentinel() {
    let color = texture(
        "color",
        TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::Independent,
        },
        true,
    );
    let data = texture("data", TextureMipRecipe::LinearData, false);
    let normal = texture(
        "normal",
        TextureMipRecipe::TangentNormal {
            source_y: TextureNormalY::Negative,
        },
        false,
    );
    let mut assets = RenderAssetSnapshot {
        textures: vec![color, data, normal],
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "parent".into(),
            revision: 1,
            label: "parent".into(),
            surface: Default::default(),
            textures: RenderMaterialTextures {
                anisotropy: None,
                sheen: None,
                transmission: None,
                volume: None,
                specular: None,

                coordinates: Default::default(),
                samplers: Default::default(),
                base_color: Some("color".into()),
                normal: Some("normal".into()),
                metallic_roughness: Some("data".into()),
                occlusion: Some("data".into()),
                emissive: Some("color".into()),
                clearcoat: None,
            },
        }],
        material_instances: vec![RenderMaterialInstanceAsset {
            key: "child".into(),
            revision: 1,
            label: "child".into(),
            parent: "parent".into(),
            overrides: Default::default(),
        }],
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "mesh".into(),
            revision: 1,
            vertices: Arc::from(
                [RenderMeshVertex {
                    position: [0.0; 3],
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                }; 3],
            ),
            indices: Arc::from([0, 1, 2]),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,

                tangent_tex_coord: 0,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                default_material: Some("unused-missing-default".into()),
                edge_indices: Some(Arc::from([])),
            }],
        }],
        ..Default::default()
    };
    let mut object = CanvasSceneObject::new("object", CanvasSceneShape::Cube);
    object.mesh_asset = Some("mesh".into());
    object.material.slots = vec!["child".into(), "unused-missing-slot".into()];
    object.material.inline_textures.normal = Some("unused-inline-texture".into());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    assets.material_instances[0].overrides.textures.normal = Some("color".into());
    let error = validate_render_scene_assets(&scene, &assets).unwrap_err();
    assert_eq!(error.domain, "纹理mip用途");
    assert!(error.reason.contains("normal"));
    assets.material_instances[0].overrides.textures.normal = None;
    // 显式空材质槽是inline，不能悄悄采用mesh默认或检查被它覆盖的named分支。
    scene.objects[0].material.slots[0].clear();
    scene.objects[0].material.inline_textures = RenderMaterialTextures {
        normal: Some("color".into()),
        ..Default::default()
    };
    assert_eq!(
        validate_render_scene_assets(&scene, &assets)
            .unwrap_err()
            .domain,
        "纹理mip用途"
    );
    scene.objects[0].material.inline_textures.normal = Some("normal".into());
    validate_render_scene_assets(&scene, &assets).unwrap();
    let normal_bytes = assets.textures[2].mips[0].rgba8.clone();
    assert_eq!(
        normal_bytes.as_ref(),
        &[128, 128, 255, 255],
        "负Y只是来源记录，Renderer不再改字节"
    );
    // None资产保留历史任意槽用途；合法旧数据不被新标签猜测或强制纠正。
    assets.textures[0].mip_provenance = None;
    scene.objects[0].material.inline_textures.normal = Some("color".into());
    validate_render_scene_assets(&scene, &assets).unwrap();
    assets.textures[1].srgb = true;
    assert!(
        validate_render_scene_assets(&scene, &assets).is_err(),
        "完整冷源仍拒绝显式Data与srgb冲突"
    );
}
