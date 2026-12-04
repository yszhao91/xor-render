//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_post_process_stack_creation() {
    let stack = PostProcessStack::new();
    assert!(stack.is_enabled());
    assert_eq!(stack.effects().len(), 0);
}

#[test]
fn test_add_effect() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );

    assert_eq!(stack.effects().len(), 1);
    assert_eq!(stack.effects()[0], PostProcessEffect::Bloom);
    assert!(stack.get_params(PostProcessEffect::Bloom).is_some());
}

#[test]
fn test_remove_effect() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );
    stack.remove_effect(PostProcessEffect::Bloom);

    assert_eq!(stack.effects().len(), 0);
    assert!(stack.get_params(PostProcessEffect::Bloom).is_none());
}

#[test]
fn test_effect_order() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );
    stack.add_effect(
        PostProcessEffect::ToneMapping,
        PostProcessParams::ToneMapping(ToneMappingParams::default()),
    );

    assert_eq!(stack.effects()[0], PostProcessEffect::Bloom);
    assert_eq!(stack.effects()[1], PostProcessEffect::ToneMapping);

    // 改变顺序
    stack.set_order(vec![
        PostProcessEffect::ToneMapping,
        PostProcessEffect::Bloom,
    ]);
    assert_eq!(stack.effects()[0], PostProcessEffect::ToneMapping);
    assert_eq!(stack.effects()[1], PostProcessEffect::Bloom);
}

#[test]
fn test_get_params_mut() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );

    if let Some(PostProcessParams::Bloom(params)) = stack.get_params_mut(PostProcessEffect::Bloom) {
        params.intensity = 0.8;
    }

    if let Some(PostProcessParams::Bloom(params)) = stack.get_params(PostProcessEffect::Bloom) {
        assert_eq!(params.intensity, 0.8);
    }
}

#[test]
fn test_enable_disable() {
    let mut stack = PostProcessStack::new();
    assert!(stack.is_enabled());

    stack.set_enabled(false);
    assert!(!stack.is_enabled());

    stack.set_enabled(true);
    assert!(stack.is_enabled());
}

#[test]
fn test_clear() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );
    stack.add_effect(
        PostProcessEffect::ToneMapping,
        PostProcessParams::ToneMapping(ToneMappingParams::default()),
    );

    stack.clear();
    assert_eq!(stack.effects().len(), 0);
}

#[test]
fn test_bloom_params_default() {
    let params = BloomParams::default();
    assert_eq!(params.threshold, 1.0);
    assert_eq!(params.intensity, 0.5);
    assert_eq!(params.blur_radius, 5);
}

#[test]
fn test_tone_mapping_params_default() {
    let params = ToneMappingParams::default();
    assert_eq!(params.tone_mapping_type, ToneMappingType::ACES);
    assert_eq!(params.exposure, 1.0);
}

#[test]
fn test_ssao_params_default() {
    let params = SSAOParams::default();
    assert_eq!(params.radius, 0.5);
    assert_eq!(params.sample_count, 16);
    assert_eq!(params.intensity, 1.0);
    assert_eq!(params.bias, 0.025);
}

#[test]
fn test_multiple_effects() {
    let mut stack = PostProcessStack::new();

    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams::default()),
    );
    stack.add_effect(
        PostProcessEffect::ToneMapping,
        PostProcessParams::ToneMapping(ToneMappingParams::default()),
    );
    stack.add_effect(
        PostProcessEffect::Vignette,
        PostProcessParams::Vignette(VignetteParams::default()),
    );

    assert_eq!(stack.effects().len(), 3);
    assert!(stack.get_params(PostProcessEffect::Bloom).is_some());
    assert!(stack.get_params(PostProcessEffect::ToneMapping).is_some());
    assert!(stack.get_params(PostProcessEffect::Vignette).is_some());
}

#[test]
fn test_duplicate_effect() {
    let mut stack = PostProcessStack::new();

    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams {
            intensity: 0.5,
            ..Default::default()
        }),
    );

    // 再次添加相同效果，应该更新参数而不是重复添加
    stack.add_effect(
        PostProcessEffect::Bloom,
        PostProcessParams::Bloom(BloomParams {
            intensity: 0.8,
            ..Default::default()
        }),
    );

    assert_eq!(stack.effects().len(), 1);
    if let Some(PostProcessParams::Bloom(params)) = stack.get_params(PostProcessEffect::Bloom) {
        assert_eq!(params.intensity, 0.8);
    }
}
