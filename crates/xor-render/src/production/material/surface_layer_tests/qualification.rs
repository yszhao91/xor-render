//! typed稀疏模型材料经真实转换，再按scene实际分支检查用途/UV/TBN。
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::production::*;
use std::sync::Arc;
use xor_asset::importers::model_importer::*;
use xor_asset::{
    TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe as R, TextureUvTransform,
};

fn source() -> MaterialData {
    let reference = |recipe| {
        Some(ModelTextureReference {
            image: 0,
            recipe,
            sampler: Default::default(),
            uv_transform: TextureUvTransform {
                tex_coord: 1,
                ..Default::default()
            },
        })
    };
    MaterialData {
        name: "源2".into(),
        source_index: Some(2),
        base_color_factor: [0.5; 4],
        metallic_factor: 0.0,
        roughness_factor: 0.4,
        emissive_strength: None,
        emissive_factor: [0.0; 3],
        normal_scale: 1.0,
        occlusion_strength: 1.0,
        double_sided: false,
        alpha_mode: xor_asset::MaterialAlphaMode::Opaque,
        alpha_cutoff: 0.5,
        base_color_texture: None,
        normal_texture: None,
        metallic_roughness_texture: None,
        occlusion_texture: None,
        emissive_texture: None,
        clearcoat: None,
        specular: None,
        ior: None,
        transmission: None,
        volume: None,
        anisotropy: Some(ModelAnisotropyData {
            parameters: xor_asset::AnisotropyParameters {
                strength: 0.0,
                rotation: 1.25,
            },
            texture: reference(R::LinearData),
        }),
        sheen: Some(ModelSheenData {
            parameters: xor_asset::SheenParameters {
                color: [0.2; 3],
                roughness: 0.0,
            },
            color_texture: reference(R::Color {
                alpha: TextureAlphaFilter::Independent,
            }),
            roughness_texture: reference(R::LinearData),
        }),
    }
}
fn texture(key: &str, recipe: R, srgb: bool) -> RenderTextureAsset {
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
fn e80_surface_ir_model_slots_and_actual_geometry_role_qualification_are_strict() {
    let source = source();
    let mapped =
        material_from_model("mesh#material:2", 5, &source, |r| r.asset_key("mesh")).unwrap();
    let slots = mapped.textures.texture_name_slots();
    assert_eq!(&slots[..12], &[None; 12]);
    assert_eq!(slots[12], slots[14]);
    assert_ne!(slots[12], slots[13]);
    assert_eq!(
        mapped.surface.anisotropy,
        Some(source.anisotropy.as_ref().unwrap().parameters)
    );
    assert_eq!(
        mapped.surface.sheen,
        Some(source.sheen.as_ref().unwrap().parameters)
    );
    assert!(mapped.textures.used_uv1());
    let model = ModelData {
        dynamic_scene: None,
        source_kind: ModelSourceKind::StaticScene,
        selected_scene: Some(0),
        source_material_count: 3,
        materials: vec![source],
        images: vec![],
        meshes: vec![MeshData {
            name: "实际基元".into(),
            skin_binding: None,
            morph_targets: Vec::new(),
            volume_transform: None,
            material_index: Some(2),
            source: ModelPrimitiveSource {
                node: Some(0),
                mesh: 0,
                primitive: 0,
            },
            tangent_diagnostics: Default::default(),
            vertices: VertexData {
                positions: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
                normals: vec![[0.0, 0.0, 1.0]; 3],
                tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                uv1: vec![[0.125, 0.25]; 3],
            },
            indices: vec![0, 1, 2],
        }],
    };
    let mesh = mesh_from_model("mesh".into(), 1, &model).unwrap();
    let data = slots[12].unwrap().to_string();
    let color = slots[13].unwrap().to_string();
    let mut assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        materials: vec![mapped],
        textures: vec![
            texture(&data, R::LinearData, false),
            texture(
                &color,
                R::Color {
                    alpha: TextureAlphaFilter::Independent,
                },
                true,
            ),
        ],
        ..Default::default()
    };
    let mut object = CanvasSceneObject::new("真实对象", CanvasSceneShape::Cube);
    object.mesh_asset = Some("mesh".into());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    assets.textures[0].srgb = true;
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    assets.textures[0].srgb = false;
    assets.textures[0].mip_provenance = Some(
        TextureMipProvenance::v1(R::Color {
            alpha: TextureAlphaFilter::Independent,
        })
        .unwrap(),
    );
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    assets.textures[0].mip_provenance = Some(TextureMipProvenance::v1(R::LinearData).unwrap());
    assets.meshes[0].submeshes[0].uv1_available = false;
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    assets.meshes[0].submeshes[0].uv1_available = true;
    Arc::make_mut(&mut assets.meshes[0].vertices)[0].tangent = [0.0, 0.0, 1.0, 1.0];
    assert_eq!(
        validate_render_scene_assets(&scene, &assets)
            .unwrap_err()
            .domain,
        "各向异性切线资格"
    );
    // Some0仍要求实际框架；只有真实base normal可替代，coat normal不够。
    assets.materials[0].textures.normal = Some("base-normal".into());
    assets.textures.push(texture(
        "base-normal",
        R::TangentNormal {
            source_y: xor_asset::TextureNormalY::Positive,
        },
        false,
    ));
    validate_render_scene_assets(&scene, &assets).unwrap();
    // 当前inline明确选择才消费其层；被覆盖named/inline不可提升成依赖。
    scene.objects[0].material.use_inline = true;
    validate_render_scene_assets(&scene, &assets).unwrap();
}
