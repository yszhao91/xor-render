//! 新旧宿主共用异步错误收集，实际设备验证失败不会污染下一批创建。
use super::support::{block_on, context};
use crate::GpuErrorScope;

#[test]
#[ignore = "需要实际GPU；统一验收时显式执行"]
fn validation_failure_drains_all_scopes_and_preserves_original_error() {
    let context = context();
    let scope = GpuErrorScope::begin(context.device());
    let candidate = context
        .device()
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("开源异步作用域错误负控"),
            source: wgpu::ShaderSource::Wgsl("invalid shader validation probe".into()),
        });
    let mut observations = Vec::new();
    let failure = block_on(scope.finish_observed(|stage, started| {
        observations.push((stage, started));
    }))
    .unwrap_err();
    drop(candidate);
    assert!(matches!(
        failure.errors().first(),
        Some(wgpu::Error::Validation { .. })
    ));
    assert!(!failure.to_string().is_empty());
    assert_eq!(
        observations,
        [
            ("validation_pop_wait", true),
            ("validation_pop_wait", false),
            ("internal_pop_wait", true),
            ("internal_pop_wait", false),
            ("oom_pop_wait", true),
            ("oom_pop_wait", false),
        ]
    );
    assert!(matches!(
        failure.into_primary(),
        wgpu::Error::Validation { .. }
    ));
    let next = GpuErrorScope::begin(context.device());
    let _valid = context
        .device()
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("错误批之后的正常创建"),
            source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into()),
        });
    block_on(next.finish()).unwrap();
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn native_context_still_requires_thread_safe_ownership() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<crate::GpuContext>();
    assert_send_sync::<crate::GpuFrameEncoder>();
}
