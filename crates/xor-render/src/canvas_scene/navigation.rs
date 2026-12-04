//! 编辑器导航的有限输入数据；相机真值仍由原ViewNavigation拥有。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasNavigationGesture {
    Fly,
    Orbit,
    Pan,
    Dolly,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasNavigationFrame {
    pub gesture: CanvasNavigationGesture,
    /// 原生相对输入是像素；普通Canvas拖动携视口比例，由实际request尺寸换算。
    pub delta: [f32; 2],
    pub normalized_delta: bool,
    /// X左右、Y世界升降、Z看向前后；同时输入在导航器内统一归一化。
    pub movement: [f32; 3],
    pub elapsed_seconds: f32,
    pub speed_meters_per_second: f32,
    pub boost: bool,
}
impl CanvasNavigationFrame {
    /// 指针帧不包含持续移动，不保存额外相机位姿。
    pub fn pointer(gesture: CanvasNavigationGesture, delta: [f32; 2]) -> Self {
        Self {
            gesture,
            delta,
            normalized_delta: true,
            movement: [0.; 3],
            elapsed_seconds: 0.,
            speed_meters_per_second: 5.,
            boost: false,
        }
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self
            .delta
            .into_iter()
            .any(|x| !x.is_finite() || x.abs() > 65536.)
            || self
                .movement
                .into_iter()
                .any(|x| !x.is_finite() || x.abs() > 1.)
            || !self.elapsed_seconds.is_finite()
            || !(0.0..=0.1).contains(&self.elapsed_seconds)
            || !self.speed_meters_per_second.is_finite()
            || !(0.01..=10000.).contains(&self.speed_meters_per_second)
        {
            return Err("导航增量、时间或速度不在有限输入范围");
        }
        Ok(())
    }
}
