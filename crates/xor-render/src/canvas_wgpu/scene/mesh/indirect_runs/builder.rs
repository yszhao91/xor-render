//! 保持原bin相邻关系；不可跨被过滤项合并，否则固定count会读取中间不兼容Args。
use super::super::{GeometryPageSlot, SceneBatch, SceneMesh};
use super::{IndirectBatchRuns, IndirectRun, RouteRuns, key};
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::RenderAlphaMode;

impl IndirectBatchRuns {
    /// 仅完整冷资源计划且全局first_instance模式获准后调用；不分配GPU或修改输入。
    pub(in crate::canvas_wgpu::scene) fn build(
        mesh: &SceneMesh,
    ) -> Result<Self, CanvasRenderError> {
        let visible_count = count(mesh.base_bins.len())?;
        let lod_count = count(mesh.lod.bins.len())?;
        let mut result = Self::default();
        for bin in 0..visible_count {
            let row = &mesh.base_bins[bin as usize];
            mesh.batches
                .get(row.base_batch as usize)
                .ok_or_else(|| invalid("多绘制目录引用不存在的原材质批次"))?;
            append(
                &mut result.visible,
                mesh,
                bin,
                row.base_batch,
                row.geometry.page,
                !row.geometry.triangles.is_empty(),
                !row.geometry.edges.is_empty(),
            );
            let batch = &mesh.batches[row.base_batch as usize];
            if batch.casts_shadow
                && batch.material.surface.alpha_mode != RenderAlphaMode::Blend
                && !row.geometry.triangles.is_empty()
            {
                // 过滤项不进入范围；不跨缺口合并，以保留原caster Args的连续物理地址。
                push(
                    &mut result.shadows,
                    mesh,
                    bin,
                    row.base_batch,
                    row.geometry.page,
                    false,
                );
            }
        }
        for bin in 0..lod_count {
            let row = &mesh.lod.bins[bin as usize];
            mesh.batches
                .get(row.base_batch as usize)
                .ok_or_else(|| invalid("多绘制LOD目录引用不存在的原材质批次"))?;
            append(
                &mut result.lod,
                mesh,
                bin,
                row.base_batch,
                row.geometry.page,
                !row.geometry.triangles.is_empty(),
                !row.geometry.edges.is_empty(),
            );
        }
        Ok(result)
    }
}

fn append(
    runs: &mut RouteRuns,
    mesh: &SceneMesh,
    bin: u32,
    base_batch: u32,
    page: GeometryPageSlot,
    surface: bool,
    edges: bool,
) {
    let batch = &mesh.batches[base_batch as usize];
    let blend = batch.material.surface.alpha_mode == RenderAlphaMode::Blend;
    if surface && !blend {
        push(&mut runs.surface, mesh, bin, base_batch, page, false);
        if batch.always_shaded {
            push(
                &mut runs.wireframe_surface,
                mesh,
                bin,
                base_batch,
                page,
                false,
            );
        }
    }
    if edges && batch.primitive.is_surface() {
        // 原边线Shader不做Blend过滤；保留单条fallback并切断两侧范围，不能丢边线。
        push(&mut runs.edges, mesh, bin, base_batch, page, blend);
    }
}

fn push(
    runs: &mut Vec<IndirectRun>,
    mesh: &SceneMesh,
    bin: u32,
    base_batch: u32,
    page: GeometryPageSlot,
    single: bool,
) {
    if let Some(last) = runs.last_mut().filter(|_| !single) {
        let previous: &SceneBatch = &mesh.batches[last.base_batch as usize];
        if last.bins.end == bin
            && last.page == page
            && (last.base_batch == base_batch
                || (!mesh.skinning.is_dynamic_batch(last.base_batch as usize)
                    && !mesh.skinning.is_dynamic_batch(base_batch as usize)))
            && key::compatible(previous, &mesh.batches[base_batch as usize])
        {
            last.bins.end = bin + 1;
            return;
        }
    }
    runs.push(IndirectRun {
        bins: bin..bin + 1,
        base_batch,
        page,
    });
}

fn count(length: usize) -> Result<u32, CanvasRenderError> {
    u32::try_from(length).map_err(|_| invalid("多绘制目录项数超过u32范围"))
}

fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_indirect_runs".to_owned(),
        reason,
    }
}
