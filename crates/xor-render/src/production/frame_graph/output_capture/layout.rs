use super::super::ProductionGraphError;
/// 固定实际格式：Rgba8Srgb/Rgba16Float/R32Float/Rgba16Float/R32Uint。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum OutputCaptureGraphRole {
    Sdr,
    LinearHdr,
    Depth,
    NormalRoughness,
    ObjectId,
}
impl OutputCaptureGraphRole {
    pub const ALL: [Self; 5] = [
        Self::Sdr,
        Self::LinearHdr,
        Self::Depth,
        Self::NormalRoughness,
        Self::ObjectId,
    ];
}
/// source为原target ledger身份；Texture单mip/layer与实际Copy区域均显式。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OutputCaptureGraphCopy {
    pub role: OutputCaptureGraphRole,
    pub source_allocation_id: u64,
    pub source_bytes: u64,
    pub source_extent: [u32; 2],
    pub rect: [u32; 4],
    pub mip_level: u32,
    pub array_layer: u32,
    pub buffer_offset: u64,
    pub bytes_per_row: u32,
    pub bytes_per_texel: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OutputCaptureGraphLayout {
    pub buffer_allocation_id: u64,
    pub buffer_bytes: u64,
    pub copies: Vec<OutputCaptureGraphCopy>,
}
impl OutputCaptureGraphLayout {
    pub fn new(
        id: u64,
        bytes: u64,
        copies: Vec<OutputCaptureGraphCopy>,
    ) -> Result<Self, ProductionGraphError> {
        let fail =
            || ProductionGraphError::InvalidGraph("输出Copy实际身份、子资源或范围不合法".into());
        if id == 0 || bytes == 0 || copies.is_empty() || copies.len() > 5 {
            return Err(fail());
        }
        let mut end = 0u64;
        let mut roles = std::collections::HashSet::new();
        for c in &copies {
            let [x, y, w, h] = c.rect;
            let [sw, sh] = c.source_extent;
            let bpp = match c.role {
                OutputCaptureGraphRole::LinearHdr | OutputCaptureGraphRole::NormalRoughness => 8,
                _ => 4,
            };
            let source = u64::from(sw)
                .checked_mul(u64::from(sh))
                .and_then(|v| v.checked_mul(bpp));
            let span = u64::from(c.bytes_per_row).checked_mul(u64::from(h));
            let stop = span.and_then(|v| c.buffer_offset.checked_add(v));
            if !roles.insert(c.role as u8)
                || c.source_allocation_id == 0
                || c.source_allocation_id == id
                || source != Some(c.source_bytes)
                || w == 0
                || h == 0
                || x.checked_add(w).is_none_or(|r| r > sw)
                || y.checked_add(h).is_none_or(|b| b > sh)
                || c.mip_level != 0
                || c.array_layer != 0
                || c.bytes_per_texel != bpp as u32
                || c.buffer_offset < end
                || c.buffer_offset % 4 != 0
                || c.bytes_per_row % 256 != 0
                || u64::from(c.bytes_per_row) < u64::from(w) * bpp
                || stop.is_none_or(|s| s > bytes)
            {
                return Err(fail());
            }
            end = stop.expect("已验证范围");
        }
        Ok(Self {
            buffer_allocation_id: id,
            buffer_bytes: bytes,
            copies,
        })
    }
}
