use super::*;
use std::{collections::BTreeMap, sync::Arc};
use xor_asset::{HeightfieldLimits, HeightfieldPayload};

#[test]
fn terrain_cold_grid_preserves_actor_topology_normals_and_bounded_seams() {
    let heights: Arc<[f32]> = (0..153)
        .map(|i| {
            let x = (i % 17) as f32;
            let z = (i / 17) as f32;
            (x * 0.47).sin() * (z * 0.31).cos() - 0.4
        })
        .collect::<Vec<_>>()
        .into();
    let source = Arc::new(
        HeightfieldPayload::from_heights(17, 9, heights, HeightfieldLimits::default()).unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 2.0,
    };
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "terrain:one-actor".into(),
        3,
        source.clone(),
        [16.0, 2.0, 8.0],
        settings,
        16 << 20,
    )
    .unwrap();
    assert_eq!(mesh.vertices.len(), 153);
    assert_eq!(mesh.submeshes.len(), 2);
    assert_eq!(
        grid.patches()[0].neighbors,
        [u32::MAX, 1, u32::MAX, u32::MAX]
    );
    assert_eq!(
        grid.patches()[1].neighbors,
        [u32::MAX, u32::MAX, u32::MAX, 0]
    );
    grid.validate_against_mesh(&mesh, 16 << 20).unwrap();
    for patch in grid.patches() {
        assert!(patch.errors.windows(2).all(|e| e[0] <= e[1]));
        assert_eq!(patch.errors[0], 0.0);
        assert_eq!(patch.choices.len(), 64);
        for choice in &patch.choices {
            let indices = choice_indices(&mesh, &grid, choice);
            let mut area = 0_i64;
            for triangle in indices.as_chunks::<3>().0 {
                let p = triangle.map(|i| [(i % 17) as i64, (i / 17) as i64]);
                let cross = (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
                    - (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]);
                assert!(cross > 0, "所有16模板须有正面积，无角点折叠");
                area += cross;
            }
            assert_eq!(area, 128, "模板须精确覆盖8×8；不能用重叠裙边遮缝");
        }
    }
    // coarse的东边主动加入step/2源点，与fine西边使用完全相同线段。
    let left = &grid.patches()[0].choices[2 * 16 + 2];
    let right = &grid.patches()[1].choices[16];
    assert_eq!(
        border(choice_indices(&mesh, &grid, left), 8),
        border(choice_indices(&mesh, &grid, right), 8)
    );
    for vertex in mesh.vertices.iter() {
        let n = vertex.normal;
        let t = vertex.tangent;
        assert!((n.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 2e-6);
        assert!((n[0] * t[0] + n[1] * t[1] + n[2] * t[2]).abs() < 2e-6);
        assert_eq!(t[3], -1.0);
    }
    let mut stale = mesh.clone();
    stale.submeshes[0].material_slot = 1;
    assert!(grid.validate_against_mesh(&stale, 16 << 20).is_err());
    assert!(RenderTerrainGridAsset::from_heightfield(
        "terrain:x".into(),
        1,
        source,
        [16.0, 2.0, 8.0],
        settings,
        1024
    )
    .is_err());
    assert!(TerrainGridSettings {
        pixel_error: f32::NAN,
        ..settings
    }
    .validate()
    .is_err());
    #[cfg(feature = "wgpu-backend")]
    {
        use wgpu::naga;
        let source = [
            include_str!("../../canvas_wgpu/scene/shaders/object_metadata.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/lod_interval.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/lod_metric.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/terrain_common.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/terrain_select.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/terrain_relax.wgsl"),
            include_str!("../../canvas_wgpu/scene/shaders/terrain_seams.wgsl"),
        ]
        .join("\n");
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(
            module
                .entry_points
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["terrain_select", "terrain_relax", "terrain_seams"]
        );
        assert!(source.contains(
            "source: vec4<u32>, neighbors: vec4<u32>, ranges: vec4<u32>, policy: vec4<f32>"
        ));
    }
    // 同时ping-pong只会细化；最长影响距离L足以使相邻差≤1。
    let mut levels = vec![0_u32, 3, 3, 3, 3, 3, 3];
    for _ in 0..3 {
        levels = (0..levels.len())
            .map(|i| {
                let mut next = levels[i];
                if i > 0 {
                    next = next.min(levels[i - 1] + 1);
                }
                if i + 1 < levels.len() {
                    next = next.min(levels[i + 1] + 1);
                }
                next
            })
            .collect();
    }
    assert_eq!(levels, [0, 1, 2, 3, 3, 3, 3]);
    assert!(levels.windows(2).all(|v| v[0].abs_diff(v[1]) <= 1));
}
fn choice_indices(
    mesh: &crate::production::RenderMeshAsset,
    grid: &RenderTerrainGridAsset,
    choice: &TerrainGeometryChoice,
) -> Vec<u32> {
    if choice.choice < 16 {
        mesh.indices[choice.indices.start as usize..choice.indices.end as usize].to_vec()
    } else {
        grid.expanded_indices()
            .skip(choice.indices.start as usize)
            .take((choice.indices.end - choice.indices.start) as usize)
            .collect()
    }
}
fn border(indices: Vec<u32>, x: u32) -> Vec<[u32; 2]> {
    let mut edges = BTreeMap::<[u32; 2], u32>::new();
    for triangle in indices.as_chunks::<3>().0 {
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            let key = [a.min(b), a.max(b)];
            *edges.entry(key).or_default() += 1;
        }
    }
    edges
        .into_iter()
        .filter(|(p, n)| *n == 1 && p[0] % 17 == x && p[1] % 17 == x)
        .map(|(p, _)| [p[0] / 17, p[1] / 17])
        .collect()
}
