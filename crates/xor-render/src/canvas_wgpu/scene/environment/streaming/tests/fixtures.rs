use super::super::super::{
    capabilities::EnvironmentCapabilities, dispatch::DiffuseDispatch, layout::EnvironmentLayout,
    recipes::RecipePlan,
};
use super::super::types::{
    BatchInputs, BoundedQuota, CandidateProgressSnapshot, TOTAL_EVALUATION_QUOTA,
};
use crate::canvas_wgpu::uploads::EnvironmentReplaySnapshot;

pub(super) fn plan(
    width: u32,
    groups: u32,
    dispatch: DiffuseDispatch,
    dfg: bool,
) -> (EnvironmentCapabilities, RecipePlan) {
    let caps = EnvironmentCapabilities::new(
        wgpu::Limits {
            max_compute_workgroups_per_dimension: groups,
            ..Default::default()
        },
        wgpu::Features::empty(),
    );
    let layout = EnvironmentLayout::new(
        &caps,
        [width, width / 2],
        u64::from(width) * u64::from(width / 2) * 8,
    )
    .unwrap();
    let plan = RecipePlan::new_with_dispatch(&layout, &caps, dfg, TOTAL_EVALUATION_QUOTA, dispatch)
        .unwrap();
    (caps, plan)
}

pub(super) fn inputs<'a>(
    plan: &'a RecipePlan,
    caps: &'a EnvironmentCapabilities,
    progress: CandidateProgressSnapshot,
) -> BatchInputs<'a> {
    let source = plan.recipes[0].params.source_layout;
    BatchInputs {
        progress,
        replay: EnvironmentReplaySnapshot::default(),
        recipes: plan,
        source_extent: [source[0], source[1]],
        max_chunk_bytes: caps.limits.max_buffer_size.min(16 * 1024 * 1024) / 4 * 4,
        limits: &caps.limits,
        quota: BoundedQuota::default(),
        has_renderable_views: true,
    }
}

/// 独立整数公式：原六阶段输出域×样本；不从selector或plan.evaluations反推期望。
pub(super) fn expected_evaluations(width: u32, dfg: bool) -> u64 {
    let cube = width.div_ceil(4).next_power_of_two().max(256);
    let convert = 6 * u64::from(cube).pow(2) * 16;
    let mips = (1..=cube.ilog2())
        .map(|level| 6 * u64::from(cube >> level).pow(2) * 4)
        .sum::<u64>();
    let projection = 6 * 32 * 32;
    let diffuse = 6 * 32 * 32 * 6144;
    let prefilter = (0..9)
        .map(|level| 6 * u64::from(256_u32 >> level).pow(2) * if level == 0 { 16 } else { 256 })
        .sum::<u64>();
    convert + mips + projection + diffuse + prefilter + if dfg { 128 * 128 * 512 } else { 0 }
}
