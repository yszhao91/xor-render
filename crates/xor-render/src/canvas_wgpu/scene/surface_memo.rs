//! 单采样不透明表面在当前像素的有序传递。保持原浮点精度、采样梯度和材质覆盖。
use super::ScenePipelines;
use crate::canvas::CanvasAuxiliaryOutputs;

/// 整屏三张 RGBA32F 的净成本较高，只在显式跨通道实验中启用。
/// 同一进程的后台管线准备和渲染线程必须看到完全一致的资源布局。
pub(super) fn supported(l: &wgpu::Limits) -> bool {
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REQUESTED.get_or_init(|| std::env::var_os("XOR_RENDER_TERRAIN_MEMO").is_some_and(|v| v == "1"))
        && capable(l)
}

pub(super) fn capable(l: &wgpu::Limits) -> bool {
    super::cloud_volume::solar_supported(l)
        && l.max_bindings_per_bind_group >= 19
        && l.max_color_attachments >= 7
        && l.max_color_attachment_bytes_per_sample >= 72
}

pub(super) fn active(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    p.surface_memo
        && p.storage_instances
        && p.scene_msaa.sample_count() == 1
        && taa
        && o.normal_roughness
        && o.motion_vectors
        && o.object_id
}

/// 只接原三层高度核，无额外作者纹理、隐式导数和光学层。避免扩张表面程序资源合同。
pub(super) fn eligible(p: &xor_asset::CompiledMaterialProgram) -> bool {
    use xor_asset::MaterialGraphOperation as Op;
    p.as_graph().is_some_and(|g| {
        g.instructions()
            .iter()
            .any(|n| matches!(n.operation, Op::TerrainHeightWeights { .. }))
            && !g
                .instructions()
                .iter()
                .any(|n| matches!(n.operation, Op::Sample { .. }))
            && xor_xsl::material_fields()
                .iter()
                .filter_map(|d| d.surface)
                .all(|d| d.connected_bit() & 55 != 0 || g.outputs().node(d.field).is_none())
    })
}

mod closure;
#[cfg(test)]
pub(super) use closure::link_receiver;
pub(super) use closure::receiver;

pub(super) fn producer(source: String) -> String {
    source.replace("struct SurfaceValues {", "struct SurfaceValues { @location(4) albedo_metal:vec4<f32>, @location(5) direction_rough:vec4<f32>, @location(6) memo_key:vec4<f32>,")
}
