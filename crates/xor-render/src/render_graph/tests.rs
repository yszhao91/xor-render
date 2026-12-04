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
