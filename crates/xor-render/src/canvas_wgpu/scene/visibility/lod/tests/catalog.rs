use super::super::{LodError, LodSource, LodViewParams};
use super::{fixture, plan};

#[test]
fn lod_bytes_and_shader_offsets_match_declared_abi() {
    assert_eq!(std::mem::size_of::<LodSource>(), 48);
    assert_eq!(std::mem::offset_of!(LodSource, levels), 32);
    assert_eq!(std::mem::size_of::<LodError>(), 16);
    assert_eq!(std::mem::size_of::<LodViewParams>(), 224);
    assert_eq!(std::mem::offset_of!(LodViewParams, counts), 64);
    assert_eq!(std::mem::offset_of!(LodViewParams, levels), 80);
    assert_eq!(std::mem::offset_of!(LodViewParams, source_counts), 176);
    assert_eq!(std::mem::offset_of!(LodViewParams, viewport), 192);
    assert_eq!(std::mem::offset_of!(LodViewParams, history), 208);
}

#[test]
fn distinct_candidate_segments_alias_only_original_source_domain() {
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    assert_eq!(plan.layout.source_count, 3);
    assert_eq!(plan.layout.candidate_count, 9);
    assert_eq!(
        plan.catalog,
        vec![
            [0, 3, 0, 30, 100, 20, 0, 0],
            [3, 6, 30, 24, 120, 20, 0, 1],
            [6, 9, 60, 18, 140, 20, 0, 2],
        ]
    );
    // 人工指定三来源选层[2,0,1]：候选2不是source2，最高层source0应仍输出0。
    let selected = [2, 0, 1];
    let actual: Vec<Vec<u32>> = plan
        .catalog
        .iter()
        .map(|row| {
            (row[0]..row[1])
                .map(|candidate| row[6] + candidate - row[0])
                .filter(|source| selected[*source as usize] == row[7])
                .collect()
        })
        .collect();
    assert_eq!(actual, vec![vec![1], vec![2], vec![0]]);
}

#[test]
fn level_holes_duplicate_levels_and_source_gap_are_rejected() {
    let (sources, errors, mut bins) = fixture();
    bins[1].level = 2;
    assert!(plan(&sources, &errors, &bins).is_err());
    bins[1].level = 0;
    assert!(plan(&sources, &errors, &bins).is_err());
    bins[1].level = 1;
    bins[0].sources = 1..3;
    assert!(plan(&sources, &errors, &bins).is_err());
}

#[test]
fn authored_errors_and_union_bounds_must_be_valid_without_silent_filtering() {
    let (mut sources, mut errors, bins) = fixture();
    errors[2].value[0] = 0.0625;
    assert!(plan(&sources, &errors, &bins).is_err());
    errors[2].value[0] = f32::NAN;
    assert!(plan(&sources, &errors, &bins).is_err());
    errors[2].value[0] = 0.5;
    sources[0].local_min[0] = 2.0;
    assert!(plan(&sources, &errors, &bins).is_err());
}

#[test]
fn zero_error_retriangulation_and_fallback_eligibility_preserve_all_sources() {
    let (mut sources, mut errors, bins) = fixture();
    for error in &mut errors {
        error.value[0] = 0.0;
    }
    for source in &mut sources {
        source.levels[2] = 0;
    }
    let plan = plan(&sources, &errors, &bins).unwrap();
    assert_eq!(plan.layout.candidate_count, 9);
    assert_eq!(plan.layout.source_count, 3);
    assert_eq!(plan.staging_bytes, 0);
}

#[test]
fn per_view_params_use_independent_offsets_and_clipped_dimensions() {
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    let matrix = [[0.0; 4]; 4];
    let a = LodViewParams::new(&plan, 0, matrix, [641, 479], 1.0).unwrap();
    let b = LodViewParams::new(&plan, 15, matrix, [31, 63], 0.5).unwrap();
    assert_eq!(a.counts, [9, 3, 0, 0]);
    assert_eq!(b.counts, [9, 3, 15, 135]);
    assert_eq!(a.viewport, [320.5, 239.5, 1.0, 0.0]);
    assert_eq!(b.viewport, [15.5, 31.5, 0.5, 0.0]);
    assert!(LodViewParams::new(&plan, 16, matrix, [1, 1], 1.0).is_err());
    assert!(LodViewParams::new(&plan, 0, matrix, [0, 1], 1.0).is_err());
}
