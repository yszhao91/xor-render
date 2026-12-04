//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_bloom_params_default() {
    let params = BloomParams::default();
    assert_eq!(params.intensity, 1.0);
    assert_eq!(params.threshold, 1.0);
    assert_eq!(params.radius, 5.0);
    assert_eq!(params.blur_passes, 5);
}

#[test]
fn test_tone_mapping_params_default() {
    let params = ToneMappingParams::default();
    assert_eq!(params.operator, ToneMappingOperator::AcesFilmic);
    assert_eq!(params.exposure, 1.0);
    assert_eq!(params.white_point, 11.2);
}

#[test]
fn test_color_grading_params_default() {
    let params = ColorGradingParams::default();
    assert_eq!(params.saturation, 1.0);
    assert_eq!(params.contrast, 1.0);
    assert_eq!(params.brightness, 0.0);
    assert_eq!(params.temperature, 0.0);
    assert_eq!(params.tint, 0.0);
}

#[test]
fn test_vignette_params_default() {
    let params = VignetteParams::default();
    assert_eq!(params.intensity, 0.5);
    assert_eq!(params.smoothness, 0.5);
    assert_eq!(params.roundness, 1.0);
}

#[test]
fn test_chromatic_aberration_params_default() {
    let params = ChromaticAberrationParams::default();
    assert_eq!(params.intensity, 0.01);
    assert_eq!(params.samples, 3);
}

#[test]
fn test_film_grain_params_default() {
    let params = FilmGrainParams::default();
    assert_eq!(params.intensity, 0.1);
    assert_eq!(params.size, 1.0);
    assert!(!params.colored);
}

#[test]
fn test_post_process_stack_empty() {
    let stack = PostProcessStack::new();
    assert!(!stack.has_effects());
    assert_eq!(stack.enabled_effects().len(), 0);
}

#[test]
fn test_post_process_stack_with_bloom() {
    let stack = PostProcessStack::new().with_bloom(BloomParams::default());
    assert!(stack.has_effects());
    assert_eq!(stack.enabled_effects().len(), 1);
    assert_eq!(stack.enabled_effects()[0], PostProcessEffect::Bloom);
}

#[test]
fn test_post_process_stack_multiple_effects() {
    let stack = PostProcessStack::new()
        .with_bloom(BloomParams::default())
        .with_tone_mapping(ToneMappingParams::default())
        .with_vignette(VignetteParams::default());

    assert!(stack.has_effects());
    assert_eq!(stack.enabled_effects().len(), 3);
    assert!(stack.enabled_effects().contains(&PostProcessEffect::Bloom));
    assert!(stack
        .enabled_effects()
        .contains(&PostProcessEffect::ToneMapping));
    assert!(stack
        .enabled_effects()
        .contains(&PostProcessEffect::Vignette));
}

#[test]
fn test_post_process_stack_all_effects() {
    let stack = PostProcessStack::new()
        .with_bloom(BloomParams::default())
        .with_tone_mapping(ToneMappingParams::default())
        .with_color_grading(ColorGradingParams::default())
        .with_vignette(VignetteParams::default())
        .with_chromatic_aberration(ChromaticAberrationParams::default())
        .with_film_grain(FilmGrainParams::default());

    assert!(stack.has_effects());
    assert_eq!(stack.enabled_effects().len(), 6);
}
