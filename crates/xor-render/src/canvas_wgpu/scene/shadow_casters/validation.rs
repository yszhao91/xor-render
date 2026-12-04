//! 分页alias只共享同一个canonical source；禁止任意重叠或越页地址。
use super::{
    super::mesh::{SceneMesh, paging},
    layout::invalid,
};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn catalog(mesh: &SceneMesh) -> Result<Vec<[u32; 8]>, CanvasRenderError> {
    if mesh.base_fragments.len() != mesh.batches.len()
        || mesh.geometry_pages.len() != mesh.page_extents.len()
    {
        return Err(invalid());
    }
    for (page, extent) in mesh.geometry_pages.iter().zip(&mesh.page_extents) {
        if page.vertices.len() != extent.vertices as usize
            || page.indices.len() != extent.indices as usize
        {
            return Err(invalid());
        }
    }
    let mut source_end = 0;
    let mut bin_end = 0;
    let mut rows = Vec::with_capacity(mesh.base_bins.len());
    for (owner, batch) in mesh.batches.iter().enumerate() {
        let fragments = &mesh.base_fragments[owner];
        if fragments.start != bin_end
            || fragments.start >= fragments.end
            || fragments.end as usize > mesh.base_bins.len()
            || batch.instances.start < source_end
            || batch.instances.start > batch.instances.end
            || batch.instances.end as usize > mesh.instances.len()
        {
            return Err(invalid());
        }
        for bin in &mesh.base_bins[fragments.start as usize..fragments.end as usize] {
            if bin.base_batch as usize != owner {
                return Err(invalid());
            }
            paging::validate_address(&bin.geometry, &mesh.page_extents)?;
            // E48每个片段同source范围；scan一次、Scatter一次，Args逐物理片段fanout。
            let eligible = batch.casts_shadow
                && batch.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend;
            rows.push([
                batch.instances.start,
                batch.instances.end,
                bin.geometry.triangles.start,
                bin.geometry.triangles.end - bin.geometry.triangles.start,
                0,
                0,
                u32::from(eligible),
                0,
            ]);
        }
        source_end = batch.instances.end;
        bin_end = fragments.end;
    }
    if bin_end as usize != mesh.base_bins.len() {
        return Err(invalid());
    }
    Ok(rows)
}
