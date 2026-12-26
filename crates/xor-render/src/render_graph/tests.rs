use super::*;

fn texture(graph: &mut RenderGraph, name: &str) -> ResourceId {
    graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: name.to_string(),
        resource_type: ResourceType::Texture,
        width: Some(512),
        height: Some(512),
        size: None,
        transient: true,
    })
}

fn pass(
    graph: &mut RenderGraph,
    name: &str,
    inputs: Vec<(ResourceId, AccessMode)>,
    outputs: Vec<(ResourceId, AccessMode)>,
) -> PassId {
    graph.add_pass(PassDesc {
        id: PassId::new(0),
        name: name.to_string(),
        inputs,
        outputs,
    })
}

#[test]
fn test_create_resource_and_pass() {
    let mut graph = RenderGraph::new();
    let resource = texture(&mut graph, "color_buffer");
    let pass_id = pass(&mut graph, "geometry_pass", vec![], vec![]);
    assert_eq!(resource, ResourceId::new(1));
    assert_eq!(pass_id, PassId::new(1));
    assert!(graph.get_resource(resource).is_some());
    assert!(graph.get_pass(pass_id).is_some());
}

#[test]
fn test_topological_sort_simple() {
    let mut graph = RenderGraph::new();
    let resource = texture(&mut graph, "res1");
    let producer = pass(
        &mut graph,
        "pass1",
        vec![],
        vec![(resource, AccessMode::Write)],
    );
    let consumer = pass(
        &mut graph,
        "pass2",
        vec![(resource, AccessMode::Read)],
        vec![],
    );
    let sorted = graph.topological_sort().unwrap();
    assert!(
        sorted.iter().position(|id| *id == producer) < sorted.iter().position(|id| *id == consumer)
    );
}

#[test]
fn repeated_writers_follow_declaration_order_without_false_cycle() {
    let mut graph = RenderGraph::new();
    let color = texture(&mut graph, "color");
    let first = pass(
        &mut graph,
        "opaque",
        vec![],
        vec![(color, AccessMode::Write)],
    );
    let second = pass(
        &mut graph,
        "overlay",
        vec![],
        vec![(color, AccessMode::Write)],
    );
    assert_eq!(graph.topological_sort().unwrap(), vec![first, second]);
}

#[test]
fn later_writer_does_not_rebind_an_earlier_reader() {
    let mut graph = RenderGraph::new();
    let ping = texture(&mut graph, "ping");
    let first_write = pass(
        &mut graph,
        "extract",
        vec![],
        vec![(ping, AccessMode::Write)],
    );
    let read = pass(
        &mut graph,
        "horizontal_blur",
        vec![(ping, AccessMode::Read)],
        vec![],
    );
    let overwrite = pass(
        &mut graph,
        "vertical_blur",
        vec![],
        vec![(ping, AccessMode::Write)],
    );
    assert_eq!(
        graph.topological_sort().unwrap(),
        vec![first_write, read, overwrite]
    );
}

#[test]
fn transient_read_before_write_is_rejected() {
    let mut graph = RenderGraph::new();
    let first = texture(&mut graph, "first");
    let second = texture(&mut graph, "second");
    pass(
        &mut graph,
        "pass1",
        vec![(second, AccessMode::Read)],
        vec![(first, AccessMode::Write)],
    );
    pass(
        &mut graph,
        "pass2",
        vec![(first, AccessMode::Read)],
        vec![(second, AccessMode::Write)],
    );
    assert!(graph.topological_sort().is_err());
}

#[test]
fn remove_and_clear_update_graph_ownership() {
    let mut graph = RenderGraph::new();
    let resource = graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: "buffer".to_string(),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(1024),
        transient: false,
    });
    let pass_id = pass(&mut graph, "test_pass", vec![], vec![]);
    assert!(graph.remove_resource(resource));
    assert!(graph.remove_pass(pass_id));
    assert!(graph.get_resource(resource).is_none());
    assert!(graph.get_pass(pass_id).is_none());

    texture(&mut graph, "res");
    pass(&mut graph, "pass", vec![], vec![]);
    graph.clear();
    assert_eq!(graph.resources().count(), 0);
    assert_eq!(graph.passes().count(), 0);
}

#[test]
fn access_history_tracks_all_conflicts_and_removal_without_self_edges() {
    use AccessMode::{Read, ReadWrite, Write};
    let mut graph = RenderGraph::new();
    let color = texture(&mut graph, "color");
    // 未登记的显式外部 ID 可以稀疏，不能按最大 ID 分配目录。
    let external = ResourceId(u64::MAX);
    let a = pass(
        &mut graph,
        "a",
        vec![],
        vec![(color, Write), (external, ReadWrite)],
    );
    let b = pass(&mut graph, "b", vec![(color, Read), (color, Read)], vec![]);
    let c = pass(
        &mut graph,
        "c",
        vec![(color, ReadWrite)],
        vec![(color, ReadWrite), (external, Write)],
    );
    let d = pass(&mut graph, "d", vec![(color, Read)], vec![]);
    assert_eq!(graph.nodes[&b].dependencies, [a]);
    assert_eq!(graph.nodes[&c].dependencies, [a, b]);
    assert_eq!(graph.nodes[&d].dependencies, [a, c]);
    assert_eq!(graph.topological_sort().unwrap(), [a, b, c, d]);
    assert!(graph.remove_pass(a));
    // 后来的写入不能替早先的读取初始化，已删除的通道不能成为新依赖。
    assert!(graph.topological_sort().is_err());
    let e = pass(
        &mut graph,
        "e",
        vec![(color, Read), (external, Read)],
        vec![],
    );
    assert_eq!(graph.nodes[&e].dependencies, [c]);
    graph.clear();
    let color = texture(&mut graph, "new");
    let a = pass(&mut graph, "read", vec![(color, Read)], vec![]);
    assert!(graph.nodes[&a].dependencies.is_empty());
    assert!(graph.topological_sort().is_err());
}

#[test]
fn indexed_pass_predecessors_match_declared_access_oracle() {
    use AccessMode::{Read, ReadWrite, Write};
    let mut graph = RenderGraph::new();
    let keys: Vec<_> = (0..83).map(|_| texture(&mut graph, "page")).collect();
    let mut previous = Vec::new();
    for i in 0..141 {
        let a = keys[i % keys.len()];
        let b = keys[i * 7 % keys.len()];
        let c = keys[i * 11 % keys.len()];
        let id = pass(
            &mut graph,
            "test",
            vec![(a, Read), (b, ReadWrite)],
            vec![(b, ReadWrite), (c, Write)],
        );
        let expected = previous
            .iter()
            .filter_map(|&(prev, x, y, z)| {
                let raw = [a, b].iter().any(|k| [y, z].contains(k));
                let write = [b, c].iter().any(|k| [x, y, z].contains(k));
                (raw || write).then_some(prev)
            })
            .collect::<Vec<_>>();
        let mut actual = graph.nodes[&id].dependencies.clone();
        actual.sort_by_key(|p| p.0);
        assert_eq!(actual, expected);
        previous.push((id, a, b, c));
    }
}

#[test]
#[ignore = "显式测量宽资源目录建图和排序，不能替代实际窗口或 GPU 时序"]
fn profile_wide_material_pages() {
    use AccessMode::{Read, Write};
    for count in [128, 512, 2048] {
        for round in 0..10 {
            let mut graph = RenderGraph::new();
            let pages: Vec<_> = (0..count)
                .map(|_| texture(&mut graph, "material"))
                .collect();
            let start = web_time::Instant::now();
            pass(
                &mut graph,
                "upload",
                vec![],
                pages.iter().map(|&id| (id, Write)).collect(),
            );
            for _ in 0..6 {
                pass(
                    &mut graph,
                    "read",
                    pages.iter().map(|&id| (id, Read)).collect(),
                    vec![],
                );
            }
            let order = std::hint::black_box(&graph).topological_sort().unwrap();
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(order, (1..=7).map(PassId).collect::<Vec<_>>());
            println!("pages={count} round={round} ns={elapsed}");
        }
    }
}
