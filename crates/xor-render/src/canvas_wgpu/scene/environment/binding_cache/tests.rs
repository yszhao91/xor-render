//! 基于原RecipePlan枚举真实描述，不能以本合同代替GPU绑定/画质验证。
use super::super::{
    capabilities::EnvironmentCapabilities,
    dispatch::DiffuseDispatch,
    layout::EnvironmentLayout,
    recipes::{DEFAULT_MAX_EVALUATIONS, RecipeKind, RecipePlan},
};
use super::{CookBindingReuse, shape::BindingShape};
use std::collections::HashSet;

mod identity;

fn plan(width: u32, dfg: bool, groups: u32) -> RecipePlan {
    let limits = wgpu::Limits {
        max_compute_workgroups_per_dimension: groups,
        ..Default::default()
    };
    let caps = EnvironmentCapabilities::new(limits, wgpu::Features::empty());
    let layout =
        EnvironmentLayout::new(&caps, [width, width / 2], u64::from(width).pow(2) * 4).unwrap();
    let mode = if groups >= 32 {
        DiffuseDispatch::Workgroup64
    } else {
        DiffuseDispatch::SerialPixels
    };
    RecipePlan::new_with_dispatch(&layout, &caps, dfg, DEFAULT_MAX_EVALUATIONS, mode).unwrap()
}

fn count(plan: &RecipePlan) -> usize {
    plan.recipes
        .iter()
        .map(BindingShape::for_recipe)
        .collect::<HashSet<_>>()
        .len()
}

#[test]
fn original_default_maximum_and_dfg_reuse_have_bounded_binding_shapes() {
    for (width, recipes, bytes, shapes) in [(1024, 128, 32768, 21), (4096, 158, 40448, 23)] {
        for dfg in [true, false] {
            let plan = plan(width, dfg, 65_535);
            assert_eq!(plan.recipes.len(), recipes - if dfg { 0 } else { 2 });
            assert_eq!(plan.slab.bytes, bytes - if dfg { 0 } else { 512 });
            assert_eq!(count(&plan), shapes - if dfg { 0 } else { 1 });
            assert_eq!(plan.dfg_required, dfg);
            // 由原计划实际枚举各阶段子范围，冻结21/23的分解而非手写总数相加。
            for (kind, expected) in [
                (RecipeKind::Convert, 1),
                (RecipeKind::Mips, if width == 1024 { 8 } else { 10 }),
                (RecipeKind::Projection, 1),
                (RecipeKind::Diffuse, 1),
                (RecipeKind::Prefilter, 9),
                (RecipeKind::Dfg, usize::from(dfg)),
            ] {
                let actual = plan
                    .recipes
                    .iter()
                    .filter(|r| r.kind == kind)
                    .map(BindingShape::for_recipe)
                    .collect::<HashSet<_>>()
                    .len();
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn shape_enumeration_keeps_original_parameters_offsets_groups_and_evaluations() {
    for width in [1024, 4096] {
        for dfg in [true, false] {
            let plan = plan(width, dfg, 65_535);
            let original: Vec<_> = plan
                .recipes
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    (
                        bytemuck::bytes_of(&r.params).to_vec(),
                        plan.slab.offset(i),
                        r.groups,
                        r.evaluations,
                    )
                })
                .collect();
            assert!(original.iter().all(|entry| entry.0.len() == 64));
            assert_eq!(plan.slab.bytes, plan.recipes.len() as u64 * 256);
            assert!(
                original
                    .iter()
                    .enumerate()
                    .all(|(index, entry)| entry.1 == index as u32 * 256)
            );
            assert_eq!(
                original.iter().map(|entry| entry.3).sum::<u64>(),
                plan.evaluations
            );
            let full = if width == 1024 {
                92_804_600
            } else {
                195_040_760
            };
            assert_eq!(plan.evaluations, full - if dfg { 0 } else { 8_388_608 });
            assert!(
                original
                    .iter()
                    .all(|entry| entry.2.into_iter().all(|n| n > 0))
            );
        }
    }
}

#[test]
fn low_actual_group_caps_add_stripes_without_aliasing_extra_binding_ranges() {
    for width in [1024, 4096] {
        for dfg in [true, false] {
            let normal = plan(width, dfg, 65_535);
            for groups in [31, 32] {
                let low = plan(width, dfg, groups);
                assert!(low.recipes.len() >= normal.recipes.len());
                if groups == 31 || width == 4096 {
                    assert!(low.recipes.len() > normal.recipes.len());
                }
                assert_eq!(count(&low), count(&normal));
                assert_eq!(low.evaluations, normal.evaluations);
                assert!(
                    low.recipes
                        .iter()
                        .all(|r| r.groups.into_iter().all(|n| n <= groups))
                );
            }
        }
    }
}

#[test]
fn faces_and_stripe_origins_use_the_same_view_but_distinct_dynamic_rows() {
    let plan = plan(1024, true, 65_535);
    for kind in [
        RecipeKind::Convert,
        RecipeKind::Projection,
        RecipeKind::Diffuse,
        RecipeKind::Dfg,
    ] {
        let rows: Vec<_> = plan
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind == kind)
            .collect();
        let first = BindingShape::for_recipe(rows[0].1);
        assert!(
            rows.iter()
                .all(|(_, row)| BindingShape::for_recipe(row) == first)
        );
        assert!(rows.windows(2).all(|pair| {
            plan.slab.offset(pair[0].0) != plan.slab.offset(pair[1].0)
                && bytemuck::bytes_of(&pair[0].1.params) != bytemuck::bytes_of(&pair[1].1.params)
        }));
    }
}

#[test]
fn candidate_selection_is_explicit_and_original_creation_remains_default() {
    assert_eq!(CookBindingReuse::default(), CookBindingReuse::PerRecipe);
    assert_eq!(
        CookBindingReuse::from_reuse(false),
        CookBindingReuse::PerRecipe
    );
    assert_eq!(
        CookBindingReuse::from_reuse(true),
        CookBindingReuse::PerScratch
    );
}
