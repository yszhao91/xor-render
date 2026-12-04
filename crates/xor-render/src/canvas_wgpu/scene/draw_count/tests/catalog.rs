use super::*;

#[test]
fn exact_wire_reuses_chunks_and_stable_source_slots_preserve_raw_singleton_tails() {
    let catalog = DrawCountCatalog::build(&shared_routes(), 7, 3).unwrap();
    let surface = catalog.chunks(DrawCountRoute::Surface, 0);
    let wire = catalog.chunks(DrawCountRoute::WireframeSurface, 0);
    let edges = catalog.chunks(DrawCountRoute::Edges, 0);
    assert!(std::ptr::eq(surface, wire));
    assert_eq!(
        surface
            .iter()
            .map(|chunk| chunk.bins.clone())
            .collect::<Vec<_>>(),
        [0..3, 3..6, 6..7]
    );
    assert_eq!(surface[2].packed_run, None);
    assert_eq!(edges[2].packed_run, None);
    assert_eq!((catalog.command_count, catalog.run_count), (12, 4));
    assert_eq!(
        catalog
            .entries
            .iter()
            .map(|entry| entry[0])
            .collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12]
    );
    assert_eq!(
        catalog.runs,
        [[0, 3, 0, 0], [3, 6, 0, 0], [6, 9, 0, 0], [9, 12, 0, 0]]
    );
    for route in [
        DrawCountRoute::Surface,
        DrawCountRoute::WireframeSurface,
        DrawCountRoute::Edges,
    ] {
        assert!(catalog.route_has_packed(route));
    }
    // 显式空edge合法，Wireframe只剩raw always-shaded项时不能为Shaded长run准入Count。
    let empty_edges = RouteRuns {
        surface: vec![run(0..4, 0, 0), run(4..5, 0, 1)],
        wireframe_surface: vec![run(4..5, 0, 1)],
        edges: Vec::new(),
    };
    assert_eq!(inspect_actual_routes(&empty_edges), [true, false, false]);
    let cold = DrawCountCatalog::build(&empty_edges, 5, 3).unwrap();
    assert!(cold.route_has_packed(DrawCountRoute::Surface));
    assert!(!cold.route_has_packed(DrawCountRoute::WireframeSurface));
    assert!(!cold.route_has_packed(DrawCountRoute::Edges));
}

#[test]
fn partial_wire_is_independent_and_page_or_state_barriers_never_join_original_runs() {
    let routes = RouteRuns {
        surface: vec![run(0..4, 0, 0), run(4..8, 1, 0)],
        wireframe_surface: vec![run(1..3, 0, 0), run(4..8, 1, 1)],
        edges: vec![run(0..8, 0, 0)],
    };
    let catalog = DrawCountCatalog::build(&routes, 8, 8).unwrap();
    // wire第二项的base_batch不同，第一项只是子段；两项均不能按几何重叠偷共享。
    assert_eq!(catalog.command_count, 22);
    assert!(catalog.command_count > catalog.bin_count * 2);
    assert_eq!(catalog.run_count, 5);
    let first = catalog.chunks(DrawCountRoute::Surface, 0);
    let second = catalog.chunks(DrawCountRoute::Surface, 1);
    assert_eq!(first[0].bins, 0..4);
    assert_eq!(second[0].bins, 4..8);
    assert_ne!(first[0].packed_run, second[0].packed_run);
    assert_ne!(
        catalog.chunks(DrawCountRoute::WireframeSurface, 1)[0].packed_run,
        second[0].packed_run
    );
}

#[test]
fn malformed_source_runs_and_unproved_native_chunk_capacity_are_rejected() {
    for routes in [
        RouteRuns {
            surface: vec![run(2..2, 0, 0)],
            ..Default::default()
        },
        RouteRuns {
            surface: vec![run(0..4, 0, 0)],
            ..Default::default()
        },
        RouteRuns {
            surface: vec![run(0..2, 0, 0), run(1..3, 0, 0)],
            ..Default::default()
        },
    ] {
        assert!(DrawCountCatalog::build(&routes, 3, 3).is_err());
    }
    assert!(DrawCountCatalog::build(&RouteRuns::default(), 0, 1).is_err());
    assert!(DrawCountCatalog::build(&RouteRuns::default(), u32::MAX / 32 + 1, 3).is_err());
}
