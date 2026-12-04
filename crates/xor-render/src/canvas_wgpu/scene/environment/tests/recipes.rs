use super::super::{
    layout::EnvironmentLayout,
    pipeline::shader_source,
    recipes::{DEFAULT_MAX_EVALUATIONS, MAX_DISPATCH_EVALUATIONS, RecipeKind, RecipePlan},
};
use super::capabilities;
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::BTreeMap;

#[test]
fn default_and_maximum_actual_work_and_recipe_counts_match_frozen_algorithm() {
    let capabilities = capabilities();
    for (width, evaluations, recipes) in [(1024_u32, 92_804_600, 128), (4096, 195_040_760, 158)] {
        let layout = EnvironmentLayout::new(
            &capabilities,
            [width, width / 2],
            u64::from(width).pow(2) * 4,
        )
        .unwrap();
        let plan = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
        assert_eq!(plan.evaluations, evaluations);
        assert_eq!(plan.recipes.len(), recipes);
        assert!(
            plan.recipes
                .iter()
                .all(|recipe| recipe.evaluations <= MAX_DISPATCH_EVALUATIONS)
        );
        let ready_dfg =
            RecipePlan::new(&layout, &capabilities, false, DEFAULT_MAX_EVALUATIONS).unwrap();
        assert_eq!(ready_dfg.evaluations, evaluations - 8_388_608);
        assert_eq!(ready_dfg.recipes.len(), recipes - 2);
        assert_eq!(ready_dfg.slab.bytes, plan.slab.bytes - 512);
        assert!(
            !ready_dfg
                .recipes
                .iter()
                .any(|recipe| recipe.kind == RecipeKind::Dfg)
        );
        assert!(matches!(
            RecipePlan::new(&layout, &capabilities, true, evaluations - 1),
            Err(CanvasRenderError::EnvironmentWorkBudgetExceeded { .. })
        ));
    }
}

fn kind_index(kind: RecipeKind) -> u8 {
    match kind {
        RecipeKind::Convert => 0,
        RecipeKind::Mips => 1,
        RecipeKind::Projection => 2,
        RecipeKind::Diffuse => 3,
        RecipeKind::Prefilter => 4,
        RecipeKind::Dfg => 5,
    }
}

#[test]
fn requested_dispatch_limit_stripes_cover_each_pixel_exactly_once() {
    let mut capabilities = capabilities();
    capabilities.limits.max_compute_workgroups_per_dimension = 2;
    let layout = EnvironmentLayout::new(&capabilities, [1024, 512], 1024 * 512 * 8).unwrap();
    let plan = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
    let mut domains = BTreeMap::new();
    for recipe in &plan.recipes {
        let extent = recipe.params.extent_face_mip;
        domains
            .entry((
                kind_index(recipe.kind),
                extent[2],
                recipe.params.counts_origin[3],
            ))
            .or_insert_with(Vec::new)
            .push(recipe);
    }
    for recipes in domains.values() {
        let [width, height, ..] = recipes[0].params.extent_face_mip;
        let mut counts = vec![0_u8; (width * height) as usize];
        for recipe in recipes {
            assert!(recipe.groups.iter().all(|&groups| groups <= 2));
            let [samples, origin_x, origin_y, ..] = recipe.params.counts_origin;
            assert_eq!(origin_x % 8, 0);
            assert_eq!(origin_y % 8, 0);
            let end_x = (origin_x + recipe.groups[0] * 8).min(width);
            let end_y = (origin_y + recipe.groups[1] * 8).min(height);
            assert_eq!(
                recipe.evaluations,
                u64::from(end_x - origin_x) * u64::from(end_y - origin_y) * u64::from(samples)
            );
            for y in origin_y..end_y {
                for x in origin_x..end_x {
                    counts[(y * width + x) as usize] += 1;
                }
            }
        }
        assert!(counts.iter().all(|&count| count == 1));
    }
    assert_eq!(plan.evaluations, 92_804_600);
}

#[test]
fn cook_kernels_parse_validate_and_keep_fixed_workgroup_size() {
    for kind in [
        RecipeKind::Convert,
        RecipeKind::Mips,
        RecipeKind::Projection,
        RecipeKind::Diffuse,
        RecipeKind::Prefilter,
        RecipeKind::Dfg,
    ] {
        let source = shader_source(kind);
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}: {}", kind.label(), error.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(module.entry_points.len(), 1);
        assert_eq!(module.entry_points[0].workgroup_size, [8, 8, 1]);
    }
}

#[test]
fn projection_precedes_complete_lambert_domain_and_work_counts_each_source_cell() {
    let capabilities = capabilities();
    for width in [1024_u32, 4096] {
        let layout = EnvironmentLayout::new(
            &capabilities,
            [width, width / 2],
            u64::from(width).pow(2) * 4,
        )
        .unwrap();
        let plan = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
        assert!(
            plan.recipes
                .windows(2)
                .all(|pair| kind_index(pair[0].kind) <= kind_index(pair[1].kind))
        );
        let projection: Vec<_> = plan
            .recipes
            .iter()
            .filter(|r| r.kind == RecipeKind::Projection)
            .collect();
        assert_eq!(projection.len(), 6);
        let source_mip = layout.source_cube_size.ilog2() - 5;
        for (face, recipe) in projection.iter().enumerate() {
            // sourceMip沿旧ABI的extent.w；counts.w是实际目标单mip，不能交换。
            assert_eq!(
                recipe.params.extent_face_mip,
                [32, 32, face as u32, source_mip]
            );
            assert_eq!(recipe.params.counts_origin, [1, 0, 0, 0]);
            assert_eq!(recipe.groups, [4, 4, 1]);
            assert_eq!(recipe.evaluations, 32 * 32);
        }
        assert_eq!(
            projection.iter().map(|r| r.evaluations).sum::<u64>(),
            6 * 32 * 32
        );
        let diffuse: Vec<_> = plan
            .recipes
            .iter()
            .filter(|r| r.kind == RecipeKind::Diffuse)
            .collect();
        assert_eq!(diffuse.len(), 12);
        for recipe in &diffuse {
            assert_eq!(recipe.params.counts_origin[0], 6 * 32 * 32);
            assert_eq!(recipe.params.extent_face_mip[..2], [32, 32]);
            assert_eq!(recipe.groups, [4, 2, 1]);
            assert_eq!(recipe.evaluations, 32 * 16 * (6 * 32 * 32));
        }
        // 输出6144点，每点遍历全部6144单元；不是按striping数重复收费。
        assert_eq!(
            diffuse.iter().map(|r| r.evaluations).sum::<u64>(),
            37_748_736
        );
    }
}

#[test]
fn projection_uses_textures_when_small_buffer_limit_forbids_grid_buffers() {
    let capabilities = super::super::capabilities::EnvironmentCapabilities::new(
        wgpu::Limits {
            max_buffer_size: 65_541,
            max_storage_buffers_per_shader_stage: 0,
            max_storage_buffer_binding_size: 16,
            ..Default::default()
        },
        wgpu::Features::empty(),
    );
    assert!(capabilities.cook_supported);
    let layout = EnvironmentLayout::new(&capabilities, [4096, 2048], 4096 * 2048 * 8).unwrap();
    assert_eq!(layout.projection_radiance_bytes, 98_304);
    assert!(layout.projection_radiance_bytes > capabilities.limits.max_buffer_size);
    let plan = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
    assert_eq!((plan.recipes.len(), plan.slab.bytes), (158, 40_448));
    assert!(plan.slab.bytes <= capabilities.limits.max_buffer_size);
    assert_eq!(DEFAULT_MAX_EVALUATIONS - plan.evaluations, 6_285_832);
}
