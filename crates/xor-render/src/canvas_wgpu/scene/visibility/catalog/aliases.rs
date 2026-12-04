//! 只接受同canonical owner的相邻片段；不通过放宽任意范围重叠实现alias。
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::mesh::{SceneMesh, paging},
};

pub(super) fn validate(mesh: &SceneMesh, candidates: u32) -> Result<(), CanvasRenderError> {
    if mesh.base_fragments.len() != mesh.batches.len()
        || mesh.page_extents.len() != mesh.geometry_pages.len()
    {
        return Err(invalid());
    }
    for (extent, page) in mesh.page_extents.iter().zip(&mesh.geometry_pages) {
        if extent.vertices as usize != page.vertices.len()
            || extent.indices as usize != page.indices.len()
        {
            return Err(invalid());
        }
    }
    let mut source_end = 0;
    let mut bin_end = 0;
    for (owner, batch) in mesh.batches.iter().enumerate() {
        let fragments = &mesh.base_fragments[owner];
        if batch.instances.start < source_end
            || batch.instances.start > batch.instances.end
            || batch.instances.end > candidates
            || batch.indices.start > batch.indices.end
            || batch.edge_indices.start > batch.edge_indices.end
            || fragments.start != bin_end
            || fragments.start >= fragments.end
            || fragments.end as usize > mesh.base_bins.len()
        {
            return Err(invalid());
        }
        for bin in &mesh.base_bins[fragments.start as usize..fragments.end as usize] {
            if bin.base_batch as usize != owner {
                return Err(invalid());
            }
            paging::validate_address(&bin.geometry, &mesh.page_extents)?;
        }
        // source只从canonical batch取；所有物理行隐式共享同一完整区间。
        source_end = batch.instances.end;
        bin_end = fragments.end;
    }
    if bin_end as usize != mesh.base_bins.len() {
        return Err(invalid());
    }
    Ok(())
}

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_visibility_catalog".into(),
        reason: "可见性canonical批次/相邻物理片段范围无效或重叠",
    }
}
