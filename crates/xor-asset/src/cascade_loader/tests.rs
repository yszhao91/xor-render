use super::*;

#[test]
fn depth_first_loads_dependencies_before_root() {
    let mut loader = CascadeLoader::new(LoadStrategy::DepthFirst);
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();
    let d = AssetId::new();
    loader.add_dependency(a, b).unwrap();
    loader.add_dependency(a, c).unwrap();
    loader.add_dependency(b, d).unwrap();

    let order = loader.compute_load_order(&a).unwrap();
    assert_eq!(order.len(), 4);
    assert_eq!(order[order.len() - 1], a);
    assert!(
        order.iter().position(|&id| id == d).unwrap()
            < order.iter().position(|&id| id == b).unwrap()
    );
}

#[test]
fn breadth_first_preserves_dependency_levels() {
    let mut loader = CascadeLoader::new(LoadStrategy::BreadthFirst);
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();
    let d = AssetId::new();
    loader.add_dependency(a, b).unwrap();
    loader.add_dependency(a, c).unwrap();
    loader.add_dependency(b, d).unwrap();

    let order = loader.compute_load_order(&a).unwrap();
    assert_eq!(order[0], a);
    let d_position = order.iter().position(|&id| id == d).unwrap();
    assert!(order.iter().position(|&id| id == b).unwrap() < d_position);
    assert!(order.iter().position(|&id| id == c).unwrap() < d_position);
}

#[test]
fn priority_orders_siblings_in_both_strategies() {
    for strategy in [LoadStrategy::DepthFirst, LoadStrategy::BreadthFirst] {
        let mut loader = CascadeLoader::new(strategy);
        let root = AssetId::new();
        let high = AssetId::new();
        let low = AssetId::new();
        loader.add_dependency(root, high).unwrap();
        loader.add_dependency(root, low).unwrap();
        loader.set_priority(high, LoadPriority::Critical);
        loader.set_priority(low, LoadPriority::Low);

        let order = loader.compute_load_order(&root).unwrap();
        assert!(
            order.iter().position(|&id| id == high).unwrap()
                < order.iter().position(|&id| id == low).unwrap()
        );
    }
}

#[test]
fn strategy_can_switch_without_rebuilding_graph() {
    let mut loader = CascadeLoader::new(LoadStrategy::DepthFirst);
    assert_eq!(loader.strategy(), LoadStrategy::DepthFirst);
    loader.set_strategy(LoadStrategy::BreadthFirst);
    assert_eq!(loader.strategy(), LoadStrategy::BreadthFirst);
}

#[test]
fn loaded_state_updates_progress() {
    let mut loader = CascadeLoader::new(LoadStrategy::DepthFirst);
    let root = AssetId::new();
    let direct = AssetId::new();
    let nested = AssetId::new();
    loader.add_dependency(root, direct).unwrap();
    loader.add_dependency(direct, nested).unwrap();
    assert_eq!(loader.compute_progress(&root).unwrap(), (0, 3));

    loader.mark_loaded(nested);
    loader.mark_loaded(direct);
    assert!(loader.is_loaded(&direct));
    assert_eq!(loader.compute_progress(&root).unwrap(), (2, 3));
}

#[test]
fn complex_depth_first_graph_respects_transitive_dependencies() {
    let mut loader = CascadeLoader::new(LoadStrategy::DepthFirst);
    let scene = AssetId::new();
    let model = AssetId::new();
    let texture = AssetId::new();
    let mesh = AssetId::new();
    let material = AssetId::new();
    let shader = AssetId::new();
    loader.add_dependency(scene, model).unwrap();
    loader.add_dependency(scene, texture).unwrap();
    loader.add_dependency(model, mesh).unwrap();
    loader.add_dependency(model, material).unwrap();
    loader.add_dependency(material, shader).unwrap();

    let order = loader.compute_load_order(&scene).unwrap();
    assert_eq!(order.len(), 6);
    assert_eq!(order.last(), Some(&scene));
    let shader_position = order.iter().position(|&id| id == shader).unwrap();
    let material_position = order.iter().position(|&id| id == material).unwrap();
    let model_position = order.iter().position(|&id| id == model).unwrap();
    assert!(shader_position < material_position);
    assert!(material_position < model_position);
}

#[test]
fn complex_breadth_first_graph_keeps_children_after_parents() {
    let mut loader = CascadeLoader::new(LoadStrategy::BreadthFirst);
    let scene = AssetId::new();
    let model = AssetId::new();
    let texture = AssetId::new();
    let mesh = AssetId::new();
    let material = AssetId::new();
    loader.add_dependency(scene, model).unwrap();
    loader.add_dependency(scene, texture).unwrap();
    loader.add_dependency(model, mesh).unwrap();
    loader.add_dependency(model, material).unwrap();

    let order = loader.compute_load_order(&scene).unwrap();
    let model_position = order.iter().position(|&id| id == model).unwrap();
    let texture_position = order.iter().position(|&id| id == texture).unwrap();
    let mesh_position = order.iter().position(|&id| id == mesh).unwrap();
    let material_position = order.iter().position(|&id| id == material).unwrap();
    assert_eq!(order[0], scene);
    assert!(model_position < mesh_position);
    assert!(model_position < material_position);
    assert!(texture_position < mesh_position);
    assert!(texture_position < material_position);
}

#[test]
fn priority_levels_are_strictly_ordered() {
    assert!(LoadPriority::Critical > LoadPriority::High);
    assert!(LoadPriority::High > LoadPriority::Normal);
    assert!(LoadPriority::Normal > LoadPriority::Low);
}
