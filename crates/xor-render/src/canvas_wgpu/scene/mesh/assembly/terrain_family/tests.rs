//! 真Heightfield/Grid/Scene装配；保fine CAD边并核全部coarse/seam边及物理地址。
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::scene::mesh::{
    build_scene_with_assets, PrimitiveMeshes, SceneMesh, SceneMeshAssetView,
};
use crate::production::{
    CompiledMaterialLibrary, RenderMeshAsset, RenderTerrainGridAsset, TerrainGridSettings,
};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

fn source(width: u32) -> (RenderMeshAsset, RenderTerrainGridAsset) {
    let heights = (0..width * width)
        .map(|i| ((i % width) % 9) as f32 * 0.001)
        .collect::<Vec<_>>();
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(
            width,
            width,
            heights.into(),
            Default::default(),
        )
        .unwrap(),
    );
    RenderTerrainGridAsset::from_heightfield(
        "terrain:all-seams".into(),
        1,
        source,
        [4000.0, 300.0, 4000.0],
        TerrainGridSettings {
            chunk_cells: 32,
            pixel_error: 1.0,
        },
        1 << 30,
    )
    .unwrap()
}
fn build(
    asset: &RenderMeshAsset,
    grid: &RenderTerrainGridAsset,
    limit: u64,
) -> Result<SceneMesh, crate::canvas_wgpu::CanvasRenderError> {
    build_at_page_size(asset, grid, limit, 16 << 20, false)
}
fn build_at_page_size(
    asset: &RenderMeshAsset,
    grid: &RenderTerrainGridAsset,
    limit: u64,
    page: u64,
    mixed: bool,
) -> Result<SceneMesh, crate::canvas_wgpu::CanvasRenderError> {
    let mut object = CanvasSceneObject::new("terrain-owner", CanvasSceneShape::Cube);
    object.mesh_asset = Some(asset.key.clone());
    let mut objects = vec![object];
    if mixed {
        objects.push(CanvasSceneObject::new("other", CanvasSceneShape::Cube));
    }
    build_scene_with_assets(
        &CanvasSceneSnapshot {
            objects,
            ..Default::default()
        },
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            terrains: &HashMap::from([(asset.key.clone(), grid.clone())]),
            controls: &HashMap::new(),
            meshes: &HashMap::from([(asset.key.clone(), asset.clone())]),
            lods: &HashMap::new(),
            max_buffer_size: 16 << 20,
            geometry_page_bytes: page,
            geometry_prepare_limit_bytes: limit,
            lod_enabled: true,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        true,
    )
}
fn edges(triangles: &[u32]) -> Vec<u32> {
    let mut set = BTreeSet::new();
    for t in triangles.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if a != b {
                set.insert((a.min(b), a.max(b)));
            }
        }
    }
    set.into_iter().flat_map(|(a, b)| [a, b]).collect()
}
#[test]
fn terrain_all_coarse_masks_have_exact_own_edges_and_fine_cad_grid_remains_original() {
    let (asset, grid) = source(65);
    let scene = build(&asset, &grid, 512 << 20).unwrap();
    assert_eq!(scene.lod.geometry.len(), 4 * 96);
    for logical in &scene.lod.geometry {
        let triangles =
            &scene.indices[logical.indices.start as usize..logical.indices.end as usize];
        let actual = &scene.indices[logical.edges.start as usize..logical.edges.end as usize];
        if logical.level >= 16 {
            assert_eq!(actual, edges(triangles));
            assert!(actual.iter().all(|v| triangles.contains(v)));
        } else {
            let original = asset.submeshes[logical.base_batch as usize]
                .edge_indices
                .as_deref()
                .unwrap();
            assert_eq!(actual, original);
        }
    }
    // 验证间接绘制实际读取的顶点，包括非零 base_vertex 的三角、线及细层阴影入口。
    let bank = &scene.terrain_grids[0].bank;
    assert_eq!(scene.geometry_pages.len(), 1);
    assert_eq!(scene.lod.bins.len(), grid.patches().len());
    assert_eq!(scene.geometry_pages[0].indices.len(), scene.indices.len());
    let mut offsets = BTreeSet::new();
    for bin in &scene.lod.bins {
        let patch_id = bin.base_batch as usize;
        let patch = &grid.patches()[patch_id];
        let first = bin.terrain_choice_offset().unwrap() as usize;
        let page = &scene.geometry_pages[bin.geometry.page.0 as usize];
        let origin = patch.origin[1] * grid.source().width() + patch.origin[0];
        let base = &scene.base_bins[scene.base_fragments[patch_id].start as usize].geometry;
        for (level, choice) in patch.choices.iter().enumerate() {
            let row = scene.lod.terrain_choices[first + level];
            let actual = |first: u32, count: u32| {
                page.indices[first as usize..(first + count) as usize]
                    .iter()
                    .map(|&i| page.vertices[(i + row[4]) as usize])
                    .collect::<Vec<_>>()
            };
            let source_triangles: Vec<u32> = if level < 16 {
                asset.indices[choice.indices.start as usize..choice.indices.end as usize].to_vec()
            } else {
                let range = &grid.patches()[0].choices[level].indices;
                grid.coarse_templates()[range.start as usize..range.end as usize]
                    .iter()
                    .map(|&v| v + origin)
                    .collect()
            };
            let source_edges = if level < 16 {
                assert_eq!(row[4], 0);
                assert_eq!(base.triangles, row[0]..row[0] + row[1]);
                assert_eq!(base.edges, row[2]..row[2] + row[3]);
                asset.submeshes[patch_id]
                    .edge_indices
                    .as_deref()
                    .unwrap()
                    .to_vec()
            } else {
                assert!(row[0] + row[1] <= bank.len() as u32);
                offsets.insert(row[4]);
                edges(&source_triangles)
            };
            for (indices, actual) in [
                (source_triangles, actual(row[0], row[1])),
                (source_edges, actual(row[2], row[3])),
            ] {
                let expected: Vec<_> = indices
                    .iter()
                    .map(|&i| scene.vertices[i as usize])
                    .collect();
                assert_eq!(actual, expected, "patch={patch_id},choice={level}");
            }
        }
        crate::canvas_wgpu::scene::mesh::paging::validate_address(
            &bin.geometry,
            &scene.page_extents,
        )
        .unwrap();
    }
    assert_eq!(offsets.len(), 4);
    assert!(build(&asset, &grid, 1024).is_err());
    let mut invalid = asset.clone();
    let mut indices = invalid.indices.to_vec();
    indices[0] = u32::MAX;
    invalid.indices = indices.into();
    assert!(build(&invalid, &grid, 512 << 20).is_err());
}
#[test]
fn shared_templates_survive_multiple_terrain_pages_and_an_ordinary_mesh() {
    let (asset, grid) = source(129);
    let scene = build_at_page_size(&asset, &grid, 128 << 20, 1 << 20, true).unwrap();
    let generic = scene
        .lod
        .bins
        .iter()
        .find(|b| b.terrain_choice_offset().is_none())
        .unwrap();
    assert_eq!(generic.geometry.page.0, 0);
    let mut page_ids = BTreeSet::new();
    for bin in scene
        .lod
        .bins
        .iter()
        .filter(|b| b.terrain_choice_offset().is_some())
    {
        assert!(bin.geometry.page.0 > 0);
        page_ids.insert(bin.geometry.page.0);
        let patch = &grid.patches()[bin.base_batch as usize];
        let origin = patch.origin[1] * grid.source().width() + patch.origin[0];
        let first = bin.terrain_choice_offset().unwrap() as usize;
        let page = &scene.geometry_pages[bin.geometry.page.0 as usize];
        let choice = &grid.patches()[0].choices[95].indices;
        let row = scene.lod.terrain_choices[first + 95];
        for (&relative, &local) in grid.coarse_templates()
            [choice.start as usize..choice.end as usize]
            .iter()
            .zip(&page.indices[row[0] as usize..(row[0] + row[1]) as usize])
        {
            assert_eq!(
                page.vertices[(row[4] + local) as usize],
                scene.vertices[(relative + origin) as usize]
            );
        }
    }
    assert!(page_ids.len() > 1);
    let packed: usize = scene.geometry_pages.iter().map(|p| p.indices.len()).sum();
    assert_eq!(
        packed,
        scene.indices.len() + (page_ids.len() - 1) * scene.terrain_grids[0].bank.len()
    );
}
#[test]
fn tiny_page_preserves_split_triangle_and_edge_sources_for_terrain() {
    let (asset, grid) = source(33);
    let scene = build_at_page_size(&asset, &grid, 128 << 20, 32 << 10, false).unwrap();
    assert!(scene.terrain_grids.is_empty());
    assert!(scene.lod.terrain_choices.is_empty());
    assert!(scene.geometry_pages.len() > 1);
    let level = 17;
    let logical = &scene.lod.geometry[level as usize];
    let mut actual = Vec::new();
    for bin in scene.lod.bins.iter().filter(|b| b.level == level) {
        let page = &scene.geometry_pages[bin.geometry.page.0 as usize];
        actual.extend(
            page.indices
                [bin.geometry.triangles.start as usize..bin.geometry.triangles.end as usize]
                .iter()
                .map(|&i| page.vertices[i as usize]),
        );
    }
    let expected: Vec<_> = scene.indices
        [logical.indices.start as usize..logical.indices.end as usize]
        .iter()
        .map(|&i| scene.vertices[i as usize])
        .collect();
    assert_eq!(actual, expected);
}
#[test]
#[ignore = "真实1025²4km/96选择原512MiB全装配，集中单独验收；不是runtime streaming"]
fn actual_four_km_1025_all_seams_pack_with_original_512_mib_without_fine_edge_duplication() {
    let started = web_time::Instant::now();
    let (asset, grid) = source(1025);
    let scene =
        build(&asset, &grid, 512 << 20).expect("真实4km全部接缝选择必须在原准备预算内，不提高限额");
    assert_eq!(grid.patches().len(), 1024);
    assert_eq!(scene.lod.geometry.len(), 1024 * 96);
    assert_eq!(scene.terrain.rows.len(), 1024);
    assert!(scene.geometry_page_cpu_capacity_bytes <= 512 << 20);
    for bin in scene
        .lod
        .bins
        .iter()
        .map(|b| &b.geometry)
        .chain(scene.base_bins.iter().map(|b| &b.geometry))
    {
        crate::canvas_wgpu::scene::mesh::paging::validate_address(bin, &scene.page_extents)
            .unwrap();
    }
    eprintln!(
        "真实4km全部seam CPU装配：elapsed={:?} source_vertices={} source_indices={} physical_pages={} page_capacity={}；GPU/RSS/流送未测",
        started.elapsed(),
        scene.vertices.len(),
        scene.indices.len(),
        scene.geometry_pages.len(),
        scene.geometry_page_cpu_capacity_bytes
    );
}
