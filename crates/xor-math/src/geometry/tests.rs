use super::*;
use crate::DVec3;

#[test]
fn mixed_targets_return_nearest_hits_in_stable_order() {
    let ray = Ray3::new(DVec3::ZERO, DVec3::Z).unwrap();
    let targets = [
        RayTarget3::Aabb {
            min: DVec3::new(-1.0, -1.0, 8.0),
            max: DVec3::new(1.0, 1.0, 9.0),
        },
        RayTarget3::Sphere {
            center: DVec3::new(0.0, 0.0, 5.0),
            radius: 1.0,
        },
        RayTarget3::Plane {
            point: DVec3::new(0.0, 0.0, 4.0),
            normal: DVec3::Z,
        },
        RayTarget3::Triangle {
            a: DVec3::new(-1.0, -1.0, 6.0),
            b: DVec3::new(1.0, -1.0, 6.0),
            c: DVec3::new(0.0, 1.0, 6.0),
        },
    ];
    let hits = ray_query(&ray, &targets, RayQueryLimits::default()).unwrap();
    assert_eq!(
        hits.iter().map(|hit| hit.target_index).collect::<Vec<_>>(),
        [1, 2, 3, 0]
    );
    assert_eq!(
        hits.iter().map(|hit| hit.distance).collect::<Vec<_>>(),
        [4.0, 4.0, 6.0, 8.0]
    );
    assert_eq!(hits[0].kind, RayTargetKind::Sphere);
    assert!(hits[2].barycentric.is_some());
}

#[test]
fn whole_batch_is_rejected_for_invalid_target_or_exceeded_budget() {
    let ray = Ray3::new(DVec3::ZERO, DVec3::Z).unwrap();
    let targets = [
        RayTarget3::Sphere {
            center: DVec3::new(0.0, 0.0, 2.0),
            radius: 1.0,
        },
        RayTarget3::Aabb {
            min: DVec3::ONE,
            max: DVec3::splat(-1.0),
        },
    ];
    assert_eq!(
        ray_query(&ray, &targets, RayQueryLimits { max_targets: 1 }),
        Err(RayQueryError::Budget {
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(
        ray_query(&ray, &targets, RayQueryLimits::default()),
        Err(RayQueryError::InvalidTarget {
            index: 1,
            source: RayError::InvalidBounds,
        })
    );
}
