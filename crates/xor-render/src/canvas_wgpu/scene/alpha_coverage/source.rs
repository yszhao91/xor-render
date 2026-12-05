//! 在原PSO源装配终点增补面积覆盖；低能力/属性入口保留原跨阶段接口。
#[path = "source/fragments.rs"]
mod fragments;
#[path = "source/varyings.rs"]
mod varyings;

pub(in crate::canvas_wgpu::scene) fn supported(device: &wgpu::Device) -> bool {
    super::super::instance_binding::storage_instances(device)
        && device.limits().max_inter_stage_shader_variables >= 14
}

/// 不建第三套设备/材质状态；只借原设备能力和当前已经选择的Storage shader域。
pub(in crate::canvas_wgpu::scene) fn finalize(device: &wgpu::Device, source: &str) -> String {
    compose(source, supported(device))
}

/// 独立CPU/Naga合同使用同生产函数；false必须逐字返回原Hard源。
pub(in crate::canvas_wgpu::scene) fn compose(source: &str, capable: bool) -> String {
    if !capable
        || source.contains("fn coverage_pcg(")
        || !source.contains("var<storage, read> object_metadata:")
        || !source.contains("fn apply_alpha_mask(")
    {
        return source.to_owned();
    }
    let normalized = source.replace("\r\n", "\n");
    let source = varyings::append(&normalized);
    let source = fragments::apply(source);
    format!("{}\n{}", source, include_str!("kernel.wgsl"))
}
