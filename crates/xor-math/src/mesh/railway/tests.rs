use super::*;
use crate::Vec3;

fn path(points: &[[f32; 3]]) -> Vec<Vec3> {
    points.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect()
}

#[test]
fn places_sleepers_by_accumulated_distance_and_chunks_long_paths() {
    let options = RailwayTrackOptions {
        sleeper_spacing: 1.0,
        chunk_length: 2.5,
        ..Default::default()
    };
    let mesh = generate_railway_track(
        &path(&[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 0.0, 2.0]]),
        options,
        RailwayTrackLimits::default(),
    )
    .unwrap();
    assert_eq!(mesh.total_length, 5.0);
    assert_eq!(mesh.sleeper_count, 5);
    assert_eq!(mesh.chunks.len(), 2);
    assert_eq!(
        mesh.chunks
            .iter()
            .map(|c| c.sleepers.triangles.len())
            .sum::<usize>(),
        60
    );
    assert_eq!(
        mesh.chunks
            .iter()
            .map(|c| c.rails.triangles.len())
            .sum::<usize>(),
        72
    );
    let sleeper_centers = mesh
        .chunks
        .iter()
        .flat_map(|chunk| {
            chunk
                .sleepers
                .vertices
                .as_chunks::<8>()
                .0
                .iter()
                .map(|vertices| {
                    [
                        vertices.iter().map(|vertex| vertex[0]).sum::<f32>() / 8.0,
                        vertices.iter().map(|vertex| vertex[2]).sum::<f32>() / 8.0,
                    ]
                })
        })
        .collect::<Vec<_>>();
    let expected = [[0.5, 0.0], [1.5, 0.0], [2.5, 0.0], [3.0, 0.5], [3.0, 1.5]];
    assert_eq!(sleeper_centers.len(), expected.len());
    for (actual, expected) in sleeper_centers.iter().zip(expected) {
        assert!((actual[0] - expected[0]).abs() < 1.0e-5);
        assert!((actual[1] - expected[1]).abs() < 1.0e-5);
    }
}

#[test]
fn rejects_repeated_points_and_reports_sleeper_budget() {
    let repeated = generate_railway_track(
        &path(&[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]]),
        RailwayTrackOptions::default(),
        RailwayTrackLimits::default(),
    );
    assert_eq!(repeated, Err(RailwayTrackError::InvalidPath));
    let limits = RailwayTrackLimits {
        max_sleepers: 2,
        ..Default::default()
    };
    let excessive = generate_railway_track(
        &path(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]),
        RailwayTrackOptions::default(),
        limits,
    );
    assert!(matches!(
        excessive,
        Err(RailwayTrackError::SleeperBudget { .. })
    ));
    let vertex_limited = RailwayTrackLimits {
        max_vertices_per_mesh: 8,
        ..Default::default()
    };
    let bounded = generate_railway_track(
        &path(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]),
        RailwayTrackOptions::default(),
        vertex_limited,
    );
    assert!(matches!(
        bounded,
        Err(RailwayTrackError::MeshVertexBudget {
            requested: 16,
            maximum: 8
        })
    ));
}

#[test]
fn output_is_deterministic_and_has_separate_material_meshes() {
    let input = path(&[[0.0, 0.0, 0.0], [0.0, 1.0, 4.0]]);
    let a = generate_railway_track(
        &input,
        RailwayTrackOptions::default(),
        RailwayTrackLimits::default(),
    )
    .unwrap();
    let b = generate_railway_track(
        &input,
        RailwayTrackOptions::default(),
        RailwayTrackLimits::default(),
    )
    .unwrap();
    assert_eq!(a, b);
    assert!(
        a.chunks
            .iter()
            .all(|chunk| !chunk.rails.vertices.is_empty() && !chunk.sleepers.vertices.is_empty())
    );
}
