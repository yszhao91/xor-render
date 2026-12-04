//! arrays/400F/16K原target账本一次准入；任意后续失败Drop未来新增而不改当前。
use super::{
    ShadowFamilyState, directory,
    types::{ShadowAllocation, ShadowFamilyLayout, ShadowFamilyRoute},
};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
        scene::shadow_cascades::uniforms::{
            ShadowUniformKind, ShadowUniformLayout, ShadowUniformLayoutRef, ShadowUniformPlan,
        },
        views::FrameViewsPlan,
    },
    production::{DirectionalShadowMode, ShadowQuality},
};
use std::sync::Arc;

#[derive(Debug)]
pub(super) enum PlannedResource {
    Reuse(Arc<ShadowAllocation>),
    Create(ResourceLease),
}
#[derive(Debug)]
pub(super) struct PlannedFamily {
    pub(super) resource: PlannedResource,
    pub(super) representative_view: u32,
}
#[derive(Debug)]
pub(in crate::canvas_wgpu) struct ShadowFamiliesPlan {
    pub(super) layouts: Arc<[ShadowFamilyLayout]>,
    pub(super) families: Vec<PlannedFamily>,
    pub(super) view_to_family: [Option<usize>; 16],
    pub(super) active: bool,
    pub(super) uniforms: Option<[ShadowUniformPlan; 2]>,
}
impl ShadowFamiliesPlan {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn resource_layouts(&self) -> &[ShadowFamilyLayout] {
        &self.layouts
    }
    pub(in crate::canvas_wgpu) fn layout_key(&self) -> Arc<[ShadowFamilyLayout]> {
        self.layouts.clone()
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn family_index_for_view(&self, slot: u32) -> Option<usize> {
        self.view_to_family.get(slot as usize).copied().flatten()
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn has_renderable_views(&self) -> bool {
        self.active
    }
    pub(in crate::canvas_wgpu::scene) fn family_routes(
        &self,
    ) -> impl Iterator<Item = ShadowFamilyRoute> + Clone + '_ {
        self.layouts
            .iter()
            .zip(self.families.iter())
            .enumerate()
            .map(|(slot, (layout, family))| ShadowFamilyRoute {
                family_slot: slot as u32,
                representative_view: family.representative_view,
                cascade_count: layout.cascade_count,
                resolution: layout.resolution,
            })
    }
    pub(in crate::canvas_wgpu) fn cascade_count(&self) -> u32 {
        self.layouts.first().map_or(1, |l| l.cascade_count)
    }
    pub(in crate::canvas_wgpu) fn route_count(&self) -> u32 {
        self.layouts.len() as u32 * self.cascade_count()
    }
    pub(in crate::canvas_wgpu::scene) fn csm_uniform_layout(
        &self,
    ) -> Option<ShadowUniformLayoutRef<'_>> {
        self.uniforms.as_ref().map(|u| u[0].layout_ref())
    }
    pub(in crate::canvas_wgpu::scene) fn selector_uniform_layout(
        &self,
    ) -> Option<ShadowUniformLayoutRef<'_>> {
        self.uniforms.as_ref().map(|u| u[1].layout_ref())
    }
}
impl ShadowFamilyState {
    pub(in crate::canvas_wgpu) fn plan(
        &self,
        limits: &wgpu::Limits,
        views: &FrameViewsPlan,
        quality: ShadowQuality,
        mode: DirectionalShadowMode,
        budget: &ResourceBudget,
    ) -> Result<ShadowFamiliesPlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(ShadowFamiliesPlan {
                layouts: Arc::from([]),
                families: Vec::new(),
                view_to_family: [None; 16],
                active: false,
                uniforms: None,
            });
        }
        let resolution = quality.resolution().max(1);
        let cascades = if quality == ShadowQuality::Disabled {
            1
        } else {
            mode.cascade_count()
        };
        if resolution > limits.max_texture_dimension_2d {
            return Err(CanvasRenderError::InvalidFrameTargetExtent {
                width: 0,
                height: 0,
                shadow_resolution: resolution,
                max_dimension: limits.max_texture_dimension_2d,
            });
        }
        if cascades > 1 && cascades > limits.max_texture_array_layers {
            return Err(CanvasRenderError::UnsupportedShadowCascades {
                limit: "max_texture_array_layers",
                required: u64::from(cascades),
                available: u64::from(limits.max_texture_array_layers),
            });
        }
        let bytes = u64::from(resolution)
            .checked_mul(u64::from(resolution))
            .and_then(|v| v.checked_mul(4))
            .and_then(|v| v.checked_mul(u64::from(cascades)))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let (descriptors, view_to_family) =
            directory::prepare(self, views, quality, resolution, cascades);
        let mut added = 0_u64;
        for entry in &descriptors {
            if entry.old.is_none() {
                added = directory::checked_add(added, bytes)?;
            }
        }
        let uniform_layouts = if cascades > 1 {
            Some([
                ShadowUniformLayout::plan(
                    limits,
                    ShadowUniformKind::Csm,
                    descriptors.len() as u32,
                )?,
                ShadowUniformLayout::plan(limits, ShadowUniformKind::Selector, cascades)?,
            ])
        } else {
            None
        };
        let reuse = uniform_layouts.map(|layouts| {
            std::array::from_fn::<_, 2, _>(|index| {
                self.uniforms
                    .as_ref()
                    .filter(|u| u[index].matches(layouts[index]))
                    .map(|u| u[index].clone())
            })
        });
        if let Some(layouts) = uniform_layouts {
            for (i, layout) in layouts.iter().enumerate() {
                if reuse.as_ref().unwrap()[i].is_none() {
                    added = directory::checked_add(added, layout.bytes())?;
                }
            }
        }
        // 复用0B也检查旧seed/活owner超额；不能释放旧版本或抬quota求通过。
        let mut reservation = budget.reserve(added).map_err(|e| budget_error(e, added))?;
        let mut layouts = Vec::with_capacity(descriptors.len());
        let mut families = Vec::with_capacity(descriptors.len());
        for entry in descriptors {
            let (lease, resource) = if let Some(index) = entry.old {
                let owner = self.families[index].owner.clone();
                (owner.lease.clone(), PlannedResource::Reuse(owner))
            } else {
                let lease = reservation
                    .lease(bytes)
                    .map_err(|e| budget_error(e, added))?;
                (lease.clone(), PlannedResource::Create(lease))
            };
            layouts.push(ShadowFamilyLayout {
                key: entry.key,
                resolution,
                logical_bytes: bytes,
                cascade_count: cascades,
                lease,
            });
            families.push(PlannedFamily {
                resource,
                representative_view: entry.representative,
            });
        }
        let uniforms = if let Some(layouts) = uniform_layouts {
            let reuse = reuse.unwrap();
            let mut plans = Vec::with_capacity(2);
            for (index, owner) in reuse.into_iter().enumerate() {
                plans.push(if let Some(owner) = owner {
                    ShadowUniformPlan::Reuse(owner)
                } else {
                    ShadowUniformPlan::Create {
                        layout: layouts[index],
                        lease: reservation
                            .lease(layouts[index].bytes())
                            .map_err(|e| budget_error(e, added))?,
                    }
                });
            }
            Some(plans.try_into().expect("恰有CSM与selector两实际Buffer"))
        } else {
            None
        };
        assert_eq!(
            reservation.remaining_bytes(),
            0,
            "新增descriptor必须消费同次联合准入"
        );
        Ok(ShadowFamiliesPlan {
            layouts: layouts.into(),
            families,
            view_to_family,
            active: true,
            uniforms,
        })
    }
}
fn budget_error(error: ResourceBudgetError, requested: u64) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产阴影族/CSM/selector",
            requested_bytes: requested,
            reserved_bytes: required_bytes - requested,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => CanvasRenderError::FrameTargetCapacityOverflow,
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("阴影只消费整批获准容量"),
    }
}
