//! 原装配与joint准入合同：两个receiver不能互盖参数，候选/重放只借实际预付身份。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::{
        mesh::*,
        textures::{LightmapGpuPlan, TexturePlanMode},
    },
};
use crate::{canvas_scene::*, production::*};
use std::{collections::HashMap, sync::Arc};
fn mesh(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    plan: &LightmapReceiverPlan,
    storage: bool,
) -> SceneMesh {
    let meshes = assets
        .meshes
        .iter()
        .map(|m| (m.key.clone(), m.clone()))
        .collect::<HashMap<_, _>>();
    let mut mesh = crate::canvas_wgpu::scene::mesh::build_scene_with_lightmaps(
        scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            terrains: &std::collections::HashMap::new(),
            controls: &std::collections::HashMap::new(),
            meshes: &meshes,
            lods: &HashMap::new(),
            max_buffer_size: u64::MAX,
            geometry_page_bytes: 1024 * 1024,
            geometry_prepare_limit_bytes: u64::MAX,
            lod_enabled: false,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        storage,
        Some(plan),
    )
    .unwrap();
    crate::canvas_wgpu::scene::material_programs::AuthorMeshPrograms::prepare(&mut mesh, storage)
        .unwrap();
    mesh
}
fn gpu_plan(
    assets: &RenderAssetSnapshot,
    p: &LightmapReceiverPlan,
    budget: &ResourceBudget,
) -> Result<LightmapGpuPlan, crate::canvas_wgpu::CanvasRenderError> {
    LightmapGpuPlan::new(
        None,
        assets,
        p,
        TexturePlanMode::Normal,
        budget,
        &wgpu::Limits::default(),
        4096,
    )
}
#[test]
fn ind05_lightmap_receivers_atlas_slots_joint_budget_and_replay_graph_keep_identity() {
    let (mut scene, mut assets) = test_fixture::fixture();
    let graph = Arc::new(xor_asset::MaterialGraph::new(
        vec![xor_asset::MaterialGraphNode {
            id: 4,
            operation: xor_asset::MaterialGraphOperation::Constant {
                value: xor_asset::MaterialGraphValue::Scalar(0.5),
            },
        }],
        xor_asset::MaterialGraphSurfaceOutput {
            roughness: Some(4),
            ..Default::default()
        },
    ));
    for o in &mut scene.objects {
        o.material.inline_graph = Some(xor_asset::MaterialGraphOverride::Graph(graph.clone()));
    }
    test_fixture::install(
        &mut scene,
        &mut assets,
        1,
        [[8., 4., 2., 1.], [2., 8., 4., 1.]],
    );
    let proof = assets.lightmaps[0].manifest().source_proof;
    for storage in [false, true] {
        let mut p = LightmapReceiverPlan::new(&scene, &assets, Some(proof), true).unwrap();
        let m = mesh(&scene, &assets, &p, storage);
        p.filter_actual_mesh(&m);
        assert_eq!(p.stats.ready, 2);
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(m.material_parameters.len(), 2);
        assert_eq!(m.material_programs.len(), 2);
        assert_ne!(m.instance_materials[0], m.instance_materials[1]);
        assert_eq!(m.batches.len(), if storage { 1 } else { 2 });
        for (i, id) in m.instance_objects.iter().enumerate() {
            let parameter = m.material_parameters[m.instance_materials[i] as usize];
            assert_eq!(parameter.optics[2..], [1., 1.]);
            assert_eq!(
                parameter.lightmap_atlas,
                [
                    0.5,
                    1.,
                    if id.as_deref() == Some("left") {
                        0.
                    } else {
                        0.5
                    },
                    0.
                ]
            );
            assert!(parameter.validate().is_ok());
        }
        assert!(m.main_layer_demands[0].families[128]);
        // 同材质但真正不同bank必须拆BG；不把CPU alias当一个实际source。
        let mut separate = assets.clone();
        let original = separate.lightmaps[0].clone();
        let payload = xor_asset::LightmapPayload::from_rgba32f(
            original.width(),
            original.height(),
            Arc::from(original.rgba32f()),
            original.manifest().clone(),
            original.metadata().clone(),
            xor_asset::LightmapPayloadLimits::default(),
        )
        .unwrap();
        let new = RenderLightmapAsset::from_payload(
            "other-bank",
            1,
            payload,
            xor_asset::LightmapPayloadLimits::default(),
        )
        .unwrap();
        separate.lightmaps.push(new);
        let mut other = scene.clone();
        other.objects[1].lightmap.as_mut().unwrap().asset_key = "other-bank".into();
        let p = LightmapReceiverPlan::new(&other, &separate, Some(proof), true).unwrap();
        assert_eq!(mesh(&other, &separate, &p, storage).batches.len(), 2);
    }
    let ready = LightmapReceiverPlan::new(&scene, &assets, Some(proof), true).unwrap();
    let (tight, seed) = ResourceBudget::with_initial(31, 0);
    drop(seed);
    assert!(gpu_plan(&assets, &ready, &tight).is_err());
    assert_eq!(tight.used_bytes(), 0);
    let (budget, seed) = ResourceBudget::with_initial(32, 0);
    drop(seed);
    let plan = gpu_plan(&assets, &ready, &budget).unwrap();
    assert_eq!(budget.used_bytes(), 32);
    assert_eq!(
        plan.staging_bytes(),
        512 + 255 + 255,
        "两行256B布局加原上传池行跨界与块首对齐上界；不是仅payload"
    );
    let (graph, owners) =
        crate::canvas_wgpu::scene::textures::lightmaps::graph::facts(None, Some(&plan), &[])
            .unwrap();
    assert_eq!(graph.writes.len(), 1);
    assert_eq!(graph.samples.len(), 1);
    assert_eq!(owners.len(), 1);
    let replay = crate::canvas_wgpu::uploads::LightmapReplayWrite {
        lease: owners[0].clone(),
        extent: [2, 2],
        format: wgpu::TextureFormat::Rgba16Float,
        mip_count: 1,
    };
    let (replayed, held) = crate::canvas_wgpu::scene::textures::lightmaps::graph::facts(
        None,
        None,
        &[replay.clone(), replay.clone()],
    )
    .unwrap();
    assert_eq!(replayed.writes.len(), 1);
    assert!(replayed.samples.is_empty());
    assert!(held[0].same_allocation(&owners[0]));
    let mut bad = replay.clone();
    bad.extent = [1, 4];
    assert!(
        crate::canvas_wgpu::scene::textures::lightmaps::graph::facts(
            None,
            None,
            &[replay.clone(), bad]
        )
        .is_err()
    );
    drop(plan);
    drop(owners);
    assert_eq!(budget.used_bytes(), 32, "强图/旧重放还拥有同票据");
    drop(held);
    drop(replay);
    assert_eq!(budget.used_bytes(), 0);
    let weak = LightmapReceiverPlan::new(&scene, &assets, Some(proof), false).unwrap();
    assert_eq!(weak.stats.unsupported, 2);
    let stale = LightmapReceiverPlan::new(&scene, &assets, None, true).unwrap();
    assert_eq!(stale.stats.stale, 2);
    let mut missing = assets.clone();
    missing.lightmaps.clear();
    assert_eq!(
        LightmapReceiverPlan::new(&scene, &missing, Some(proof), true)
            .unwrap()
            .stats
            .missing,
        2
    );
    let mut no_diffuse = scene.clone();
    for o in &mut no_diffuse.objects {
        o.material.inline_surface.unlit = true;
        o.material.inline_graph = None;
    }
    let mut p = LightmapReceiverPlan::new(&no_diffuse, &assets, Some(proof), true).unwrap();
    p.filter_actual_mesh(&mesh(&no_diffuse, &assets, &p, true));
    assert_eq!(p.stats.ready, 0);
    assert_eq!(p.stats.unsupported, 2);
    // LOD资格读实际所有层，不能借base的UV1资格冒充coarse可用。
    let mut lod_assets = assets.clone();
    let mut coarse = lod_assets.meshes[0].clone();
    coarse.key = "coarse-without-uv1".into();
    coarse.uv1 = None;
    coarse.submeshes[0].uv1_available = false;
    lod_assets.mesh_lods.push(RenderMeshLodChain {
        base_mesh_key: assets.meshes[0].key.clone(),
        base_revision: 1,
        revision: 1,
        levels: vec![RenderMeshLodLevel {
            mesh_key: coarse.key.clone(),
            revision: 1,
            geometric_error_local: 0.01,
        }],
    });
    lod_assets.meshes.push(coarse);
    assert_eq!(
        LightmapReceiverPlan::new_with_lods(&scene, &lod_assets, Some(proof), true, true)
            .unwrap()
            .stats
            .unsupported,
        2
    );
}
