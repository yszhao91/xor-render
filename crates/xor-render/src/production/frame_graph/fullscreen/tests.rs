use super::*;
fn resource(id: u64, bytes: u64) -> ComputeGraphResource {
    ComputeGraphResource { id, bytes }
}
fn valid() -> FullscreenGraphLayout {
    FullscreenGraphLayout {
        textures: vec![resource(1, 280), resource(2, 280)],
        inputs: vec![vec![], vec![1]],
        targets: vec![1, 2],
        readback: Some(resource(3, 256 * 5 * 2)),
        copied: vec![1, 2],
        ..Default::default()
    }
}
#[test]
fn ordered_graph_preserves_actual_two_pass_dependencies_and_single_pass() {
    let g = CompiledProductionGraph::compile_fullscreen(valid()).unwrap();
    assert_eq!(
        g.passes(),
        &[
            P::AuthorFullscreen,
            P::AuthorFullscreen,
            P::AuthorComputeReadback
        ]
    );
    assert_eq!(
        g.fullscreen_layout().steps.as_slice(),
        &[
            FullscreenGraphStep::Draw(0),
            FullscreenGraphStep::Draw(1),
            FullscreenGraphStep::Readback
        ]
    );
    let single = FullscreenGraphLayout {
        textures: vec![resource(1, 280)],
        inputs: vec![vec![]],
        targets: vec![1],
        ..Default::default()
    };
    assert_eq!(
        CompiledProductionGraph::compile_fullscreen(single)
            .unwrap()
            .passes(),
        &[P::AuthorFullscreen]
    );
}
#[test]
fn graph_refuses_unknown_unproduced_and_same_pass_aliases() {
    for inputs in [
        vec![vec![1], vec![1]],
        vec![vec![2], vec![1]],
        vec![vec![], vec![99]],
    ] {
        let mut l = valid();
        l.inputs = inputs;
        assert!(CompiledProductionGraph::compile_fullscreen(l).is_err());
    }
    let mut l = valid();
    l.targets[1] = l.targets[0];
    assert!(CompiledProductionGraph::compile_fullscreen(l).is_err());
    assert!(CompiledProductionGraph::compile_fullscreen(Default::default()).is_err());
}

#[test]
fn graphics_depth_is_an_actual_unique_write_resource_in_the_same_pass_graph() {
    let mut l = valid();
    l.textures.extend([resource(4, 140), resource(5, 140)]);
    l.depths = vec![Some(4), Some(5)];
    let g = CompiledProductionGraph::compile_fullscreen(l.clone()).unwrap();
    assert_eq!(g.fullscreen_layout().depths, vec![Some(4), Some(5)]);
    assert_eq!(g.fullscreen_layout().steps.len(), g.passes().len());
    let mut alias = l.clone();
    alias.depths[1] = Some(4);
    assert!(CompiledProductionGraph::compile_fullscreen(alias).is_err());
    let mut color_alias = l.clone();
    color_alias.depths[0] = Some(1);
    assert!(CompiledProductionGraph::compile_fullscreen(color_alias).is_err());
    l.depths[0] = Some(99);
    assert!(CompiledProductionGraph::compile_fullscreen(l).is_err());
}
