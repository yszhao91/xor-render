use super::*;
use crate::importers::texture_filter::{color, coverage::Coverage};

#[test]
fn coverage_quantization_reaches_independent_minimum_integer_area_across_all_source_ratios() {
    // 独立数学集合：这些二进制精确alpha的单调scale可达覆盖数只有以下8项。
    // .25两项必须同时跃迁，零alpha永远不通过；不复写生产位二分作为oracle。
    let alphas = [0.0, 0.03125, 0.0625, 0.125, 0.25, 0.25, 0.5, 0.75, 1.0];
    let reachable = [0u64, 1, 2, 3, 5, 6, 7, 8];
    let work = alphas.map(|a| [a, 0.0, 0.0, a]);
    for cutoff in [0.1, 0.5, 0.9] {
        let recipe = recipe(cutoff, 1.0);
        for source_passing in 0..=16u64 {
            let mut source = [0u8; 64];
            for p in &mut source.as_chunks_mut::<4>().0[..source_passing as usize] {
                p[3] = 255;
            }
            let target = Coverage::from_source(&source, recipe).unwrap().unwrap();
            let mut output = work
                .iter()
                .flat_map(|p| color::encode(*p, recipe, false))
                .collect::<Vec<_>>();
            target.adjust(&work, &mut output).unwrap();
            let actual = passing(&output, cutoff, 1.0) as u64;
            let expected_error = reachable
                .iter()
                .map(|n| (n * 16).abs_diff(source_passing * 9))
                .min()
                .unwrap();
            assert_eq!(
                (actual * 16).abs_diff(source_passing * 9),
                expected_error,
                "cutoff={cutoff} source_passing={source_passing} actual={actual}"
            );
            for (rgba, &alpha) in output.as_chunks::<4>().0.iter().zip(&alphas) {
                assert_eq!(
                    &rgba[..3],
                    if alpha == 0.0 {
                        &[0, 0, 0]
                    } else {
                        &[255, 0, 0]
                    }
                );
            }
        }
    }
}
