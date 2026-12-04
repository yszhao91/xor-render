//! 逻辑视口身份的小型纯事务；不遍历source、不读取GPU选层结果。
#[cfg(test)]
mod independent_tests;
mod plan;
mod signature;
mod state;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu::scene) use state::{
    HistoryViewToken, LodViewHistory, LodViewHistoryPlan,
};
