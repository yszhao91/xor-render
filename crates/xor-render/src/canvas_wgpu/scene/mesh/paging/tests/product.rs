use super::*;
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::scene::mesh::{
    build_scene_with_assets, PrimitiveMeshes, SceneMeshAssetView,
};
use crate::production::{
    CompiledMaterialLibrary, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
};
use std::collections::HashMap;

#[test]
fn imported_single_mesh_exceeds_device_buffer_but_all_actual_pages_fit() {
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "large".into(),
        revision: 7,
        vertices: (0..9)
            .map(|i| RenderMeshVertex {
                position: [i as f32, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .collect::<Vec<_>>()
            .into(),
        indices: vec![0, 1, 2, 3, 4, 5, 6, 7, 8].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,

            tangent_tex_coord: 0,
            index_start: 0,
            index_count: 9,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
        }],
    };
    let assets = HashMap::from([("large".into(), asset)]);
    let mut object = CanvasSceneObject::new("owner", CanvasSceneShape::Cube);
    object.mesh_asset = Some("large".into());
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mesh = build_scene_with_assets(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            terrains: &std::collections::HashMap::new(),
            controls: &std::collections::HashMap::new(),
            meshes: &assets,
            lods: &HashMap::new(),
            max_buffer_size: 216,
            geometry_page_bytes: 16 * 1024 * 1024,
            geometry_prepare_limit_bytes: 4096,
            lod_enabled: false,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        true,
    )
    .unwrap();
    // 同步几何上限按阶段生效；保留实际参考索引，而非跳过它来恢复分页。
    assert!(mesh.reference_meshes.capacity_bytes() > 0);
    assert!(mesh.reference_meshes.capacity_bytes() <= 4096);
    assert_eq!(mesh.vertices.len(), 9);
    assert!(mesh.vertices.len() * 72 > 216);
    assert_eq!(mesh.instances.len(), 1);
    assert_eq!(mesh.instance_objects, [Some("owner".into())]);
    assert_eq!(source(&mesh, 0, true), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(source(&mesh, 0, false).len(), 18);
    assert!(mesh
        .geometry_pages
        .iter()
        .all(|page| page.vertices.len() * 72 <= 216 && page.indices.len() * 4 <= 216));
}

#[test]
fn lod_routing_checks_canonical_source_and_reuses_base_geometry() {
    let mut mesh = fixture(6, vec![0, 1, 2, 3, 4, 5], vec![batch(0..3, 3..3, 0)]);
    mesh.lod.geometry = vec![
        LogicalLodGeometry {
            base_batch: 0,
            level: 0,
            sources: 0..1,
            indices: 0..3,
            edges: 3..3,
        },
        LogicalLodGeometry {
            base_batch: 0,
            level: 1,
            sources: 0..1,
            indices: 3..6,
            edges: 6..6,
        },
    ];
    pack(&mut mesh, 216).unwrap();
    assert_eq!(mesh.lod.bins[0].geometry, mesh.base_bins[0].geometry);
    assert_ne!(
        mesh.lod.bins[1].geometry.page,
        mesh.base_bins[0].geometry.page
    );
    let old_pages = mesh.geometry_pages.as_ptr();
    mesh.lod.geometry[1].sources = 1..2;
    assert!(pack(&mut mesh, 216).is_err());
    assert_eq!(mesh.geometry_pages.as_ptr(), old_pages);
}

#[test]
fn packing_levels_together_keeps_base_identity_and_shrinks_page_runs() {
    for local in [false, true] {
        // 每页恰容两组三角形，原物理序 A0 B0 A1 B1，GPU 绘制序 A0 A1 B0 B1。
        let mut mesh = fixture(
            12,
            (0..12).collect(),
            vec![batch(0..3, 3..3, 0), batch(3..6, 6..6, 1)],
        );
        for (base_batch, level, n) in [(0, 0, 0), (0, 1, 6), (1, 0, 3), (1, 1, 9)] {
            mesh.lod.geometry.push(LogicalLodGeometry {
                base_batch,
                level,
                sources: base_batch..base_batch + 1,
                indices: n..n + 3,
                edges: n + 3..n + 3,
            });
        }
        routes::pack_ordered(
            &mut mesh,
            432,
            u64::MAX,
            None,
            routes::Placement {
                stream: false,
                local,
            },
        )
        .unwrap();
        let pages: Vec<_> = mesh.lod.bins.iter().map(|b| b.geometry.page.0).collect();
        assert_eq!(pages, if local { [0, 0, 1, 1] } else { [0, 1, 0, 1] });
        for (i, start) in [0, 6, 3, 9].into_iter().enumerate() {
            let a = &mesh.lod.bins[i].geometry;
            let page = &mesh.geometry_pages[a.page.0 as usize];
            let original: Vec<_> = page.indices
                [a.triangles.start as usize..a.triangles.end as usize]
                .iter()
                .map(|j| page.vertices[*j as usize].position[0] as u32)
                .collect();
            assert_eq!(original, [start, start + 1, start + 2]);
            if i % 2 == 0 {
                assert_eq!(*a, mesh.base_bins[i / 2].geometry);
            }
        }
    }
}
