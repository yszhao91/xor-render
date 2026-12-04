use super::super::{
    batch,
    recipes::{SheenRecipeKind, SheenRecipes},
};
use crate::{
    canvas_wgpu::scene::environment::EnvironmentCapabilities, production::EnvironmentUpdatePolicy,
};

#[test]
fn e80_sheen_recipes_joint_capacity_bounded_prefix_and_source_layout_are_strict() {
    let capabilities =
        EnvironmentCapabilities::new(wgpu::Limits::default(), wgpu::Features::empty());
    let recipes = SheenRecipes::new(&capabilities, [256, 9], true, 50_331_136).unwrap();
    assert_eq!(recipes.rows.len(), 52);
    assert_eq!(recipes.slab.bytes, 13_312);
    assert_eq!(
        recipes.rows.iter().map(|r| r.evaluations).sum::<u64>(),
        50_331_136
    );
    assert!(SheenRecipes::new(&capabilities, [256, 9], true, 50_331_135).is_err());
    assert!(SheenRecipes::new(&capabilities, [0, 0], false, u64::MAX).is_err());
    assert!(SheenRecipes::new(&capabilities, [256, 10], false, u64::MAX).is_err());
    // 独立实际Rgba16F尺寸求和，不借生产texture_bytes镜像预算。
    let cube = (0..8)
        .map(|mip| u64::from(128u32 >> mip).pow(2) * 6 * 8)
        .sum::<u64>();
    assert_eq!(cube + 128 * 128 * 8 + 13_312, 1_192_944);
    let mut seen = [false; 6 * 8];
    let mut start = 0;
    let mut total = 0;
    while start < recipes.rows.len() {
        let range = batch::range(
            &recipes,
            start,
            EnvironmentUpdatePolicy::Bounded,
            50_331_136,
        )
        .unwrap();
        assert_eq!(range[0], start);
        let work = recipes.rows[range[0]..range[1]]
            .iter()
            .map(|r| r.evaluations)
            .sum::<u64>();
        assert!(work > 0 && work <= 4_194_304);
        for row in &recipes.rows[range[0]..range[1]] {
            if row.kind == SheenRecipeKind::Cube {
                let index = (row.parameters.counts_origin[3] * 6
                    + row.parameters.extent_face_mip[2]) as usize;
                assert!(!seen[index]);
                seen[index] = true;
            }
        }
        total += work;
        start = range[1];
    }
    assert!(seen.iter().all(|v| *v));
    assert_eq!(total, 50_331_136);
    let reuse = SheenRecipes::new(&capabilities, [256, 9], false, 33_553_920).unwrap();
    assert_eq!(reuse.rows.len(), 48);
    assert_eq!(
        reuse.rows.iter().map(|r| r.evaluations).sum::<u64>(),
        33_553_920
    );
    // Direct能量表独立HDR开关；面积/采样工作由128²×1024独立核算。
    let energy =
        SheenRecipes::energy(&capabilities.clone().with_hdr_enabled(false), 16_777_216).unwrap();
    assert_eq!(energy.rows.len(), 4);
    assert_eq!(energy.slab.bytes, 1024);
    assert_eq!(
        energy.rows.iter().map(|r| r.evaluations).sum::<u64>(),
        128 * 128 * 1024
    );
    assert!(
        energy
            .rows
            .iter()
            .all(|r| r.kind == SheenRecipeKind::Energy)
    );
    assert!(SheenRecipes::energy(&capabilities, 16_777_215).is_err());
    let cook = crate::production::SheenGraphCook {
        source: None,
        cube: None,
        energy: crate::production::SheenGraphTexture {
            allocation_id: 7,
            logical_bytes: 128 * 128 * 8,
            extent: [128; 2],
            layers: 1,
            mip_count: 1,
        },
        parameters: crate::production::SheenGraphBuffer {
            allocation_id: 8,
            logical_bytes: energy.slab.bytes,
        },
        recipes: energy
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| crate::production::SheenGraphRecipe {
                kind: crate::production::SheenGraphRecipeKind::Energy,
                mip: 0,
                face: 0,
                origin: [r.parameters.counts_origin[1], r.parameters.counts_origin[2]],
                groups: r.groups,
                parameter_offset: energy.slab.offset(i),
                evaluations: r.evaluations,
            })
            .collect(),
    };
    let graph = crate::production::CompiledProductionGraph::compile(Default::default())
        .unwrap()
        .with_sheen_resources(
            Default::default(),
            std::sync::Arc::new(crate::production::SheenGraphLayout {
                cook: Some(cook),
                samples: None,
            }),
        )
        .unwrap();
    assert!(
        graph
            .passes()
            .contains(&crate::production::ProductionPass::SheenEnvironmentCook)
    );
    assert!(graph.sheen_layout().cook.as_ref().unwrap().source.is_none());
}
