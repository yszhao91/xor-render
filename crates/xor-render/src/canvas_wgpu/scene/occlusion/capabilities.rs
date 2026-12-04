//! 只根据实际Device已获准的限制/格式；不请求额外feature，不改变普通渲染降级。
#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct OcclusionCapabilities {
    pub(in crate::canvas_wgpu::scene) unsupported_reason: Option<&'static str>,
}

impl OcclusionCapabilities {
    pub(in crate::canvas_wgpu::scene) fn new(l: &wgpu::Limits, features: wgpu::Features) -> Self {
        let depth = wgpu::TextureFormat::Depth32Float.guaranteed_format_features(features);
        let hzb = wgpu::TextureFormat::R32Float.guaranteed_format_features(features);
        let reason =
            if l.max_storage_buffers_per_shader_stage < 7
                || l.max_bindings_per_bind_group < 8
                || l.max_bind_groups < 4
                || l.max_storage_buffer_binding_size < 112
            {
                Some("seed选择需要七Storage及四个Raster绑定组")
            } else if l.max_compute_invocations_per_workgroup < 64
                || l.max_compute_workgroup_size_x < 64
                || l.max_compute_workgroup_size_y < 8
                || l.max_compute_workgroups_per_dimension == 0
            {
                Some("seed64及HZB8×8分派未获准")
            } else if l.max_sampled_textures_per_shader_stage < 1
                || l.max_storage_textures_per_shader_stage < 1
                || l.max_uniform_buffers_per_shader_stage < 2
                || l.max_dynamic_uniform_buffers_per_pipeline_layout < 2
                || l.max_uniform_buffer_binding_size < super::super::SCENE_PARAMS_SIZE
                || l.max_vertex_attributes < 5
                || l.max_vertex_buffers < 1
                || l.max_vertex_buffer_array_stride
                    < std::mem::size_of::<super::super::mesh::SceneVertex>() as u32
            {
                Some("depth/HZB真实Shader接口限制未获准")
            } else if !depth.allowed_usages.contains(
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            ) || !hzb.allowed_usages.contains(
                wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            ) {
                Some("Depth32采样或R32Storage格式usage未获准")
            } else {
                None
            };
        Self {
            unsupported_reason: reason,
        }
    }
}
