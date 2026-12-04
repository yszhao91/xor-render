use xor_math::graph::{
    CapacityEdge, FlowError, FlowLimits, PriorityAllocation, PriorityFlowLimits, SupplyRequest,
    allocate_priority_flows,
};

const LIMITS: PriorityFlowLimits = PriorityFlowLimits {
    graph: FlowLimits {
        max_nodes: 16,
        max_edges: 16,
        max_arc_scans: 500,
    },
    max_requests: 8,
    max_edge_entries: 128,
};
fn edge(from: usize, to: usize, capacity: u64) -> CapacityEdge {
    CapacityEdge { from, to, capacity }
}
fn order(source: usize, sink: usize, requested: u64) -> SupplyRequest {
    SupplyRequest {
        source,
        sink,
        requested,
    }
}

#[test]
fn freight_grid_384_stations_48_orders_cpu_baseline() {
    const LANES: usize = 12;
    const STATIONS: usize = 32;
    const RUNS: usize = 21;
    const NODES: usize = LANES * STATIONS;
    const BUDGET: PriorityFlowLimits = PriorityFlowLimits {
        graph: FlowLimits {
            max_nodes: NODES,
            max_edges: 526,
            max_arc_scans: 1_000_000,
        },
        max_requests: 48,
        max_edge_entries: 48 * 526,
    };
    let station = |lane: usize, column: usize| lane * STATIONS + column;
    let mut edges = Vec::new();
    for lane in 0..LANES {
        for column in 0..STATIONS - 1 {
            let from = station(lane, column);
            edges.push(edge(from, station(lane, column + 1), 20));
            // 每四站设一个双向换线点；各方向每班最多接纳六个标准载荷格。
            if column > 0 && column % 4 == 0 && lane + 1 < LANES {
                let adjacent = station(lane + 1, column);
                edges.push(edge(from, adjacent, 6));
                edges.push(edge(adjacent, from, 6));
            }
        }
    }
    let mut requests = Vec::new();
    for round in 0..4 {
        for lane in 0..LANES {
            requests.push(order(
                station(lane, 0),
                station((lane + round) % LANES, STATIONS - 1),
                5 + 2 * round as u64,
            ));
        }
    }
    assert_eq!((edges.len(), requests.len()), (526, 48));
    let solve = || allocate_priority_flows(NODES, &edges, &requests, BUDGET).unwrap();
    let warm = solve();
    verify(NODES, &edges, &requests, &warm);
    // 第一轮 12 张不换线的运单均能满足；出发站切面合计只有 12 × 20 格/班。
    assert!(warm.shipments[..LANES].iter().all(|s| s.delivered == 5));
    let delivered: u64 = warm.shipments.iter().map(|s| s.delivered).sum();
    let requested: u64 = requests.iter().map(|r| r.requested).sum();
    assert!(delivered <= 20 * LANES as u64 && delivered < requested);
    let mut durations_ms = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let start = std::time::Instant::now();
        let result = solve();
        durations_ms.push(start.elapsed().as_secs_f64() * 1000.0);
        verify(NODES, &edges, &requests, &result);
        assert_eq!(result, warm);
    }
    durations_ms.sort_by(f64::total_cmp);
    // 最近秩百分位；输入构建、预热、证书校验和结果析构都在计时区间外。
    let percentile = |p: usize| durations_ms[(RUNS * p).div_ceil(100) - 1];
    println!(
        "freight_grid nodes={NODES} edges={} orders={} arc_scan_budget={} delivered={delivered}/{requested} warmups=1 runs={RUNS} p50_ms={:.3} p95_ms={:.3} max_ms={:.3}",
        edges.len(),
        requests.len(),
        BUDGET.graph.max_arc_scans,
        percentile(50),
        percentile(95),
        durations_ms[RUNS - 1]
    );
}

/// 从公开结果逐节点算每张单的净流，再核对共享容量，独立于残量图表示。
fn verify(
    nodes: usize,
    edges: &[CapacityEdge],
    requests: &[SupplyRequest],
    result: &PriorityAllocation,
) {
    assert_eq!(result.shipments.len(), requests.len());
    let mut used = vec![0_u128; edges.len()];
    for (row, request) in result.shipments.iter().zip(requests) {
        assert_eq!(row.edge_flows.len(), edges.len());
        assert!(row.delivered <= request.requested);
        let mut net = vec![0_i128; nodes];
        for (i, (edge, flow)) in edges.iter().zip(&row.edge_flows).enumerate() {
            net[edge.from] += i128::from(*flow);
            net[edge.to] -= i128::from(*flow);
            used[i] += u128::from(*flow);
        }
        net[request.source] -= i128::from(row.delivered);
        net[request.sink] += i128::from(row.delivered);
        assert!(net.iter().all(|n| *n == 0));
    }
    assert_eq!(result.remaining_capacities.len(), edges.len());
    for ((edge, amount), remaining) in edges.iter().zip(used).zip(&result.remaining_capacities) {
        assert_eq!(u128::from(edge.capacity), amount + u128::from(*remaining));
    }
}

#[test]
fn oxygen_and_parts_share_one_shift_of_freight_capacity() {
    // 两个仓库、一个共用货运段、两个接收站，单位为每班标准载荷格。
    let edges = [
        edge(0, 2, 8),
        edge(1, 2, 8),
        edge(2, 3, 10),
        edge(3, 4, 8),
        edge(3, 5, 8),
    ];
    let oxygen = order(0, 4, 8);
    let parts = order(1, 5, 8);
    for (requests, expected) in [
        (vec![oxygen, parts], vec![8, 2]),
        (vec![parts, oxygen], vec![8, 2]),
        (vec![parts], vec![8]), // 撤掉氧气运单后按原始容量重排。
        (vec![oxygen], vec![8]),
        (vec![order(0, 4, 1), parts], vec![1, 8]), // 需求低于潜在瓶颈。
        (vec![order(0, 4, 0), parts], vec![0, 8]),
        (vec![order(5, 0, 8), parts], vec![0, 8]), // 第一张单不可达。
    ] {
        let result = allocate_priority_flows(6, &edges, &requests, LIMITS).unwrap();
        assert_eq!(
            result
                .shipments
                .iter()
                .map(|s| s.delivered)
                .collect::<Vec<_>>(),
            expected
        );
        verify(6, &edges, &requests, &result);
        assert_eq!(
            allocate_priority_flows(6, &edges, &requests, LIMITS).unwrap(),
            result
        );
    }
}

#[test]
fn earlier_route_is_preserved_when_another_routing_could_serve_more_cargo() {
    // 第一单有两条等长路，提交边序令它取 0-1-3。后单不能撤销前单占用的 1-3。
    let edges = [edge(0, 1, 1), edge(0, 2, 1), edge(1, 3, 1), edge(2, 3, 1)];
    let requests = [order(0, 3, 1), order(1, 3, 1)];
    let result = allocate_priority_flows(4, &edges, &requests, LIMITS).unwrap();
    assert_eq!(result.shipments[0].edge_flows, [1, 0, 1, 0]);
    assert_eq!(result.shipments[1].delivered, 0);
    verify(4, &edges, &requests, &result);
}

#[test]
fn scan_allowance_is_shared_and_partial_results_are_not_published() {
    let edges = [edge(0, 1, 20)];
    let request = order(0, 1, 1);
    // 一单恰需的扫描预算，第二单仍能通行但必须重新搜索。
    let scans = (0..50)
        .find(|&max_arc_scans| {
            allocate_priority_flows(
                2,
                &edges,
                &[request],
                PriorityFlowLimits {
                    graph: FlowLimits {
                        max_arc_scans,
                        ..LIMITS.graph
                    },
                    ..LIMITS
                },
            )
            .is_ok()
        })
        .unwrap();
    let limits = PriorityFlowLimits {
        graph: FlowLimits {
            max_arc_scans: scans,
            ..LIMITS.graph
        },
        ..LIMITS
    };
    assert_eq!(
        allocate_priority_flows(2, &edges, &[request, request], limits),
        Err(FlowError::Budget)
    );
    for limit in [
        PriorityFlowLimits {
            max_requests: 1,
            ..LIMITS
        },
        PriorityFlowLimits {
            max_edge_entries: 1,
            ..LIMITS
        },
    ] {
        assert_eq!(
            allocate_priority_flows(2, &edges, &[request, request], limit),
            Err(FlowError::Budget)
        );
    }
    assert_eq!(
        allocate_priority_flows(2, &edges, &[request, order(2, 0, 0)], LIMITS),
        Err(FlowError::InvalidNode(2))
    );
    assert_eq!(
        allocate_priority_flows(2, &edges, &[order(1, 1, 1)], LIMITS),
        Err(FlowError::SameTerminal)
    );
}
