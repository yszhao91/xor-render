//! 根据真实设备上限选择原无存储源或完整体采样源，无作者时复用既有64B占位。
use super::BYTES;
pub(in crate::canvas_wgpu::scene) fn supported(l: &wgpu::Limits) -> bool {
    // 原主面最多使用四个FS存储（局部灯行/掩码、材质和命名参数）。Wind已占组0第7槽。
    l.max_storage_buffers_per_shader_stage >= 5
        && l.max_bindings_per_bind_group >= 9
        && l.max_storage_buffer_binding_size >= BYTES
        && l.max_buffer_size >= BYTES
}
pub(in crate::canvas_wgpu::scene) fn layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 8,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(4),
        },
        count: None,
    }
}
const STUB: &str = "fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {return -1.0;}";
pub(in crate::canvas_wgpu::scene) fn compose(source: String, l: &wgpu::Limits) -> String {
    if supported(l) && source.contains(STUB) {
        source.replacen(STUB, include_str!("formation.wgsl"), 1)
    } else {
        source
    }
}

/// 集成材质、统计及受控地形图共用完整资源合同。其它照明族仍使用逐像素积分。
pub(in crate::canvas_wgpu::scene) fn solar_supported(l: &wgpu::Limits) -> bool {
    supported(l)
        && l.max_sampled_textures_per_shader_stage >= 32
        && l.max_bindings_per_bind_group >= 16
}

pub(in crate::canvas_wgpu::scene) fn solar_receiver(
    mut source: String,
    l: &wgpu::Limits,
) -> String {
    if !solar_supported(l) || !source.contains("// XOR_SUN_GRID") {
        return source;
    }
    source = source.replace(
        "cloud_shadow_visibility(input.world_position, directional)",
        "sun_grid_direct(input.world_position, directional)",
    );
    source = source.replace(
        "sun_beam_midpoint(weather_receiver,scene.sky_sun.xyz,lo,hi)",
        "sun_grid_bounce(weather_receiver,scene.sky_sun.xyz,lo,hi)",
    );
    source.push_str(include_str!("sun_grid.wgsl"));
    source.push_str(include_str!("sun_read.wgsl"));
    source
}
