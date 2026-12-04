//! 绑定当前真正GPU Scene表；不从CPU选择结果伪造GPU选层。
use super::{LodPipelines, LodVisibility, abi::PARAM_BYTES};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;

#[cfg(test)]
mod budget_gpu_tests;
mod cache;
#[cfg(test)]
mod gpu_tests;
pub(super) use cache::LodBindingCache;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct LodInputBuffers<'a> {
    pub(in crate::canvas_wgpu::scene) models: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) references: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) metadata: &'a wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) bounds: &'a wgpu::Buffer,
    /// 与models/reference/metadata/bounds四个真实分配逐项配对。
    pub(in crate::canvas_wgpu::scene) leases: [&'a ResourceLease; 4],
}

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct LodFrameBindings {
    pub(super) select: wgpu::BindGroup,
    pub(super) count: wgpu::BindGroup,
    /// 冷绑定才物化14份别名；稳定帧只clone一个Arc，不创建逐帧Vec。
    pub(super) resources: Arc<[ResourceLease]>,
}

impl LodFrameBindings {
    /// 同一实际Context内的专项比较；观察副本始终携带14份原allocation票据。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_same_groups(&self, other: &Self) -> bool {
        self.select == other.select && self.count == other.count
    }
    /// 仅实际Compute阶段保留纯Read寿命；Copy/replay由参数写入另行捕获。
    pub(in crate::canvas_wgpu::scene) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for lease in self.resources.iter() {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}

impl LodVisibility {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_frame_bindings(&self) -> Option<LodFrameBindings> {
        self.binding_cache
            .as_ref()
            .map(|cache| cache.bindings.clone())
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn bind_inputs(
        &mut self,
        pipelines: &LodPipelines,
        input: LodInputBuffers<'_>,
    ) -> LodFrameBindings {
        self.bind_inputs_with_hlod(pipelines, input, None)
    }
    pub(in crate::canvas_wgpu::scene) fn bind_inputs_with_hlod(
        &mut self,
        pipelines: &LodPipelines,
        input: LodInputBuffers<'_>,
        hlod: Option<&crate::canvas_wgpu::scene::hlod::owner::HlodCatalogOwner>,
    ) -> LodFrameBindings {
        let hlod = hlod.filter(|h| h.matches(&self.leases[2]));
        // 必须在缓存命中/替换之前验证；相同raw Buffer不能给不一致的PSO地址合同复用。
        assert_eq!(
            pipelines.index_mode, self.layout.index_mode,
            "LOD目录和PSO地址模式必须一致"
        );
        if let Some(cache) = &self.binding_cache {
            if cache.matches(pipelines, input, self, hlod) {
                // 仅克隆wgpu强句柄，不创建GPU绑定，也不分配逐帧资源表。
                return cache.bindings.clone();
            }
        }
        // 绑定必须使用本代PSO的实际owned device，不能传入另一个裸Device配旧PSO。
        let device = pipelines.device_owner.as_ref();
        let select = group(
            device,
            &pipelines.select_layout,
            &[
                input.models,
                input.references,
                input.metadata,
                &self.sources,
                &self.errors,
                &self.selected,
                &self.history,
            ],
            &self.params,
            None,
        );
        let count = group(
            device,
            &pipelines.count_layout,
            &[
                input.bounds,
                input.references,
                input.metadata,
                hlod.map_or(&self.catalog, |h| &h.buffer),
                &self.visible,
                &self.args,
                &self.scratch,
                &self.selected,
            ],
            &self.params,
            Some(&self.selectors),
        );
        let resources = input
            .leases
            .into_iter()
            .chain([0, 1, 3, 10, 2, 4, 5, 9, 7, 8].map(|index| {
                if index == 2 {
                    hlod.map_or(&self.leases[index], |h| &h.lease)
                } else {
                    &self.leases[index]
                }
            }))
            .cloned()
            .collect::<Arc<[ResourceLease]>>();
        let bindings = LodFrameBindings {
            select,
            count,
            resources,
        };
        // 此入口仅在全帧准入成功且实际编码LOD时调用。旧命令持有自己的资源强引用。
        self.binding_cache = Some(LodBindingCache::new(
            pipelines,
            input,
            self,
            bindings.clone(),
            hlod,
        ));
        bindings
    }
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: &[&wgpu::Buffer],
    params: &wgpu::Buffer,
    selector: Option<&wgpu::Buffer>,
) -> wgpu::BindGroup {
    let mut entries = buffers
        .iter()
        .enumerate()
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: binding as u32,
            resource: buffer.as_entire_binding(),
        })
        .collect::<Vec<_>>();
    entries.push(wgpu::BindGroupEntry {
        binding: buffers.len() as u32,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: params,
            offset: 0,
            size: std::num::NonZeroU64::new(PARAM_BYTES),
        }),
    });
    if let Some(selector) = selector {
        entries.push(wgpu::BindGroupEntry {
            binding: buffers.len() as u32 + 1,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: selector,
                offset: 0,
                size: std::num::NonZeroU64::new(16),
            }),
        });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor frame LOD source/candidate binding"),
        layout,
        entries: &entries,
    })
}
