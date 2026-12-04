//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_tonemapper_creation() {
    let tm = Tonemapper::new(TonemapOperator::ACES);
    assert_eq!(tm.operator, TonemapOperator::ACES);
    assert_eq!(tm.exposure, 1.0);
}

#[test]
fn test_aces_tonemap() {
    let tm = Tonemapper::new(TonemapOperator::ACES);
    let color = Vec3::new(2.0, 2.0, 2.0);
    let result = tm.tonemap(color);
    assert!(result.x <= 1.0 && result.y <= 1.0 && result.z <= 1.0);
}

#[test]
fn test_reinhard_tonemap() {
    let tm = Tonemapper::new(TonemapOperator::Reinhard);
    let color = Vec3::new(5.0, 5.0, 5.0);
    let result = tm.tonemap(color);
    assert!(result.x < 1.0 && result.y < 1.0 && result.z < 1.0);
}

#[test]
fn test_bloom_creation() {
    let bloom = BloomPass::new(1.0, 0.5, 5);
    assert_eq!(bloom.threshold, 1.0);
    assert_eq!(bloom.intensity, 0.5);
    assert_eq!(bloom.blur_passes, 5);
}

#[test]
fn test_bloom_extract_bright() {
    let bloom = BloomPass::new(1.0, 0.5, 5);
    let bright = Vec3::new(2.0, 2.0, 2.0);
    let result = bloom.extract_bright(bright);
    assert!(result.length() > 0.0);
}

#[test]
fn test_bloom_extract_dark() {
    let bloom = BloomPass::new(1.0, 0.5, 5);
    let dark = Vec3::new(0.5, 0.5, 0.5);
    let result = bloom.extract_bright(dark);
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn test_bloom_gaussian_weight() {
    let bloom = BloomPass::new(1.0, 0.5, 5);
    let w1 = bloom.gaussian_weight(0.0, 1.0);
    let w2 = bloom.gaussian_weight(1.0, 1.0);
    assert!(w1 > w2); // 中心权重更大
}

#[test]
fn test_bloom_downsample_chain() {
    let mut bloom = BloomPass::new(1.0, 0.5, 5);
    bloom.create_downsample_chain(1024, 4);
    assert_eq!(bloom.downsample_levels(), 4);
}

#[test]
fn test_ssao_creation() {
    let ssao = SSAOPass::new(16, 0.5);
    assert_eq!(ssao.sample_count, 16);
    assert_eq!(ssao.radius, 0.5);
    assert_eq!(ssao.kernel.len(), 16);
}

#[test]
fn test_ssao_kernel_hemisphere() {
    let ssao = SSAOPass::new(32, 1.0);
    // 检查所有采样点在半球内
    for sample in &ssao.kernel {
        assert!(sample.z >= 0.0); // Z分量非负
        assert!(sample.length() <= 1.0); // 在单位球内
    }
}

#[test]
fn test_ssao_occlusion() {
    let ssao = SSAOPass::new(16, 0.5);
    let occ1 = ssao.compute_occlusion(0.5, 1.0);
    let occ2 = ssao.compute_occlusion(1.5, 1.0);
    assert!(occ1 > 0.0); // 有遮蔽
    assert_eq!(occ2, 0.0); // 无遮蔽
}

#[test]
fn test_taa_creation() {
    let taa = TAAPass::new();
    assert_eq!(taa.jitter_pattern.len(), 16);
    assert_eq!(taa.jitter_index, 0);
}

#[test]
fn test_taa_jitter_pattern() {
    let taa = TAAPass::new();
    let jitter = taa.get_jitter();
    assert!(jitter.x >= -1.0 && jitter.x <= 1.0);
    assert!(jitter.y >= -1.0 && jitter.y <= 1.0);
}

#[test]
fn test_taa_advance_frame() {
    let mut taa = TAAPass::new();
    let j1 = taa.get_jitter();
    taa.advance_frame();
    let j2 = taa.get_jitter();
    assert_ne!(j1, j2);
}

#[test]
fn test_taa_blend() {
    let taa = TAAPass::new();
    let current = Vec3::new(1.0, 1.0, 1.0);
    let history = Vec3::new(0.0, 0.0, 0.0);
    let result = taa.blend(current, history);
    assert!(result.x > 0.0 && result.x < 1.0);
}

#[test]
fn test_taa_motion_vector() {
    let taa = TAAPass::new();
    let current = Vec2::new(1.0, 1.0);
    let previous = Vec2::new(0.5, 0.5);
    let motion = taa.compute_motion_vector(current, previous);
    assert_eq!(motion, Vec2::new(0.5, 0.5));
}

#[test]
fn test_hdr_config() {
    let config = HDRConfig::new();
    assert!(config.enabled);
    assert!(config.auto_exposure);
}

#[test]
fn test_auto_exposure() {
    let config = HDRConfig::new();
    let exposure = config.compute_auto_exposure(0.5, 0.016);
    assert!(exposure > 0.0);
}

#[test]
fn test_pipeline_creation() {
    let pipeline = PostProcessPipeline::new();
    assert!(pipeline.bloom.is_none());
    assert!(pipeline.ssao.is_none());
    assert!(pipeline.taa.is_none());
}

#[test]
fn test_pipeline_enable_bloom() {
    let mut pipeline = PostProcessPipeline::new();
    pipeline.enable_bloom(1.0, 0.5);
    assert!(pipeline.bloom.is_some());
    assert_eq!(pipeline.enabled_effects_count(), 1);
}

#[test]
fn test_pipeline_enable_ssao() {
    let mut pipeline = PostProcessPipeline::new();
    pipeline.enable_ssao(16, 0.5);
    assert!(pipeline.ssao.is_some());
    assert_eq!(pipeline.enabled_effects_count(), 1);
}

#[test]
fn test_pipeline_enable_taa() {
    let mut pipeline = PostProcessPipeline::new();
    pipeline.enable_taa();
    assert!(pipeline.taa.is_some());
    assert_eq!(pipeline.enabled_effects_count(), 1);
}

#[test]
fn test_pipeline_multiple_effects() {
    let mut pipeline = PostProcessPipeline::new();
    pipeline.enable_bloom(1.0, 0.5);
    pipeline.enable_ssao(16, 0.5);
    pipeline.enable_taa();
    assert_eq!(pipeline.enabled_effects_count(), 3);
}
