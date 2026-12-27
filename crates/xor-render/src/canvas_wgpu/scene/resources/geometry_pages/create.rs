//! 工厂唯一配对实际Buffer与获准lease，恢复保持同一个account。
use super::types::{
    AdmittedGeometryPagesPlan, GeometryPageCapacity, GeometryPages, GpuGeometryPage,
};
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
use std::sync::Arc;

impl GeometryPages {
    /// 旧不可失败构造保持真实8B初值；低于8B的quota在首次reserve(0)仍拒绝。
    pub(in crate::canvas_wgpu::scene) fn initial(device: &wgpu::Device, limit: u64) -> Self {
        let (budget, leases) = ResourceBudget::with_initial_parts(limit, [4, 4]);
        Self::from_pages(
            budget,
            vec![create_page(device, seed_capacity(), [0, 0], leases, false)],
            None,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn vertex_usage() -> wgpu::BufferUsages {
        usage(wgpu::BufferUsages::VERTEX)
    }
    pub(in crate::canvas_wgpu::scene) fn index_usage() -> wgpu::BufferUsages {
        usage(wgpu::BufferUsages::INDEX | wgpu::BufferUsages::VERTEX)
    }

    pub(super) fn from_pages(
        budget: ResourceBudget,
        pages: Vec<Arc<GpuGeometryPage>>,
        layout: Option<Arc<[GeometryPageCapacity]>>,
    ) -> Self {
        let mut capacities = Vec::with_capacity(pages.len());
        let mut capacity_sum = [0_u64; 2];
        let mut used_sum = [0_u64; 2];
        for page in &pages {
            let bytes = [page.vertices.size(), page.indices.size()];
            assert_eq!(page.leases.each_ref().map(ResourceLease::bytes), bytes);
            capacities.push(GeometryPageCapacity {
                vertices: bytes[0],
                indices: bytes[1],
            });
            for index in 0..2 {
                capacity_sum[index] = capacity_sum[index]
                    .checked_add(bytes[index])
                    .expect("已准入页容量");
                used_sum[index] = used_sum[index]
                    .checked_add(page.used[index])
                    .expect("已准入页payload");
            }
        }
        let capacities = if let Some(layout) = layout {
            assert_eq!(
                &layout[..],
                capacities.as_slice(),
                "未来描述必须对应actual Buffer.size"
            );
            layout
        } else {
            Arc::from(capacities)
        };
        Self {
            budget,
            pages,
            capacities,
            capacity_sum,
            used_sum,
            skinning: None,
        }
    }
}

impl AdmittedGeometryPagesPlan {
    /// 恢复基线只能消费一次；它和本计划的新页使用同一个既有account。
    pub(in crate::canvas_wgpu::scene) fn create_recovery_pages(
        &mut self,
        device: &wgpu::Device,
    ) -> GeometryPages {
        let leases = self
            .recovery_seeds
            .take()
            .expect("同次获准恢复seed只能消费一次");
        GeometryPages::from_pages(
            self.budget.clone(),
            vec![create_page(device, seed_capacity(), [0, 0], leases, false)],
            None,
        )
    }
}

pub(super) fn create_page(
    device: &wgpu::Device,
    capacity: GeometryPageCapacity,
    used: [u64; 2],
    leases: [ResourceLease; 2],
    dynamic: bool,
) -> Arc<GpuGeometryPage> {
    assert_eq!(
        leases.each_ref().map(ResourceLease::bytes),
        [capacity.vertices, capacity.indices]
    );
    let buffer = |label, size, usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    Arc::new(GpuGeometryPage {
        vertices: buffer(
            "Xor admitted geometry page vertices",
            capacity.vertices,
            GeometryPages::vertex_usage()
                | if dynamic {
                    wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC
                } else {
                    wgpu::BufferUsages::empty()
                },
        ),
        indices: buffer(
            "Xor admitted geometry page indices",
            capacity.indices,
            GeometryPages::index_usage(),
        ),
        leases,
        used,
        dynamic,
    })
}

fn seed_capacity() -> GeometryPageCapacity {
    GeometryPageCapacity {
        vertices: 4,
        indices: 4,
    }
}
fn usage(kind: wgpu::BufferUsages) -> wgpu::BufferUsages {
    kind | wgpu::BufferUsages::COPY_DST
        | if cfg!(test) {
            wgpu::BufferUsages::COPY_SRC
        } else {
            wgpu::BufferUsages::empty()
        }
}
