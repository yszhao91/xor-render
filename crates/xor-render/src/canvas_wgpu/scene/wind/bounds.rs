//! 解析位移有界，先在局部空间扩大支持盒；实例M之后仍由原bounds路径处理。
use super::recipe::WindRecipe;
use crate::canvas_wgpu::{CanvasRenderError, scene::bounds::SceneAabb};
pub(in crate::canvas_wgpu::scene) fn expanded(
    bounds: SceneAabb,
    recipe: WindRecipe,
) -> Result<SceneAabb, CanvasRenderError> {
    let mut result = bounds;
    for axis in 0..3 {
        let extent =
            f64::from(recipe.parameters.amplitude) * f64::from(recipe.direction[axis]).abs();
        let lo = f64::from(bounds.minimum[axis]) - extent;
        let hi = f64::from(bounds.maximum[axis]) + extent;
        if !lo.is_finite() || !hi.is_finite() || lo.abs().max(hi.abs()) > f64::from(f32::MAX) / 64.
        {
            return Err(super::invalid("变形支持盒无法保守表示为有限f32"));
        }
        // gamma32覆盖有限权重/方向/振幅乘积，最终缩窄再向外一ULP。
        let eps = 32. * f64::from(f32::EPSILON);
        let margin = (lo.abs().max(hi.abs()) + extent) * eps / (1. - eps)
            + f64::from(f32::MIN_POSITIVE) * 32.;
        result.minimum[axis] = ((lo - margin) as f32).next_down();
        result.maximum[axis] = ((hi + margin) as f32).next_up();
    }
    result.occlusion_padding = None;
    Ok(result)
}
