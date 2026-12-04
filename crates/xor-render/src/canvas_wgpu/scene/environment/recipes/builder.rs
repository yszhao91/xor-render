//! 保留原条带和工作预算；仅漫反射的工作组映射由已固定变体决定。
use super::{MAX_DISPATCH_EVALUATIONS, Recipe, RecipeKind};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::environment::{
        capabilities::EnvironmentCapabilities,
        dispatch::DiffuseDispatch,
        layout::{EnvironmentLayout, capacity_overflow},
        parameters::CookParameters,
    },
};

pub(super) struct Builder<'a> {
    pub(super) layout: &'a EnvironmentLayout,
    pub(super) capabilities: &'a EnvironmentCapabilities,
    pub(super) recipes: Vec<Recipe>,
    pub(super) evaluations: u64,
    pub(super) max_evaluations: u64,
    pub(super) diffuse_dispatch: DiffuseDispatch,
}

pub(super) struct RecipeSpec {
    pub(super) kind: RecipeKind,
    pub(super) extent: [u32; 2],
    pub(super) face: u32,
    pub(super) source_mip: u32,
    pub(super) dest_mip: u32,
    pub(super) samples: u32,
    pub(super) roughness: f32,
}

impl Builder<'_> {
    pub(super) fn add(&mut self, spec: RecipeSpec) -> Result<(), CanvasRenderError> {
        let RecipeSpec {
            kind,
            extent,
            face,
            source_mip,
            dest_mip,
            samples,
            roughness,
        } = spec;
        let max_axis = self
            .capabilities
            .limits
            .max_compute_workgroups_per_dimension
            .checked_mul(8)
            .ok_or_else(capacity_overflow)?;
        if max_axis == 0 || samples == 0 || extent.contains(&0) {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "Cook dispatch或采样范围为空",
            });
        }
        // 非尾部tile按8对齐，避免rounded工作组越过stripe后重复积分。
        let width = extent[0].min(max_axis);
        let height_budget = MAX_DISPATCH_EVALUATIONS / (u64::from(width) * u64::from(samples));
        let height = extent[1]
            .min(max_axis)
            .min(u32::try_from(height_budget).map_err(|_| capacity_overflow())?);
        let width = if width < extent[0] {
            width / 8 * 8
        } else {
            width
        };
        let height = if height < extent[1] {
            height / 8 * 8
        } else {
            height
        };
        if width == 0 || height == 0 {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "Cook stripe不足一个合法8×8工作组",
            });
        }
        let mut y = 0;
        while y < extent[1] {
            let tile_height = height.min(extent[1] - y);
            let mut x = 0;
            while x < extent[0] {
                let tile_width = width.min(extent[0] - x);
                let evaluations = u64::from(tile_width)
                    .checked_mul(u64::from(tile_height))
                    .and_then(|n| n.checked_mul(u64::from(samples)))
                    .ok_or_else(capacity_overflow)?;
                if evaluations > MAX_DISPATCH_EVALUATIONS {
                    return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
                        required: evaluations,
                        max: MAX_DISPATCH_EVALUATIONS,
                    });
                }
                self.evaluations = self
                    .evaluations
                    .checked_add(evaluations)
                    .ok_or_else(capacity_overflow)?;
                if self.evaluations > self.max_evaluations {
                    return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
                        required: self.evaluations,
                        max: self.max_evaluations,
                    });
                }
                let groups = if kind == RecipeKind::Diffuse {
                    self.diffuse_dispatch.groups(tile_width, tile_height)
                } else {
                    [tile_width.div_ceil(8), tile_height.div_ceil(8), 1]
                };
                if groups.iter().any(|&axis| {
                    axis == 0
                        || axis
                            > self
                                .capabilities
                                .limits
                                .max_compute_workgroups_per_dimension
                }) {
                    return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                        reason: "Cook实际dispatch超过已请求设备范围",
                    });
                }
                self.recipes.push(Recipe {
                    kind,
                    params: CookParameters {
                        extent_face_mip: [extent[0], extent[1], face, source_mip],
                        counts_origin: [samples, x, y, dest_mip],
                        source_layout: [
                            self.layout.source_extent[0],
                            self.layout.source_extent[1],
                            self.layout.source_cube_size,
                            self.layout.source_mip_count,
                        ],
                        roughness_misc: [roughness, 0.0, 0.0, 0.0],
                    },
                    groups,
                    evaluations,
                });
                x += tile_width;
            }
            y += tile_height;
        }
        Ok(())
    }
}
