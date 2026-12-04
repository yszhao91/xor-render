//! Xor Engine 使用 RCMG 作为统一数学语义核心。
//!
//! `xor-math` 为 Xor 消费者提供稳定命名和必要的数据合同适配；通用计算由 RCMG
//! 统一拥有。既有批量查询和生成门面仍需逐项下沉，不能据入口注释宣称迁移已完成。

pub mod curves;
pub mod geometry;
pub mod graph;
pub mod mesh;
pub mod noise;
pub mod spatial;
mod types;

pub use types::*;

pub mod prelude {
    pub use crate::{
        AABB, ClipDepthRange, DVec2, DVec3, DVec4, Frustum, FrustumBuildError, IVec2, IVec3, Mat3,
        Mat4, Plane, Quat, Ray, Transform, UVec2, UVec3, Vec2, Vec3, Vec3A, Vec4,
    };
}

#[cfg(test)]
mod tests;
