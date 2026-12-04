//! 与真实Cook view及dispatch对应的读写：Cube过滤保守声明全部面。
use super::{
    coverage::{Builder, area, invalid},
    types::{AccessRole, InitializationProof, ResourceAccess},
};
use crate::{
    AccessMode,
    canvas_wgpu::{
        CanvasRenderError,
        scene::environment::{
            dispatch::DiffuseDispatch,
            layout::{
                DFG_SIZE, DIFFUSE_SIZE, PREFILTER_MIPS, PREFILTER_SIZE, PROJECTION_SIZE,
                capacity_overflow,
            },
            recipes::{Recipe, RecipeKind, RecipePlan},
        },
    },
};

impl Builder {
    pub(super) fn recipe(
        &mut self,
        plan: &RecipePlan,
        recipe: &Recipe,
        index: usize,
    ) -> Result<(), CanvasRenderError> {
        let [_, _, cube, levels] = recipe.params.source_layout;
        let [width, height, face, source_mip] = recipe.params.extent_face_mip;
        let [samples, x, y, mip] = recipe.params.counts_origin;
        if source_mip >= levels || face >= 6 || samples == 0 {
            return Err(invalid("环境recipe子资源索引越界"));
        }
        match recipe.kind {
            RecipeKind::Convert => self.read(
                AccessRole::Panorama,
                0,
                None,
                [
                    recipe.params.source_layout[0],
                    recipe.params.source_layout[1],
                ],
                index,
            )?,
            RecipeKind::Mips => {
                if mip != source_mip + 1 {
                    return Err(invalid("空间mip必须读取紧邻上一层"));
                }
                for f in 0..6 {
                    self.read(
                        AccessRole::SourceCube,
                        source_mip,
                        Some(f),
                        [cube >> source_mip; 2],
                        index,
                    )?;
                }
            }
            RecipeKind::Projection => self.read(
                AccessRole::SourceCube,
                source_mip,
                Some(face),
                [PROJECTION_SIZE; 2],
                index,
            )?,
            RecipeKind::Diffuse => {
                for role in [
                    AccessRole::ProjectionRadiance,
                    AccessRole::ProjectionDirections,
                ] {
                    for f in 0..6 {
                        self.read(role, 0, Some(f), [PROJECTION_SIZE; 2], index)?;
                    }
                }
            }
            RecipeKind::Prefilter => {
                for level in 0..levels {
                    for f in 0..6 {
                        self.read(
                            AccessRole::SourceCube,
                            level,
                            Some(f),
                            [cube >> level; 2],
                            index,
                        )?;
                    }
                }
            }
            RecipeKind::Dfg => {}
        }
        let (role, full, target_face) = match recipe.kind {
            RecipeKind::Convert | RecipeKind::Mips if mip < levels => {
                (AccessRole::SourceCube, [cube >> mip; 2], Some(face))
            }
            RecipeKind::Projection if mip == 0 => (
                AccessRole::ProjectionRadiance,
                [PROJECTION_SIZE; 2],
                Some(face),
            ),
            RecipeKind::Diffuse if mip == 0 => (AccessRole::Diffuse, [DIFFUSE_SIZE; 2], Some(face)),
            RecipeKind::Prefilter if mip < PREFILTER_MIPS => (
                AccessRole::Prefilter,
                [PREFILTER_SIZE >> mip; 2],
                Some(face),
            ),
            RecipeKind::Dfg if mip == 0 && face == 0 => (AccessRole::Dfg, [DFG_SIZE; 2], None),
            _ => return Err(invalid("环境recipe目标mip/面不满足派生布局")),
        };
        if [width, height] != full
            || x >= width
            || y >= height
            || recipe.groups[2] != 1
            || recipe.groups[..2].contains(&0)
        {
            return Err(invalid("环境recipe目标坐标或dispatch范围不合法"));
        }
        let scale = if recipe.kind == RecipeKind::Diffuse
            && plan.diffuse_dispatch == DiffuseDispatch::Workgroup64
        {
            1
        } else {
            8
        };
        let tile = [
            recipe.groups[0]
                .checked_mul(scale)
                .ok_or_else(capacity_overflow)?
                .min(width - x),
            recipe.groups[1]
                .checked_mul(scale)
                .ok_or_else(capacity_overflow)?
                .min(height - y),
        ];
        if area(tile)?.checked_mul(u64::from(samples)) != Some(recipe.evaluations) {
            return Err(invalid("环境recipe实际tile与原评估次数不一致"));
        }
        let offset = u64::try_from(index)
            .map_err(|_| capacity_overflow())?
            .checked_mul(plan.slab.stride)
            .ok_or_else(capacity_overflow)?;
        if plan.slab.stride < 64
            || offset
                .checked_add(64)
                .is_none_or(|end| end > plan.slab.bytes)
        {
            return Err(invalid("环境recipe原slab字节范围不完整"));
        }
        self.push(ResourceAccess {
            role: AccessRole::RecipeParameters,
            recipe_index: Some(index),
            mip: 0,
            face: None,
            origin: [u32::try_from(offset).map_err(|_| capacity_overflow())?, 0],
            extent: [64, 1],
            mode: AccessMode::Read,
            initialized_by: Some(InitializationProof::MappedAtCreation),
        });
        let write = ResourceAccess {
            role,
            recipe_index: Some(index),
            mip,
            face: target_face,
            origin: [x, y],
            extent: tile,
            mode: AccessMode::Write,
            initialized_by: None,
        };
        self.write(write.clone(), full, index)?;
        if recipe.kind == RecipeKind::Projection {
            self.write(
                ResourceAccess {
                    role: AccessRole::ProjectionDirections,
                    ..write
                },
                full,
                index,
            )?;
        }
        Ok(())
    }
}
