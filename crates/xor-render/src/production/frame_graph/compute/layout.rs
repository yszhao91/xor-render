use super::super::ProductionGraphError as Error;
/// id为同次backend Owner快照映射，不是资产、作者slot或跨帧缓存身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ComputeGraphResource {
    pub id: u64,
    pub bytes: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ComputeGraphBuffer {
    pub resource: ComputeGraphResource,
    pub upload: ComputeGraphResource,
    pub read: bool,
    pub write: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ComputeGraphCopy {
    pub source: u64,
    pub source_offset: u64,
    pub size: u64,
    pub target_offset: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ComputeGraphTexture {
    pub resource: ComputeGraphResource,
    pub uploads: Vec<ComputeGraphResource>,
    pub extent: [u32; 3],
    pub read: bool,
    pub write: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ComputeGraphTextureCopy {
    pub source: u64,
    pub target_offset: u64,
    pub padded_bytes: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ComputeGraphLayout {
    pub buffers: Vec<ComputeGraphBuffer>,
    pub readback: Option<ComputeGraphResource>,
    pub copies: Vec<ComputeGraphCopy>,
    pub textures: Vec<ComputeGraphTexture>,
    pub texture_copies: Vec<ComputeGraphTextureCopy>,
}
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(dead_code, reason = "无设备布局校验与GPU后端复用同一实现")
)]
impl ComputeGraphLayout {
    pub(super) fn validate(&self) -> Result<(), Error> {
        let invalid = || Error::InvalidGraph("作者Compute实际资源/Copy目录不一致".into());
        if self.buffers.len() + self.textures.len() > 64
            || self.copies.len() + self.texture_copies.len() > 16
            || self.readback.is_some()
                != !(self.copies.is_empty() && self.texture_copies.is_empty())
        {
            return Err(invalid());
        }
        let mut resources = std::collections::HashSet::new();
        for b in &self.buffers {
            if b.resource.bytes == 0
                || b.resource.bytes != b.upload.bytes
                || !resources.insert(b.resource.id)
                || !resources.insert(b.upload.id)
            {
                return Err(invalid());
            }
        }
        for t in &self.textures {
            if t.resource.bytes == 0
                || t.extent.contains(&0)
                || !resources.insert(t.resource.id)
                || t.uploads.is_empty()
            {
                return Err(invalid());
            }
            for u in &t.uploads {
                if u.bytes == 0 || !resources.insert(u.id) {
                    return Err(invalid());
                }
            }
        }
        for c in &self.texture_copies {
            let target = self.readback.ok_or_else(invalid)?;
            if !self.textures.iter().any(|t| t.resource.id == c.source)
                || c.padded_bytes == 0
                || !c.target_offset.is_multiple_of(256)
                || c.target_offset
                    .checked_add(c.padded_bytes)
                    .is_none_or(|n| n > target.bytes)
            {
                return Err(invalid());
            }
        }
        if self
            .readback
            .is_some_and(|r| r.bytes == 0 || !resources.insert(r.id))
        {
            return Err(invalid());
        }
        for copy in &self.copies {
            let source = self
                .buffers
                .iter()
                .find(|b| b.resource.id == copy.source)
                .ok_or_else(invalid)?;
            let target = self.readback.ok_or_else(invalid)?;
            if copy.size == 0
                || copy
                    .source_offset
                    .checked_add(copy.size)
                    .is_none_or(|n| n > source.resource.bytes)
                || copy
                    .target_offset
                    .checked_add(copy.size)
                    .is_none_or(|n| n > target.bytes)
                || ![copy.size, copy.source_offset, copy.target_offset]
                    .into_iter()
                    .all(|n| n.is_multiple_of(4))
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}
