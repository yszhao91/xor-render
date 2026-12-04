//! 单目录缓存先检查PSO实际设备owner，再在其合法资源域内比较wgpu句柄。
use super::{LodFrameBindings, LodInputBuffers, LodPipelines, LodVisibility};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene::visibility::lod) struct LodBindingCache {
    device_owner: Arc<wgpu::Device>,
    layouts: [wgpu::BindGroupLayout; 2],
    pipelines: [wgpu::ComputePipeline; 5],
    buffers: [wgpu::Buffer; 14],
    pub(super) bindings: LodFrameBindings,
}

impl LodBindingCache {
    pub(super) fn new(
        pipelines: &LodPipelines,
        input: LodInputBuffers<'_>,
        lod: &LodVisibility,
        bindings: LodFrameBindings,
        hlod: Option<&crate::canvas_wgpu::scene::hlod::owner::HlodCatalogOwner>,
    ) -> Self {
        debug_assert!(
            buffer_handles(input, lod, hlod)
                .into_iter()
                .zip(bindings.resources.iter())
                .all(|(buffer, lease)| buffer.size() == lease.bytes())
        );
        Self {
            device_owner: pipelines.device_owner.clone(),
            layouts: [
                pipelines.select_layout.clone(),
                pipelines.count_layout.clone(),
            ],
            pipelines: pipeline_handles(pipelines).map(Clone::clone),
            buffers: buffer_handles(input, lod, hlod).map(Clone::clone),
            bindings,
        }
    }

    pub(super) fn matches(
        &self,
        pipelines: &LodPipelines,
        input: LodInputBuffers<'_>,
        lod: &LodVisibility,
        hlod: Option<&crate::canvas_wgpu::scene::hlod::owner::HlodCatalogOwner>,
    ) -> bool {
        // wgpu原生Eq只含Global内index/epoch，跨Instance可碰撞；先比较强owner防ABA。
        // 本私有入口的四表/目录由同一SceneRenderer设备创建，禁止拼接任意外部Buffer。
        // 此域内内容更新不换身份；换表或新PSO owner均失效，不是通用跨域句柄缓存。
        Arc::ptr_eq(&self.device_owner, &pipelines.device_owner)
            && self.layouts[0] == pipelines.select_layout
            && self.layouts[1] == pipelines.count_layout
            && self
                .pipelines
                .iter()
                .zip(pipeline_handles(pipelines))
                .all(|(a, b)| a == b)
            && self
                .buffers
                .iter()
                .zip(buffer_handles(input, lod,hlod))
                .all(|(a, b)| a == b)
            // 票据必须是该真实owner的原分配，不能给同句柄临时换观察者身份。
            && self.bindings.resources.iter().zip(
                input.leases.into_iter().chain(
                    [0, 1, 3, 10, 2, 4, 5, 9, 7, 8].map(|index| if index==2 {hlod.map_or(&lod.leases[index],|h|&h.lease)}else{&lod.leases[index]}),
                ),
            ).all(|(a, b)| a.same_allocation(b))
    }
}

fn pipeline_handles(pipelines: &LodPipelines) -> [&wgpu::ComputePipeline; 5] {
    [
        &pipelines.select,
        &pipelines.cull,
        &pipelines.scan,
        &pipelines.scatter,
        &pipelines.arguments,
    ]
}

fn buffer_handles<'a>(
    input: LodInputBuffers<'a>,
    lod: &'a LodVisibility,
    hlod: Option<&'a crate::canvas_wgpu::scene::hlod::owner::HlodCatalogOwner>,
) -> [&'a wgpu::Buffer; 14] {
    [
        input.models,
        input.references,
        input.metadata,
        input.bounds,
        &lod.sources,
        &lod.errors,
        &lod.selected,
        &lod.history,
        hlod.map_or(&lod.catalog, |h| &h.buffer),
        &lod.visible,
        &lod.args,
        &lod.scratch,
        &lod.params,
        &lod.selectors,
    ]
}
