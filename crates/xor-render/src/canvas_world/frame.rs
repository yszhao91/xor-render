//! 世界框架的精度准入；先相减，再检查最终单精度表示的实际误差。

/// 一个批次内所有 GPU/拾取坐标共用的平移原点；方向和长度不平移。
/// 单位由宿主定义，误差预算与源坐标使用相同单位。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasWorldFrame {
    origin: [f64; 3],
    maximum_local_error: f64,
}

/// 非法源坐标或区域过大时显式拒绝，不将溢出或超预算位置提交给 GPU。
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasWorldError {
    InvalidFrame,
    NonFinitePosition,
    PrecisionExceeded { axis: usize, error: f64, limit: f64 },
    InvalidCamera(&'static str),
    InvalidWorkplane(&'static str),
    InvalidHlod(String),
    InvalidLightmap(String),
    InvalidReflectionProbe(String),
    InvalidParticle(String),
    InvalidEnvironment(String),
}

impl std::fmt::Display for CanvasWorldError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidFrame => formatter.write_str("世界原点和正精度预算必须有限"),
            Self::NonFinitePosition => formatter.write_str("世界位置或局部差值必须有限"),
            Self::PrecisionExceeded { axis, error, limit } => write!(
                formatter,
                "局部坐标轴 {axis} 的误差 {error} 超过预算 {limit}，需要分区或更近原点"
            ),
            Self::InvalidCamera(reason) => write!(formatter, "作者相机非法：{reason}"),
            Self::InvalidWorkplane(reason) => write!(formatter, "世界工作平面非法：{reason}"),
            Self::InvalidHlod(reason) => write!(formatter, "世界静态代理非法：{reason}"),
            Self::InvalidLightmap(reason) => write!(formatter, "世界静态光照来源非法：{reason}"),
            Self::InvalidReflectionProbe(reason) => write!(formatter, "世界反射探针非法：{reason}"),
            Self::InvalidEnvironment(reason) => write!(formatter, "世界照明环境非法：{reason}"),
            Self::InvalidParticle(reason) => write!(formatter, "世界粒子发射器非法：{reason}"),
        }
    }
}
impl std::error::Error for CanvasWorldError {}

impl Default for CanvasWorldFrame {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            maximum_local_error: 0.001,
        }
    }
}

impl CanvasWorldFrame {
    /// 显式选择原点和每轴最大局部量化误差；不从已舍入的 f32 位置推测源数据。
    pub fn new(origin: [f64; 3], maximum_local_error: f64) -> Result<Self, CanvasWorldError> {
        if !origin.into_iter().all(f64::is_finite)
            || !maximum_local_error.is_finite()
            || maximum_local_error <= 0.0
        {
            return Err(CanvasWorldError::InvalidFrame);
        }
        // 源框架本身也须能表示所需细节；不可把极大 f64 原点当无限精度。
        if origin
            .into_iter()
            .any(|value| (value.abs().next_up() - value.abs()) * 0.5 > maximum_local_error)
        {
            return Err(CanvasWorldError::InvalidFrame);
        }
        Ok(Self {
            origin,
            maximum_local_error,
        })
    }

    pub const fn origin(self) -> [f64; 3] {
        self.origin
    }
    pub const fn maximum_local_error(self) -> f64 {
        self.maximum_local_error
    }

    /// 世界位置→当前局部渲染位置；绝不能先 cast 世界位置再减原点。
    pub fn local_position(self, position: [f64; 3]) -> Result<[f32; 3], CanvasWorldError> {
        // 整点有限值先准入，避免前轴精度错误掩盖后轴 NaN/Inf 的作者输入错误。
        if !position.into_iter().all(f64::is_finite) {
            return Err(CanvasWorldError::NonFinitePosition);
        }
        let mut result = [0.0; 3];
        for axis in 0..3 {
            let local = position[axis] - self.origin[axis];
            let encoded = local as f32;
            if !local.is_finite() || !encoded.is_finite() {
                return Err(CanvasWorldError::NonFinitePosition);
            }
            // 即使恰好整数的 cast 误差为0，该区域相邻浮点间距也可能吞掉局部细节。
            // 位置准入同时检查实际误差与半 ULP；完整几何/矩阵误差仍须生产验收。
            let spacing_error =
                (f64::from(encoded.abs().next_up()) - f64::from(encoded.abs())) * 0.5;
            let error = (local - f64::from(encoded)).abs().max(spacing_error);
            if error > self.maximum_local_error {
                return Err(CanvasWorldError::PrecisionExceeded {
                    axis,
                    error,
                    limit: self.maximum_local_error,
                });
            }
            result[axis] = encoded;
        }
        Ok(result)
    }

    /// 局部渲染/拾取结果→f64 世界位置；不宣称恢复源网格中已丢失的细节。
    pub fn world_position(self, position: [f32; 3]) -> Result<[f64; 3], CanvasWorldError> {
        let world = std::array::from_fn(|axis| self.origin[axis] + f64::from(position[axis]));
        if !position.into_iter().all(f32::is_finite) || !world.into_iter().all(f64::is_finite) {
            return Err(CanvasWorldError::NonFinitePosition);
        }
        for (axis, value) in world.into_iter().enumerate() {
            let error = (value.abs().next_up() - value.abs()) * 0.5;
            if error > self.maximum_local_error {
                return Err(CanvasWorldError::PrecisionExceeded {
                    axis,
                    error,
                    limit: self.maximum_local_error,
                });
            }
        }
        self.local_position(world)?;
        Ok(world)
    }
}
