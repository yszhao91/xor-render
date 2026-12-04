//! 上传逐视口视锥，独立 Compute Pass 完成后，FrameGraph 才允许主图消费输出。
use super::GpuVisibility;
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::{
    canvas::{RenderCanvasProfile, RenderCanvasRequest},
    production::RenderWorkStats,
};

impl GpuVisibility {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_outputs(
        &self,
    ) -> (&wgpu::Buffer, &wgpu::Buffer, u32, u32) {
        let scene = self.scene.as_ref().unwrap();
        (&scene.args, &scene.visible, scene.bins, scene.candidates)
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_spatial_stats(
        &self,
        view: u32,
    ) -> (&wgpu::Buffer, u64, u64) {
        let scene = self.scene.as_ref().unwrap();
        let (offset, bytes) = scene.hierarchy.as_ref().unwrap().test_stats(view);
        (&scene.scratch, offset, bytes)
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_spatial_root_links(
        &self,
    ) -> (&wgpu::Buffer, u64, u32) {
        self.scene
            .as_ref()
            .unwrap()
            .hierarchy
            .as_ref()
            .unwrap()
            .test_root_links()
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        instances: &super::super::instance_buffers::InstanceBuffers,
        requests: &[RenderCanvasRequest],
        timer: Option<&mut super::super::gpu_timing::GpuFrameTimer>,
    ) -> RenderWorkStats {
        self.encode_with_occlusion(
            device, encoder, uploads, instances, requests, timer, None, None,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "原可见性输入和可选同ownerHZB域分别借用"
    )]
    pub(in crate::canvas_wgpu::scene) fn encode_with_occlusion(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        instances: &super::super::instance_buffers::InstanceBuffers,
        requests: &[RenderCanvasRequest],
        mut timer: Option<&mut super::super::gpu_timing::GpuFrameTimer>,
        occlusion: Option<&super::super::occlusion_consumer::OcclusionConsumerState>,
        hlod: Option<&super::super::hlod::owner::HlodCatalogOwner>,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let Some(scene) = &self.scene else {
            return work;
        };
        assert_eq!(
            scene.index_mode, self.index_mode,
            "可见目录和PSO地址模式必须一致"
        );
        if scene.bins == 0
            || scene.candidates == 0
            || !requests
                .iter()
                .any(|request| request.profile != RenderCanvasProfile::Cad)
        {
            return work;
        }
        // 只有实际dispatch才保留Compute依赖；BG缓存不存在额外owner。
        uploads.retain_frame_resource(self.params_lease.clone());
        scene.leases.retain_compute(uploads);
        if let Some(tree) = &scene.hierarchy {
            uploads.retain_frame_resource(tree.lease.clone());
        }
        let tables = instances
            .storage_buffers()
            .expect("可见性要求对象 Storage 表");
        // 实际可见性Shader读取边界、引用和元数据；旧命令必须保留对应分配。
        let leases = instances.storage_leases().expect("Storage表容量凭证");
        uploads.retain_frame_resource(leases[2].clone());
        uploads.retain_frame_resource(leases[3].clone());
        uploads.retain_frame_resource(instances.bounds_lease().expect("边界容量凭证").clone());
        let hlod = hlod.filter(|h| h.matches(&scene.leases.catalog));
        if let Some(h) = hlod {
            uploads.retain_frame_resource(h.lease.clone());
        }
        let buffers = [
            instances.bounds_buffer().expect("GPU 世界边界表"),
            tables[2],
            tables[3],
            hlod.map_or(&scene.catalog, |h| &h.buffer),
            &scene.visible,
            &scene.args,
            &scene.scratch,
        ];
        let mut entries = buffers
            .iter()
            .enumerate()
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: buffer.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        entries.push(wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.params,
                offset: 0,
                size: std::num::NonZeroU64::new(176),
            }),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &scene.scan_stages,
                offset: 0,
                size: std::num::NonZeroU64::new(16),
            }),
        });
        if let Some(hierarchy) = &scene.hierarchy {
            entries.push(wgpu::BindGroupEntry {
                binding: 9,
                resource: self
                    .spatial_frame
                    .as_ref()
                    .filter(|f| f.source.same_allocation(&hierarchy.lease))
                    .map_or(hierarchy.buffer(), |f| &f.buffer)
                    .as_entire_binding(),
            });
        }
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor current frame visibility input/output bindings"),
            layout: if scene.hierarchy.is_some() {
                &self
                    .hierarchy_compute
                    .as_ref()
                    .expect("空间设备管线")
                    .layout
            } else {
                &self.compute.layout
            },
            entries: &entries,
        });
        if let Some(frame) = self.spatial_frame.as_ref().filter(|f| {
            scene
                .hierarchy
                .as_ref()
                .is_some_and(|h| f.source.same_allocation(&h.lease))
        }) {
            work.buffer_copy_bytes +=
                frame.copy(encoder, uploads, scene.hierarchy.as_ref().unwrap());
            work.buffer_copy_commands += 2;
        }
        let limit = device.limits().max_compute_workgroups_per_dimension;
        for (view, request) in requests.iter().enumerate() {
            if request.profile == RenderCanvasProfile::Cad {
                continue;
            }
            let query = occlusion
                .and_then(|state| state.binding(view as u32).zip(state.program.as_deref()));
            if let Some((binding, _)) = query {
                binding.retain(uploads);
                occlusion.unwrap().mark_encoded(view as u32);
            }
            work += self.encode_phases(
                encoder,
                &bindings,
                scene,
                view as u32,
                limit,
                &mut timer,
                query,
            );
        }
        work
    }
}

pub(in crate::canvas_wgpu::scene) fn dispatch(items: u32, limit: u32) -> (u32, u32) {
    let groups = items.div_ceil(64);
    let x = groups.min(limit).max(1);
    (x, groups.div_ceil(x).max(1))
}
