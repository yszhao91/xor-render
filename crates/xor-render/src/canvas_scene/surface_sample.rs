//! 同一次投影的有限几何见证；不含作者、选择策略或持久状态。
/// 供最近Surface认证实际显示三角上的点/边接触，不能代表任意同owner可见。
#[derive(Debug, Clone, Copy)]
pub enum CanvasSurfaceSample {
    /// 世界点须与实际胜出三角的某个显示顶点逐值相同。
    Point([f32; 3]),
    /// 原显示线端点与NDC屏幕比例；不是世界比例或作者native参数。
    Segment {
        endpoints: [[f32; 3]; 2],
        screen_fraction: f64,
    },
}
