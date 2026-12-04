//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_dependency_graph_creation() {
    let graph = DependencyGraph::new();
    assert_eq!(graph.len(), 0);
    assert!(graph.is_empty());
}

#[test]
fn test_add_dependency() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();

    graph.add_dependency(a, b);

    let deps = graph.get_dependencies(&a);
    assert!(deps.is_some());
    assert_eq!(deps.unwrap().len(), 1);
    assert!(deps.unwrap().contains(&b));

    let dependents = graph.get_dependents(&b);
    assert!(dependents.is_some());
    assert!(dependents.unwrap().contains(&a));
}

#[test]
fn test_remove_dependency() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();

    graph.add_dependency(a, b);
    graph.remove_dependency(&a, &b);

    assert!(graph.get_dependencies(&a).is_none());
    assert!(graph.get_dependents(&b).is_none());
}

#[test]
fn test_remove_asset() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    graph.add_dependency(a, b);
    graph.add_dependency(b, c);
    graph.remove_asset(&b);

    assert!(graph.get_dependencies(&a).is_none());
    assert!(graph.get_dependents(&c).is_none());
}

#[test]
fn test_get_all_dependencies() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    // A -> B -> C
    graph.add_dependency(a, b);
    graph.add_dependency(b, c);

    let all_deps = graph.get_all_dependencies(&a);
    assert_eq!(all_deps.len(), 2);
    assert!(all_deps.contains(&b));
    assert!(all_deps.contains(&c));
}

#[test]
fn test_topological_sort() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    // A 依赖 B，B 依赖 C
    // 所以加载顺序应该是：C -> B -> A
    graph.add_dependency(a, b);
    graph.add_dependency(b, c);

    let result = graph.topological_sort();
    assert!(result.is_ok());

    let order = result.unwrap();
    let c_pos = order.iter().position(|r| r == &c).unwrap();
    let b_pos = order.iter().position(|r| r == &b).unwrap();
    let a_pos = order.iter().position(|r| r == &a).unwrap();

    // C 应该在 B 之前，B 应该在 A 之前
    assert!(c_pos < b_pos);
    assert!(b_pos < a_pos);
}

#[test]
fn test_circular_dependency() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    graph.add_dependency(a, b);
    graph.add_dependency(b, c);
    graph.add_dependency(c, a);

    assert!(graph.has_circular_dependency());
    assert!(graph.topological_sort().is_err());
}

#[test]
fn test_no_circular_dependency() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    graph.add_dependency(a, b);
    graph.add_dependency(b, c);

    assert!(!graph.has_circular_dependency());
}

#[test]
fn test_would_create_cycle() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();
    let c = AssetId::new();

    graph.add_dependency(a, b);
    graph.add_dependency(b, c);

    // 添加 C -> A 会形成循环
    assert!(graph.would_create_cycle(c, a));

    // 添加 C -> D 不会形成循环
    let d = AssetId::new();
    assert!(!graph.would_create_cycle(c, d));
}

#[test]
fn test_clear() {
    let mut graph = DependencyGraph::new();
    let a = AssetId::new();
    let b = AssetId::new();

    graph.add_dependency(a, b);
    assert!(!graph.is_empty());

    graph.clear();
    assert!(graph.is_empty());
}

#[test]
fn replace_dependencies_removes_stale_edges_and_snapshot_is_stable() {
    let mut graph = DependencyGraph::new();
    let asset = AssetId::from_u64(3);
    let old = AssetId::from_u64(9);
    let current = AssetId::from_u64(5);
    graph.add_dependency(asset, old);

    graph.replace_dependencies(asset, [current]);

    assert_eq!(graph.get_dependencies(&asset).unwrap().len(), 1);
    assert!(graph.get_dependencies(&asset).unwrap().contains(&current));
    assert_eq!(
        graph.snapshot(),
        vec![AssetDependencyEdge {
            asset,
            dependency: current
        }]
    );
}

#[test]
fn all_dependents_follows_the_complete_reverse_chain() {
    let mut graph = DependencyGraph::new();
    let source = AssetId::new();
    let material = AssetId::new();
    let scene = AssetId::new();
    graph.add_dependency(material, source);
    graph.add_dependency(scene, material);

    let dependents = graph.get_all_dependents(&source);
    assert!(dependents.contains(&material));
    assert!(dependents.contains(&scene));
}
