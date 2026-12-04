//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_reflection_probe_creation() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere);
    assert_eq!(probe.position(), Vec3::ZERO);
    assert_eq!(probe.shape(), ProbeShape::Sphere);
    assert_eq!(probe.intensity(), 1.0);
}

#[test]
fn test_probe_with_size() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere).with_size(Vec3::ONE * 5.0);
    assert_eq!(probe.size(), Vec3::ONE * 5.0);
}

#[test]
fn test_sphere_probe_weight() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere).with_size(Vec3::ONE * 10.0);

    let weight_center = probe.calculate_weight(Vec3::ZERO);
    let weight_edge = probe.calculate_weight(Vec3::new(10.0, 0.0, 0.0));
    let weight_outside = probe.calculate_weight(Vec3::new(15.0, 0.0, 0.0));

    assert!(weight_center > 0.9);
    assert!(weight_edge < 0.1);
    assert_eq!(weight_outside, 0.0);
}

#[test]
fn test_box_probe_weight() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Box).with_size(Vec3::ONE * 10.0);

    let weight_center = probe.calculate_weight(Vec3::ZERO);
    let weight_inside = probe.calculate_weight(Vec3::new(2.0, 2.0, 2.0));
    let weight_outside = probe.calculate_weight(Vec3::new(10.0, 0.0, 0.0));

    assert!(weight_center > 0.0);
    assert!(weight_inside > 0.0);
    assert_eq!(weight_outside, 0.0);
}

#[test]
fn test_probe_intensity() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere).with_intensity(0.5);
    assert_eq!(probe.intensity(), 0.5);

    let weight = probe.calculate_weight(Vec3::ZERO);
    assert!(weight <= 0.5);
}

#[test]
fn test_probe_contains_point() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere).with_size(Vec3::ONE * 10.0);

    assert!(probe.contains_point(Vec3::ZERO));
    assert!(probe.contains_point(Vec3::new(5.0, 0.0, 0.0)));
    assert!(!probe.contains_point(Vec3::new(15.0, 0.0, 0.0)));
}

#[test]
fn test_probe_blender() {
    let mut blender = ProbeBlender::new();
    blender.add_probe(ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere));
    blender.add_probe(ReflectionProbe::new(
        Vec3::new(20.0, 0.0, 0.0),
        ProbeShape::Sphere,
    ));

    assert_eq!(blender.probe_count(), 2);
}

#[test]
fn test_blend_weights() {
    let mut blender = ProbeBlender::new();
    blender.add_probe(
        ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere).with_size(Vec3::ONE * 10.0),
    );
    blender.add_probe(
        ReflectionProbe::new(Vec3::new(15.0, 0.0, 0.0), ProbeShape::Sphere)
            .with_size(Vec3::ONE * 10.0),
    );

    let weights = blender.calculate_blend_weights(Vec3::new(7.5, 0.0, 0.0));
    assert_eq!(weights.len(), 2);

    // 权重应该归一化
    let total: f32 = weights.iter().map(|(_, w)| w).sum();
    assert!((total - 1.0).abs() < 0.001);
}

#[test]
fn test_nearest_probe() {
    let mut blender = ProbeBlender::new();
    blender.add_probe(ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere));
    blender.add_probe(ReflectionProbe::new(
        Vec3::new(20.0, 0.0, 0.0),
        ProbeShape::Sphere,
    ));

    let nearest = blender.get_nearest_probe(Vec3::new(1.0, 0.0, 0.0));
    assert!(nearest.is_some());
    assert_eq!(nearest.unwrap().position(), Vec3::ZERO);
}

#[test]
fn test_parallax_correction() {
    let probe = ReflectionProbe::new(Vec3::ZERO, ProbeShape::Sphere)
        .with_size(Vec3::ONE * 10.0)
        .with_parallax_correction(true);

    let view_dir = Vec3::new(1.0, 0.0, 0.0).normalize();
    let point = Vec3::new(5.0, 0.0, 0.0);
    let corrected = probe.apply_parallax_correction(view_dir, point);

    assert!(corrected.length() > 0.0);
}
