//! 场景目录在任何GPU预留前严格准入。
use super::*;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasParticleError(pub &'static str);
impl std::fmt::Display for CanvasParticleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for CanvasParticleError {}
/// 同一作者目录只接受稳定唯一ID、有限TRS及共同有界容量。
pub fn validate_particle_emitters<C: Copy + Into<f64>>(
    emitters: &[CanvasParticleEmitter<C>],
) -> Result<(), CanvasParticleError> {
    if emitters.len() > MAX_CANVAS_PARTICLE_EMITTERS {
        return Err(CanvasParticleError("首层粒子目录最多64个发射器"));
    }
    let mut ids = std::collections::HashSet::new();
    let mut total = 0u32;
    for e in emitters {
        if e.id.is_empty() || !ids.insert(&e.id) {
            return Err(CanvasParticleError("发射器ID必须非空唯一"));
        }
        e.parameters.validate()?;
        total = total
            .checked_add(e.parameters.capacity)
            .ok_or(CanvasParticleError("共同粒子容量溢出"))?;
        if total > MAX_CANVAS_PARTICLES {
            return Err(CanvasParticleError("共同粒子容量超过首层有界目录"));
        }
        if e.position.into_iter().any(|x| !x.into().is_finite())
            || e.rotation_degrees.into_iter().any(|x| !x.is_finite())
            || e.scale.into_iter().any(|x| !x.is_finite() || x == 0.0)
        {
            return Err(CanvasParticleError("粒子原Actor TRS须有限且scale非零"));
        }
    }
    Ok(())
}
