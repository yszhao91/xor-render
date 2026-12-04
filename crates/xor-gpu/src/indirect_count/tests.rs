//! 纯准入与原因合同；不证明设备支持、native提交次数或实际GPU图像。
use super::{IndexedIndirectCountReason as Reason, query};
use wgpu::{Backend, DownlevelFlags, Features, InstanceFlags};

#[test]
fn count_admission_requires_owned_features_and_keeps_dx12_fixed_despite_validation() {
    let pair = Features::MULTI_DRAW_INDIRECT_COUNT | Features::INDIRECT_FIRST_INSTANCE;
    let indirect = DownlevelFlags::INDIRECT_EXECUTION;
    let flags = Some(InstanceFlags::VALIDATION_INDIRECT_CALL);
    for backend in [Backend::Dx12, Backend::Vulkan] {
        assert_eq!(
            query::rejection(backend, pair, indirect, None),
            Some(Reason::UnknownInstanceFlags)
        );
        for features in [
            Features::empty(),
            Features::MULTI_DRAW_INDIRECT_COUNT,
            Features::INDIRECT_FIRST_INSTANCE,
        ] {
            assert_eq!(
                query::rejection(backend, features, indirect, flags),
                Some(Reason::MissingRequestedFeatures)
            );
        }
        assert_eq!(
            query::rejection(backend, pair, DownlevelFlags::empty(), flags),
            Some(Reason::IndirectExecutionUnavailable)
        );
    }
    assert!(crate::indirect::supported(
        Backend::Dx12,
        pair,
        indirect,
        flags
    ));
    assert_eq!(
        query::rejection(Backend::Dx12, pair, indirect, flags),
        Some(Reason::Dx12FirstInstanceUnavailable)
    );
    assert_eq!(
        query::rejection(
            Backend::Vulkan,
            pair,
            indirect,
            Some(InstanceFlags::empty())
        ),
        None
    );
    for backend in [
        Backend::Noop,
        Backend::Gl,
        Backend::Metal,
        Backend::BrowserWebGpu,
    ] {
        assert_eq!(
            query::rejection(backend, pair, indirect, flags),
            Some(Reason::UnsupportedBackend)
        );
    }
}

#[test]
fn count_vulkan_limit_preserves_real_bound_and_unavailable_reasons_have_no_capacity() {
    for (limits, expected) in [
        (None, Reason::VulkanAdapterUnavailable),
        (Some((false, u32::MAX)), Reason::VulkanMultiDrawUnavailable),
        (Some((true, 0)), Reason::VulkanLimitTooSmall),
        (Some((true, 1)), Reason::VulkanLimitTooSmall),
    ] {
        let support = query::from_vulkan_limits(limits);
        assert_eq!(support.max_count(), None);
        assert_eq!(support.reason(), expected);
    }
    for actual in [2, 65_535, u32::MAX] {
        let support = query::from_vulkan_limits(Some((true, actual)));
        let copied = support;
        assert_eq!(copied.max_count().map(|value| value.get()), Some(actual));
        assert_eq!(copied.reason(), Reason::Supported);
    }
    let reasons = [
        Reason::Supported,
        Reason::UnknownInstanceFlags,
        Reason::UnsupportedBackend,
        Reason::MissingRequestedFeatures,
        Reason::IndirectExecutionUnavailable,
        Reason::Dx12FirstInstanceUnavailable,
        Reason::VulkanAdapterUnavailable,
        Reason::VulkanMultiDrawUnavailable,
        Reason::VulkanLimitTooSmall,
    ];
    let names: std::collections::HashSet<_> =
        reasons.iter().map(|reason| reason.as_str()).collect();
    assert_eq!(names.len(), reasons.len());
    assert_eq!(Reason::Supported.as_str(), "supported");
    assert_eq!(
        Reason::UnknownInstanceFlags.as_str(),
        "unknown_instance_flags"
    );
    assert!(reasons.iter().all(|reason| !reason.message().is_empty()));
}
