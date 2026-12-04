use super::*;

fn bounds(minimum: [f32; 3], maximum: [f32; 3]) -> Bounds3 {
    Bounds3::new(
        Vec3::new(minimum[0], minimum[1], minimum[2]),
        Vec3::new(maximum[0], maximum[1], maximum[2]),
    )
    .unwrap()
}

fn overlaps(left: Bounds3, right: Bounds3) -> bool {
    left.min.x <= right.max.x
        && left.max.x >= right.min.x
        && left.min.y <= right.max.y
        && left.max.y >= right.min.y
        && left.min.z <= right.max.z
        && left.max.z >= right.min.z
}

#[test]
fn bvh_candidates_match_independent_brute_force_and_refit_preserves_ids() {
    let original = (0..64)
        .map(|index| {
            let x = index as f32 * 2.0;
            bounds([x, -1.0, -1.0], [x + 1.0, 1.0, 1.0])
        })
        .collect::<Vec<_>>();
    let query = bounds([20.0, 0.0, 0.0], [30.0, 0.0, 0.0]);
    let mut index = BoundsIndex3::build(&original, SpatialIndexLimits::default()).unwrap();
    let expected = original
        .iter()
        .enumerate()
        .filter_map(|(id, candidate)| overlaps(*candidate, query).then_some(id))
        .collect::<Vec<_>>();
    assert_eq!(index.query_intersections(query), expected);
    assert!(
        expected
            .iter()
            .all(|expected| index.query_candidates(query).contains(expected))
    );

    let moved = original
        .iter()
        .map(|item| {
            let offset = Vec3::new(0.0, 8.0, 0.0);
            Bounds3::new(item.min + offset, item.max + offset).unwrap()
        })
        .collect::<Vec<_>>();
    index.refit(&moved).unwrap();
    let shifted_query = bounds([20.0, 8.0, 0.0], [30.0, 8.0, 0.0]);
    let expected = moved
        .iter()
        .enumerate()
        .filter_map(|(id, candidate)| overlaps(*candidate, shifted_query).then_some(id))
        .collect::<Vec<_>>();
    assert_eq!(index.query_intersections(shifted_query), expected);
}

#[test]
fn bounds_index_rejects_invalid_input_and_preserves_old_tree_on_bad_refit() {
    assert_eq!(
        Bounds3::new(Vec3::ONE, Vec3::splat(f32::NAN)),
        Err(BoundsError::NonFinite)
    );
    assert_eq!(
        Bounds3::new(Vec3::ONE, Vec3::ZERO),
        Err(BoundsError::Inverted)
    );
    let original = [bounds([0.0; 3], [1.0; 3])];
    assert_eq!(
        BoundsIndex3::build(&original, SpatialIndexLimits { max_bounds: 0 }).unwrap_err(),
        BoundsIndexError::Budget {
            requested: 1,
            maximum: 0,
        }
    );
    let mut index = BoundsIndex3::build(&original, SpatialIndexLimits::default()).unwrap();
    assert_eq!(
        index.refit(&[]),
        Err(BoundsIndexError::RefitCount {
            expected: 1,
            actual: 0,
        })
    );
    assert_eq!(index.query_intersections(original[0]), [0]);
}
