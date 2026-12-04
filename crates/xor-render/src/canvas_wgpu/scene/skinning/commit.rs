//! 只消费已准入lease；实际mapped初始化不进入普通取消上传journal。
use super::{
    abi::DispatchParams,
    owners::{OwnedBuffer, PendingSkinWork, SkinJob, SkinPage, SkinResources},
    plan::{PlannedPage, SkinningFramePlan},
};
use crate::canvas_wgpu::scene::SceneRenderer;
use std::sync::{Arc, atomic::AtomicBool};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_skinning(
        &mut self,
        device: &wgpu::Device,
        plan: SkinningFramePlan,
    ) {
        if !plan.render {
            self.skinning.pending = None;
            self.skinning.history = None;
            return;
        }
        if self
            .skinning
            .resources
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(&old.sources, &plan.sources))
        {
            self.skinning.poses.retain(|id, entry| {
                plan.sources.by_id.get(id).is_some_and(|actor| {
                    let source = &plan.sources.actors[*actor];
                    entry.mesh_key == source.mesh_key
                        && entry.mesh_revision == source.mesh_revision
                        && Arc::ptr_eq(&entry.pose.source, &source.animation.source)
                })
            });
        }
        if plan.sources.actors.is_empty() {
            self.mesh.dynamic_draw_bounds.clear();
            self.skinning.mirrors.clear();
            self.skinning.resources = None;
            self.skinning.pending = None;
            self.skinning.history = None;
            self.geometry_pages.set_skinning(None);
            return;
        }
        if plan.reset_metadata {
            self.mesh.dynamic_draw_bounds.clear();
            self.skinning.mirrors.clear();
        }
        for (base, mirror, bounds) in plan.metadata {
            self.skinning.mirrors.insert(base, mirror);
            self.mesh.dynamic_draw_bounds.insert(base, bounds);
        }
        let resources = if let Some(reuse) = plan.reuse {
            reuse
        } else {
            let mut pages = Vec::with_capacity(plan.pages.len());
            let mut seeds = Vec::new();
            let mut initializers = Vec::new();
            for (slot, page) in plan.pages.into_iter().enumerate() {
                pages.push(match page {
                    None => None,
                    Some(PlannedPage::Reuse(page)) => Some(page),
                    Some(PlannedPage::Create {
                        leases,
                        vertex_count,
                        seed,
                        initializer,
                    }) => {
                        let [vertices, positions] = leases;
                        let vertices = OwnedBuffer::new(
                            device,
                            "Xor immutable deformed vertices",
                            vertices,
                            wgpu::BufferUsages::VERTEX
                                | wgpu::BufferUsages::STORAGE
                                | wgpu::BufferUsages::COPY_SRC
                                | wgpu::BufferUsages::COPY_DST,
                            None,
                        );
                        let positions = OwnedBuffer::new(
                            device,
                            "Xor immutable deformed positions",
                            positions,
                            wgpu::BufferUsages::STORAGE
                                | wgpu::BufferUsages::COPY_SRC
                                | wgpu::BufferUsages::COPY_DST,
                            None,
                        );
                        if let Some((lease, groups)) = initializer {
                            let params = DispatchParams {
                                words: [vertex_count, groups[0], vertex_count, 0],
                            };
                            initializers.push((
                                slot,
                                OwnedBuffer::new(
                                    device,
                                    "Xor skin GPU rest-position init16",
                                    lease,
                                    wgpu::BufferUsages::UNIFORM,
                                    Some(bytemuck::bytes_of(&params)),
                                ),
                                groups,
                            ));
                        }
                        seeds.push((slot, seed));
                        Some(Arc::new(SkinPage {
                            vertices,
                            positions,
                            vertex_count,
                        }))
                    }
                });
            }
            let page_count = pages.len();
            let mut resources = SkinResources {
                sources: plan.sources.clone(),
                pages,
                ready: AtomicBool::new(false),
                encoded: AtomicBool::new(false),
                influences: vec![Vec::new(); page_count],
                morphs: plan.morph_owners,
            };
            if let Some(old) = self
                .skinning
                .resources
                .as_ref()
                .filter(|old| std::sync::Arc::ptr_eq(&old.sources, &resources.sources))
            {
                resources.influences = old.influences.clone();
            }
            for (actor, lease) in plan.morph_leases {
                let data = plan.sources.actors[actor]
                    .morph
                    .data
                    .as_ref()
                    .expect("实际获准银行");
                resources.morphs.push((
                    actor,
                    OwnedBuffer::new(
                        device,
                        "Xor immutable morph PNT48",
                        lease,
                        wgpu::BufferUsages::STORAGE,
                        Some(bytemuck::cast_slice(data)),
                    ),
                ));
            }
            let jobs = plan
                .jobs
                .into_iter()
                .map(|job| {
                    let [rows, palette, params] = job.leases;
                    let influences = job.rows_owner.unwrap_or_else(|| {
                        OwnedBuffer::new(
                            device,
                            "Xor immutable eight influence rows",
                            rows.expect("冷影响行获准"),
                            wgpu::BufferUsages::STORAGE,
                            Some(bytemuck::cast_slice(&job.rows)),
                        )
                    });
                    if !resources.influences[job.page]
                        .iter()
                        .any(|(actor, _)| *actor == job.actor)
                    {
                        resources.influences[job.page].push((job.actor, influences.clone()));
                    }
                    let count = job.rows.len() as u32;
                    let page = resources.pages[job.page].as_ref().unwrap();
                    let args = DispatchParams {
                        words: [
                            count,
                            job.groups[0],
                            page.vertex_count,
                            job.pose.palette.len() as u32,
                        ],
                    };
                    SkinJob {
                        morph: resources
                            .morphs
                            .iter()
                            .find(|(actor, _)| *actor == job.actor)
                            .map(|(_, b)| b.clone()),
                        page: job.page,
                        groups: job.groups,
                        influences,
                        palette: OwnedBuffer::new(
                            device,
                            "Xor immutable evaluated joint palette",
                            palette.expect("获准palette"),
                            wgpu::BufferUsages::STORAGE,
                            Some(bytemuck::cast_slice(&job.pose.palette)),
                        ),
                        params: OwnedBuffer::new(
                            device,
                            "Xor immutable skin dispatch16",
                            params.expect("获准dispatch参数"),
                            wgpu::BufferUsages::UNIFORM,
                            Some(bytemuck::bytes_of(&args)),
                        ),
                    }
                })
                .collect();
            let resources = Arc::new(resources);
            self.skinning.pending = Some(PendingSkinWork {
                resources: resources.clone(),
                jobs,
                seeds,
                initializers,
            });
            resources
        };
        self.skinning.history =
            (!plan.previous.is_empty()).then(|| super::history::SkinHistoryCandidate {
                resources: resources.clone(),
                previous: Arc::from(
                    plan.previous
                        .into_iter()
                        .map(|lease| {
                            lease.map(|lease| {
                                OwnedBuffer::new(
                                    device,
                                    "Xor private skin submitted previous position",
                                    lease,
                                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                                    Some(&[]),
                                )
                            })
                        })
                        .collect::<Vec<_>>(),
                ),
            });
        self.geometry_pages.set_skinning(Some(resources.clone()));
        self.skinning.resources = Some(resources);
        self.skinning.dirty.clear();
    }
}
