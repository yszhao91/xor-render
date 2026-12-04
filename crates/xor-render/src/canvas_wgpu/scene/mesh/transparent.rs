//! 透明目录仅在共享几何重组时计算局部中心；排序不复制网格或GPU身份。
use super::SceneMesh;
use crate::canvas_wgpu::views::ViewCamera;
use crate::production::RenderAlphaMode;
mod distance;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene) struct TransparentDraw {
    pub(in crate::canvas_wgpu::scene) batch: usize,
    pub(in crate::canvas_wgpu::scene) instance: u32,
    source_order: u64,
    center: [f64; 3],
    extent: [f64; 3],
}

pub(super) fn directory(mesh: &SceneMesh) -> Vec<TransparentDraw> {
    directory_where(
        mesh,
        |b| b.material.surface.alpha_mode == RenderAlphaMode::Blend,
        false,
    )
}
pub(super) fn glass_directory(mesh: &SceneMesh) -> Vec<TransparentDraw> {
    directory_where(mesh, |b| b.material_key.glass(), true)
}
fn directory_where(
    mesh: &SceneMesh,
    select: impl Fn(&super::SceneBatch) -> bool,
    optical: bool,
) -> Vec<TransparentDraw> {
    let mut draws = Vec::new();
    let mut centers = std::collections::HashMap::new();
    // edge_batches已经保留原对象/子槽来源顺序；不能把合批后的[A,C,B]当[A,B,C]。
    for edge in &mesh.edge_batches {
        let entry = &mesh.batches[edge.batch];
        if entry.hlod_proxy || !select(entry) || entry.indices.is_empty() {
            continue;
        }
        let (center, extent) = *centers
            .entry((entry.indices.start, entry.indices.end))
            .or_insert_with(|| {
                let mut lower = [f64::INFINITY; 3];
                let mut upper = [f64::NEG_INFINITY; 3];
                for index in entry.indices.clone() {
                    let position = mesh.vertices[mesh.indices[index as usize] as usize].position;
                    for axis in 0..3 {
                        lower[axis] = lower[axis].min(f64::from(position[axis]));
                        upper[axis] = upper[axis].max(f64::from(position[axis]));
                    }
                }
                (
                    std::array::from_fn(|axis| lower[axis] * 0.5 + upper[axis] * 0.5),
                    std::array::from_fn(|axis| upper[axis] * 0.5 - lower[axis] * 0.5),
                )
            });
        for instance in edge.instances.clone() {
            let active = mesh.material_parameters
                [mesh.instance_materials[instance as usize] as usize]
                .transmission[3]
                > 0.5;
            if active != optical {
                continue;
            }
            draws.push(TransparentDraw {
                batch: edge.batch,
                instance,
                center,
                extent,
                source_order: draws.len() as u64,
            });
        }
    }
    draws
}

/// 与当前实际camera负Z方向一致，按每个子网格实例中心由远到近排序。
/// f64仅用于有限f32输入的排序键中间值，不能据此宣称大世界几何精度已完成。
pub(in crate::canvas_wgpu::scene) fn ordered_for_view(
    mesh: &SceneMesh,
    camera: &ViewCamera,
    policy: crate::canvas::CanvasVisibilityDistance,
) -> Vec<TransparentDraw> {
    let (eye, forward, _) = camera.light_depth_camera();
    ordered_subset_with_basis(mesh, &mesh.transparent, eye, forward, policy)
}

fn ordered_subset_with_basis(
    mesh: &SceneMesh,
    draws: &[TransparentDraw],
    eye: [f32; 3],
    forward: [f32; 3],
    policy: crate::canvas::CanvasVisibilityDistance,
) -> Vec<TransparentDraw> {
    let mut entries = draws
        .iter()
        .filter_map(|draw| {
            let model = &mesh.instances[draw.instance as usize].model;
            let (center, extent) =
                mesh.dynamic_draw_bounds
                    .get(&draw.batch)
                    .map_or((draw.center, draw.extent), |b| {
                        (
                            std::array::from_fn(|i| {
                                (f64::from(b.minimum[i]) + f64::from(b.maximum[i])) * 0.5
                            }),
                            std::array::from_fn(|i| {
                                (f64::from(b.maximum[i]) - f64::from(b.minimum[i])) * 0.5
                            }),
                        )
                    });
            let (center, extent) =
                super::super::wind::draw_bounds::current(mesh, draw.batch, center, extent);
            let world: [f64; 3] = std::array::from_fn(|axis| {
                (0..3).fold(f64::from(model[3][axis]), |sum, column| {
                    sum + f64::from(model[column][axis]) * center[column]
                })
            });
            if !distance::visible(world, extent, model, eye, policy) {
                return None;
            }
            let depth = (0..3)
                .map(|axis| (world[axis] - f64::from(eye[axis])) * f64::from(forward[axis]))
                .sum::<f64>();
            Some((*draw, depth))
        })
        .collect::<Vec<_>>();
    // 等深按原source绘制位置破平局；重排资源组不会让HashMap次序决定覆盖。
    entries.sort_unstable_by(|(left, a), (right, b)| {
        b.total_cmp(a)
            .then_with(|| left.source_order.cmp(&right.source_order))
    });
    entries.into_iter().map(|(draw, _)| draw).collect()
}

#[cfg(test)]
fn ordered_with_basis(
    mesh: &SceneMesh,
    eye: [f32; 3],
    forward: [f32; 3],
    policy: crate::canvas::CanvasVisibilityDistance,
) -> Vec<TransparentDraw> {
    ordered_subset_with_basis(mesh, &mesh.transparent, eye, forward, policy)
}

#[cfg(test)]
mod tests;

/// 仅有界玻璃subset沿原中心/距离/源序稳定排序，不遍历整个Scene。
pub(in crate::canvas_wgpu::scene) fn ordered_glass_for_view(
    mesh: &SceneMesh,
    camera: &ViewCamera,
    policy: crate::canvas::CanvasVisibilityDistance,
) -> Vec<TransparentDraw> {
    let (eye, forward, _) = camera.light_depth_camera();
    ordered_subset_with_basis(mesh, &mesh.glass, eye, forward, policy)
}
