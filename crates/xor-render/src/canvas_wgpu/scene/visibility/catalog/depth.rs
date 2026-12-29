//! 只为深度准备空间上分层的连续索引段。主绘制保留原索引序，深度相等时仍由原覆盖顺序裁决。
use super::super::super::{
    mesh::{SceneDrawDomain, SceneMesh},
    MAX_VIEWPORTS,
};
use super::layout::VisibilityLayout;
use crate::production::RenderAlphaMode;

/// 每条候选固定 32 个索引段。一个段至少一片三角形，不能整除时均摊余数。
pub(in crate::canvas_wgpu::scene) const PARTS: usize = 32;
#[derive(Debug)]
pub(in crate::canvas_wgpu::scene) struct DepthRun {
    pub bin: usize,
    pub offset: u64,
    /// 从首段指向末段的世界空间位移，单位 m。只影响收益选择，不参与最终可见性。
    pub travel: [f32; 3],
    /// 混序时两个方向都需重排。纯单调时只对逆向视口预写。
    pub mixed: bool,
}

impl DepthRun {
    /// 全部视口的预写参数属于同一分配，但不能计入主图压缩的逻辑 bin 数。
    pub(in crate::canvas_wgpu::scene) const ARGS_BYTES: u64 = {
        const BYTES: u64 = crate::production::DrawCountGraphLayout::DEPTH_RUN_BYTES;
        assert!(BYTES == (PARTS * MAX_VIEWPORTS * 20) as u64);
        BYTES
    };
}
type Row = [u32; 8];
fn layers(mesh: &SceneMesh, bin: usize) -> Option<([Row; PARTS], [f32; 3], bool)> {
    let source = &mesh.base_bins[bin];
    let index = source.base_batch as usize;
    let batch = &mesh.batches[index];
    let g = &source.geometry;
    if batch.instances.len() != 1
        || batch.draw_domain != SceneDrawDomain::Scene
        || !batch.primitive.is_surface()
        || batch.hlod_proxy
        || batch.double_sided
        || batch.mirrored
        || batch.wind_recipe.is_some()
        || batch.terrain_patch_bounds.is_some()
        || batch.material.surface.alpha_mode != RenderAlphaMode::Opaque
        || batch.material.surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash
        || batch.material_key.program_digest().is_some()
        || batch.material_key.control_key().is_some()
        || batch.material_key.glass()
        || !batch.material_key.cluster_depth_compatible()
        || !batch.default_optics()
        || mesh.skinning.is_dynamic_batch(index)
        || g.triangles.len() < PARTS * 3
        || !g.triangles.len().is_multiple_of(3)
    {
        return None;
    }
    let page = mesh.geometry_pages.get(g.page.0 as usize)?;
    let m = &mesh.instances[batch.instances.start as usize].model;
    let indices = page
        .indices
        .get(g.triangles.start as usize..g.triangles.end as usize)?;
    // 从每段首、中、末三角形试算收益。大平板和严重交织的网格不需要为此遍历整页。
    // 抽样只可否决预写。真正写入 GPU 的包围盒总是覆盖该段全部索引。
    let position = |id: u32| -> Option<[f32; 3]> {
        let [x, y, z] = page.vertices.get(id as usize)?.position;
        Some(std::array::from_fn(|axis| {
            m[0][axis] * x + m[1][axis] * y + m[2][axis] * z + m[3][axis]
        }))
    };
    if indices.len() > PARTS * 9 {
        measure_segments(indices, g.triangles.start, position, true)?;
    }
    measure_segments(indices, g.triangles.start, position, false)
}

fn measure_segments(
    indices: &[u32],
    start: u32,
    position: impl Fn(u32) -> Option<[f32; 3]>,
    sample: bool,
) -> Option<([Row; PARTS], [f32; 3], bool)> {
    let mut rows = [[0; 8]; PARTS];
    let mut extent = [0.; 3];
    for (part, row) in rows.iter_mut().enumerate() {
        let range = cluster_range(indices.len() / 3, part);
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let slice = &indices[range.clone()];
        let mid = (slice.len() / 6) * 3;
        let selected = if sample {
            [&slice[..3], &slice[mid..mid + 3], &slice[slice.len() - 3..]]
        } else {
            [slice, &[], &[]]
        };
        for &id in selected.into_iter().flatten() {
            for (axis, v) in position(id)?.into_iter().enumerate() {
                if !v.is_finite() {
                    return None;
                }
                lo[axis] = lo[axis].min(v);
                hi[axis] = hi[axis].max(v);
            }
        }
        for axis in 0..3 {
            let center = 0.5 * lo[axis] + 0.5 * hi[axis];
            let half = (hi[axis] - center).max(center - lo[axis]);
            extent[axis] += half;
            row[axis] = center.to_bits();
            row[axis + 4] = half.to_bits();
        }
        row[3] = start + range.start as u32;
        row[7] = range.len() as u32;
    }
    ordered_layers(rows, extent)
}

fn ordered_layers(
    mut rows: [Row; PARTS],
    extent: [f32; 3],
) -> Option<([Row; PARTS], [f32; 3], bool)> {
    // 用轴向跨度与平均直径筛掉厚块；平行于薄平面的切片不能产生有面积的遮挡。
    let center = |row: &Row, j: usize| f32::from_bits(row[j]);
    let mut best = None;
    let mut score = 0.;
    for j in 0..3 {
        if extent[(j + 1) % 3] == 0. || extent[(j + 2) % 3] == 0. {
            continue;
        }
        let lo = rows
            .iter()
            .map(|r| center(r, j))
            .fold(f32::INFINITY, f32::min);
        let hi = rows
            .iter()
            .map(|r| center(r, j))
            .fold(f32::NEG_INFINITY, f32::max);
        let span = hi - lo;
        let gap = span - 8. * extent[j] / PARTS as f32;
        if gap.is_finite() && gap > score {
            score = gap;
            best = Some(j);
        }
    }
    let j = best?;
    let increasing = rows
        .windows(2)
        .all(|w| center(&w[0], j) <= center(&w[1], j));
    let decreasing = rows
        .windows(2)
        .all(|w| center(&w[0], j) >= center(&w[1], j));
    let mixed = !increasing && !decreasing;
    if mixed {
        // 冷目录按空间位置排，不移动顶点和索引。运行时 GPU 按各视口投影选取遍历方向。
        rows.sort_unstable_by(|a, b| center(a, j).total_cmp(&center(b, j)).then(a[3].cmp(&b[3])));
    }
    let travel = std::array::from_fn(|k| center(&rows[PARTS - 1], k) - center(&rows[0], k));
    Some((rows, travel, mixed))
}

fn cluster_range(triangles: usize, i: usize) -> std::ops::Range<usize> {
    let split = |p: usize| 3 * ((triangles / PARTS) * p + (triangles % PARTS) * p / PARTS);
    split(i)..split(i + 1)
}

/// 扩展尾区沿用可见性目录与间接参数的票据。原主图、边线与每视口偏移都不变。
pub(super) fn append(
    mesh: &SceneMesh,
    layout: &mut VisibilityLayout,
    catalog: &mut Vec<Row>,
    headroom: u64,
    limits: &wgpu::Limits,
) -> Vec<DepthRun> {
    let mut runs = Vec::new();
    if !mesh.hlod.groups.is_empty() || !layout.index_mode.global_first_instance() {
        return runs;
    }
    let mut available = headroom;
    let limit = limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size);
    let args_bytes = DepthRun::ARGS_BYTES;
    let rows_bytes = (PARTS * size_of::<Row>()) as u64;
    for i in 0..mesh.base_bins.len() {
        if available < args_bytes + rows_bytes
            || layout.sizes[1] + args_bytes > limit
            || layout.sizes[2] + rows_bytes > limit
            || layout.sizes[1] + args_bytes > u64::from(u32::MAX)
            || layout.sizes[2] + rows_bytes > u64::from(u32::MAX)
        {
            break;
        }
        let Some((rows, travel, mixed)) = layers(mesh, i) else {
            continue;
        };
        if catalog.try_reserve(PARTS).is_err() || runs.try_reserve(1).is_err() {
            break;
        }
        let offset = layout.sizes[1];
        catalog[i][6] = catalog.len() as u32;
        catalog[i][7] = (offset / 20) as u32;
        catalog.extend(rows);
        runs.push(DepthRun {
            bin: i,
            offset,
            travel,
            mixed,
        });
        layout.sizes[1] += args_bytes;
        layout.sizes[2] += rows_bytes;
        available -= args_bytes + rows_bytes;
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_resorts_metadata_without_losing_physical_ranges() {
        let rows = std::array::from_fn(|i| {
            let mut row = [0; 8];
            row[2] = (((i * 13) % PARTS) as f32).to_bits();
            row[3] = (i * 6) as u32;
            row
        });
        let (sorted, travel, mixed) = ordered_layers(rows, [32., 32., 0.]).unwrap();
        assert!(mixed);
        assert_eq!(travel, [0., 0., 31.]);
        for (i, row) in sorted.iter().enumerate() {
            assert_eq!(f32::from_bits(row[2]), i as f32);
            assert_eq!(*row, rows[row[3] as usize / 6]);
        }
        assert!(!ordered_layers(sorted, [32., 32., 0.]).unwrap().2);
        assert!(ordered_layers(rows, [32., 32., 256.]).is_none());
        assert!(ordered_layers(rows, [0., 32., 0.]).is_none());
    }
    #[test]
    fn sampled_bounds_never_replace_exact_segment_bounds() {
        let indices = (0..(PARTS * 12) as u32).collect::<Vec<_>>();
        let position = |i: u32| {
            Some([
                (i % 3) as f32,
                if i % 12 == 4 { 99. } else { (i % 2) as f32 },
                (i / 12) as f32,
            ])
        };
        let preview = measure_segments(&indices, 0, position, true).unwrap().0;
        let exact = measure_segments(&indices, 0, position, false).unwrap().0;
        assert_eq!(f32::from_bits(preview[0][5]), 0.5);
        assert_eq!(f32::from_bits(exact[0][5]), 49.5);
        assert!(
            measure_segments(&indices, 0, |i| Some([i as f32, (i % 7) as f32, 0.]), true).is_none()
        );
    }

    #[test]
    fn depth_ranges_cover_all_indices_once_without_cutting_triangles() {
        for n in [32, 33, 61, 55301, 65536] {
            let mut next = 0;
            for i in 0..PARTS {
                let r = cluster_range(n, i);
                assert_eq!(r.start, next);
                assert!(!r.is_empty() && r.len().is_multiple_of(3));
                next = r.end;
            }
            assert_eq!(next, n * 3);
        }
    }
}
