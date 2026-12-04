use xor_math::graph::{CapacityEdge, FlowError, FlowLimits, MaximumFlow, maximum_flow};

const LIMITS: FlowLimits = FlowLimits {
    max_nodes: 32,
    max_edges: 128,
    max_arc_scans: 100_000,
};

fn edge(from: usize, to: usize, capacity: u64) -> CapacityEdge {
    CapacityEdge { from, to, capacity }
}

/// 独立 oracle 逐一枚举含源不含汇的划分，只按输入边相加，不读残量图。
fn cut_oracle(nodes: usize, edges: &[CapacityEdge]) -> u128 {
    (0..1_usize << nodes)
        .filter(|mask| mask & 1 != 0 && mask & (1 << (nodes - 1)) == 0)
        .map(|mask| {
            edges
                .iter()
                .filter(|e| mask & (1 << e.from) != 0 && mask & (1 << e.to) == 0)
                .map(|e| u128::from(e.capacity))
                .sum()
        })
        .min()
        .unwrap()
}

fn verify(nodes: usize, edges: &[CapacityEdge], flow: &MaximumFlow) {
    assert_eq!(flow.edge_flows.len(), edges.len());
    assert_eq!(flow.source_side.len(), nodes);
    assert!(flow.source_side[0] && !flow.source_side[nodes - 1]);
    let mut incoming = vec![0_u128; nodes];
    let mut outgoing = vec![0_u128; nodes];
    let mut cut = 0_u128;
    for (e, &used) in edges.iter().zip(&flow.edge_flows) {
        assert!(used <= e.capacity);
        outgoing[e.from] += u128::from(used);
        incoming[e.to] += u128::from(used);
        if flow.source_side[e.from] && !flow.source_side[e.to] {
            cut += u128::from(e.capacity);
        }
    }
    assert_eq!(outgoing[0] - incoming[0], flow.total);
    assert_eq!(incoming[nodes - 1] - outgoing[nodes - 1], flow.total);
    assert_eq!(incoming[1..nodes - 1], outgoing[1..nodes - 1]);
    assert_eq!(cut, flow.total);
    assert_eq!(flow.total, cut_oracle(nodes, edges));
}

#[test]
fn lunar_oxygen_pipeline_is_limited_by_receiving_ports() {
    // 同一班次可输送的氧气千克数。0 是制氧站，1/2 是中转站，3 是月面基地。
    let edges = [
        edge(0, 1, 70),
        edge(0, 2, 50),
        edge(1, 3, 30),
        edge(2, 3, 45),
    ];
    let flow = maximum_flow(4, &edges, 0, 3, LIMITS).unwrap();
    assert_eq!(flow.total, 75);
    assert_eq!(flow.source_side, [true, true, true, false]);
    verify(4, &edges, &flow);
}

#[test]
fn reverse_residual_reroutes_an_earlier_assignment() {
    // 首次 BFS 选中 0-1-3-5。第二次必须沿 3→1 撤销这次分配才能送足两份。
    let edges = [
        edge(0, 1, 1),
        edge(0, 2, 1),
        edge(1, 3, 1),
        edge(1, 4, 1),
        edge(2, 3, 1),
        edge(3, 5, 1),
        edge(4, 5, 1),
    ];
    let flow = maximum_flow(6, &edges, 0, 5, LIMITS).unwrap();
    assert_eq!(flow.total, 2);
    assert_eq!(flow.edge_flows[2], 0);
    verify(6, &edges, &flow);
}

#[test]
fn exhaustive_four_node_unit_networks_match_every_cut() {
    let possible: Vec<_> = (0..4)
        .flat_map(|a| (0..4).filter(move |&b| a != b).map(move |b| edge(a, b, 1)))
        .collect();
    for mask in 0..1_u32 << possible.len() {
        let edges: Vec<_> = possible
            .iter()
            .enumerate()
            .filter_map(|(i, e)| (mask & (1 << i) != 0).then_some(*e))
            .collect();
        let flow = maximum_flow(4, &edges, 0, 3, LIMITS).unwrap();
        verify(4, &edges, &flow);
    }
}

#[test]
fn parallel_large_capacities_and_invalid_inputs() {
    let edges = [
        edge(0, 1, u64::MAX),
        edge(1, 0, 9),
        edge(0, 0, 7),
        edge(0, 1, u64::MAX),
        edge(0, 1, 0),
    ];
    let flow = maximum_flow(2, &edges, 0, 1, LIMITS).unwrap();
    assert_eq!(flow.total, u128::from(u64::MAX) * 2);
    verify(2, &edges, &flow);
    assert_eq!(
        maximum_flow(2, &edges, 1, 1, LIMITS),
        Err(FlowError::SameTerminal)
    );
    assert_eq!(
        maximum_flow(2, &[edge(0, 2, 1)], 0, 1, LIMITS),
        Err(FlowError::InvalidNode(2))
    );
    for limits in [
        FlowLimits {
            max_arc_scans: 1,
            ..LIMITS
        },
        FlowLimits {
            max_nodes: 1,
            ..LIMITS
        },
        FlowLimits {
            max_edges: 1,
            ..LIMITS
        },
    ] {
        assert_eq!(
            maximum_flow(2, &edges, 0, 1, limits),
            Err(FlowError::Budget)
        );
    }
}
