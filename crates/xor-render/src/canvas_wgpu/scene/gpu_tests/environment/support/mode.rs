//! 只供验收进程选择；没有产品运行时环境变量，不在Rust进程修改环境。
use super::super::*;
use std::sync::OnceLock;

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn requested_lanes() -> Option<u32> {
    static REQUESTED: OnceLock<Option<u32>> = OnceLock::new();
    *REQUESTED.get_or_init(|| match std::env::var("XOR_E37_DIFFUSE_LANES") {
        Err(std::env::VarError::NotPresent) => None,
        Ok(value) if value == "1" => Some(1),
        Ok(value) if value == "64" => Some(64),
        other => panic!("验收XOR_E37_DIFFUSE_LANES只允许1/64或未设置：{other:?}"),
    })
}

/// HDR实际Cook成功后，未force的版本必须精确遵守生产能力策略，不能接受任意变体。
pub(super) fn expected_lanes(device: &wgpu::Device) -> u32 {
    requested_lanes().unwrap_or_else(|| {
        let limits = device.limits();
        if limits.max_compute_workgroup_storage_size >= 1024
            && limits.max_compute_workgroups_per_dimension >= 32
        {
            64
        } else {
            1
        }
    })
}

pub(super) fn apply_requested(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    let Some(lanes) = requested_lanes() else {
        return;
    };
    let before = renderer.scene.environment.stats();
    let result = renderer
        .scene
        .environment
        .test_force_diffuse_workgroup_lanes(lanes);
    if let Err(error) = result {
        let after = renderer.scene.environment.stats();
        support::save_report(
            &format!("e37-requested-lanes{lanes}-failure"),
            serde_json::json!({
                "requested_lanes":lanes,"actual_device_limits":format!("{:?}",device.limits()),
                "before":before,"after":after,"error":error.to_string(),
                "state_unchanged":before==after,"logical_capacity_not_vram":true,
                "silent_fallback":false,
            }),
        );
        assert_eq!(before, after, "失败force不得变更状态/容量");
        panic!("实际设备不能执行所请求的E37变体：{error}");
    }
}
