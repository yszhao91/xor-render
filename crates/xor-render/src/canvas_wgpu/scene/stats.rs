//! 最近成功编码帧的事实型统计更新。

use crate::production::{CpuPassTiming, GpuTimingStatus, RenderWorkStats, SceneBufferMemory};

use super::SceneRenderer;

pub(super) struct ResidentResourceStats {
    pub textures: u32,
    pub rejected_textures: u32,
    pub materials: u32,
    pub rejected_materials: u32,
}

impl SceneRenderer {
    pub(super) fn update_diagnostics(
        &mut self,
        pass_timings: Vec<CpuPassTiming>,
        resources: ResidentResourceStats,
        cpu_encode_time_us: u64,
    ) {
        let updates = std::mem::take(&mut self.pending_resource_updates);
        let mut work = RenderWorkStats::default();
        for sample in &pass_timings {
            work += sample.work;
        }
        self.diagnostics.frame_index += 1;
        self.diagnostics.passes = pass_timings.iter().map(|sample| sample.pass).collect();
        self.diagnostics.visible_objects = self.mesh.visible_objects;
        self.diagnostics.shadow_casters = self.mesh.shadow_casters;
        self.diagnostics.active_lights = self.active_lights;
        self.diagnostics.geometry_buffer_memory = self.geometry_memory();
        self.diagnostics.visibility_buffer_memory = self.visibility_memory();
        self.diagnostics.mesh_lod_buffer_memory = self.mesh_lod_memory();
        self.diagnostics.scene_table_buffer_memory = self.instance_buffers.memory(
            self.materials
                .as_ref()
                .map_or(0, |m| m.named_capacity_bytes()),
            self.materials
                .as_ref()
                .map_or(0, |m| m.uniform_capacity_bytes()),
            self.materials
                .as_ref()
                .map_or(0, |m| m.sampling_capacity_bytes()),
        );
        self.diagnostics.local_lighting = self.local_lighting.stats;
        let sampling_capacity = self
            .materials
            .as_ref()
            .map_or(0, |m| m.sampling_capacity_bytes());
        self.diagnostics.texture_residency =
            crate::production::MaterialTextureResidencyDiagnostics {
                requested: self.config.material_texture_residency,
                accepted: self.accepted_material_texture_residency,
                pending: self.config.material_texture_residency
                    != self.accepted_material_texture_residency
                    || self.texture_streaming_pending(),
                sampling_uniform_capacity_bytes: sampling_capacity,
                uploaded_sampling_uniform_bytes: updates.material_sampling_upload_bytes,
            };
        self.update_texture_streaming_diagnostics();
        let textures = self
            .materials
            .as_ref()
            .expect("材质库须先准入")
            .resident_stats();
        let live_textures = self.resident_texture_budget.used_bytes();
        self.diagnostics.resident_texture_memory = crate::production::ResidentTextureMemory {
            recorded: true,
            current_capacity_bytes: textures.current_capacity_bytes,
            live_capacity_bytes: live_textures,
            retained_capacity_bytes: live_textures.saturating_sub(textures.current_capacity_bytes),
            budget_bytes: self.resident_texture_budget.limit_bytes(),
            fallback_capacity_bytes: textures.fallback_capacity_bytes,
            current_asset_capacity_bytes: textures.current_asset_capacity_bytes,
            resource_count: textures.resource_count,
            mip_levels: textures.mip_levels,
        };
        let current_targets = self
            .targets
            .as_ref()
            .map_or(0, |targets| targets.logical_bytes())
            + self
                .surface_identity
                .as_ref()
                .map_or(0, |owner| owner.logical_bytes())
            + self.shadow_families.current_bytes()
            + self.shadow_families.uniform_capacity_bytes()
            + self.view_uniforms.capacity_bytes()
            + self.post.uniform_capacity_bytes()
            + self.screen_ao.current_bytes();
        let live_targets = self.target_budget.used_bytes();
        self.update_shared_surface_diagnostics();
        self.diagnostics.frame_target_memory = crate::production::FrameTargetMemory {
            recorded: true,
            current_capacity_bytes: current_targets,
            live_capacity_bytes: live_targets,
            retained_capacity_bytes: live_targets.saturating_sub(current_targets),
            budget_bytes: self.target_budget.limit_bytes(),
            resource_count: self
                .targets
                .as_ref()
                .map_or(0, |targets| targets.resource_count())
                + self.shadow_families.resource_count(),
            bloom_fallback_shared: self
                .targets
                .as_ref()
                .is_some_and(|targets| targets.bloom_fallback_shared()),
            scene_sample_count: self.targets.as_ref().map_or(0, |t| t.scene_sample_count()),
            msaa_color_capacity_bytes: self
                .targets
                .as_ref()
                .map_or(0, |t| t.msaa_color_capacity_bytes()),
            msaa_depth_capacity_bytes: self
                .targets
                .as_ref()
                .map_or(0, |t| t.msaa_depth_capacity_bytes()),
            spatial_aa_capacity_bytes: self
                .targets
                .as_ref()
                .map_or(0, |targets| targets.spatial_aa_capacity_bytes()),
            shadow_family_count: self.shadow_families.resource_count(),
            shadow_capacity_bytes: self.shadow_families.current_bytes(),
            shadow_csm_family_count: self
                .shadow_families
                .csm_uniform_layout()
                .map_or(0, |u| u.rows()),
            shadow_csm_cascade_count: self
                .shadow_families
                .selector_uniform_layout()
                .map_or(0, |u| u.rows()),
            shadow_csm_params_capacity_bytes: self
                .shadow_families
                .csm_uniform_layout()
                .map_or(0, |u| u.capacity_bytes()),
            shadow_csm_selector_capacity_bytes: self
                .shadow_families
                .selector_uniform_layout()
                .map_or(0, |u| u.capacity_bytes()),
            scene_uniform_capacity_bytes: self.view_uniforms.capacity_bytes(),
            post_uniform_capacity_bytes: self.post.uniform_capacity_bytes(),
        };
        self.diagnostics.draw_calls = work.draw_calls;
        self.diagnostics.triangles = work.submitted_triangles;
        self.diagnostics.work = work;
        self.diagnostics.cpu_pass_timings = pass_timings;
        self.diagnostics.resident_textures = resources.textures;
        self.diagnostics.resident_materials = resources.materials;
        self.diagnostics.resident_meshes = self.asset_meshes.len() as u32;
        self.diagnostics.scene_mesh_rebuilt = updates.mesh_rebuilt;
        self.diagnostics.scene_lighting_updated = updates.lighting_updated;
        self.diagnostics.uploaded_vertex_bytes = updates.vertex_upload_bytes;
        self.diagnostics.uploaded_index_bytes = updates.index_upload_bytes;
        self.diagnostics.uploaded_instance_bytes = updates.instance_upload_bytes;
        self.diagnostics.uploaded_bounds_bytes = updates.bounds_upload_bytes;
        self.diagnostics.visibility_capacity_bytes = self
            .visibility
            .as_ref()
            .and_then(|visibility| visibility.scene.as_ref())
            .map_or(0, |scene| scene.capacity_bytes);
        self.diagnostics.instance_records_updated = updates.instance_records_updated;
        self.diagnostics.instance_write_calls = updates.instance_write_calls;
        self.diagnostics.uploaded_material_parameter_bytes = updates.material_upload_bytes;
        self.diagnostics.material_parameter_write_calls = updates.material_write_calls;
        self.diagnostics.material_parameter_copy_commands = updates.material_copy_commands;
        self.diagnostics.copied_material_parameter_bytes = updates.material_copy_bytes;
        self.diagnostics.material_bind_groups_created = updates.material_bindings_created;
        let (parameter_capacity, parameter_used, parameter_count) =
            self.instance_buffers.material_memory();
        let uniform_parameter_bytes = if self.pipelines.storage_instances {
            0
        } else {
            u64::from(resources.materials) * super::materials::MaterialParameters::BYTE_SIZE
        };
        self.diagnostics.resident_material_parameters = parameter_count;
        self.diagnostics.instance_buffer_update_cpu_ns = updates.instance_buffer_update_cpu_ns;
        self.diagnostics.bounds_buffer_update_cpu_ns = updates.bounds_buffer_update_cpu_ns;
        self.diagnostics.scene_bounds_rebuilt = updates.bounds_rebuilt;
        self.diagnostics.bounds_objects_updated = updates.bounds_objects_updated;
        self.diagnostics.bounds_nodes_visited = updates.bounds_nodes_visited;
        self.diagnostics.spatial = updates.spatial;
        self.diagnostics.hlod = updates.hlod;
        self.diagnostics.preparation = updates.preparation;
        let hierarchy = self
            .visibility
            .as_ref()
            .and_then(|visibility| visibility.scene.as_ref())
            .and_then(|scene| scene.hierarchy.as_ref());
        let (bounds_capacity_bytes, bounds_used_bytes) = self.instance_buffers.bounds_memory();
        self.diagnostics.scene_buffer_memory = SceneBufferMemory {
            cpu_instance_cache_capacity_bytes: self.instance_cache.capacity_bytes(),
            spatial_capacity_bytes: hierarchy.map_or(0, |state| state.gpu_capacity_bytes()),
            cpu_spatial_capacity_bytes: hierarchy.map_or(0, |state| state.cpu_capacity_bytes()),
            bounds_capacity_bytes,
            bounds_used_bytes,
            vertex_capacity_bytes: self
                .diagnostics
                .geometry_buffer_memory
                .vertex_capacity_bytes,
            index_capacity_bytes: self.diagnostics.geometry_buffer_memory.index_capacity_bytes,
            instance_capacity_bytes: self.instance_buffers.capacity_bytes(),
            vertex_used_bytes: self.diagnostics.geometry_buffer_memory.vertex_used_bytes,
            index_used_bytes: self.diagnostics.geometry_buffer_memory.index_used_bytes,
            instance_used_bytes: self.instance_buffers.used_bytes(),
            material_parameter_capacity_bytes: parameter_capacity + uniform_parameter_bytes,
            material_parameter_used_bytes: parameter_used + uniform_parameter_bytes,
            material_sampling_capacity_bytes: sampling_capacity,
            named_parameter_capacity_bytes: self
                .materials
                .as_ref()
                .map_or(0, |m| m.named_capacity_bytes()),
            cpu_geometry_capacity_bytes: (self.mesh.vertices.capacity()
                * std::mem::size_of::<super::mesh::SceneVertex>()
                + self.mesh.indices.capacity() * std::mem::size_of::<u32>()
                + self.mesh.instances.capacity()
                    * std::mem::size_of::<super::mesh::SceneInstance>()
                + self.mesh.material_parameters.capacity()
                    * std::mem::size_of::<super::materials::MaterialParameters>()
                + self.mesh.instance_materials.capacity() * 4)
                as u64
                + self.mesh.inline_parameters.capacity() as u64
                + self.mesh.geometry_page_cpu_capacity_bytes
                + std::mem::size_of_val(self.mesh.named_parameter_cells.as_ref()) as u64,
            cpu_bounds_capacity_bytes: self.bounds.capacity_bytes(),
            cpu_gpu_scene_table_capacity_bytes: self.instance_buffers.cpu_table_capacity_bytes(),
        };
        self.diagnostics.scene_buffer_reallocations = updates.buffer_reallocations;
        self.diagnostics.cpu_encode_time_us = cpu_encode_time_us;
        self.diagnostics.gpu_timing = GpuTimingStatus::Unavailable;
        self.diagnostics
            .capabilities
            .degradations
            .retain(|entry| !entry.starts_with("纹理资产验证失败："));
        if resources.rejected_textures > 0 {
            self.diagnostics.capabilities.degradations.push(format!(
                "纹理资产验证失败：{} 个，已使用回退纹理",
                resources.rejected_textures
            ));
        }
        self.diagnostics
            .capabilities
            .degradations
            .retain(|entry| !entry.starts_with("材质资产解析失败："));
        if resources.rejected_materials > 0 {
            self.diagnostics.capabilities.degradations.push(format!(
                "材质资产解析失败：{} 个，已使用对象内联材质",
                resources.rejected_materials
            ));
        }
    }
}
