//! 最近成功编码帧的上传/资源更新查询。
use super::ProductionFrameDiagnostics;
impl ProductionFrameDiagnostics {
    /// 返回本帧场景几何、实例、边界、材质、局部灯表及HDR环境的有效上传字节。
    pub const fn scene_upload_bytes(&self) -> u64 {
        self.uploaded_bounds_bytes
            + self.spatial.uploaded_node_bytes
            + self.uploaded_vertex_bytes
            + self.uploaded_index_bytes
            + self.uploaded_instance_bytes
            + self.uploaded_material_parameter_bytes
            + self.texture_residency.uploaded_sampling_uniform_bytes
            + self.local_lighting.uploaded_light_bytes
            + self.environment.source_uploaded_bytes
            + self.environment.params_uploaded_bytes
    }

    /// 返回本帧编码前是否执行了场景资源更新工作。
    pub const fn has_scene_resource_updates(&self) -> bool {
        self.scene_mesh_rebuilt
            || self.scene_lighting_updated
            || self.scene_upload_bytes() > 0
            || self.scene_buffer_reallocations > 0
            || self.environment.recipe_count > 0
    }
}
