//! 小型同序双槽资产经过正式catalog和装配，避免手造LOD描述镜像实现。
use super::*;

pub(super) fn asset(key: &str, extent: f32) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: [[-extent, 0.0, 0.0], [extent, 0.0, 0.0], [0.0, extent, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .into(),
        indices: vec![0, 1, 2, 0, 2, 1].into(),
        submeshes: (0..2)
            .map(|slot| RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,

                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: slot * 3,
                index_count: 3,
                material_slot: slot,
                default_material: None,
            })
            .collect(),
    }
}

pub(super) fn chain() -> RenderMeshLodChain {
    RenderMeshLodChain {
        base_mesh_key: "base".into(),
        base_revision: 1,
        revision: 1,
        levels: vec![RenderMeshLodLevel {
            mesh_key: "low".into(),
            revision: 1,
            geometric_error_local: 0.125,
        }],
    }
}

pub(super) fn assets() -> HashMap<String, RenderMeshAsset> {
    [asset("base", 1.0), asset("low", 2.0)]
        .into_iter()
        .map(|m| (m.key.clone(), m))
        .collect()
}

pub(super) fn resolve(
    assets: &HashMap<String, RenderMeshAsset>,
    chain: &RenderMeshLodChain,
) -> ResolvedMeshLods {
    let meshes = assets.values().cloned().collect::<Vec<_>>();
    let chains = [chain.clone()];
    let resolved = MeshLodAssetCatalog::new(&meshes, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    HashMap::from([("base".into(), resolved)])
}

pub(super) fn scene(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("building-{i}"), CanvasSceneShape::Cube);
                object.mesh_asset = Some("base".into());
                object.position = [i as f32 * 10.0, 0.0, 0.0];
                object
            })
            .collect(),
        ..Default::default()
    }
}

pub(super) fn build(
    scene: &CanvasSceneSnapshot,
    assets: &HashMap<String, RenderMeshAsset>,
    lods: &ResolvedMeshLods,
    enabled: bool,
    gizmo: CanvasGizmoMode,
    limit: u64,
) -> Result<SceneMesh, crate::canvas_wgpu::CanvasRenderError> {
    build_scene_with_assets(
        scene,
        gizmo,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            terrains: &std::collections::HashMap::new(),
            controls: &std::collections::HashMap::new(),
            meshes: assets,
            lods,
            max_buffer_size: limit,
            geometry_page_bytes: 16 * 1024 * 1024,
            geometry_prepare_limit_bytes: 4 * 1024 * 1024,
            lod_enabled: enabled,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        true,
    )
}
