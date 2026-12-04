//! 原间接参数目录的连续兼容范围；构造由启用多绘制的纯资源计划显式调用。
mod builder;
mod key;
mod types;

pub(in crate::canvas_wgpu::scene) use types::{IndirectBatchRuns, IndirectRun, RouteRuns};

#[cfg(test)]
mod tests;
