//! 全部条带/评估/slab先验证；仍受原环境额度，不把每face拆成独立额度。
use super::super::{
    capabilities::EnvironmentCapabilities,
    layout::capacity_overflow,
    parameters::{CookParameters, SlabLayout},
    recipes::MAX_DISPATCH_EVALUATIONS,
};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) const CUBE_SIZE: u32 = 128;
pub(super) const CUBE_MIPS: u32 = 8;
pub(super) const ENERGY_SIZE: u32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum SheenRecipeKind {
    Cube,
    Energy,
}

#[derive(Clone, Debug)]
pub(super) struct SheenRecipe {
    pub kind: SheenRecipeKind,
    pub parameters: CookParameters,
    pub groups: [u32; 3],
    pub evaluations: u64,
}

#[derive(Clone, Debug)]
pub(super) struct SheenRecipes {
    pub rows: Vec<SheenRecipe>,
    pub slab: SlabLayout,
    pub energy_required: bool,
}

impl SheenRecipes {
    pub(super) fn new(
        capabilities: &EnvironmentCapabilities,
        source: [u32; 2],
        energy_required: bool,
        max_evaluations: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::build(capabilities, source, true, energy_required, max_evaluations)
    }
    pub(super) fn energy(
        capabilities: &EnvironmentCapabilities,
        maximum: u64,
    ) -> Result<Self, CanvasRenderError> {
        Self::build(capabilities, [0, 0], false, true, maximum)
    }
    fn build(
        capabilities: &EnvironmentCapabilities,
        source: [u32; 2],
        cube: bool,
        energy_required: bool,
        max_evaluations: u64,
    ) -> Result<Self, CanvasRenderError> {
        if cube {
            capabilities.require_cook()?;
        } else {
            capabilities.require_sheen_energy()?;
        }
        if cube
            && (source[0] == 0
                || source[1] == 0
                || source[1] > u32::BITS - source[0].leading_zeros()
                || source[0] > capabilities.limits.max_texture_dimension_2d)
        {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "Charlie实际source mip布局非法",
            });
        }
        let max_axis = capabilities
            .limits
            .max_compute_workgroups_per_dimension
            .checked_mul(8)
            .ok_or_else(capacity_overflow)?;
        let mut rows = Vec::new();
        let mut evaluations = 0u64;
        let mut add = |kind, size: u32, mip, face, samples: u32, roughness| {
            let width = size.min(max_axis);
            if width == 0 {
                return Err(capacity_overflow());
            }
            let height = size
                .min(max_axis)
                .min((MAX_DISPATCH_EVALUATIONS / (u64::from(width) * u64::from(samples))) as u32);
            let width = if width < size { width / 8 * 8 } else { width };
            let height = if height < size {
                height / 8 * 8
            } else {
                height
            };
            if width == 0 || height == 0 {
                return Err(capacity_overflow());
            }
            for y in (0..size).step_by(height as usize) {
                for x in (0..size).step_by(width as usize) {
                    let w = width.min(size - x);
                    let h = height.min(size - y);
                    let work = u64::from(w) * u64::from(h) * u64::from(samples);
                    evaluations = evaluations
                        .checked_add(work)
                        .ok_or_else(capacity_overflow)?;
                    if evaluations > max_evaluations {
                        return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
                            required: evaluations,
                            max: max_evaluations,
                        });
                    }
                    rows.push(SheenRecipe {
                        kind,
                        evaluations: work,
                        groups: [w.div_ceil(8), h.div_ceil(8), 1],
                        parameters: CookParameters {
                            extent_face_mip: [size, size, face, 0],
                            counts_origin: [samples, x, y, mip],
                            source_layout: [0, 0, source[0], source[1]],
                            roughness_misc: [roughness, 0.0, 0.0, 0.0],
                        },
                    });
                }
            }
            Ok(())
        };
        for mip in 0..if cube { CUBE_MIPS } else { 0 } {
            let q = mip as f32 / (CUBE_MIPS - 1) as f32;
            for face in 0..6 {
                add(
                    SheenRecipeKind::Cube,
                    CUBE_SIZE >> mip,
                    mip,
                    face,
                    256,
                    q * q,
                )?;
            }
        }
        if energy_required {
            add(SheenRecipeKind::Energy, ENERGY_SIZE, 0, 0, 1024, 0.0)?;
        }
        let slab = SlabLayout::new(&capabilities.limits, rows.len())?;
        Ok(Self {
            rows,
            slab,
            energy_required,
        })
    }
}
