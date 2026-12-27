//! 冷装配期的投影索引。所有共用同一物理区间的基础批和 LOD 都必须通过资格检查。
//! 保留主图的完整材质缝、轮廓、三角形序、顶点 ABI 与间接命令的 first_index。
use super::{Cache, CanvasRenderError, GeometryCpuPage, SceneBatch, SceneVertex};
use crate::canvas_wgpu::scene::cpu_preparation::checkpoint;
use std::sync::atomic::AtomicBool;

impl SceneBatch {
    /// 内建刚性风动位置只依赖模型空间位置（m）、原实例和本帧配方。
    /// 自定义程序、概率覆盖和透明裁剪可能依赖任意角属性，不能走纯位置入口。
    pub(in crate::canvas_wgpu::scene) fn opaque_wind_depth(&self) -> bool {
        self.wind_recipe.is_some()
            && !self.primitive.is_authored_line()
            && self.material.surface.alpha_mode == crate::production::RenderAlphaMode::Opaque
            && self.material.surface.mask_coverage != xor_asset::MaterialMaskCoverage::AreaHash
            && self.material_key.program_digest().is_none()
            && self.material_key.control_key().is_none()
            && !self.material_key.glass()
    }
}

pub(super) fn build(
    cache: Cache,
    pages: &mut [GeometryCpuPage],
    page_bytes: u64,
    limit: u64,
    cancel: Option<&AtomicBool>,
) -> Result<(), CanvasRenderError> {
    // 标记页只用来决定分配顺序。最终无论成功或回退均不暴露哨兵给 GPU。
    for entry in cache.values().filter(|e| e.depth) {
        for a in &entry.addresses {
            let p = &mut pages[a.page.0 as usize];
            if p.source_vertices.is_none() && !a.triangles.is_empty() {
                p.depth_offset = u32::MAX;
            }
        }
    }
    let mut free = limit.saturating_sub(size_of_val(pages) as u64);
    for p in pages.iter() {
        free = free
            .saturating_sub(p.vertices.capacity() as u64 * size_of::<SceneVertex>() as u64)
            .saturating_sub(p.indices.capacity() as u64 * 4);
    }
    for p in pages.iter_mut().filter(|p| p.depth_offset == u32::MAX) {
        checkpoint(cancel)?;
        p.depth_offset = 0;
        let first = p.indices.len();
        let count = if p.surface_offset == 0 {
            first
        } else {
            p.surface_offset as usize
        };
        let total = first as u64 + count as u64;
        if total > page_bytes / 4
            || total > u64::from(u32::MAX)
            || count as u64 * 4 > free
            || p.indices.try_reserve_exact(count).is_err()
        {
            continue;
        }
        free -= count as u64 * 4;
        p.depth_offset = first as u32;
        // 混合页中未获资格的其它物体仍依照原始角寻址，包括遮罩和边索引。
        p.indices.extend_from_within(..count);
    }
    for entry in cache.into_values().filter(|e| e.depth) {
        for a in entry.addresses {
            let p = &mut pages[a.page.0 as usize];
            let first = p.depth_offset as usize;
            if first == 0 {
                continue;
            }
            let r = a.triangles;
            let slice = &mut p.indices[first + r.start as usize..first + r.end as usize];
            for block in slice.chunks_mut(4095) {
                checkpoint(cancel)?;
                reuse_positions(&p.vertices, block);
            }
        }
    }
    // 先保证所有页的精确索引，再按物理页顺序尝试紧凑数据。设备端另行核算实际容量。
    if std::env::var("XOR_RENDER_SPLIT_LIGHT").as_deref() == Ok("packed") {
        pack_positions(pages, page_bytes, free, cancel)?;
    }
    Ok(())
}

fn pack_positions(
    pages: &mut [GeometryCpuPage],
    page_bytes: u64,
    mut free: u64,
    cancel: Option<&AtomicBool>,
) -> Result<(), CanvasRenderError> {
    for p in pages
        .iter_mut()
        .filter(|p| p.depth_offset != 0 && p.source_vertices.is_none())
    {
        let bytes = p.vertices.len() as u64 * size_of::<[f32; 3]>() as u64;
        // 主 VB 可能正好占满页。使用同页 IB 的独立尾段，不改变任何原始绘制地址。
        let original = size_of_val(p.indices.as_slice()) as u64;
        if bytes > free
            || original + bytes > page_bytes
            || p.positions.try_reserve_exact(p.vertices.len()).is_err()
        {
            continue;
        }
        free -= bytes;
        for chunk in p.vertices.chunks(4096) {
            checkpoint(cancel)?;
            p.positions.extend(chunk.iter().map(|v| v.position));
        }
    }
    Ok(())
}

// 两路组相联保留邻近三角形的复用机会。比较原 f32 位模式，哈希冲突只影响命中率。
fn reuse_positions(vertices: &[SceneVertex], indices: &mut [u32]) {
    let mut slots = [[u32::MAX; 2]; 256];
    for index in indices {
        let bits = vertices[*index as usize].position.map(f32::to_bits);
        let [x, y, z] = bits;
        let key = (x ^ y.rotate_left(11) ^ z.rotate_left(22)).wrapping_mul(0x9e3779b9);
        let pair = &mut slots[(key >> 24) as usize];
        if let Some(hit) = pair
            .iter()
            .copied()
            .find(|&i| i != u32::MAX && vertices[i as usize].position.map(f32::to_bits) == bits)
        {
            *index = hit;
        } else {
            *pair = [*index, pair[0]];
        }
    }
}

#[cfg(test)]
#[test]
fn position_tail_is_exact_cancellable_and_optional() {
    use bytemuck::Zeroable;
    let mut page = GeometryCpuPage {
        vertices: vec![SceneVertex::zeroed(); 3],
        indices: vec![0, 1, 2, 0, 1, 2],
        source_vertices: None,
        positions: vec![],
        depth_offset: 3,
        surface_offset: 0,
    };
    page.vertices[0].position = [0.25, -0., 0.75];
    let span = size_of_val(page.indices.as_slice()) as u64 + 36;
    let pages = std::slice::from_mut(&mut page);
    pack_positions(pages, span - 1, 36, None).unwrap();
    pack_positions(pages, span, 35, None).unwrap();
    assert!(pages[0].positions.is_empty());
    let cancel = AtomicBool::new(true);
    assert!(pack_positions(pages, span, 36, Some(&cancel)).is_err());
    pack_positions(pages, span, 36, None).unwrap();
    assert_eq!(pages[0].positions.len(), 3);
    assert_eq!(
        pages[0].positions[0].map(f32::to_bits),
        [0.25f32, -0., 0.75].map(f32::to_bits)
    );
}
