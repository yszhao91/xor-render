use super::super::{
    budget::{BuildPlan, TerrainMaterialBuildLimits},
    decode::HeightHeader,
};
use super::recipe;

#[test]
fn v2_capacity_admission_preserves_exact_lower_boundary_and_256mib_hard_gate() {
    let r = recipe(2);
    let pbr = [[1024, 1024]; 9];
    let heights = [HeightHeader {
        extent: [1024, 1024],
        bits: 16,
    }; 3];
    let p = BuildPlan::new(&r, &pbr, &heights, Default::default()).unwrap();
    assert_eq!(p.source_bytes, 9 * 1024 * 1024 * 4 + 3 * 1024 * 1024 * 2);
    for (source, working, valid) in [
        (p.source_bytes, p.working_bytes, true),
        (p.source_bytes - 1, p.working_bytes, false),
        (p.source_bytes, p.working_bytes - 1, false),
        (0, u64::MAX, false),
        (u64::MAX, 0, false),
    ] {
        assert_eq!(
            BuildPlan::new(
                &r,
                &pbr,
                &heights,
                TerrainMaterialBuildLimits {
                    max_decoded_source_bytes: source,
                    max_working_bytes: working,
                    ..Default::default()
                }
            )
            .is_ok(),
            valid
        );
    }
    assert!(BuildPlan::new(
        &r,
        &[[4096, 4096]; 9],
        &heights,
        TerrainMaterialBuildLimits {
            max_decoded_source_bytes: u64::MAX,
            max_working_bytes: u64::MAX,
            ..Default::default()
        }
    )
    .is_err());
    for extent in [[0, 1], [1, 0], [4097, 1], [u32::MAX, u32::MAX]] {
        let mut invalid = pbr;
        invalid[0] = extent;
        assert!(BuildPlan::new(&r, &invalid, &heights, Default::default()).is_err());
    }
    let mut wrong_bits = heights;
    wrong_bits[0].bits = 4;
    assert!(BuildPlan::new(&r, &pbr, &wrong_bits, Default::default()).is_err());
}
