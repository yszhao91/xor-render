//! 整批准入后创建/upload/交换；新页Copy不改写仍被旧命令使用的页。
use super::{
    create::create_page,
    types::{AdmittedGeometryPagesPlan, GeometryPageUploadStats, GeometryPages, PlannedPage},
};
use crate::canvas_wgpu::{scene::mesh::GeometryCpuPage, uploads::FrameUploads};

impl GeometryPages {
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        next_cpu: &[GeometryCpuPage],
        plan: AdmittedGeometryPagesPlan,
    ) -> GeometryPageUploadStats {
        let AdmittedGeometryPagesPlan {
            budget,
            pages,
            capacities,
            recovery_seeds,
            empty,
            ..
        } = plan;
        assert!(
            recovery_seeds.is_none(),
            "恢复基线须在业务commit前消费获准seed"
        );
        assert_eq!(empty, next_cpu.is_empty());
        let mut result = GeometryPageUploadStats::default();
        let mut next = Vec::with_capacity(pages.len().max(1));
        for (slot, entry) in pages.into_iter().enumerate() {
            match entry {
                PlannedPage::Reuse(page) => next.push(page),
                PlannedPage::Create {
                    capacity,
                    used,
                    leases,
                    dynamic,
                } => {
                    let page = create_page(device, capacity, used, leases, dynamic);
                    if let Some(cpu) = next_cpu.get(slot) {
                        let payloads = [
                            bytemuck::cast_slice::<_, u8>(&cpu.vertices),
                            bytemuck::cast_slice::<_, u8>(&cpu.indices),
                        ];
                        for (index, bytes) in payloads.into_iter().enumerate() {
                            assert_eq!(bytes.len() as u64, used[index]);
                            if bytes.is_empty() {
                                continue;
                            }
                            let buffer = if index == 0 {
                                &page.vertices
                            } else {
                                &page.indices
                            };
                            uploads.retain_resource(page.leases[index].clone());
                            uploads.write(encoder, buffer, 0, bytes);
                        }
                        result.vertex_bytes += used[0];
                        result.index_bytes += used[1];
                    } else {
                        assert!(empty && used == [0, 0], "只有empty实际seed可无CPU payload");
                    }
                    result.reallocations += 2;
                    next.push(page);
                }
            }
        }
        if next.is_empty() {
            // Authoritative empty恢复沿用刚创建的同批seed，无late reserve/第三份种子。
            assert!(empty && self.pages.len() == 1 && self.pages[0].used == [0, 0]);
            next.push(self.pages[0].clone());
        }
        *self = Self::from_pages(budget, next, Some(capacities));
        result
    }
}
