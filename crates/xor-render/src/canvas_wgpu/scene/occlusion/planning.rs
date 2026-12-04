//! 全部描述、实际获准limits与新容量先计划；未消费计划Drop不会改变旧GPU缓存。
use super::{
    OcclusionCapabilities, OcclusionProducerError,
    catalog::SeedCatalogPlan,
    error::sum,
    layout::PyramidLayout,
    recipes::RecipePlan,
    state::{OcclusionProducer, OcclusionViewDesc},
};
use crate::canvas_scene::CanvasDisplayStyle;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{mesh::SceneMesh, resources::geometry_pages::GeometryPageCapacity},
};

/// 取SceneResourcePlan提交后将有的实际容量；禁止把used_rows冒充整个绑定Buffer的size。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct SeedInputCapacities {
    pub(in crate::canvas_wgpu::scene) transforms: u64,
    pub(in crate::canvas_wgpu::scene) appearances: u64,
    pub(in crate::canvas_wgpu::scene) references: u64,
    pub(in crate::canvas_wgpu::scene) metadata: u64,
    pub(in crate::canvas_wgpu::scene) materials: u64,
}

pub(in crate::canvas_wgpu::scene) struct OcclusionPlanInputs<'a> {
    pub(in crate::canvas_wgpu::scene) enabled: bool,
    /// 必须沿用实际主图样式；Wireframe会跳过非always_shaded表面，不能生成实体遮挡深度。
    pub(in crate::canvas_wgpu::scene) display_style: CanvasDisplayStyle,
    /// 实际ScenePipelines的模式，不能仅凭传入CPU容量推断Attribute Shader可用。
    pub(in crate::canvas_wgpu::scene) storage_instances: bool,
    /// 来自权威Scene装配版本，结构/几何/材质Opaque资格变化均须增长，拒绝时不可提交版本。
    pub(in crate::canvas_wgpu::scene) mesh_revision: u64,
    pub(in crate::canvas_wgpu::scene) mesh: &'a SceneMesh,
    pub(in crate::canvas_wgpu::scene) capacities: SeedInputCapacities,
    pub(in crate::canvas_wgpu::scene) geometry_capacities: &'a [GeometryPageCapacity],
    pub(in crate::canvas_wgpu::scene) extent: [u32; 2],
    pub(in crate::canvas_wgpu::scene) views: &'a [OcclusionViewDesc],
}

pub(super) enum CatalogAction {
    Reuse,
    /// 仅冷目录重建分配Box，稳定复用帧不产生额外堆分配。
    Replace(Box<SeedCatalogPlan>, [ResourceLease; 6]),
    Empty,
}
pub(super) enum ViewAction {
    Reuse(usize),
    New(PyramidLayout, RecipePlan, [ResourceLease; 3]),
}
// 整帧短寿命owned计划保留栈布局；稳定Reuse/禁用帧不为缩小enum新增Box分配。
#[allow(clippy::large_enum_variant)]
pub(super) enum FrameAction {
    NoWork {
        reason: Option<&'static str>,
        enabled: bool,
    },
    Render {
        catalog: CatalogAction,
        views: Vec<(OcclusionViewDesc, ViewAction)>,
        capacities: SeedInputCapacities,
    },
}
pub(in crate::canvas_wgpu::scene) struct OcclusionFramePlan {
    pub(super) action: FrameAction,
}

impl OcclusionFramePlan {
    pub(in crate::canvas_wgpu::scene) fn has_render_work(&self) -> bool {
        matches!(self.action, FrameAction::Render { .. })
    }
}

impl OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        limits: &wgpu::Limits,
        features: wgpu::Features,
        input: OcclusionPlanInputs<'_>,
    ) -> Result<OcclusionFramePlan, OcclusionProducerError> {
        if !input.enabled || input.views.is_empty() {
            return Ok(OcclusionFramePlan {
                action: FrameAction::NoWork {
                    reason: None,
                    enabled: input.enabled,
                },
            });
        }
        if input.display_style == CanvasDisplayStyle::Wireframe {
            return Ok(OcclusionFramePlan {
                action: FrameAction::NoWork {
                    reason: Some("Wireframe主图不绘制全部实体表面，M1 producer保守停用"),
                    enabled: true,
                },
            });
        }
        if !input.storage_instances {
            return Ok(OcclusionFramePlan {
                action: FrameAction::NoWork {
                    reason: Some("当前生产SceneShader使用Attributes，M1 seed仅支持Storage ABI"),
                    enabled: true,
                },
            });
        }
        let capabilities = OcclusionCapabilities::new(limits, features);
        if let Some(reason) = capabilities.unsupported_reason {
            return Ok(OcclusionFramePlan {
                action: FrameAction::NoWork {
                    reason: Some(reason),
                    enabled: true,
                },
            });
        }
        let layout = PyramidLayout::new(limits, input.extent)?;
        validate_views(input.views, input.extent)?;
        let reuse = self
            .catalog
            .as_ref()
            .is_some_and(|c| c.plan.revision == input.mesh_revision);
        super::input_validation::validate(
            input.capacities,
            input.geometry_capacities,
            limits,
            input.mesh,
            !reuse,
        )?;
        let catalog = if reuse {
            None
        } else {
            Some(SeedCatalogPlan::new(
                limits,
                input.mesh,
                input.mesh_revision,
                input.geometry_capacities,
            )?)
        };
        let mut new_bytes = match &catalog {
            Some(c) => sum(c.bytes)?,
            None => 0,
        };
        let mut planned = Vec::with_capacity(input.views.len());
        for view in input.views {
            if let Some(index) = self
                .views
                .iter()
                .position(|v| v.slot == view.slot && v.layout.extent == input.extent)
            {
                planned.push((*view, Ok(index)));
            } else {
                let recipes = RecipePlan::new(limits, &layout)?;
                new_bytes = sum([
                    new_bytes,
                    layout.depth_bytes,
                    layout.hzb_bytes,
                    recipes.bytes,
                ])?;
                planned.push((*view, Err((layout.clone(), recipes))));
            }
        }
        // 一次总新增准入，旧缓存/旧宿主命令尚存凭证完全不提前抵扣。
        let mut reservation =
            self.budget
                .reserve(new_bytes)
                .map_err(|error| OcclusionProducerError::Budget {
                    requested_bytes: new_bytes,
                    error,
                })?;
        let mut lease = |bytes| {
            reservation
                .lease(bytes)
                .map_err(|error| OcclusionProducerError::Budget {
                    requested_bytes: new_bytes,
                    error,
                })
        };
        let catalog = match catalog {
            None => CatalogAction::Reuse,
            Some(c) if c.candidates.is_empty() => CatalogAction::Empty,
            Some(c) => {
                let b = c.bytes;
                CatalogAction::Replace(
                    Box::new(c),
                    [
                        lease(b[0])?,
                        lease(b[1])?,
                        lease(b[2])?,
                        lease(b[3])?,
                        lease(b[4])?,
                        lease(b[5])?,
                    ],
                )
            }
        };
        let mut views = Vec::with_capacity(planned.len());
        for (view, action) in planned {
            let action = match action {
                Ok(index) => ViewAction::Reuse(index),
                Err((layout, recipes)) => {
                    let tickets = [
                        lease(layout.depth_bytes)?,
                        lease(layout.hzb_bytes)?,
                        lease(recipes.bytes)?,
                    ];
                    ViewAction::New(layout, recipes, tickets)
                }
            };
            views.push((view, action));
        }
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        Ok(OcclusionFramePlan {
            action: FrameAction::Render {
                catalog,
                views,
                capacities: input.capacities,
            },
        })
    }
}

fn validate_views(
    views: &[OcclusionViewDesc],
    extent: [u32; 2],
) -> Result<(), OcclusionProducerError> {
    if views.len() > super::super::MAX_VIEWPORTS {
        return Err(OcclusionProducerError::InvalidInput(
            "HZB视口数超过真实SceneUniform槽位",
        ));
    }
    for (index, view) in views.iter().enumerate() {
        let [x, y, w, h] = view.rect;
        if w == 0
            || h == 0
            || x.checked_add(w).is_none_or(|n| n > extent[0])
            || y.checked_add(h).is_none_or(|n| n > extent[1])
            || view.slot as usize >= super::super::MAX_VIEWPORTS
            || views[..index].iter().any(|v| v.slot == view.slot)
        {
            return Err(OcclusionProducerError::InvalidInput(
                "HZB必须使用同HDR的有效clipped视口和原始slot",
            ));
        }
    }
    Ok(())
}
