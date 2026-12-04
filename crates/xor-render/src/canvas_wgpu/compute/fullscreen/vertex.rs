//! 图形状态只在冷prepare验证；大小/映射借wgpu29唯一格式定义。
use super::super::ComputeError as E;
use super::graphics_types::*;
use sha2::{Digest, Sha256};

impl GraphicsVertexFormat {
    pub(super) fn gpu(self) -> wgpu::VertexFormat {
        match self {
            Self::Float32 => wgpu::VertexFormat::Float32,
            Self::Float32x2 => wgpu::VertexFormat::Float32x2,
            Self::Float32x3 => wgpu::VertexFormat::Float32x3,
            Self::Float32x4 => wgpu::VertexFormat::Float32x4,
        }
    }
}
impl GraphicsIndexFormat {
    pub(super) fn gpu(self) -> wgpu::IndexFormat {
        match self {
            Self::Uint16 => wgpu::IndexFormat::Uint16,
            Self::Uint32 => wgpu::IndexFormat::Uint32,
        }
    }
}
impl GraphicsCompare {
    pub(super) fn gpu(self) -> wgpu::CompareFunction {
        match self {
            Self::Never => wgpu::CompareFunction::Never,
            Self::Less => wgpu::CompareFunction::Less,
            Self::Equal => wgpu::CompareFunction::Equal,
            Self::LessEqual => wgpu::CompareFunction::LessEqual,
            Self::Greater => wgpu::CompareFunction::Greater,
            Self::NotEqual => wgpu::CompareFunction::NotEqual,
            Self::GreaterEqual => wgpu::CompareFunction::GreaterEqual,
            Self::Always => wgpu::CompareFunction::Always,
        }
    }
}
/// 不解析WGSL布局；stage/location真正匹配仍由原checked PSO设备验证。
pub(super) fn validate(layouts: &[GraphicsVertexLayout], limits: &wgpu::Limits) -> Result<(), E> {
    if layouts.len() > limits.max_vertex_buffers as usize {
        return Err(E::Invalid("vertex buffer布局超过真实Device限额".into()));
    }
    let mut locations = Vec::new();
    for layout in layouts {
        if layout.array_stride == 0
            || !layout.array_stride.is_multiple_of(wgpu::VERTEX_ALIGNMENT)
            || layout.array_stride > u64::from(limits.max_vertex_buffer_array_stride)
            || layout.attributes.is_empty()
        {
            return Err(E::Invalid(
                "vertex stride为空/未对齐/超设备限额或属性为空".into(),
            ));
        }
        for a in &layout.attributes {
            let size = a.format.gpu().size();
            if a.shader_location >= limits.max_vertex_attributes
                || locations.contains(&a.shader_location)
                || !a.offset.is_multiple_of(size.min(4))
                || a.offset
                    .checked_add(size)
                    .is_none_or(|end| end > layout.array_stride)
            {
                return Err(E::Invalid(
                    "vertex location重复/超限或属性offset越过stride".into(),
                ));
            }
            locations.push(a.shader_location);
            if locations.len() > limits.max_vertex_attributes as usize {
                return Err(E::Invalid("vertex属性总数超Device限额".into()));
            }
        }
    }
    Ok(())
}
/// 布局和depth进入PSO身份；运行数据、VB/IB句柄和extent均不入key。
pub(super) fn hash_state(h: &mut Sha256, r: &GraphicsProgramRequest) {
    h.update((r.vertex_layouts.len() as u64).to_le_bytes());
    for layout in &r.vertex_layouts {
        h.update(layout.array_stride.to_le_bytes());
        h.update((layout.attributes.len() as u64).to_le_bytes());
        for a in &layout.attributes {
            h.update(a.shader_location.to_le_bytes());
            h.update(a.offset.to_le_bytes());
            h.update([a.format as u8]);
        }
    }
    match r.depth {
        None => h.update([0]),
        Some(d) => h.update([1, u8::from(d.write_enabled), d.compare as u8]),
    }
}
pub(super) fn attributes(layouts: &[GraphicsVertexLayout]) -> Vec<Vec<wgpu::VertexAttribute>> {
    layouts
        .iter()
        .map(|l| {
            l.attributes
                .iter()
                .map(|a| wgpu::VertexAttribute {
                    format: a.format.gpu(),
                    offset: a.offset,
                    shader_location: a.shader_location,
                })
                .collect()
        })
        .collect()
}
