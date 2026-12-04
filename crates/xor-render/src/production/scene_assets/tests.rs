//! 一项合并CPU合同覆盖真实材质分支、数学拒绝及完整配置不抬预算。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape},
    production::*,
};
use std::sync::Arc;

#[test]
fn e53_cold_scene_checks_used_material_branch_and_preserves_all_resource_budgets() {
    let vertices = Arc::from(
        [RenderMeshVertex {
            position: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        }; 3],
    );
    let mut assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "mesh".into(),
            revision: 1,
            vertices,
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
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "material".into(),
            revision: 1,
            label: "材质".into(),
            surface: RenderMaterialSurface::default(),
            textures: RenderMaterialTextures::default(),
        }],
        ..RenderAssetSnapshot::default()
    };
    let mut object = CanvasSceneObject::new("object", CanvasSceneShape::Cube);
    object.mesh_asset = Some("mesh".into());
    object.material.slots = vec!["material".into(), "unused-slot".into()];
    object.material.inline_surface.roughness = 0.0;
    object.material.inline_textures.normal = Some("unused-inline".into());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..CanvasSceneSnapshot::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    scene.objects[0].material.slots[0].clear();
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.objects[0].material.inline_surface = RenderMaterialSurface::default();
    scene.objects[0].material.inline_textures = RenderMaterialTextures::default();
    validate_render_scene_assets(&scene, &assets).unwrap();
    scene.objects[0].material.inline_textures.normal = Some(String::new());
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.objects[0].material.inline_textures.normal = None;
    scene.objects[0].material.slots.clear();
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    assets.meshes[0].submeshes[0].default_material = Some(String::new());
    validate_render_scene_assets(&scene, &assets).unwrap();
    scene.objects[0].scale[0] = 1.0e-40;
    assert!(validate_render_scene_assets(&scene, &assets).is_err());

    let config = ProductionRendererConfig {
        geometry_budget_bytes: 0,
        resident_texture_budget_bytes: 0,
        target_budget_bytes: 0,
        scene_table_budget_bytes: 0,
        visibility_budget_bytes: 0,
        local_lighting_budget_bytes: 0,
        environment_budget_bytes: 0,
        environment_max_evaluations: 0,
        mesh_lod_budget_bytes: 0,
        occlusion_producer_budget_bytes: 0,
        ..ProductionRendererConfig::default()
    };
    assert_eq!(
        RuntimeRenderOptions::new(config).unwrap().renderer_config(),
        config
    );
    for bad in [
        ProductionRendererConfig {
            upload_staging_budget_bytes: 0,
            ..config
        },
        ProductionRendererConfig {
            exposure_ev: f32::NAN,
            ..config
        },
        ProductionRendererConfig {
            bloom: BloomConfig {
                knee: 0.0,
                ..config.bloom
            },
            ..config
        },
        ProductionRendererConfig {
            gpu_mesh_lod: true,
            gpu_occlusion_producer: true,
            ..config
        },
        ProductionRendererConfig {
            material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(0),
            ..config
        },
    ] {
        assert!(RuntimeRenderOptions::new(bad).is_err());
    }
}
