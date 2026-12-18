//! 实际本帧解析支持盒供原透明排序/距离门；cull/HISM的全相位支持盒保持原路径。
use crate::canvas_wgpu::scene::SceneMesh;
pub(in crate::canvas_wgpu::scene) fn current(
    mesh: &SceneMesh,
    base: usize,
    center: [f64; 3],
    extent: [f64; 3],
) -> ([f64; 3], [f64; 3]) {
    let Some(slot) = mesh.batches[base].wind_recipe else {
        return (center, extent);
    };
    let recipe = mesh.wind_recipes[slot as usize];
    let p = recipe.parameters;
    if p.amplitude == 0. {
        return (center, extent);
    }
    let phase = mesh
        .wind_phases
        .get(slot as usize)
        .filter(|(key, _)| *key == recipe.key)
        .map_or(0., |(_, s)| f64::from(*s));
    let w = |y: f64| {
        let u = ((y - f64::from(p.root_height)) / f64::from(p.bend_height)).clamp(0., 1.);
        u * u * (3. - 2. * u)
    };
    let weights = [w(center[1] - extent[1]), w(center[1] + extent[1])];
    if mesh.weather_wind {
        // 每个实例的局部偏航不同，排序距离门使用本帧最大水平位移支持盒。
        let pad = f64::from(p.amplitude)
            * phase.abs()
            * weights[1]
            * (1. + 32. * f64::from(f32::EPSILON));
        return (center, [extent[0] + pad, extent[1], extent[2] + pad]);
    }
    let mut lower = [0.; 3];
    let mut upper = [0.; 3];
    for i in 0..3 {
        let c = f64::from(recipe.direction[i]) * f64::from(p.amplitude) * phase;
        let a = c * weights[0];
        let b = c * weights[1];
        lower[i] = center[i] - extent[i] + a.min(b);
        upper[i] = center[i] + extent[i] + a.max(b);
        let eps = 32. * f64::from(f32::EPSILON);
        let margin = (lower[i].abs().max(upper[i].abs()) + c.abs()) * eps / (1. - eps)
            + 32. * f64::from(f32::MIN_POSITIVE);
        lower[i] -= margin;
        upper[i] += margin;
    }
    (
        std::array::from_fn(|i| lower[i] * 0.5 + upper[i] * 0.5),
        std::array::from_fn(|i| upper[i] * 0.5 - lower[i] * 0.5),
    )
}
