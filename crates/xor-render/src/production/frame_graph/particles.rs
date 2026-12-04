//! 四个真实粒子阶段，目录只有同版已预付实际buffer；未知late-source不虚构ID。
mod access;
mod api;
use super::ProductionGraphError;
pub(super) use api::extend_existing;
use std::sync::Arc;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParticleGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
}
/// 顺序 input/output/live/indirect/control/view；前四scene_table，后两target账本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParticleGraphEmitter {
    pub capacity: u32,
    pub buffers: [ParticleGraphBuffer; 6],
    pub view_stride: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ParticleGraphLayout {
    pub emitters: Arc<[ParticleGraphEmitter]>,
}
#[cfg(feature = "wgpu-backend")]
impl ParticleGraphLayout {
    pub(crate) fn new(emitters: Vec<ParticleGraphEmitter>) -> Result<Self, ProductionGraphError> {
        if emitters.len() > crate::canvas_scene::MAX_CANVAS_PARTICLE_EMITTERS {
            return Err(invalid());
        }
        let mut tables = std::collections::HashSet::new();
        let mut targets = std::collections::HashSet::new();
        let mut total = 0u64;
        for e in &emitters {
            let c = u64::from(e.capacity);
            total += c;
            let expected = [
                c * 64,
                c * 64,
                c * 4,
                16,
                96,
                e.view_stride.checked_mul(16).ok_or_else(invalid)?,
            ];
            if c == 0
                || total > u64::from(crate::canvas_scene::MAX_CANVAS_PARTICLES)
                || e.view_stride < 320
                || !e.view_stride.is_multiple_of(16)
            {
                return Err(invalid());
            }
            for (i, b) in e.buffers.iter().enumerate() {
                let ids = if i < 4 { &mut tables } else { &mut targets };
                if b.allocation_id == 0
                    || b.logical_bytes != expected[i]
                    || !ids.insert(b.allocation_id)
                {
                    return Err(invalid());
                }
            }
        }
        Ok(Self {
            emitters: emitters.into(),
        })
    }
}
#[cfg(feature = "wgpu-backend")]
fn invalid() -> ProductionGraphError {
    ProductionGraphError::InvalidGraph("粒子原账本角色/容量目录无效".into())
}
