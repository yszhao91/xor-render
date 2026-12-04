use super::*;

#[test]
fn vec3_basic_operations_use_rcmg() {
    let vector = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(vector.x, 1.0);
    assert_eq!(vector.y, 2.0);
    assert_eq!(vector.z, 3.0);
}

#[test]
fn transform_moves_points() {
    let transform = Transform::from_translation(Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(
        transform.transform_point(Vec3::new(0.0, 0.0, 0.0)),
        Vec3::new(1.0, 2.0, 3.0)
    );
}

#[test]
fn aabb_contains_center() {
    let bounds = AABB::new(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0));
    assert!(bounds.contains_point(Vec3::new(0.0, 0.0, 0.0)));
}
