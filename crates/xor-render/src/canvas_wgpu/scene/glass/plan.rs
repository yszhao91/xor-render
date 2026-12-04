//! 同未来mesh和k条instance写建立一份有界玻璃计划；稳态复用真实owner。
use super::super::mesh::SceneMesh;
use super::{
    GlassDraw,
    budget::{GlassExtent, invalid, slab},
    owners::{BackgroundOwner, GlassState, GlassView, UniformOwner},
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
    views::FrameViewsPlan,
};
use std::{collections::HashMap, sync::Arc};
pub(super) enum OwnerPlan<T> {
    Ready(Arc<T>),
    Reserved(ResourceLease),
}
/// 同一玻璃Uniform候选、实际stride与不可变上传字节。
pub(super) type UniformFramePlan = (OwnerPlan<UniformOwner>, u64, Arc<[u8]>);
pub(super) struct BackgroundPlan {
    pub(super) slot: u32,
    pub(super) packet: GlassView,
    pub(super) extent: GlassExtent,
    pub(super) ready: Option<Arc<BackgroundOwner>>,
    pub(super) leases: Option<[ResourceLease; 2]>,
}
pub(in crate::canvas_wgpu) struct GlassFramePlan {
    pub(super) views: Vec<BackgroundPlan>,
    pub(super) uniform: Option<UniformFramePlan>,
    pub(super) metric: Option<UniformFramePlan>,
    pub(super) rows: Arc<HashMap<(usize, u32), u32>>,
    pub(super) graph: Arc<crate::production::GlassGraphLayout>,
    pub(super) active: bool,
    pub(super) keep_previous: bool,
}
impl GlassFramePlan {
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &Arc<crate::production::GlassGraphLayout> {
        &self.graph
    }
    pub(in crate::canvas_wgpu::scene) fn demand(
        &self,
        mesh: &SceneMesh,
    ) -> super::super::pipeline::glass::GlassDemand {
        mesh.glass_demand.gated(self.active)
    }
    fn empty(keep_previous: bool) -> Self {
        Self {
            views: Vec::new(),
            uniform: None,
            metric: None,
            rows: Default::default(),
            graph: Default::default(),
            active: false,
            keep_previous,
        }
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "同帧未来mesh、稀疏写、两个账本与目录必须独立借用"
    )]
    pub(super) fn plan(
        device: &wgpu::Device,
        current: &GlassState,
        mesh: &SceneMesh,
        writes: &[(u32, super::super::mesh::SceneInstance)],
        views: &FrameViewsPlan,
        target_budget: &ResourceBudget,
        table_budget: &ResourceBudget,
        recovery: bool,
        rebuild: bool,
        material_writes: &[(u32, super::super::materials::MaterialParameters)],
        parameters: impl Fn(u32) -> Option<super::super::materials::MaterialParameters>,
        sampling: Arc<[crate::production::GlassGraphBuffer]>,
    ) -> Result<Self, CanvasRenderError> {
        if mesh.glass.is_empty() || !views.has_renderable_views() {
            return Ok(Self::empty(!views.has_renderable_views()));
        }
        let l = device.limits();
        let (metric_stride, metric, metric_owner, rows) = if let Some(v) = current
            .metric
            .as_ref()
            .filter(|_| !recovery && !rebuild && writes.is_empty() && material_writes.is_empty())
        {
            (
                v.stride,
                v.bytes.clone(),
                OwnerPlan::Ready(v.clone()),
                current.rows.clone(),
            )
        } else {
            let changed = writes
                .iter()
                .map(|(i, v)| (*i, v))
                .collect::<HashMap<_, _>>();
            let future_parameters = material_writes.iter().copied().collect::<HashMap<_, _>>();
            let (metric_stride, metric_bytes) = slab(&l, 64, mesh.glass.len())?;
            let mut metric = vec![
                0u8;
                usize::try_from(metric_bytes)
                    .map_err(|_| invalid("玻璃CPU行大小溢出"))?
            ];
            let mut rows = HashMap::new();
            for (row, draw) in mesh.glass.iter().enumerate() {
                let b = &mesh.batches[draw.batch];
                let instance = changed
                    .get(&draw.instance)
                    .copied()
                    .unwrap_or(&mesh.instances[draw.instance as usize]);
                let params = future_parameters
                    .get(&draw.instance)
                    .copied()
                    .or_else(|| parameters(draw.instance))
                    .ok_or_else(|| invalid("玻璃未来draw缺少同版实际材质参数"))?;
                let required = params.transmission[0] > 0.
                    && params.transmission[1] > 0.
                    && !(params.pbr[0] == 1. && b.material.textures.metallic_roughness.is_none());
                let value = GlassDraw::prepare(b.volume_transform, instance.model, required)
                    .map_err(invalid)?;
                let start = row * metric_stride as usize;
                metric[start..start + 64].copy_from_slice(bytemuck::bytes_of(&value));
                rows.insert((draw.batch, draw.instance), row as u32);
            }
            let metric: Arc<[u8]> = metric.into();
            let metric_owner = uniform_plan(
                current.metric.as_ref().filter(|_| !recovery),
                table_budget,
                metric_stride,
                &metric,
            )?;
            (metric_stride, metric, metric_owner, Arc::new(rows))
        };
        let (view_stride, view_bytes) = slab(&l, 32, views.views().len())?;
        let mut view_bytes = vec![
            0u8;
            usize::try_from(view_bytes)
                .map_err(|_| invalid("玻璃view行大小溢出"))?
        ];
        let mut planned = Vec::new();
        for (row, view) in views.views().iter().enumerate() {
            let extent = GlassExtent::new(&l, [view.rect.width, view.rect.height])?;
            let packet = GlassView {
                rect: [view.rect.x, view.rect.y, view.rect.width, view.rect.height],
                extent_mips_flags: [extent.width, extent.height, extent.mip_count - 1, 0],
            };
            let start = row * view_stride as usize;
            view_bytes[start..start + 32].copy_from_slice(bytemuck::bytes_of(&packet));
            let ready = current
                .views
                .iter()
                .find(|old| old.slot == view.output_slot && old.background.extent == extent)
                .map(|old| old.background.clone());
            let leases = if ready.is_none() {
                let mut r =
                    super::budget::reserve(target_budget, extent.color_bytes + extent.depth_bytes)?;
                Some([
                    r.lease(extent.color_bytes)
                        .map_err(|_| invalid("玻璃颜色凭证"))?,
                    r.lease(extent.depth_bytes)
                        .map_err(|_| invalid("玻璃深度凭证"))?,
                ])
            } else {
                None
            };
            planned.push(BackgroundPlan {
                slot: view.output_slot,
                packet,
                extent,
                ready,
                leases,
            });
        }
        let view_bytes: Arc<[u8]> = view_bytes.into();
        let uniform = uniform_plan(
            current.uniforms.as_ref().filter(|_| !recovery),
            target_budget,
            view_stride,
            &view_bytes,
        )?;
        let mut out = Self {
            views: planned,
            uniform: Some((uniform, view_stride, view_bytes)),
            metric: Some((metric_owner, metric_stride, metric)),
            rows,
            graph: Default::default(),
            active: true,
            keep_previous: false,
        };
        out.graph = super::graph::layout(&out, sampling)?;
        if out.graph.as_ref() == current.graph.as_ref() {
            out.graph = current.graph.clone();
        }
        Ok(out)
    }
}
fn uniform_plan(
    current: Option<&Arc<UniformOwner>>,
    budget: &ResourceBudget,
    stride: u64,
    bytes: &Arc<[u8]>,
) -> Result<OwnerPlan<UniformOwner>, CanvasRenderError> {
    if let Some(v) = current.filter(|v| v.stride == stride && v.bytes.as_ref() == bytes.as_ref()) {
        return Ok(OwnerPlan::Ready(v.clone()));
    }
    let lease = super::budget::reserve(budget, bytes.len() as u64)?
        .lease(bytes.len() as u64)
        .map_err(|_| invalid("玻璃Uniform分配凭证"))?;
    Ok(OwnerPlan::Reserved(lease))
}
