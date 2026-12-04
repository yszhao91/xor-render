//! 非方向静态Lightmap实际完整纹理目录；仅Main diffuse采样，绝不声明Surface或Shadow读取。
pub(super) mod access;
pub(in crate::production::frame_graph) use access::extend as extend_existing;
#[cfg(feature = "wgpu-backend")]
mod api;
use super::ProductionGraphError;
#[cfg(feature = "wgpu-backend")]
use std::collections::HashSet;
use std::sync::Arc;
/// 一次实际RGBA16F分配；借用它的Graph缓存必须保同paid lease。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LightmapGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
}
/// 本帧真实Copy与Main采样分别列出；Ready来源和重放来源可以同分配。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LightmapGraphLayout {
    pub writes: Arc<[LightmapGraphTexture]>,
    pub samples: Arc<[LightmapGraphTexture]>,
}
#[cfg(feature = "wgpu-backend")]
impl LightmapGraphLayout {
    pub(crate) fn new(
        writes: Vec<LightmapGraphTexture>,
        samples: Vec<LightmapGraphTexture>,
    ) -> Result<Self, ProductionGraphError> {
        let mut all = std::collections::HashMap::new();
        for list in [&writes, &samples] {
            let mut ids = HashSet::new();
            for t in list {
                let bytes = u64::from(t.extent[0])
                    .checked_mul(u64::from(t.extent[1]))
                    .and_then(|p| p.checked_mul(8));
                if t.allocation_id == 0
                    || t.extent.contains(&0)
                    || bytes != Some(t.logical_bytes)
                    || !ids.insert(t.allocation_id)
                    || all.insert(t.allocation_id, *t).is_some_and(|old| old != *t)
                {
                    return Err(ProductionGraphError::InvalidGraph(
                        "Lightmap真实RGBA16F分配/容量失配".into(),
                    ));
                }
            }
        }
        Ok(Self {
            writes: writes.into(),
            samples: samples.into(),
        })
    }
}
