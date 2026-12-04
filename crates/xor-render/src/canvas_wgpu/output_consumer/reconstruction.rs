//! 同帧深度的像素中心重建；世界位置只使用输出携带的旧框架。
use super::{CanvasDepthConvention, CanvasSurfaceOutputMetadata};
use crate::canvas_world::CanvasWorldError;

/// 非法深度、区域或投影不能生成可供作者文档消费的位置。
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasSurfacePositionError {
    PixelOutsideView,
    InvalidDepth,
    InvalidProjection,
    WorldCoordinates(CanvasWorldError),
}

impl std::fmt::Display for CanvasSurfacePositionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PixelOutsideView => formatter.write_str("像素必须在输出视图的有效区域内"),
            Self::InvalidDepth => formatter.write_str("投影深度必须是有限的0..1值"),
            Self::InvalidProjection => formatter.write_str("投影范围、逆VP或齐次重建非法"),
            Self::WorldCoordinates(error) => std::fmt::Display::fmt(error, formatter),
        }
    }
}
impl std::error::Error for CanvasSurfacePositionError {}

impl CanvasSurfaceOutputMetadata {
    /// 从 atlas 的整数像素与非线性深度重建 f64 世界位置，采样点为像素中心。
    /// Standard深度1或Reverse深度0可代表远裁剪面；背景用同帧ID/法线判定。
    /// MSAA 深度来自最近子样本；本方法按像素中心反投影，不恢复未导出的子样本位置。
    /// 使用本输出的 world_frame；稍后 renderer 重定位不会改变旧帧的位置解释。
    /// NDC与齐次运算使用f64中间值；真实f32逆VP的条件误差仍存在，最终局部位置走f32准入。
    pub fn reconstruct_world_position(
        &self,
        atlas_pixel: [u32; 2],
        depth: f32,
    ) -> Result<[f64; 3], CanvasSurfacePositionError> {
        let [x, y] = atlas_pixel;
        let Some(local_x) = x.checked_sub(self.rect.x) else {
            return Err(CanvasSurfacePositionError::PixelOutsideView);
        };
        let Some(local_y) = y.checked_sub(self.rect.y) else {
            return Err(CanvasSurfacePositionError::PixelOutsideView);
        };
        if local_x >= self.rect.width
            || local_y >= self.rect.height
            || x >= self.target_extent[0]
            || y >= self.target_extent[1]
        {
            return Err(CanvasSurfacePositionError::PixelOutsideView);
        }
        match self.depth_convention {
            CanvasDepthConvention::StandardZeroToOne | CanvasDepthConvention::ReverseZeroToOne => {
                if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
                    return Err(CanvasSurfacePositionError::InvalidDepth);
                }
            }
        }
        // 生产 ViewCamera 已左乘 crop：此逆 VP 属于实际 raster rect，不能再次使用原尺寸。
        let [width, height] = [self.rect.width, self.rect.height];
        if width == 0
            || height == 0
            || !self
                .inverse_view_projection
                .iter()
                .all(|value| value.is_finite())
        {
            return Err(CanvasSurfacePositionError::InvalidProjection);
        }
        let ndc = [
            (f64::from(local_x) + 0.5) / f64::from(width) * 2.0 - 1.0,
            1.0 - (f64::from(local_y) + 0.5) / f64::from(height) * 2.0,
            f64::from(depth),
            1.0,
        ];
        let homogeneous: [f64; 4] = std::array::from_fn(|row| {
            (0..4)
                .map(|column| {
                    f64::from(self.inverse_view_projection[column * 4 + row]) * ndc[column]
                })
                .sum()
        });
        if !homogeneous.into_iter().all(f64::is_finite) || homogeneous[3] == 0.0 {
            return Err(CanvasSurfacePositionError::InvalidProjection);
        }
        let local = std::array::from_fn(|axis| (homogeneous[axis] / homogeneous[3]) as f32);
        self.world_frame
            .world_position(local)
            .map_err(CanvasSurfacePositionError::WorldCoordinates)
    }
}

#[cfg(test)]
mod depth_contract_tests;
#[cfg(test)]
mod tests;
