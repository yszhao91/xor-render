//! 只在冷分页时把真实global顶点对应到actor影响行；保原物理索引顺序。
use super::{abi::InfluenceRow, budget::invalid, catalog::SkinningSources};
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct PageInfluences {
    pub actor: usize,
    pub rows: Arc<[InfluenceRow]>,
}
impl SkinningSources {
    pub(in crate::canvas_wgpu::scene) fn pack_pages(
        &mut self,
        pages: &[super::super::mesh::GeometryCpuPage],
    ) -> Result<(), CanvasRenderError> {
        let mut planned = Vec::new();
        planned
            .try_reserve_exact(pages.len())
            .map_err(|_| invalid("动态页目录分配失败"))?;
        for page in pages {
            let mut groups = std::collections::BTreeMap::<usize, Vec<InfluenceRow>>::new();
            if let Some(source_vertices) = &page.source_vertices {
                let mut counts = std::collections::BTreeMap::<usize, usize>::new();
                for &global in source_vertices {
                    if let Some(actor) = self
                        .actors
                        .iter()
                        .position(|a| a.vertices.contains(&global))
                    {
                        *counts.entry(actor).or_default() += 1;
                    }
                }
                for (actor, count) in counts {
                    let mut rows = Vec::new();
                    rows.try_reserve_exact(count)
                        .map_err(|_| invalid("动态影响缓存分配失败"))?;
                    groups.insert(actor, rows);
                }
                for (physical, &global) in source_vertices.iter().enumerate() {
                    let Some((actor, source)) = self
                        .actors
                        .iter()
                        .enumerate()
                        .find(|(_, a)| a.vertices.contains(&global))
                    else {
                        continue;
                    };
                    let local = global - source.vertices.start;
                    let (primitive_index, primitive) = source
                        .animation
                        .primitives
                        .iter()
                        .enumerate()
                        .find(|(_, p)| {
                            local >= p.vertex_start && local - p.vertex_start < p.vertex_count
                        })
                        .ok_or_else(|| invalid("动态physical顶点缺少真实primitive来源"))?;
                    let mut row = if let Some(skin) = &primitive.skin {
                        let base = *source
                            .bind
                            .skin_offsets
                            .get(skin.skin as usize)
                            .ok_or_else(|| invalid("动态skin palette目录越界"))?;
                        InfluenceRow::new(
                            physical as u32,
                            base,
                            *skin
                                .vertices
                                .get((local - primitive.vertex_start) as usize)
                                .ok_or_else(|| invalid("动态8影响行未与physical顶点配对"))?,
                        )
                    } else {
                        InfluenceRow::rigid(physical as u32, primitive.node)
                    };
                    row.address[2] = source.morph.headers[primitive_index];
                    row.address[3] = local - primitive.vertex_start;
                    groups
                        .get_mut(&actor)
                        .expect("预检页actor计数一致")
                        .push(row);
                }
            }
            planned.push(
                groups
                    .into_iter()
                    .map(|(actor, rows)| PageInfluences {
                        actor,
                        rows: rows.into(),
                    })
                    .collect(),
            );
        }
        self.pages = planned;
        Ok(())
    }
}

impl super::catalog::SkinningSources {
    pub(in crate::canvas_wgpu::scene) fn pack_batches(
        &mut self,
        batches: &[super::super::mesh::SceneBatch],
        indices: &[u32],
    ) {
        self.batches = vec![Vec::new(); self.actors.len()];
        for (base, batch) in batches.iter().enumerate() {
            let Some(global) = indices.get(batch.indices.start as usize) else {
                continue;
            };
            if let Some((actor, source)) = self
                .actors
                .iter()
                .enumerate()
                .find(|(_, a)| a.vertices.contains(global))
            {
                let local = *global - source.vertices.start;
                if let Some((primitive, _)) =
                    source
                        .animation
                        .primitives
                        .iter()
                        .enumerate()
                        .find(|(_, p)| {
                            local >= p.vertex_start && local - p.vertex_start < p.vertex_count
                        })
                {
                    self.batches[actor].push((base, primitive));
                }
            }
        }
    }
}
