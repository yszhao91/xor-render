//! 遮蔽另占一个片元只读表；无相应能力的设备仍可使用无区域作者的原场景。
pub(in crate::canvas_wgpu::scene) fn supported(l: &wgpu::Limits) -> bool {
    l.max_bindings_per_bind_group >= 10
        && l.max_storage_buffers_per_shader_stage >= 6
        && l.max_storage_buffer_binding_size >= 64
        && l.max_buffer_size >= 64
}
pub(in crate::canvas_wgpu::scene) fn layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 9,
        ..super::super::cloud_volume::layout_entry()
    }
}
const STUB: &str = include_str!("stub.wgsl");
pub(in crate::canvas_wgpu::scene) fn compose(source: String, limits: &wgpu::Limits) -> String {
    // 主材质和AOV会先归一化换行；粒子保留检出时的行尾。只匹配完整单行函数本体。
    let stub = STUB.trim_end();
    if supported(limits) && source.contains(stub) {
        source.replacen(stub, include_str!("mask.wgsl"), 1)
    } else {
        source
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelter_link_survives_host_line_ending_normalization_and_retains_low_limit_stub() {
        let capable = wgpu::Limits::default();
        assert!(supported(&capable));
        let mut low = capable.clone();
        low.max_storage_buffers_per_shader_stage = 0;
        for eol in ["\n", "\r\n", ""] {
            let host = format!("{}{}", STUB.trim_end(), eol);
            let linked = compose(host.clone(), &capable);
            assert!(linked.contains("@binding(9) var<storage, read> weather_shelters"));
            assert!(!linked.contains(STUB.trim_end()));
            assert_eq!(compose(host.clone(), &low), host);
        }
    }
}
