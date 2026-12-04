//! 原场景的有限GPU粒子作者目录；首层只有顺序无关的加法混合。
mod parameters;
mod validation;
use super::CanvasLayerMask;
pub use parameters::CanvasParticleParameters;
pub use validation::{validate_particle_emitters, CanvasParticleError};

/// 原Actor的局部空间发射器；粒子随该TRS，未复制第二场景。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasParticleEmitter<Coordinate = f32> {
    pub id: String,
    pub position: [Coordinate; 3],
    pub rotation_degrees: [f32; 3],
    pub scale: [f32; 3],
    pub layers: CanvasLayerMask,
    pub parameters: CanvasParticleParameters,
}
impl<C> CanvasParticleEmitter<C> {
    /// 世界入口只替换原坐标字段，不通过局部f32反推作者源。
    pub fn with_position<Next>(self, position: [Next; 3]) -> CanvasParticleEmitter<Next> {
        CanvasParticleEmitter {
            id: self.id,
            position,
            rotation_degrees: self.rotation_degrees,
            scale: self.scale,
            layers: self.layers,
            parameters: self.parameters,
        }
    }
}
/// 初层有限目录上限，不代表性能或不限规模承诺。
pub const MAX_CANVAS_PARTICLE_EMITTERS: usize = 64;
/// 全部发射器共同容量上限；实际还必须通过设备和原资源预算。
pub const MAX_CANVAS_PARTICLES: u32 = 1_048_576;
