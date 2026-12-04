//! 独立汇水和极端候选流量合同；量账不靠最终高度图视觉推断。
use super::*;
use crate::{HeightfieldErosionRecipe, HeightfieldLimits, HeightfieldPayload};

#[test]
fn hydraulic_face_flux_converges_into_basin_and_keeps_water_and_sediment_mass() {
    let source = HeightfieldPayload::from_heights(
        5,
        5,
        (0..25)
            .map(|i| if i == 12 { 0. } else { 10. })
            .collect::<Vec<_>>()
            .into(),
        HeightfieldLimits::default(),
    )
    .unwrap();
    let recipe = HeightfieldErosionRecipe::default();
    let grid = Grid::new(&source, [2., 3.], recipe.height_unit_m, &|| false).unwrap();
    let mut water = Water::new(25).unwrap();
    water.depth.fill(0.001);
    water.sediment.fill(0.003);
    let initial_water = grid.volume(&water.depth);
    let initial_sediment = grid.volume(&water.sediment);
    let hydro = HeightfieldHydraulicErosion {
        timestep_seconds: 0.1,
        ..Default::default()
    };
    // 所有阶段使用配方同一真实f32→f64步长；0.1_f64与0.1_f32不是同一个数。
    let dt = f64::from(hydro.timestep_seconds);
    flow::flux(&grid, &mut water, dt, &|| false).unwrap();
    for i in 0..25 {
        assert!(dt * water.flux[i].iter().sum::<f64>() <= water.depth[i] * grid.area(i));
    }
    flow::water_and_capacity(&grid, &mut water, &hydro, &|| false).unwrap();
    assert!(
        water.next_depth[12] > water.depth[12],
        "地形盆地必须实际汇水"
    );
    assert!(water.next_depth.iter().all(|v| v.is_finite() && *v >= 0.));
    assert!((grid.volume(&water.next_depth) - initial_water).abs() < initial_water * 1e-14);
    transport::apply(&grid, &mut water, dt, &|| false).unwrap();
    assert!(
        water.sediment[12] > 0.003,
        "泥沙必须沿同一face水通量进入盆地"
    );
    assert!(water.sediment.iter().all(|v| v.is_finite() && *v >= 0.));
    assert!((grid.volume(&water.sediment) - initial_sediment).abs() < initial_sediment * 1e-14);
}
