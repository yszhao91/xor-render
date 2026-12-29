//! 只重用现有页内的顶点槽。按通道区分基色读取和刚性风动的 UV1 依赖。
//! 原始 VB、边、逻辑拓扑、实例、LOD 与三角形顺序保持不变。
use super::super::super::{SceneBatch, SceneVertex};
use super::super::GeometryCpuPage;
use super::*;

mod depth;
pub(super) type Cache = HashMap<GeometryKey, Entry>;
pub(super) struct Entry {
    contours: bool,
    reuse: bool,
    main: bool,
    depth: bool,
    addresses: Vec<GeometryDrawAddress>,
}

impl Entry {
    fn observe(&mut self, batch: &SceneBatch) {
        // 主图始终使用基色。只有不透明、无概率覆盖的表面与阴影才允许忽略它。
        let surface = &batch.material.surface;
        let skip_base = surface.alpha_mode == crate::production::RenderAlphaMode::Opaque
            && surface.mask_coverage != xor_asset::MaterialMaskCoverage::AreaHash;
        self.depth &= batch.opaque_wind_depth();
        self.main &= batch.material_key.wind_uses_primary_uv_only(false);
        self.reuse &= batch.wind_recipe.is_some()
            && !batch.primitive.is_authored_line()
            && batch.material_key.wind_uses_primary_uv_only(skip_base);
    }
}

pub(super) fn visit_geometry(
    packer: &mut GeometryPacker<'_>,
    cache: &mut Cache,
    triangles: &Range<u32>,
    edges: &Range<u32>,
    batch: &SceneBatch,
    shared: Option<(GeometryDrawAddress, i32)>,
    mut emit: impl FnMut(GeometryDrawAddress, i32),
) -> Result<(), CanvasRenderError> {
    let contours = batch.primitive.contour_mask().is_some();
    if let Some((address, base)) = shared {
        if contours {
            return Err(super::super::layout::invalid("共享地形页不支持作者面轮廓"));
        }
        emit(address, base);
        return Ok(());
    }
    let key = (triangles.start, triangles.end, edges.start, edges.end);
    let entry = match cache.entry(key) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => entry.insert(Entry {
            contours,
            reuse: !contours,
            main: true,
            depth: !contours,
            addresses: packer.geometry_with_contours(
                triangles.clone(),
                edges.clone(),
                contours,
                batch.opaque_wind_depth(),
            )?,
        }),
    };
    if entry.contours != contours {
        return Err(super::super::layout::invalid("同几何来源的轮廓资格冲突"));
    }
    entry.observe(batch);
    for address in &entry.addresses {
        emit(address.clone(), 0);
    }
    Ok(())
}

/// 必须等所有基础批和 LOD 都登记以后才可改写。共享范围任一消费者否决即保留整段。
pub(super) fn reuse_vertices(
    cache: Cache,
    pages: &mut [GeometryCpuPage],
    page_bytes: u64,
    limit: u64,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<(), CanvasRenderError> {
    // 先处理能在所有通道复用的几何。其次仅标记需要独立表面索引的页。
    for entry in cache.values().filter(|e| e.reuse) {
        for address in &entry.addresses {
            let page = &mut pages[address.page.0 as usize];
            if page.source_vertices.is_some() || address.triangles.is_empty() {
                continue;
            }
            if entry.main {
                remap(page, address, 0, cancel)?;
            } else {
                page.surface_offset = u32::MAX;
            }
        }
    }
    let mut remaining = limit;
    for page in pages.iter() {
        remaining = remaining
            .saturating_sub(page.vertices.capacity() as u64 * size_of::<SceneVertex>() as u64)
            .saturating_sub(page.indices.capacity() as u64 * 4);
    }
    // 物理页号决定分配顺序，不受 HashMap 遍历顺序影响。整页复制使原有间接命令保持不变。
    for page in pages.iter_mut().filter(|p| p.surface_offset == u32::MAX) {
        crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
        page.surface_offset = 0;
        let n = page.indices.len();
        let added = n as u64 * 4;
        if added > remaining
            || added * 2 > page_bytes
            || n > u32::MAX as usize / 2
            || page.indices.try_reserve_exact(n).is_err()
        {
            continue;
        }
        remaining -= added;
        page.surface_offset = n as u32;
        page.indices.extend_from_within(..);
    }
    for entry in cache.values().filter(|e| e.reuse && !e.main) {
        for address in &entry.addresses {
            let page = &mut pages[address.page.0 as usize];
            if page.surface_offset != 0 {
                remap(page, address, page.surface_offset as usize, cancel)?;
            }
        }
    }
    depth::build(cache, pages, page_bytes, limit, cancel)
}

fn remap(
    page: &mut GeometryCpuPage,
    address: &GeometryDrawAddress,
    first: usize,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<(), CanvasRenderError> {
    let range = &address.triangles;
    let indices = &mut page.indices[first + range.start as usize..first + range.end as usize];
    for block in indices.chunks_mut(4095) {
        crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
        reuse_block(&page.vertices, block);
    }
    Ok(())
}

// 1 KiB 栈表只给出候选。冲突至多漏掉一次复用，永远不能绕过全部可见属性的逐位比较。
// 比较切线及手性，保留法线硬边、负零和 UV0 接缝。表内不跨范围、不跨物理页。
fn reuse_block(vertices: &[SceneVertex], indices: &mut [u32]) {
    let mut slots = [u32::MAX; 256];
    for index in indices {
        let v = &vertices[*index as usize];
        let [x, y, z] = v.position.map(f32::to_bits);
        let key = (x ^ y.rotate_left(11) ^ z.rotate_left(22)).wrapping_mul(0x9e3779b9);
        let slot = &mut slots[(key >> 24) as usize];
        if *slot != u32::MAX {
            let mut old = vertices[*slot as usize];
            old.uv1 = v.uv1;
            if bytemuck::bytes_of(&old) == bytemuck::bytes_of(v) {
                *index = *slot;
                continue;
            }
        }
        *slot = *index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    #[test]
    fn wind_reuses_only_exact_shader_inputs() {
        let mut vertices = [SceneVertex::zeroed(); 8];
        vertices[1].uv1 = [0.5, 1.0];
        vertices[2].uv[0] = 0.5;
        vertices[3].normal[0] = 1.0;
        vertices[4].tangent[3] = -1.0;
        vertices[5].color[3] = 0.1;
        vertices[6].uv[0] = -0.0;
        vertices[7].position[0] = 0.125;
        let mut indices = [0, 1, 2, 3, 4, 5, 6, 7, 7];
        reuse_block(&vertices, &mut indices);
        assert_eq!(indices, [0, 0, 2, 3, 4, 5, 6, 7, 7]);
    }
}
