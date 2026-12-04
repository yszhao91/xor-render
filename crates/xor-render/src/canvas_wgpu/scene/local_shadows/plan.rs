//! 同一联合准入阶段锁定未来票据；无Render不创建或丢弃旧paid owner。
use super::super::{
    mesh::SceneMesh, shadow_casters::ShadowCasterPlan, visibility::IndirectIndexMode,
};
use super::{
    allocation::AdmittedLocalShadowTargets, owner::LocalShadowOwner, state::LocalShadowState,
    types::*,
};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudget, ResourceLease},
        views::FrameViewsPlan,
    },
    production::*,
};
use std::sync::Arc;
pub(in crate::canvas_wgpu) struct LocalShadowFrameInputs<'a> {
    pub(in crate::canvas_wgpu::scene) source: &'a CanvasSceneSnapshot,
    pub(in crate::canvas_wgpu::scene) views: &'a FrameViewsPlan,
    pub(in crate::canvas_wgpu::scene) mesh: &'a SceneMesh,
    pub(in crate::canvas_wgpu::scene) lighting_changed: bool,
    pub(in crate::canvas_wgpu::scene) catalog_changed: bool,
    pub(in crate::canvas_wgpu::scene) gpu_casters: bool,
    pub(in crate::canvas_wgpu::scene) index_mode: IndirectIndexMode,
    /// Uniform实际只消费前四行；Storage传同获准局部灯表上限。
    pub(in crate::canvas_wgpu::scene) local_light_limit: u32,
}
pub(in crate::canvas_wgpu) enum LocalShadowFramePlan {
    NoRender { dirty: bool },
    Render(Box<LocalShadowRenderPlan>),
}
pub(in crate::canvas_wgpu) struct LocalShadowRenderPlan {
    pub(super) geometry: LocalShadowGeometryRef,
    pub(super) replacement: Option<AdmittedLocalShadowTargets>,
    pub(super) caster: ShadowCasterPlan,
    pub(super) graph: Arc<LocalShadowGraphLayout>,
}
impl LocalShadowState {
    /// dirty来自原Scene/灯权威，不以每帧扫描全灯表替代冷变更凭据。
    pub(in crate::canvas_wgpu) fn plan(
        &self,
        limits: &wgpu::Limits,
        target: &ResourceBudget,
        visibility: &ResourceBudget,
        input: LocalShadowFrameInputs<'_>,
    ) -> Result<LocalShadowFramePlan, CanvasRenderError> {
        if input.views.views().is_empty() {
            return Ok(LocalShadowFramePlan::NoRender {
                dirty: input.lighting_changed || input.catalog_changed,
            });
        }
        let mut masks = [None; 16];
        for v in input.views.views() {
            masks[v.output_slot as usize] = Some(v.cull_mask);
        }
        let geometry =
            if !self.geometry_dirty && !input.lighting_changed && masks == self.geometry.view_masks
            {
                Arc::clone(&self.geometry)
            } else {
                Arc::new(super::geometry::prepare_with_limit(
                    input.source,
                    input.views,
                    input.local_light_limit,
                )?)
            };
        let replacement = if geometry.enabled()
            && !self.owner.as_ref().is_some_and(|o| {
                o.resolution == geometry.resolution && o.face_count as usize == geometry.faces.len()
            }) {
            Some(AdmittedLocalShadowTargets::new(
                limits,
                target,
                geometry.resolution,
                geometry.faces.len() as u32,
            )?)
        } else {
            None
        };
        let caster = if geometry.enabled() && input.gpu_casters {
            ShadowCasterPlan::prepare_flat_routes(
                limits,
                input.mesh,
                geometry.faces.len() as u32,
                self.casters.as_ref(),
                visibility,
                input.index_mode,
                input.catalog_changed || self.geometry_dirty,
            )?
        } else {
            ShadowCasterPlan::Direct
        };
        let reusable = replacement.is_none()
            && Arc::ptr_eq(&geometry, &self.geometry)
            && !caster.needs_program();
        let graph = if reusable {
            Arc::clone(&self.graph)
        } else if geometry.enabled() {
            Arc::new(graph_layout(
                &geometry,
                replacement.as_ref(),
                self.owner.as_deref(),
                caster.graph_layout(self.casters.as_ref()),
            )?)
        } else {
            Arc::new(LocalShadowGraphLayout::default())
        };
        Ok(LocalShadowFramePlan::Render(Box::new(
            LocalShadowRenderPlan {
                geometry,
                replacement,
                caster,
                graph,
            },
        )))
    }
    /// 只有获准程序与三票据共同成立后安装；失败的纯计划Drop自动退款新票据。
    pub(in crate::canvas_wgpu) fn commit(
        &mut self,
        device: &wgpu::Device,
        plan: LocalShadowFramePlan,
    ) {
        match plan {
            LocalShadowFramePlan::NoRender { dirty } => {
                self.active = false;
                self.geometry_dirty |= dirty;
            }
            LocalShadowFramePlan::Render(p) => {
                if let Some(a) = p.replacement {
                    self.owner = Some(
                        a.create(device, self.program.as_ref().expect("先获准并发布局部程序")),
                    );
                }
                p.caster.commit(
                    self.program.as_ref().and_then(|p| p.caster.as_ref()),
                    &mut self.casters,
                );
                self.active = p.geometry.enabled();
                self.geometry = p.geometry;
                self.graph = p.graph;
                self.geometry_dirty = false;
                if !self.active {
                    self.owner = None;
                }
            }
        }
    }
}
impl LocalShadowFramePlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        matches!(self,Self::Render(p) if p.geometry.enabled())
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        match self {
            Self::NoRender { .. } => 0,
            Self::Render(p) if p.geometry.enabled() => {
                p.geometry.view_masks.iter().filter(|m| m.is_some()).count() as u64 * LOOKUP_BYTES
                    + p.geometry.faces.len() as u64 * RASTER_BYTES
                    + p.caster.staging_bytes()
            }
            _ => 0,
        }
    }
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> Arc<LocalShadowGraphLayout> {
        match self {
            Self::NoRender { .. } => Arc::new(LocalShadowGraphLayout::default()),
            Self::Render(p) => Arc::clone(&p.graph),
        }
    }
    /// Target与Visibility分别用原票据域去重；相同数字ID不跨账本混合。
    pub(in crate::canvas_wgpu) fn resource_leases(
        &self,
        current: &LocalShadowState,
    ) -> (Vec<ResourceLease>, Vec<ResourceLease>) {
        match self {
            Self::NoRender { .. } => (vec![], vec![]),
            Self::Render(p) if p.geometry.enabled() => {
                let target = p.replacement.as_ref().map_or_else(
                    || current.owner.as_ref().expect("当前三票据").leases.to_vec(),
                    |a| a.leases.to_vec(),
                );
                (target, p.caster.resource_leases(current.casters.as_ref()))
            }
            _ => (vec![], vec![]),
        }
    }
}
fn graph_layout(
    g: &LocalShadowGeometry,
    replacement: Option<&AdmittedLocalShadowTargets>,
    current: Option<&LocalShadowOwner>,
    caster: &ShadowCasterGraphLayout,
) -> Result<LocalShadowGraphLayout, CanvasRenderError> {
    let (leases, strides) = replacement.map_or_else(
        || {
            let o = current.expect("同尺寸旧owner");
            (&o.leases, [o.lookup_stride, o.raster_stride])
        },
        |a| (&a.leases, a.strides),
    );
    LocalShadowGraphLayout::new(
        LocalShadowGraphTexture {
            allocation_id: leases[0].id(),
            logical_bytes: leases[0].bytes(),
            resolution: g.resolution,
            layers: g.faces.len() as u32,
        },
        LocalShadowGraphBuffer {
            allocation_id: leases[1].id(),
            logical_bytes: leases[1].bytes(),
            stride: strides[0],
        },
        LocalShadowGraphBuffer {
            allocation_id: leases[2].id(),
            logical_bytes: leases[2].bytes(),
            stride: strides[1],
        },
        g.view_masks
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_some())
            .map(|(slot, _)| LocalShadowGraphView {
                output_slot: slot as u32,
                dynamic_offset: (slot as u64 * strides[0]) as u32,
                family_count: g.view_families[slot].len() as u32,
            })
            .collect(),
        caster.buffers.clone(),
    )
    .map_err(|_| CanvasRenderError::InvalidSceneLight {
        reason: "局部阴影获准票据图无效",
    })
}
