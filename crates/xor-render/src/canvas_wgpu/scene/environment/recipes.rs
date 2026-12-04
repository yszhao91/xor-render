//! 实际recipe、stripe与计算工作量在创建资源前全部固定。
use super::{
    capabilities::EnvironmentCapabilities,
    dispatch::DiffuseDispatch,
    layout::{
        DFG_SIZE, DIFFUSE_SIZE, EnvironmentLayout, PREFILTER_MIPS, PREFILTER_SIZE,
        PROJECTION_SAMPLES, PROJECTION_SIZE,
    },
    parameters::{CookParameters, SlabLayout},
};
use crate::canvas_wgpu::CanvasRenderError;

mod builder;
use builder::{Builder, RecipeSpec};

pub(super) const MAX_DISPATCH_EVALUATIONS: u64 = 4_194_304;
#[cfg(test)]
pub(super) const DEFAULT_MAX_EVALUATIONS: u64 = 201_326_592;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecipeKind {
    Convert,
    Mips,
    Projection,
    Diffuse,
    Prefilter,
    Dfg,
}

impl RecipeKind {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Convert => "Xor environment convert",
            Self::Mips => "Xor environment spatial mip",
            Self::Projection => "Xor environment source32 area projection",
            Self::Diffuse => "Xor environment diffuse",
            Self::Prefilter => "Xor environment GGX prefilter",
            Self::Dfg => "Xor environment correlated DFG",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Recipe {
    pub kind: RecipeKind,
    pub params: CookParameters,
    pub groups: [u32; 3],
    pub evaluations: u64,
}

#[derive(Clone, Debug)]
pub(super) struct RecipePlan {
    pub recipes: Vec<Recipe>,
    pub slab: SlabLayout,
    pub evaluations: u64,
    pub dfg_required: bool,
    pub diffuse_dispatch: DiffuseDispatch,
}

impl RecipePlan {
    #[cfg(test)]
    pub(super) fn new(
        layout: &EnvironmentLayout,
        capabilities: &EnvironmentCapabilities,
        dfg_required: bool,
        max_evaluations: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_dispatch(
            layout,
            capabilities,
            dfg_required,
            max_evaluations,
            DiffuseDispatch::SerialPixels,
        )
    }

    /// 所有recipe和变体先验证再预留资源；旧测试入口保持串行。
    pub(super) fn new_with_dispatch(
        layout: &EnvironmentLayout,
        capabilities: &EnvironmentCapabilities,
        dfg_required: bool,
        max_evaluations: u64,
        diffuse_dispatch: DiffuseDispatch,
    ) -> Result<Self, CanvasRenderError> {
        diffuse_dispatch.validate(capabilities)?;
        let mut builder = Builder {
            layout,
            capabilities,
            recipes: Vec::new(),
            evaluations: 0,
            max_evaluations,
            diffuse_dispatch,
        };
        for face in 0..6 {
            builder.add(RecipeSpec {
                kind: RecipeKind::Convert,
                extent: [layout.source_cube_size; 2],
                face,
                source_mip: 0,
                dest_mip: 0,
                samples: 16,
                roughness: 0.0,
            })?;
        }
        for mip in 1..layout.source_mip_count {
            for face in 0..6 {
                builder.add(RecipeSpec {
                    kind: RecipeKind::Mips,
                    extent: [layout.source_cube_size >> mip; 2],
                    face,
                    source_mip: mip - 1,
                    dest_mip: mip,
                    samples: 4,
                    roughness: 0.0,
                })?;
            }
        }
        // 源完整空间mip已生成；source32精确子资源只在实际commit创建view。
        let projection_source_mip = layout.source_cube_size.ilog2() - PROJECTION_SIZE.ilog2();
        for face in 0..6 {
            builder.add(RecipeSpec {
                kind: RecipeKind::Projection,
                extent: [PROJECTION_SIZE; 2],
                face,
                source_mip: projection_source_mip,
                dest_mip: 0,
                samples: 1,
                roughness: 0.0,
            })?;
        }
        for face in 0..6 {
            builder.add(RecipeSpec {
                kind: RecipeKind::Diffuse,
                extent: [DIFFUSE_SIZE; 2],
                face,
                source_mip: 0,
                dest_mip: 0,
                samples: PROJECTION_SAMPLES,
                roughness: 0.0,
            })?;
        }
        for mip in 0..PREFILTER_MIPS {
            let q = mip as f32 / (PREFILTER_MIPS - 1) as f32;
            for face in 0..6 {
                builder.add(RecipeSpec {
                    kind: RecipeKind::Prefilter,
                    extent: [PREFILTER_SIZE >> mip; 2],
                    face,
                    source_mip: 0,
                    dest_mip: mip,
                    samples: if mip == 0 { 16 } else { 256 },
                    roughness: q * q,
                })?;
            }
        }
        if dfg_required {
            builder.add(RecipeSpec {
                kind: RecipeKind::Dfg,
                extent: [DFG_SIZE; 2],
                face: 0,
                source_mip: 0,
                dest_mip: 0,
                samples: 512,
                roughness: 0.0,
            })?;
        }
        let slab = SlabLayout::new(&capabilities.limits, builder.recipes.len())?;
        Ok(Self {
            recipes: builder.recipes,
            slab,
            evaluations: builder.evaluations,
            dfg_required,
            diffuse_dispatch,
        })
    }
}
