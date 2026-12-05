//! 深度目录独立GPU回读支持与f64球体贡献样本；不调用生产候选构建算法。
use super::gpu_tests::TestLight;
use super::{ClusterView, DepthParams, LightClusters};
use crate::canvas_wgpu::{scene::view_params::columns, uploads::FrameUploadPool};
use rcmg_core::Mat4;

pub(super) fn encode(
    device: &wgpu::Device,
    compute: &LightClusters,
    view: &ClusterView,
    matrix: Mat4,
    depth: Option<DepthParams>,
    pool: &mut FrameUploadPool,
) -> wgpu::CommandBuffer {
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    uploads.replay_pending(&mut encoder);
    uploads.prepare(device, 160).unwrap();
    compute
        .write_depth_params(&mut encoder, &mut uploads, view, columns(matrix), depth)
        .unwrap();
    compute.encode(&mut encoder, view);
    uploads.finish(&mut encoder);
    encoder.finish()
}

pub(super) fn reference_slice(depth: f64, params: DepthParams) -> usize {
    let depth = depth.clamp(f64::from(params.slice[0]), f64::from(params.slice[1]));
    let depth = if params.grid[2] == 1 {
        depth.log2()
    } else {
        depth
    };
    (depth * f64::from(params.slice[2]) + f64::from(params.slice[3]))
        .floor()
        .clamp(0.0, 31.0) as usize
}

/// 对投影内的真实球体样本检查XY∩Z无假阴性；真实主图HDR配对由集成专项独立验证。
pub(super) fn assert_samples(
    matrix: Mat4,
    params: DepthParams,
    lights: &[TestLight],
    masks: &[u32],
    view: &ClusterView,
) -> usize {
    let columns = columns(matrix);
    let mut tested = 0;
    for (index, light) in lights.iter().enumerate() {
        for offset in [
            [0.0, 0.0, 0.0],
            [0.99, 0.0, 0.0],
            [-0.99, 0.0, 0.0],
            [0.0, 0.99, 0.0],
            [0.0, -0.99, 0.0],
            [0.0, 0.0, 0.99],
            [0.0, 0.0, -0.99],
        ] {
            let point: [f64; 4] = std::array::from_fn(|axis| {
                if axis == 3 {
                    1.0
                } else {
                    f64::from(light.position_range[axis])
                        + offset[axis] * f64::from(light.position_range[3])
                }
            });
            let clip: [f64; 4] = std::array::from_fn(|axis| {
                (0..4)
                    .map(|column| f64::from(columns[column][axis]) * point[column])
                    .sum()
            });
            if clip[3] <= 0.0 {
                continue;
            }
            let ndc: [f64; 3] = std::array::from_fn(|axis| clip[axis] / clip[3]);
            if ndc[0].abs() > 1.0 || ndc[1].abs() > 1.0 || ndc[2] < 0.0 || ndc[2] > 1.0 {
                continue;
            }
            let depth: f64 = (0..3)
                .map(|axis| {
                    f64::from(params.forward[axis]) * (point[axis] - f64::from(params.eye[axis]))
                })
                .sum();
            if depth < f64::from(params.slice[0]) || depth > f64::from(params.slice[1]) {
                continue;
            }
            let x = (((ndc[0] * 0.5 + 0.5) * f64::from(view.plan.width)) / 32.0) as u32;
            let y = (((-ndc[1] * 0.5 + 0.5) * f64::from(view.plan.height)) / 32.0) as u32;
            let tile =
                y.min(view.plan.tiles_y - 1) * view.plan.tiles_x + x.min(view.plan.tiles_x - 1);
            let word = index / 32;
            let xy = masks[tile as usize * view.plan.words as usize + word];
            let z = masks[view.plan.z_first_word as usize
                + reference_slice(depth, params) * view.plan.words as usize
                + word];
            assert_ne!(
                xy & z & (1 << (index % 32)),
                0,
                "index={index} tile={tile} depth={depth}"
            );
            tested += 1;
        }
    }
    tested
}
