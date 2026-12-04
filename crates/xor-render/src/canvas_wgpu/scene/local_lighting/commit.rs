//! 按通过预检的帧计划装配灯表、目录与主图绑定。
use super::{super::SceneRenderer, LightFramePlan};
use crate::{canvas_wgpu::uploads::FrameUploads, production::LocalLightingDiagnostics};
impl SceneRenderer {
    /// 所有写入使用当前编码器；共享mask在clear→Compute→HDR顺序内复用。
    pub(in crate::canvas_wgpu) fn commit_light_frame(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mut plan: LightFramePlan,
    ) {
        assert!(!plan.recovery_seed_pending, "恢复必须先消费已准入种子");
        let allocations = plan
            .allocations
            .take()
            .expect("真实GPU提交使用纯准入同版票据");
        assert!(allocations.seed.is_none(), "恢复种子必须已移交reset");
        let mut view_tickets = allocations.views.into_iter();
        self.local_lighting.stats = LocalLightingDiagnostics::default();
        self.local_lighting.stats.worst_case_tile_writes = plan.worst_case_writes;
        if let Some(table) = plan.table {
            let lease = allocations.table;
            self.local_lighting.stats.uploaded_light_bytes = self
                .local_lighting
                .table
                .commit(device, encoder, uploads, table, lease);
        }
        self.local_lighting.stats.source_local_lights = self.local_lighting.table.rows.len() as u32;
        self.local_lighting.stats.uniform_local_lights =
            self.local_lighting.stats.source_local_lights.min(4);
        self.local_lighting.stats.light_table_capacity_bytes = self.local_lighting.table.capacity;
        if plan.views.is_empty() {
            self.local_lighting.views.clear();
            self.local_lighting.bindings.clear();
            self.local_lighting.depths.clear();
            self.local_lighting.base_binding = None;
            drop(plan.reservation);
            self.local_lighting.retain_resources(uploads);
            self.local_lighting.update_budget_stats();
            return;
        }
        let compute = self
            .local_lighting
            .compute
            .as_ref()
            .expect("多灯能力已预检");
        let mut bindings_changed =
            self.local_lighting.base_binding.as_ref() != Some(&self.uniform_bind_group);
        let view_count = plan.views.len();
        self.local_lighting.views.truncate(view_count);
        for (slot, view_plan) in plan.views.into_iter().enumerate() {
            let tickets = view_tickets.next().expect("view与票据一一对应");
            if plan.reused_views[slot] {
                let view = &mut self.local_lighting.views[slot];
                assert!(view.reuse(view_plan, &self.local_lighting.table.buffer));
            } else {
                let mut view = compute.create_budgeted_view(
                    device,
                    &plan.params[slot],
                    &self.local_lighting.table.buffer,
                    tickets.main,
                );
                if let Some(layout) = view_plan.directory {
                    let program = self
                        .local_lighting
                        .directory_program
                        .as_ref()
                        .expect("四个目录PSO已共同获准");
                    view.directory =
                        Some(super::super::light_clusters::DirectoryResources::create(
                            device,
                            program,
                            layout,
                            view_plan.words,
                            &view.mask,
                            tickets.directory.expect("scratch/slab同版收费"),
                        ));
                }
                if slot < self.local_lighting.views.len() {
                    self.local_lighting.views[slot] = view;
                } else {
                    self.local_lighting.views.push(view);
                }
                bindings_changed = true;
            }
            compute.write_validated_params(
                encoder,
                uploads,
                &self.local_lighting.views[slot],
                &plan.params[slot],
            );
        }
        if bindings_changed || self.local_lighting.bindings.len() != view_count {
            self.local_lighting.bindings = self
                .local_lighting
                .views
                .iter()
                .map(|view| {
                    super::super::instance_binding::lit_scene_bind_group(
                        device,
                        &self.pipelines,
                        &self.view_uniforms,
                        &self.instance_buffers,
                        &self.local_lighting.table.buffer,
                        &view.mask,
                        Some([&self.local_lighting.table.lease, view.mask_lease()]),
                    )
                })
                .collect();
            self.local_lighting.stats.bind_groups_created = view_count as u32;
            self.local_lighting.base_binding = Some(self.uniform_bind_group.clone());
        }
        self.local_lighting.stats.depth_clustering = plan.depths.iter().any(Option::is_some);
        self.local_lighting.stats.depth_slices = self
            .local_lighting
            .views
            .first()
            .map_or(0, |v| v.plan.z_slices);
        self.local_lighting.depths = plan.depths;
        self.local_lighting.stats.forward_plus = true;
        self.local_lighting.stats.compute_dispatches = self
            .local_lighting
            .views
            .iter()
            .map(|v| {
                1 + v
                    .plan
                    .directory
                    .map_or(0, |d| (2 * d.level_count + 1) as u32)
            })
            .sum();
        self.local_lighting.stats.directory_views = self
            .local_lighting
            .views
            .iter()
            .filter(|v| v.directory.is_some())
            .count() as u32;
        self.local_lighting.stats.directory_scratch_bytes = self
            .local_lighting
            .views
            .iter()
            .filter_map(|v| v.directory.as_ref())
            .map(|d| d.scratch.size())
            .sum();
        self.local_lighting.stats.directory_uniform_bytes = self
            .local_lighting
            .views
            .iter()
            .filter_map(|v| v.directory.as_ref())
            .map(|d| d.uniform.size())
            .sum();
        self.local_lighting.stats.tile_mask_capacity_bytes = self
            .local_lighting
            .views
            .iter()
            .map(|v| v.mask.size())
            .sum();
        debug_assert_eq!(plan.reservation.remaining_bytes(), 0);
        drop(plan.reservation);
        self.local_lighting.retain_resources(uploads);
        self.local_lighting.update_budget_stats();
    }
}
