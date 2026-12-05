//! 冷目录按真实程序摘要收集需求；稳定帧仅借同一Arc，不按实例分派Shader。
use super::{directory::error, AuthorProgramDirectory};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{scene::mesh::SceneMesh, views::FrameViewsPlan, CanvasRenderError},
};
use std::sync::Arc;
use xor_asset::CompiledMaterialProgram;
#[cfg(test)]
mod capacity_tests;
mod demand;
pub(in crate::canvas_wgpu) use demand::{AuthorRasterRole, AuthorSceneDemand, AuthorVariantKey};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ProgramUse {
    family: usize,
    program: [u8; 32],
    controlled: bool,
    profiles: u8,
    raster: [u8; 2],
    transparent: [u8; 2],
    static_surface: [u8; 2],
    wind_surface: [u8; 2],
    // 静态与风动画投影各自的真实光栅变体，由冷批次一次计算。
    shadow_raster: [u8; 2],
}
pub(in crate::canvas_wgpu::scene) struct AuthorMeshPrograms {
    pub directory: Arc<AuthorProgramDirectory>,
    uses: Vec<ProgramUse>,
    usage_digest: [u8; 32],
}
impl AuthorMeshPrograms {
    /// 程序身份已在合批前进入MaterialBindingKey；此处只构造冷需求和局部presence。
    pub(in crate::canvas_wgpu::scene) fn prepare(
        mesh: &mut SceneMesh,
        _storage: bool,
    ) -> Result<(), CanvasRenderError> {
        if mesh.material_programs.len() != mesh.material_parameters.len() {
            return Err(error("程序和材质参数目录必须同版对齐"));
        }
        // 全内建场景保持空状态，避免按材质行数预分配随后丢弃的空目录。
        if !mesh.material_programs.iter().any(Option::is_some) {
            for row in &mut mesh.material_parameters {
                row.optics[2] = 0.0;
            }
            mesh.author_programs = None;
            return Ok(());
        }
        let directory = AuthorProgramDirectory::from_programs(
            mesh.material_programs
                .iter()
                .filter_map(Option::as_ref)
                .cloned(),
        )?;
        for (row, program) in mesh
            .material_parameters
            .iter_mut()
            .zip(&mesh.material_programs)
        {
            row.optics[2] = f32::from(program.is_some());
        }
        let mut uses = Vec::new();
        let capacity = mesh
            .batches
            .len()
            .checked_mul(2)
            .ok_or_else(|| error("程序需求容量溢出"))?;
        uses.try_reserve_exact(capacity)
            .map_err(|_| error("程序需求容量分配失败"))?;
        for (batch_index, batch) in mesh.batches.iter().enumerate() {
            let Some(program) = batch.material_key.program_digest() else {
                continue;
            };
            let family = super::super::pipeline::main_layers::key(&batch.material_key, false) & 399;
            let profiles = u8::from(batch.draw_domain.visible_in(RenderCanvasProfile::Scene3D))
                | (u8::from(batch.draw_domain.visible_in(RenderCanvasProfile::Game)) << 1);
            let surface = batch.primitive.is_surface()
                && batch.draw_domain == super::super::mesh::SceneDrawDomain::Scene
                && batch.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend;
            let mask = super::super::pipeline::main_layers::raster_mask(Some(mesh), batch_index);
            let raster = std::array::from_fn(|profile| {
                if profiles & (1 << profile) != 0 {
                    mask
                } else {
                    0
                }
            });
            let transparent = raster.map(|m| {
                if batch.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend {
                    m
                } else {
                    0
                }
            });
            let usage = ProgramUse {
                shadow_raster: {
                    let mut roles = [0; 2];
                    if batch.casts_shadow
                        && !batch.hlod_proxy
                        && !batch.indices.is_empty()
                        && batch.material.surface.alpha_mode
                            == crate::production::RenderAlphaMode::Mask
                        && batch.material.surface.mask_coverage
                            == xor_asset::MaterialMaskCoverage::HardCutoff
                        && directory
                            .get(&program)
                            .is_some_and(|p| super::program_has_mask(p))
                    {
                        roles[usize::from(batch.wind_recipe.is_some())] = mask;
                    }
                    roles
                },
                family,
                program,
                profiles,
                controlled: batch.material_key.control_key().is_some(),
                raster: raster.map(|m| {
                    if batch.material.surface.alpha_mode
                        != crate::production::RenderAlphaMode::Blend
                    {
                        m
                    } else {
                        0
                    }
                }),
                transparent,
                static_surface: raster.map(|m| {
                    if surface && batch.wind_recipe.is_none() {
                        m
                    } else {
                        0
                    }
                }),
                wind_surface: raster.map(|m| {
                    if surface && batch.wind_recipe.is_some() {
                        m
                    } else {
                        0
                    }
                }),
            };
            uses.push(usage);
            if family & 4 != 0 {
                uses.push(ProgramUse {
                    family: family & !4,
                    ..usage
                });
            }
        }
        uses.sort_unstable();
        // 同来源不同batch的profile/Surface资格合并，不保留重复需求或堆节点。
        let mut unique = 0;
        for index in 0..uses.len() {
            let value = uses[index];
            if unique > 0
                && (
                    uses[unique - 1].family,
                    uses[unique - 1].program,
                    uses[unique - 1].controlled,
                ) == (value.family, value.program, value.controlled)
            {
                let last = &mut uses[unique - 1];
                last.profiles |= value.profiles;
                for profile in 0..2 {
                    last.raster[profile] |= value.raster[profile];
                    last.transparent[profile] |= value.transparent[profile];
                    last.static_surface[profile] |= value.static_surface[profile];
                    last.wind_surface[profile] |= value.wind_surface[profile];
                    last.shadow_raster[profile] |= value.shadow_raster[profile];
                }
            } else {
                uses[unique] = value;
                unique += 1;
            }
        }
        uses.truncate(unique);
        let usage_digest = Self::digest(&uses);
        mesh.author_programs = (!directory.is_empty()).then(|| {
            Arc::new(Self {
                directory,
                uses,
                usage_digest,
            })
        });
        Ok(())
    }
    fn digest(uses: &[ProgramUse]) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"xor-author-cold-uses-v3\0");
        hash.update((uses.len() as u64).to_le_bytes());
        for usage in uses {
            hash.update((usage.family as u64).to_le_bytes());
            hash.update(usage.program);
            hash.update([u8::from(usage.controlled), usage.profiles]);
            hash.update(usage.raster);
            hash.update(usage.transparent);
            hash.update(usage.static_surface);
            hash.update(usage.wind_surface);
            hash.update(usage.shadow_raster);
        }
        hash.finalize().into()
    }
    /// 已保留逻辑几何与新增冷metadata联合门；不把共享Program深拷贝计入。
    pub(in crate::canvas_wgpu::scene) fn preflight(
        mesh: &SceneMesh,
        limit: u64,
    ) -> Result<(), CanvasRenderError> {
        if !mesh.material_programs.iter().any(Option::is_some) {
            return Ok(());
        }
        let count = mesh
            .batches
            .len()
            .checked_mul(2)
            .ok_or_else(|| error("程序需求容量溢出"))?;
        let uses = count
            .checked_mul(std::mem::size_of::<ProgramUse>())
            .ok_or_else(|| error("程序需求字节溢出"))?;
        let directory = mesh
            .material_programs
            .len()
            .checked_mul(std::mem::size_of::<Arc<CompiledMaterialProgram>>())
            .ok_or_else(|| error("程序目录字节溢出"))?;
        let metadata = uses
            .checked_add(directory)
            .and_then(|n| {
                n.checked_add(std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>())
            })
            .and_then(|n| {
                n.checked_add(
                    std::mem::size_of::<AuthorProgramDirectory>()
                        + 2 * std::mem::size_of::<usize>(),
                )
            })
            .ok_or_else(|| error("程序metadata联合容量溢出"))? as u64;
        let current = super::super::cpu_preparation::mesh_capacity_bytes(mesh);
        let required = current
            .checked_add(metadata)
            .ok_or_else(|| error("程序metadata联合容量溢出"))?;
        if required > limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "SceneCPU几何/作者程序metadata联合容量",
                required_bytes: required,
                max_bytes: limit,
            });
        }
        Ok(())
    }
    /// 仅拥有的冷Vec与目录结构计费；共享CompiledProgram/IR由原资产Owner持有。
    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        ((std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>()) as u64)
            .saturating_add(
                (self.uses.capacity() as u64)
                    .saturating_mul(std::mem::size_of::<ProgramUse>() as u64),
            )
            .saturating_add(self.directory.capacity_bytes())
    }
    fn uses_for(&self, family: usize) -> &[ProgramUse] {
        let start = self.uses.partition_point(|u| u.family < family);
        let end = self.uses.partition_point(|u| u.family <= family);
        &self.uses[start..end]
    }
    pub(in crate::canvas_wgpu) fn demand(
        self: &Arc<Self>,
        views: &FrameViewsPlan,
        actual: super::super::pipeline::MainLayerDemand,
    ) -> AuthorSceneDemand {
        let profiles = views.views().iter().fold(0, |mask, v| {
            mask | match v.profile {
                RenderCanvasProfile::Scene3D => 1,
                RenderCanvasProfile::Game => 2,
                // 与MainLayerDemand一致：非Game入口沿Scene3D冷资格，包含CAD/工具预览。
                _ => 1,
            }
        });
        AuthorSceneDemand {
            active: !views.views().is_empty(),
            directory: Some(self.directory.clone()),
            source: Some(self.clone()),
            families: actual.families,
            profiles,
            wind_only: false,
        }
    }
}
