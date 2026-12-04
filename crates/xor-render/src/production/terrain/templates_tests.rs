//! 同原拓扑生成器逐索引对照；共享改变所有权，不改变细网格/接缝或GPU地址。
use super::*;
use std::sync::Arc;
use xor_asset::{HeightfieldLimits, HeightfieldPayload};

#[test]
fn relative_templates_reproduce_every_original_patch_level_and_stitch_index() {
    for cells in [8, 16, 32] {
        let width = cells * 3 + 1;
        let settings = TerrainGridSettings {
            chunk_cells: cells,
            pixel_error: 2.0,
        };
        let bank = templates::build(width, 6, settings, 16 << 20).unwrap();
        let words = bank.indices.len() as u32;
        let mut expected_full = Vec::new();
        let mut expanded = Vec::new();
        for pz in 0..2 {
            for px in 0..3 {
                let origin = [px * cells, pz * cells];
                let base = origin[1] * width + origin[0];
                for level in 1..=settings.maximum_level() {
                    for mask in 0..16 {
                        let mut original = Vec::new();
                        topology::indices(width, origin, cells, level, mask, &mut original);
                        let range = &bank.ranges[((level - 1) * 16 + mask) as usize];
                        let relative = bank.indices[range.start as usize..range.end as usize]
                            .iter()
                            .map(|index| base + *index)
                            .collect::<Vec<_>>();
                        assert_eq!(relative, original, "{cells}/{origin:?}/{level}/{mask}");
                        expected_full.extend(original);
                    }
                }
                expanded.extend(bank.indices.iter().map(|index| base + *index));
            }
        }
        assert_eq!(expanded, expected_full);
        assert_eq!(bank.expanded_count, 6 * words);
    }
}

#[test]
fn grid_virtual_ranges_and_lazy_expansion_preserve_original_patch_addressing() {
    let source = Arc::new(HeightfieldPayload::flat(17, 9, HeightfieldLimits::default()).unwrap());
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "terrain:shared".into(),
        1,
        source.clone(),
        [16.0, 2.0, 8.0],
        TerrainGridSettings {
            chunk_cells: 8,
            pixel_error: 2.0,
        },
        16 << 20,
    )
    .unwrap();
    assert!(Arc::ptr_eq(grid.source(), &source));
    assert_eq!(
        grid.coarse_templates().as_ptr(),
        grid.clone().coarse_templates().as_ptr()
    );
    let expanded = grid.expanded_indices().collect::<Vec<_>>();
    assert_eq!(expanded.len(), grid.expanded_index_count() as usize);
    let mut offset = 0;
    for patch in grid.patches() {
        for choice in patch.choices.iter().filter(|choice| choice.choice >= 16) {
            let mut original = Vec::new();
            topology::indices(
                17,
                patch.origin,
                8,
                choice.choice / 16,
                choice.choice % 16,
                &mut original,
            );
            assert_eq!(choice.indices.start as usize, offset);
            offset += original.len();
            assert_eq!(choice.indices.end as usize, offset);
            assert_eq!(
                &expanded[choice.indices.start as usize..choice.indices.end as usize],
                original
            );
        }
    }
    assert_eq!(offset, expanded.len());
    assert!(expanded
        .iter()
        .all(|index| *index < mesh.vertices.len() as u32));
    grid.validate_against_mesh(&mesh, 16 << 20).unwrap();
}

#[test]
fn four_km_coarse_bank_is_one_template_but_gpu_expanded_capacity_is_unchanged() {
    let bank = templates::build(1025, 1024, TerrainGridSettings::default(), 1 << 20).unwrap();
    assert_eq!(bank.indices.len(), 41_178);
    assert_eq!(bank.indices.len() * 4, 164_712);
    assert_eq!(bank.expanded_count, 42_166_272);
    assert_eq!(u64::from(bank.expanded_count) * 4, 168_665_088);
    assert!(templates::build(1025, 1024, TerrainGridSettings::default(), 0).is_err());
    assert!(templates::build(1025, 1024, TerrainGridSettings::default(), 1024).is_err());
    assert!(templates::build(u32::MAX, 1, TerrainGridSettings::default(), 1 << 20).is_err());
    assert!(templates::build(1025, u32::MAX, TerrainGridSettings::default(), 1 << 20).is_err());
}
