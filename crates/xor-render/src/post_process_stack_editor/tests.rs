//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_tonemap_aces() {
    let effect = TonemapEffect::new(TonemapOperator::ACES);
    let color = Vec3::new(2.0, 2.0, 2.0);
    let result = effect.apply(color);
    assert!(result.x > 0.0 && result.x < 2.0);
}

#[test]
fn test_tonemap_reinhard() {
    let effect = TonemapEffect::new(TonemapOperator::Reinhard);
    let color = Vec3::new(2.0, 2.0, 2.0);
    let result = effect.apply(color);
    assert!(result.x < 1.0);
}

#[test]
fn test_bloom_extract_bright() {
    let bloom = BloomEffect::new();
    let bright = Vec3::new(2.0, 2.0, 2.0);
    let dark = Vec3::new(0.5, 0.5, 0.5);

    let result_bright = bloom.extract_bright(bright);
    let result_dark = bloom.extract_bright(dark);

    assert!(result_bright.length() > 0.0);
    assert_eq!(result_dark, Vec3::ZERO);
}

#[test]
fn test_bloom_blend_additive() {
    let mut bloom = BloomEffect::new();
    bloom.blend_mode = BloomBlendMode::Additive;
    bloom.intensity = 1.0;

    let base = Vec3::new(0.5, 0.5, 0.5);
    let bloom_color = Vec3::new(0.2, 0.2, 0.2);
    let result = bloom.blend(base, bloom_color);

    assert!(result.x > base.x);
}

#[test]
fn test_ssao_compute_occlusion() {
    let ssao = SSAOEffect::new();
    let occlusion = ssao.compute_occlusion(Vec3::ZERO, Vec3::Y);
    assert!((0.0..=1.0).contains(&occlusion));
}

#[test]
fn test_color_grading_brightness() {
    let mut grading = ColorGradingEffect::new();
    grading.brightness = 0.2;

    let color = Vec3::new(0.5, 0.5, 0.5);
    let result = grading.apply(color);

    assert!(result.x > color.x);
}

#[test]
fn test_color_grading_contrast() {
    let mut grading = ColorGradingEffect::new();
    grading.contrast = 1.5;

    let color = Vec3::new(0.5, 0.5, 0.5);
    let result = grading.apply(color);

    assert_eq!(result, color); // 0.5 is neutral for contrast
}

#[test]
fn test_depth_of_field_blur() {
    let dof = DepthOfFieldEffect::new();
    // focus_distance = 10.0, focus_range = 5.0
    // In focus: [5.0, 15.0]
    let blur_near = dof.compute_blur(3.0); // 3.0 is outside focus range
    let blur_focus = dof.compute_blur(10.0); // 10.0 is at focus
    let blur_far = dof.compute_blur(20.0); // 20.0 is outside focus range

    assert!(blur_near > 0.0);
    assert_eq!(blur_focus, 0.0);
    assert!(blur_far > 0.0);
}

#[test]
fn test_post_process_stack_add() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(PostProcessEffect::Tonemap(TonemapEffect::new(
        TonemapOperator::ACES,
    )));
    assert_eq!(stack.effect_count(), 1);
}

#[test]
fn test_post_process_stack_remove() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(PostProcessEffect::Bloom(BloomEffect::new()));
    let removed = stack.remove_effect(0);
    assert!(removed.is_some());
    assert_eq!(stack.effect_count(), 0);
}

#[test]
fn test_post_process_stack_move() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(PostProcessEffect::Tonemap(TonemapEffect::new(
        TonemapOperator::ACES,
    )));
    stack.add_effect(PostProcessEffect::Bloom(BloomEffect::new()));

    stack.move_effect(0, 1);
    assert_eq!(stack.get_effect(0).unwrap().name(), "Bloom");
}

#[test]
fn test_post_process_stack_apply() {
    let mut stack = PostProcessStack::new();
    stack.add_effect(PostProcessEffect::Tonemap(TonemapEffect::new(
        TonemapOperator::Reinhard,
    )));

    let color = Vec3::new(2.0, 2.0, 2.0);
    let result = stack.apply(color);

    assert!(result.x < color.x);
}

#[test]
fn test_editor_add_effects() {
    let mut editor = PostProcessStackEditor::new();
    editor.add_tonemap(TonemapOperator::ACES);
    editor.add_bloom();
    editor.add_ssao();

    assert_eq!(editor.get_stack().effect_count(), 3);
}

#[test]
fn test_editor_remove_effect() {
    let mut editor = PostProcessStackEditor::new();
    editor.add_bloom();
    assert!(editor.remove_effect(0));
    assert_eq!(editor.get_stack().effect_count(), 0);
}

#[test]
fn test_editor_toggle_effect() {
    let mut editor = PostProcessStackEditor::new();
    editor.add_bloom();

    let was_enabled = editor.get_stack().get_effect(0).unwrap().is_enabled();
    editor.toggle_effect(0);
    let is_enabled = editor.get_stack().get_effect(0).unwrap().is_enabled();

    assert_ne!(was_enabled, is_enabled);
}

#[test]
fn test_editor_preview() {
    let mut editor = PostProcessStackEditor::new();
    editor.add_tonemap(TonemapOperator::Reinhard);

    let color = Vec3::new(2.0, 2.0, 2.0);
    let result = editor.preview(color);

    assert!(result.x < color.x);
}

#[test]
fn test_editor_toggle_preview() {
    let mut editor = PostProcessStackEditor::new();
    assert!(editor.is_preview_enabled());

    editor.toggle_preview();
    assert!(!editor.is_preview_enabled());
}
