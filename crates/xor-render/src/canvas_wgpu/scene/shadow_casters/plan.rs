//! 业务/Scope/Copy提交前的联合准入；拒绝不更改旧GPU目录或参数。
use super::super::{mesh::SceneMesh, visibility::IndirectIndexMode};
use super::{
    CasterProgram, GpuShadowCasters,
    layout::{CasterLayout, overflow},
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};
use crate::production::{ShadowCasterGraphBuffer, ShadowCasterGraphLayout, ShadowCasterGraphRole};
use std::sync::{Arc, OnceLock};

pub(in crate::canvas_wgpu::scene) enum ShadowCasterPlan {
    Direct,
    Reuse(u32),
    Replace(Box<AdmittedCasterPlan>),
}

pub(in crate::canvas_wgpu::scene) struct AdmittedCasterPlan {
    pub(super) layout: CasterLayout,
    pub(super) catalog: Vec<[u32; 8]>,
    pub(super) graph: Arc<ShadowCasterGraphLayout>,
    pub(super) leases: [ResourceLease; 7],
    pub(super) budget: ResourceBudget,
}

impl ShadowCasterPlan {
    /// rebuild只描述canonical目录结构变化；TRS/层/政策已有row Delta不重建。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::canvas_wgpu::scene) fn prepare(
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        family_count: u32,
        cascade_count: u32,
        current: Option<&GpuShadowCasters>,
        budget: &ResourceBudget,
        index_mode: IndirectIndexMode,
        rebuild: bool,
    ) -> Result<Self, CanvasRenderError> {
        if family_count > 16 || !matches!(cascade_count, 1 | 2 | 4) {
            return Err(super::layout::invalid());
        }
        Self::prepare_admitted(
            limits,
            mesh,
            (family_count, cascade_count),
            current,
            budget,
            index_mode,
            rebuild,
            false,
        )
    }
    /// 真实Point/Spot面使用连续F面、K1；拒绝超过四十八面。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::canvas_wgpu::scene) fn prepare_flat_routes(
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        face_count: u32,
        current: Option<&GpuShadowCasters>,
        budget: &ResourceBudget,
        index_mode: IndirectIndexMode,
        rebuild: bool,
    ) -> Result<Self, CanvasRenderError> {
        if face_count > 48 {
            return Err(super::layout::invalid());
        }
        Self::prepare_admitted(
            limits,
            mesh,
            (face_count, 1),
            current,
            budget,
            index_mode,
            rebuild,
            true,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn prepare_admitted(
        limits: &wgpu::Limits,
        mesh: &SceneMesh,
        shape: (u32, u32),
        current: Option<&GpuShadowCasters>,
        budget: &ResourceBudget,
        index_mode: IndirectIndexMode,
        rebuild: bool,
        flat: bool,
    ) -> Result<Self, CanvasRenderError> {
        let (family_count, cascade_count) = shape;
        if family_count == 0 || mesh.base_bins.is_empty() || mesh.instances.is_empty() {
            return Ok(Self::Direct);
        }
        if !rebuild
            && current.is_some_and(|c| {
                c.family_count == family_count
                    && c.cascade_count == cascade_count
                    && c.mode == index_mode
                    && c.candidates as usize == mesh.instances.len()
                    && c.bins as usize == mesh.base_bins.len()
            })
        {
            return Ok(Self::Reuse(family_count * cascade_count));
        }
        let layout = if flat {
            CasterLayout::new_flat(
                limits,
                mesh.instances.len() as u64,
                mesh.base_bins.len() as u64,
                family_count,
                index_mode,
            )?
        } else {
            CasterLayout::new(
                limits,
                mesh.instances.len() as u64,
                mesh.base_bins.len() as u64,
                family_count,
                cascade_count,
                index_mode,
            )?
        };
        let catalog = super::validation::catalog(mesh)?;
        let total = layout
            .sizes
            .iter()
            .try_fold(0_u64, |sum, b| sum.checked_add(*b))
            .ok_or_else(overflow)?;
        let mut reservation = budget.reserve(total).map_err(|error| match error {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "独立阴影caster/共享可见性缓冲",
                requested_bytes: total,
                reserved_bytes: required_bytes - total,
                max_bytes: limit_bytes,
            },
            ResourceBudgetError::ArithmeticOverflow => overflow(),
            ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批caster准入"),
        })?;
        let leases = layout
            .sizes
            .map(|bytes| reservation.lease(bytes).expect("获准完整descriptor"));
        use ShadowCasterGraphRole::*;
        let roles = [
            Params, Catalog, ScanStages, Scratch, Visible, Indirect, Bases,
        ];
        let graph = Arc::new(ShadowCasterGraphLayout {
            family_count,
            cascade_count,
            route_count: layout.routes,
            buffers: roles
                .into_iter()
                .zip(&leases)
                .map(|(role, l)| ShadowCasterGraphBuffer {
                    role,
                    allocation_id: l.id(),
                    logical_bytes: l.bytes(),
                })
                .collect(),
        });
        Ok(Self::Replace(Box::new(AdmittedCasterPlan {
            layout,
            catalog,
            graph,
            leases,
            budget: budget.clone(),
        })))
    }

    pub(in crate::canvas_wgpu::scene) fn graph_layout<'a>(
        &'a self,
        current: Option<&'a GpuShadowCasters>,
    ) -> &'a Arc<ShadowCasterGraphLayout> {
        static EMPTY: OnceLock<Arc<ShadowCasterGraphLayout>> = OnceLock::new();
        match self {
            Self::Direct => EMPTY.get_or_init(|| Arc::new(ShadowCasterGraphLayout::default())),
            Self::Reuse(_) => current.expect("Reuse保留原caster目录").graph_layout(),
            Self::Replace(p) => &p.graph,
        }
    }

    /// 图缓存和旧命令只持同七个实际票据，不借裸Buffer宣称已收费。
    pub(in crate::canvas_wgpu::scene) fn resource_leases(
        &self,
        current: Option<&GpuShadowCasters>,
    ) -> Vec<ResourceLease> {
        match self {
            Self::Direct => vec![],
            Self::Reuse(_) => current.expect("Reuse真实目录").resource_leases(),
            Self::Replace(p) => p.leases.to_vec(),
        }
    }

    /// 每实际family/cascade route一次176B Copy；不是mapped目录初始化或GPU容量。
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        let families = match self {
            Self::Direct => 0,
            Self::Reuse(f) => *f,
            Self::Replace(p) => p.layout.routes,
        };
        u64::from(families) * 176
    }

    /// 只有真实新目录需要准备程序；Direct/Reuse/NoRender不触发首次编译。
    pub(in crate::canvas_wgpu::scene) fn needs_program(&self) -> bool {
        matches!(self, Self::Replace(_))
    }

    pub(in crate::canvas_wgpu::scene) fn commit(
        self,
        program: Option<&Arc<CasterProgram>>,
        current: &mut Option<GpuShadowCasters>,
    ) {
        match self {
            Self::Direct => *current = None,
            Self::Reuse(_) => {}
            Self::Replace(plan) => {
                let program = Arc::clone(program.expect("替换目录前已完成程序编译事务"));
                *current = Some(plan.create(program));
            }
        }
    }
}
