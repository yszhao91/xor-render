//! 每一级实际单mip source/target，NPOT与低maxGroups条带在创建前完整规划。
use super::{OcclusionProducerError, error::checked_buffer, layout::PyramidLayout};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct HzbParams {
    pub(super) source: [u32; 2],
    pub(super) target: [u32; 2],
    pub(super) origin: [u32; 2],
    pub(super) reserved: [u32; 2],
}
pub(super) struct MipRecipe {
    pub(super) level: u32,
    pub(super) offset: u32,
    pub(super) groups: [u32; 2],
    pub(super) params: HzbParams,
}
pub(super) struct RecipePlan {
    pub(super) recipes: Vec<MipRecipe>,
    pub(super) bytes: u64,
}

impl RecipePlan {
    pub(super) fn new(
        l: &wgpu::Limits,
        pyramid: &PyramidLayout,
    ) -> Result<Self, OcclusionProducerError> {
        let axis = l
            .max_compute_workgroups_per_dimension
            .checked_mul(8)
            .ok_or(OcclusionProducerError::CapacityOverflow)?;
        if axis == 0 {
            return Err(OcclusionProducerError::InvalidInput("HZB分派轴为零"));
        }
        let stride = u64::from(l.min_uniform_buffer_offset_alignment).max(32);
        let mut recipes = Vec::new();
        for (level, &target) in pyramid.mips.iter().enumerate() {
            let source = if level == 0 {
                target
            } else {
                pyramid.mips[level - 1]
            };
            let mut y = 0;
            while y < target[1] {
                let rows = (target[1] - y).min(axis);
                let mut x = 0;
                while x < target[0] {
                    if recipes.len() == super::MAX_MIP_RECIPES {
                        return Err(OcclusionProducerError::InvalidInput(
                            "HZB完整条带超出有界recipe门禁",
                        ));
                    }
                    let columns = (target[0] - x).min(axis);
                    let offset = u64::try_from(recipes.len())
                        .unwrap()
                        .checked_mul(stride)
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or(OcclusionProducerError::CapacityOverflow)?;
                    recipes.push(MipRecipe {
                        level: level as u32,
                        offset,
                        groups: [columns.div_ceil(8), rows.div_ceil(8)],
                        params: HzbParams {
                            source,
                            target,
                            origin: [x, y],
                            reserved: [0; 2],
                        },
                    });
                    x += columns;
                }
                y += rows;
            }
        }
        let bytes = (recipes.len() as u64)
            .checked_mul(stride)
            .ok_or(OcclusionProducerError::CapacityOverflow)?;
        checked_buffer(l, "HZB immutable recipe参数", bytes, false)?;
        if l.max_uniform_buffer_binding_size < 32 {
            return Err(OcclusionProducerError::InvalidInput("HZB参数32B绑定未获准"));
        }
        Ok(Self { recipes, bytes })
    }

    pub(super) fn packed(&self) -> Vec<u8> {
        let mut data = vec![0; self.bytes as usize];
        for recipe in &self.recipes {
            let i = recipe.offset as usize;
            data[i..i + 32].copy_from_slice(bytemuck::bytes_of(&recipe.params));
        }
        data
    }
}
