//! 多场景有向加权图门面；算法复用 RCMG，接口不携带场景或后端类型。
mod model;
mod search;

pub use model::{GraphEdge, GraphError, GraphLimits, WeightedGraph};
pub use rcmg_core::capacity_flow::{
    CapacityEdge, FlowError, FlowLimits, MaximumFlow, PriorityAllocation, PriorityFlowLimits,
    ShipmentFlow, SupplyRequest, allocate_priority_flows, maximum_flow,
};
pub use search::{GraphSearch, ShortestPath, distances, shortest_path};

// 通用关系算法保持RCMG唯一所有者；宿主只借用节点/邻接与标准队列策略。
pub use rcmg_core::directed_graph::{
    DepthFirstOrder, GraphOrder, GraphOrderError, ReadyQueue, depth_first_finish, topological_order,
};

#[cfg(test)]
mod tests;
