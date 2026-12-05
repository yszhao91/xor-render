//! 原冷Scene/LOD装配与独立支持盒；不同recipe不能被Count兼容段跨越。
use super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    production::*,
};
use std::collections::HashMap;
#[test]
fn e96_wind_mask_lod_recipe_batches_and_bounds_remain_conservative() {
    let p = CanvasWindParameters {
        enabled: true,
        amplitude: 0.25,
        direction: [1., 0.],
        ..Default::default()
    };
    let r = recipe::WindRecipe::new(p).unwrap();
    let a = super::super::super::bounds::SceneAabb {
        minimum: [-1.; 3],
        maximum: [1.; 3],
        occlusion_padding: Some(0.),
    };
    let b = bounds::expanded(a, r).unwrap();
    assert!(b.occlusion_padding.is_none());
    for y in [-1_f64, 0., 0.5, 1.] {
        for s in [-1., 0., 1.] {
            let u = ((y - p.root_height as f64) / p.bend_height as f64).clamp(0., 1.);
            for x in [-1., 1.] {
                let deformed = x + p.amplitude as f64 * s * u * u * (3. - 2. * u);
                assert!(deformed >= b.minimum[0] as f64 && deformed <= b.maximum[0] as f64);
            }
        }
    }
    assert!(r.error_scale() as f64 >= 1. + 1.5 * p.amplitude as f64 / p.bend_height as f64);
    let meshes = HashMap::from([
        ("base".to_string(), asset("base")),
        ("low".to_string(), asset("low")),
    ]);
    let chain = RenderMeshLodChain {
        base_mesh_key: "base".into(),
        base_revision: 1,
        revision: 1,
        levels: vec![RenderMeshLodLevel {
            mesh_key: "low".into(),
            revision: 1,
            geometric_error_local: 0.01,
        }],
    };
    let bank = meshes.values().cloned().collect::<Vec<_>>();
    let chains = [chain];
    let resolved = MeshLodAssetCatalog::new(&bank, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    let lods = HashMap::from([("base".into(), resolved)]);
    let scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|i| {
                let mut o = CanvasSceneObject::new(format!("plant-{i}"), CanvasSceneShape::Plane);
                o.mesh_asset = Some("base".into());
                o.wind = Some(if i == 2 {
                    CanvasWindParameters {
                        frequency_hz: 2.,
                        ..p
                    }
                } else {
                    p
                });
                o.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                o
            })
            .collect(),
        ..Default::default()
    };
    for storage in [false, true] {
        let m = super::super::super::mesh::build_scene_with_assets(
            &scene,
            CanvasGizmoMode::Hidden,
            &super::super::super::PrimitiveMeshes::new(),
            super::super::super::mesh::SceneMeshAssetView {
                terrains: &std::collections::HashMap::new(),
                controls: &std::collections::HashMap::new(),
                meshes: &meshes,
                lods: &lods,
                max_buffer_size: u64::MAX,
                geometry_page_bytes: 4096,
                geometry_prepare_limit_bytes: 1024 * 1024,
                lod_enabled: true,
                cancel: None,
                joint_cpu_limit: None,
            },
            &CompiledMaterialLibrary::default(),
            storage,
        )
        .unwrap();
        assert_eq!(m.wind_recipes.len(), 2);
        assert_eq!(m.batches.len(), 2);
        assert_eq!(m.batches[0].instances, 0..2);
        assert_eq!(m.batches[1].instances, 2..3);
        assert!(
            m.lod
                .sources
                .iter()
                .all(|s| s.levels[2] == 1 && f32::from_bits(s.levels[3]) >= 1.375)
        );
        assert_eq!(m.lod.geometry.len(), 4);
        let mut cache = super::super::super::instances::PersistentInstances::default();
        cache.capture(&scene, &m, CanvasGizmoMode::Hidden);
        let mut changed = scene.clone();
        changed.objects[0].material.inline_surface.unlit = true;
        assert!(
            cache
                .plan_delta(&changed, &[0], CanvasGizmoMode::Hidden, true)
                .is_none(),
            "Mask unlit资格变动必须Full，不得继承旧LOD flag"
        );
        let mut m = m;
        m.wind_phases = m
            .wind_recipes
            .iter()
            .map(|w| (w.key, 1.))
            .collect::<Vec<_>>()
            .into();
        let (c, e) = super::super::draw_bounds::current(&m, 0, [0., 0.5, 0.], [1., 0.5, 0.]);
        assert!(c[0] > 0. && e[0] >= 1.);
    }
}
fn asset(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        key: key.into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[-1., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .into(),
        indices: vec![0, 1, 2].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
        }],
    }
}
