//! 指定作者近端球内点的独立f64贡献oracle；不允许通用样本过滤静默跳过。
use super::{ClusterView, TestLight};
use crate::canvas_wgpu::scene::{
    light_clusters::{depth_gpu_support::reference_slice, DepthParams},
    view_params::columns,
};
use rcmg_core::Mat4;

pub(in crate::canvas_wgpu::scene::light_clusters) struct NearBandSample {
    pub(in crate::canvas_wgpu::scene::light_clusters) index: usize,
    pub(in crate::canvas_wgpu::scene::light_clusters) eye: [f32; 3],
    pub(in crate::canvas_wgpu::scene::light_clusters) forward: [f32; 3],
    pub(in crate::canvas_wgpu::scene::light_clusters) range: [f32; 2],
    pub(in crate::canvas_wgpu::scene::light_clusters) depth: Option<DepthParams>,
}

pub(in crate::canvas_wgpu::scene::light_clusters) fn assert_near_band_sample(
    matrix: Mat4,
    lights: &[TestLight],
    masks: &[u32],
    view: &ClusterView,
    sample: NearBandSample,
) {
    let light = lights[sample.index];
    assert!(light.position_range[3] > 0.0);
    // 向前偏移四分之一半径，避免精确光心零方向；点严格在有限range球内。
    let radius = f64::from(light.position_range[3]);
    let offset = sample.forward.map(|value| f64::from(value) * radius * 0.25);
    assert!(offset.into_iter().map(|value| value * value).sum::<f64>() < radius * radius);
    let point: [f64; 4] = std::array::from_fn(|axis| {
        if axis == 3 {
            1.0
        } else {
            f64::from(light.position_range[axis]) + offset[axis]
        }
    });
    let eye_depth: f64 = (0..3)
        .map(|axis| f64::from(sample.forward[axis]) * (point[axis] - f64::from(sample.eye[axis])))
        .sum();
    let [near, far] = sample.range.map(f64::from);
    let old_gl_zero_to_one_near = 2.0 * near * (far / (far + near));
    assert!(
        near < eye_depth && eye_depth < old_gl_zero_to_one_near,
        "指定球点必须位于作者新增近端: n={near}, s={eye_depth}, 旧GL近端={old_gl_zero_to_one_near}"
    );
    let columns = columns(matrix);
    let clip: [f64; 4] = std::array::from_fn(|axis| {
        (0..4)
            .map(|column| f64::from(columns[column][axis]) * point[column])
            .sum()
    });
    assert!(clip[3].is_finite() && clip[3] > 0.0);
    let ndc: [f64; 3] = std::array::from_fn(|axis| clip[axis] / clip[3]);
    assert!(
        ndc[0].abs() <= 1.0 && ndc[1].abs() <= 1.0 && (0.0..=1.0).contains(&ndc[2]),
        "指定近端球点必须实际进入Reverse视锥，不能跳过: {ndc:?}"
    );
    let x = (((ndc[0] * 0.5 + 0.5) * f64::from(view.plan.width)) / 32.0) as u32;
    let y = (((-ndc[1] * 0.5 + 0.5) * f64::from(view.plan.height)) / 32.0) as u32;
    let tile = y.min(view.plan.tiles_y - 1) * view.plan.tiles_x + x.min(view.plan.tiles_x - 1);
    let word = sample.index / 32;
    let xy = masks[tile as usize * view.plan.words as usize + word];
    let z = sample.depth.map_or(u32::MAX, |depth| {
        assert_eq!([depth.slice[0], depth.slice[1]], sample.range);
        masks[view.plan.z_first_word as usize
            + reference_slice(eye_depth, depth) * view.plan.words as usize
            + word]
    });
    assert_ne!(
        xy & z & (1 << (sample.index % 32)),
        0,
        "真实GPU目录不能丢指定近端球贡献点: index={}, tile={tile}, eyeDepth={eye_depth}",
        sample.index
    );
}
