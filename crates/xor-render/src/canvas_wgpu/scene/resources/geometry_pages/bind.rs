//! 每次真实光栅绑定只保留所读页；无绘制帧不会延长全页纯Read寿命。
use super::types::{GeometryPageCapacity, GeometryPages};
#[cfg(test)]
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget, scene::mesh::GeometryPageSlot, uploads::FrameUploads,
};
use std::sync::Arc;

impl GeometryPages {
    pub(in crate::canvas_wgpu::scene) fn bind(
        &self,
        slot: GeometryPageSlot,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) {
        self.bind_from(slot, 0, 0, pass, uploads);
    }

    /// 顶点起点为字节，索引起点为 u32 元素。全部地址范围在同一页、同一次准入、上传和原子发布内。
    pub(in crate::canvas_wgpu::scene) fn bind_from(
        &self,
        slot: GeometryPageSlot,
        first: u32,
        vertex_offset: u64,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) {
        let page = &self.pages[slot.0 as usize];
        for lease in &page.leases {
            uploads.retain_frame_resource(lease.clone());
        }
        let skin = self
            .skinning
            .as_ref()
            .and_then(|s| s.pages.get(slot.0 as usize))
            .and_then(Option::as_ref);
        let vertices = if let Some(skin) = skin {
            uploads.retain_frame_resource(skin.vertices.lease.clone());
            &skin.vertices.buffer
        } else {
            &page.vertices
        };
        let start = u64::from(first) * 4;
        let indices = if vertex_offset != 0 {
            // 同一不可变缓冲的两段只读视图。切换回遮罩时恢复原 VB 和索引地址。
            debug_assert!(skin.is_none() && start < vertex_offset);
            pass.set_vertex_buffer(0, page.indices.slice(vertex_offset..));
            page.indices.slice(start..vertex_offset)
        } else {
            pass.set_vertex_buffer(0, vertices.slice(..));
            page.indices.slice(start..)
        };
        pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
    }

    pub(in crate::canvas_wgpu::scene) fn capacities(&self) -> &[GeometryPageCapacity] {
        &self.capacities
    }
    pub(in crate::canvas_wgpu::scene) fn layout(&self) -> &Arc<[GeometryPageCapacity]> {
        &self.capacities
    }
    pub(in crate::canvas_wgpu::scene) fn budget(&self) -> &ResourceBudget {
        &self.budget
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_leases(&self) -> Vec<[ResourceLease; 2]> {
        self.pages.iter().map(|page| page.leases.clone()).collect()
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_pages(
        &self,
    ) -> Vec<[(wgpu::Buffer, ResourceLease); 2]> {
        self.pages
            .iter()
            .map(|page| {
                [
                    (page.vertices.clone(), page.leases[0].clone()),
                    (page.indices.clone(), page.leases[1].clone()),
                ]
            })
            .collect()
    }
}
