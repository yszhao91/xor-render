//! 只验证准入真值表；CPU合同不证明实际GPU支持或后端提交次数。
use super::supported;
use wgpu::{Backend, DownlevelFlags, Features, InstanceFlags};

fn pair() -> Features {
    Features::MULTI_DRAW_INDIRECT_COUNT | Features::INDIRECT_FIRST_INSTANCE
}

#[test]
fn enabled_feature_pair_and_actual_indirect_execution_are_both_required() {
    for backend in [Backend::Dx12, Backend::Vulkan] {
        for features in [
            Features::empty(),
            Features::MULTI_DRAW_INDIRECT_COUNT,
            Features::INDIRECT_FIRST_INSTANCE,
        ] {
            assert!(!supported(
                backend,
                features,
                DownlevelFlags::INDIRECT_EXECUTION,
                Some(InstanceFlags::VALIDATION_INDIRECT_CALL)
            ));
        }
        assert!(!supported(
            backend,
            pair(),
            DownlevelFlags::empty(),
            Some(InstanceFlags::VALIDATION_INDIRECT_CALL)
        ));
        assert!(supported(
            backend,
            pair(),
            DownlevelFlags::INDIRECT_EXECUTION,
            Some(InstanceFlags::VALIDATION_INDIRECT_CALL)
        ));
    }
}

#[test]
fn unknown_instance_flags_and_unvalidated_dx12_are_rejected() {
    for backend in [Backend::Dx12, Backend::Vulkan] {
        assert!(!supported(
            backend,
            pair(),
            DownlevelFlags::INDIRECT_EXECUTION,
            None
        ));
    }
    assert!(!supported(
        Backend::Dx12,
        pair(),
        DownlevelFlags::INDIRECT_EXECUTION,
        Some(InstanceFlags::DEBUG | InstanceFlags::VALIDATION)
    ));
    assert!(supported(
        Backend::Vulkan,
        pair(),
        DownlevelFlags::INDIRECT_EXECUTION,
        Some(InstanceFlags::empty())
    ));
}

#[test]
fn unsupported_backend_cannot_claim_native_multi_draw_from_feature_bits() {
    for backend in [
        Backend::Noop,
        Backend::Gl,
        Backend::Metal,
        Backend::BrowserWebGpu,
    ] {
        assert!(!supported(
            backend,
            Features::all(),
            DownlevelFlags::all(),
            Some(InstanceFlags::all())
        ));
    }
}

#[test]
fn pinned_wgpu_default_keeps_indirect_validation_in_this_build() {
    // 29.0.1实际from_build_config在release也保留此位，不能依过期doc注释猜成empty。
    assert!(InstanceFlags::default().contains(InstanceFlags::VALIDATION_INDIRECT_CALL));
}
