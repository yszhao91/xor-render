//! 实际typed子资产映射和唯一scene；参考资产只从手写黄金装配。
use super::*;
pub(super) fn assets(model: &ModelData) -> RenderAssetSnapshot {
    let mesh = mesh_from_model(golden::KEY.into(), 1, model).unwrap();
    let expected = golden::mesh();
    assert_eq!(mesh.vertices.as_ref(), expected.vertices.as_ref());
    assert_eq!(mesh.indices.as_ref(), expected.indices.as_ref());
    assert_eq!(mesh.submeshes, expected.submeshes);
    let materials = model
        .materials
        .iter()
        .map(|material| {
            let key = material.source_index.map_or_else(
                || format!("{}#material:default", golden::KEY),
                |i| format!("{}#material:{i}", golden::KEY),
            );
            let actual =
                material_from_model(key, 1, material, |r| r.asset_key(golden::KEY)).unwrap();
            let expected = golden::material(material.source_index.unwrap_or(2));
            assert_eq!(actual.surface, expected.surface);
            assert_eq!(actual.textures, expected.textures);
            actual
        })
        .collect();
    let textures = model
        .images
        .iter()
        .map(|image| RenderTextureAsset {
            key: ModelTextureReference {
                uv_transform: Default::default(),
                sampler: Default::default(),
                image: image.image,
                recipe: image.recipe,
            }
            .asset_key(golden::KEY)
            .unwrap(),
            revision: 1,
            srgb: image.texture.srgb,
            mip_provenance: image.texture.mip_provenance,
            cooked_bc7: image.texture.cooked_bc7.clone(),
            mips: image
                .texture
                .mips
                .iter()
                .map(|mip| RenderTextureMip {
                    width: mip.width,
                    height: mip.height,
                    rgba8: mip.rgba8.clone(),
                })
                .collect(),
        })
        .collect();
    RenderAssetSnapshot {
        meshes: vec![mesh],
        materials,
        textures,
        ..Default::default()
    }
}
pub(super) fn scene() -> CanvasSceneSnapshot {
    let mut object = CanvasSceneObject::new("e56-imported", CanvasSceneShape::Plane);
    object.mesh_asset = Some(golden::KEY.into());
    object.cast_shadows = true;
    let mut light = CanvasSceneLight::new("e56-sun", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.intensity = 1200.0;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        lights: vec![light],
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
            position: [0.0, 0.0, 4.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0; 3]),
            up: Some([0.0, 1.0, 0.0]),
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.0,
                near: 0.1,
                far: 10.0,
            },
        }),
        ..Default::default()
    };
    scene.environment.mode = EnvironmentMode::Disabled;
    scene
}
pub(super) fn options() -> RuntimeRenderOptions {
    RuntimeRenderOptions::new(ProductionRendererConfig {
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Low,
        material_texture_residency: MaterialTextureResidencyPolicy::Full,
        material_texture_encoding: MaterialTextureEncodingPolicy::Rgba8,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap()
}
