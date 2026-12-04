//! 阴影连续Args合同：过滤缺口、真实绑定和动态owner不得被合批跨越。
use super::*;
use crate::canvas_wgpu::scene::shadow_draw_routes::ShadowDrawRoutes;
use crate::production::RenderAlphaMode;

#[test]
fn shadow_runs_preserve_filtered_gaps_pages_and_original_bin_addresses() {
    let original = batch("shared", true);
    let mut input = mesh(vec![original.clone(); 9]);
    input.batches[2].casts_shadow = false;
    input.batches[4].material.surface.alpha_mode = RenderAlphaMode::Blend;
    input.base_bins[6].geometry.triangles = 0..0;
    input.base_bins[8].geometry.page = GeometryPageSlot(1);
    // 不同几何仍可共享同一绑定，但不得重排原20B Args地址。
    input.base_bins[1].geometry.triangles = 3..15;
    input.indirect_runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(
        ranges(&input.indirect_runs.shadows),
        [(0..2, 0), (3..4, 3), (5..6, 5), (7..8, 7), (8..9, 8)]
    );
    let expected = vec![0, 1, 3, 5, 7, 8];
    let grouped: Vec<_> = ShadowDrawRoutes::new(&input, true)
        .flat_map(|r| r.bins)
        .collect();
    let fallback: Vec<_> = ShadowDrawRoutes::new(&input, false)
        .flat_map(|r| r.bins)
        .collect();
    assert_eq!(grouped, expected);
    assert_eq!(fallback, expected);
    for route in ShadowDrawRoutes::new(&input, true) {
        let first = &input.base_bins[route.bins.start as usize];
        assert_eq!(route.base_batch, first.base_batch as usize);
        assert_eq!(route.geometry.triangles, first.geometry.triangles);
        for bin in route.bins {
            assert_eq!(
                input.base_bins[bin as usize].geometry.page,
                route.geometry.page
            );
        }
    }
    assert_eq!(input.batches.len(), 9);
    assert!(input.batches.iter().all(|b| b.instances == (0..1)));
}

#[test]
fn shadow_runs_split_mask_binding_raster_wind_and_skinning_owners() {
    let original = batch("shared", true);
    for change in 0..5 {
        let mut changed = original.clone();
        match change {
            0 => changed.material.surface.alpha_mode = RenderAlphaMode::Mask,
            1 => changed.mirrored = true,
            2 => changed.double_sided = true,
            3 => {
                changed.material.textures.base_color = Some("other".into());
                changed.material_key = MaterialBindingKey::new(&changed.material, true);
            }
            4 => changed.wind_recipe = Some(1),
            _ => unreachable!(),
        }
        let runs = IndirectBatchRuns::build(&mesh(vec![original.clone(), changed])).unwrap();
        assert_eq!(ranges(&runs.shadows), [(0..1, 0), (1..2, 1)]);
    }
    let mut input = mesh(vec![original.clone(), original]);
    std::sync::Arc::get_mut(&mut input.skinning)
        .unwrap()
        .batches = vec![vec![(0, 0), (1, 1)]];
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.shadows), [(0..1, 0), (1..2, 1)]);
    // 同一动态base的多个primitive可共享该owner，不跨另一个动态base。
    input.base_bins[1].base_batch = 0;
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.shadows), [(0..2, 0)]);
}

#[test]
fn shadow_runs_empty_scene_and_all_ineligible_keep_empty_submission() {
    let empty = mesh(Vec::new());
    assert!(IndirectBatchRuns::build(&empty).unwrap().shadows.is_empty());
    let mut noncaster = batch("unused", true);
    noncaster.casts_shadow = false;
    let mut input = mesh(vec![noncaster]);
    input.indirect_runs = IndirectBatchRuns::build(&input).unwrap();
    assert!(ShadowDrawRoutes::new(&input, true).next().is_none());
    assert!(ShadowDrawRoutes::new(&input, false).next().is_none());
}
