//! 同patch/LOD的保守fine高度范围只算一次，16边模板共用完全相同的最大界限。
use crate::production::RenderMeshVertex;
pub(super) fn level_vertical_bound(
    vertices: &[RenderMeshVertex],
    width: u32,
    origin: [u32; 2],
    cells: u32,
    level: u32,
) -> f32 {
    let mut maximum = 0.0_f64;
    let step = 1 << level;
    // mask0两triangle的矩形都是完整粗cell；其它mask的fan矩形都是它的子集。
    // 所以16mask最大值严格等于全粗cell的最大fine高度范围，不需重扫每个fan。
    // 这仍是原矩形范围保守界，不是双线性面或精确fine/coarse残差。
    for z in (origin[1]..origin[1] + cells).step_by(step as usize) {
        for x in (origin[0]..origin[0] + cells).step_by(step as usize) {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for row in z..=z + step {
                let start = (row * width + x) as usize;
                for vertex in &vertices[start..=start + step as usize] {
                    let y = f64::from(vertex.position[1]);
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
            maximum = maximum.max(hi - lo);
        }
    }
    let rounded = maximum as f32;
    if f64::from(rounded) < maximum {
        rounded.next_up()
    } else {
        rounded
    }
}

#[cfg(test)]
#[path = "errors/tests.rs"]
mod tests;
