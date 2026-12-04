//! 显式4km冷构建合同：逻辑容量/细网格/patch实数，不以CPU结果冒充GPU性能。
use super::*;
use std::sync::Arc;
use xor_asset::HeightfieldNoiseRecipe;

#[test]
#[ignore = "实际1025²/4km全驻留冷构建，集中验收时单独运行"]
fn terrain_four_kilometers_1025_source_builds_with_original_one_gib_budget() {
    let recipe = HeightfieldNoiseRecipe {
        resolution: [1025, 1025],
        frequency: 4.0,
        octaves: 5,
        min_height: -0.15,
        max_height: 0.85,
        ..Default::default()
    };
    let source = Arc::new(recipe.generate().unwrap());
    let before = web_time::Instant::now();
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "terrain:scale-contract".into(),
        1,
        source.clone(),
        [4000.0, 120.0, 4000.0],
        TerrainGridSettings {
            chunk_cells: 32,
            pixel_error: 4.0,
        },
        1 << 30,
    )
    .unwrap();
    assert_eq!(mesh.vertices.len(), 1_050_625);
    assert_eq!(mesh.indices.len(), 6_291_456);
    assert_eq!(grid.patches().len(), 1024);
    assert_eq!(mesh.vertices[0].position[0], -2000.0);
    assert_eq!(mesh.vertices.last().unwrap().position[2], 2000.0);
    assert!(Arc::ptr_eq(grid.source(), &source));
    assert!(grid.working_bytes() < 1 << 30);
    assert!(grid
        .patches()
        .iter()
        .all(|patch| patch.choices.len() == 96 && patch.errors.len() == 6));
    eprintln!(
        "4km cold CPU elapsed={:?}, source={}B, fine_vertex={}B, fine_index={}B, derived={}B, retained_work={}B, shared_template={}B, expanded_gpu_indices={}B; GPU/RSS未测",
        before.elapsed(),
        source.logical_bytes(),
        mesh.vertices.len() * 48,
        mesh.indices.len() * 4,
        grid.derived_bytes(),
        grid.working_bytes(),
        grid.coarse_templates().len() * 4,
        u64::from(grid.expanded_index_count()) * 4,
    );
}
