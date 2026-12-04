//! 同次未来来源的全活资源计划；姿态改变仅COW受影响页并Compute该页的dirty对象。
use super::{
    abi::InfluenceRow,
    budget,
    catalog::SkinningSources,
    owners::{SkinPage, SkinResources},
    pose::DerivedPose,
    state::SkinningState,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
    scene::mesh::GeometryCpuPage,
};
use std::sync::{Arc, atomic::Ordering};
mod metadata;
pub(super) struct PlannedJob {
    pub page: usize,
    pub rows: Arc<[InfluenceRow]>,
    pub pose: Arc<DerivedPose>,
    pub rows_owner: Option<super::owners::OwnedBuffer>,
    pub leases: [Option<ResourceLease>; 3],
    pub actor: usize,
    pub groups: [u32; 2],
}
pub(super) enum PlannedPage {
    Reuse(Arc<SkinPage>),
    Create {
        leases: [ResourceLease; 2],
        vertex_count: u32,
        seed: Option<Arc<SkinPage>>,
        initializer: Option<(ResourceLease, [u32; 2])>,
    },
}
pub(in crate::canvas_wgpu) struct SkinningFramePlan {
    pub(super) sources: Arc<SkinningSources>,
    pub(super) morph_leases: Vec<(usize, ResourceLease)>,
    pub(super) morph_owners: Vec<(usize, super::owners::OwnedBuffer)>,
    pub(super) pages: Vec<Option<PlannedPage>>,
    pub(super) jobs: Vec<PlannedJob>,
    pub(super) reuse: Option<Arc<SkinResources>>,
    pub(super) render: bool,
    pub(super) previous: Vec<Option<ResourceLease>>,
    pub(super) metadata: Vec<(usize, bool, super::super::bounds::SceneAabb)>,
    pub(super) reset_metadata: bool,
}
impl SkinningFramePlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        !self.jobs.is_empty()
    }
    pub(in crate::canvas_wgpu) fn dynamic_motion(&self, motion: bool) -> bool {
        self.render && motion && !self.sources.actors.is_empty()
    }
}
impl SkinningState {
    #[expect(
        clippy::too_many_arguments,
        reason = "同次未来来源、实际Device与两原账本及Render恢复语义分别借用，不建立第二权威"
    )]
    pub(super) fn plan(
        &self,
        l: &wgpu::Limits,
        sources: Arc<SkinningSources>,
        cpu: &[GeometryCpuPage],
        geometry: &ResourceBudget,
        tables: &ResourceBudget,
        render: bool,
        recovery: bool,
    ) -> Result<SkinningFramePlan, CanvasRenderError> {
        let mut plan = SkinningFramePlan {
            sources: sources.clone(),
            morph_leases: Vec::new(),
            morph_owners: Vec::new(),
            pages: Vec::new(),
            jobs: Vec::new(),
            reuse: None,
            render,
            previous: Vec::new(),
            metadata: Vec::new(),
            reset_metadata: false,
        };
        if !render || sources.actors.is_empty() {
            return Ok(plan);
        }
        budget::validate(l, false, true, false)?;
        let previous = self.resources.as_ref().filter(|p| {
            !recovery && Arc::ptr_eq(&p.sources, &sources) && p.ready.load(Ordering::Acquire)
        });
        if let Some(old) = previous.filter(|_| self.dirty.is_empty()) {
            plan.reuse = Some(old.clone());
            return Ok(plan);
        }
        plan.reset_metadata = previous.is_none();
        let changed_actors = if previous.is_none() {
            (0..sources.actors.len()).collect::<Vec<_>>()
        } else {
            self.dirty
                .iter()
                .filter_map(|id| sources.by_id.get(id.as_ref()).copied())
                .collect()
        };
        metadata::prepare(self, &mut plan, &sources, changed_actors)?;
        plan.pages
            .try_reserve_exact(cpu.len())
            .map_err(|_| budget::invalid("蒙皮页计划分配失败"))?;
        for (page_index, page) in cpu.iter().enumerate() {
            let source_rows = &sources.pages[page_index];
            if source_rows.is_empty() {
                plan.pages.push(None);
                continue;
            }
            let old = previous
                .and_then(|p| p.pages.get(page_index))
                .and_then(Option::as_ref);
            let changed: Vec<_> = source_rows
                .iter()
                .filter(|rows| {
                    old.is_none() || self.dirty.contains(&sources.actors[rows.actor].object_id)
                })
                .collect();
            if changed.is_empty() {
                plan.pages
                    .push(Some(PlannedPage::Reuse(old.unwrap().clone())));
                continue;
            }
            let vertex_count = u32::try_from(page.vertices.len())
                .map_err(|_| budget::invalid("蒙皮实际顶点数量溢出"))?;
            let positions_bytes = budget::bytes(l, u64::from(vertex_count), 16)?;
            let vertices_bytes = budget::bytes(l, u64::from(vertex_count), 72)?;
            if vertices_bytes > l.max_buffer_size
                || vertices_bytes > l.max_storage_buffer_binding_size
            {
                return Err(budget::invalid("蒙皮实际物理页超过Storage容量"));
            }
            let leases = [
                budget::lease(geometry, vertices_bytes)?,
                budget::lease(geometry, positions_bytes)?,
            ];
            let initializer = old
                .is_none()
                .then(|| {
                    Ok::<_, CanvasRenderError>((
                        budget::lease(tables, 16)?,
                        budget::dispatch(l, vertex_count)?,
                    ))
                })
                .transpose()?;
            plan.pages.push(Some(PlannedPage::Create {
                leases,
                vertex_count,
                seed: old.cloned(),
                initializer,
            }));
            for rows in changed {
                let pose = self.pose_for(&sources.actors[rows.actor]);
                let count = u32::try_from(rows.rows.len())
                    .map_err(|_| budget::invalid("蒙皮影响数量溢出"))?;
                let groups = budget::dispatch(l, count)?;
                let row_bytes = budget::bytes(l, u64::from(count), 64)?;
                let palette_bytes = budget::bytes(l, pose.palette.len() as u64, 64)?;
                let rows_owner = previous
                    .and_then(|p| p.influences.get(page_index))
                    .and_then(|entries| entries.iter().find(|(actor, _)| *actor == rows.actor))
                    .map(|(_, owner)| owner.clone());
                plan.jobs.push(PlannedJob {
                    page: page_index,
                    actor: rows.actor,
                    rows: rows.rows.clone(),
                    pose,
                    leases: [
                        if rows_owner.is_some() {
                            None
                        } else {
                            Some(budget::lease(tables, row_bytes)?)
                        },
                        Some(budget::lease(tables, palette_bytes)?),
                        Some(budget::lease(tables, 16)?),
                    ],
                    rows_owner,
                    groups,
                });
            }
        }
        if let Some(old) = previous {
            plan.morph_owners = old.morphs.clone();
        }
        let mut actors = std::collections::BTreeSet::new();
        for job in &plan.jobs {
            if actors.insert(job.actor) && !plan.morph_owners.iter().any(|(a, _)| *a == job.actor) {
                if let Some(data) = &sources.actors[job.actor].morph.data {
                    let bytes = budget::bytes(l, data.len() as u64, 4)?;
                    plan.morph_leases
                        .push((job.actor, budget::lease(geometry, bytes)?));
                }
            }
        }
        Ok(plan)
    }
}

impl SkinningFramePlan {
    pub(super) fn admit_previous(
        &mut self,
        l: &wgpu::Limits,
        geometry: &ResourceBudget,
        motion: bool,
    ) -> Result<(), CanvasRenderError> {
        if !self.dynamic_motion(motion) {
            return Ok(());
        }
        if let Some(resources) = &self.reuse {
            for page in &resources.pages {
                self.previous.push(
                    page.as_ref()
                        .map(|p| budget::lease(geometry, p.positions.lease.bytes()))
                        .transpose()?,
                );
            }
        } else {
            for page in &self.pages {
                let bytes = page.as_ref().map(|p| match p {
                    PlannedPage::Reuse(p) => p.positions.lease.bytes(),
                    PlannedPage::Create { vertex_count, .. } => u64::from(*vertex_count) * 16,
                });
                self.previous.push(
                    bytes
                        .map(|bytes| {
                            budget::bytes(l, bytes / 16, 16)
                                .and_then(|size| budget::lease(geometry, size))
                        })
                        .transpose()?,
                );
            }
        }
        Ok(())
    }
}
