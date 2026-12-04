//! 稳定兼容门面；批量查询算法归 `rcmg-geometry::ray_query`。
pub use rcmg_geometry::ray_query::{
    RayQueryError, RayQueryLimits, RayTarget3, RayTargetHit, RayTargetKind, ray_query,
};
