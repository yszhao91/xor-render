//! 多场景曲线段的稳定门面；不依赖动画世界、编辑器或协议。
mod segment;
pub use rcmg_curve::{
    PolylinePath, PolylinePathError, PolylinePathLimits, PolylineSample, PolylineVertexSide,
};
pub use segment::{CurveKind, CurveSegment};

#[cfg(test)]
mod tests;
