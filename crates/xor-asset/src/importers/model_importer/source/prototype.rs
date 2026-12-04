//! 正常 glTF 作者副本的冷计划；沿原捕获器，不增加运行时模型子视图。
use super::*;
mod branch;
mod graph;
mod plan;
mod query;
mod references;
mod types;
pub use plan::plan_model_prototype;
pub use query::query_model_nodes;
pub use types::{
    ModelNodeQuery, ModelNodeSummary, ModelPrototypeOrigin, ModelPrototypePlan,
    ModelPrototypeRecipe,
};

#[cfg(test)]
mod tests;
