//! VB/IB使用原BufferOwner的真实有界切片，不建立第二资源目录或CPU几何替身。
use super::super::{request::BufferShape, ComputeBufferKind, ComputeError as E};
use super::{GraphicsDraw, GraphicsDrawKind, GraphicsIndexFormat, GraphicsVertexLayout};
#[derive(Debug, Clone, Copy)]
pub(super) struct Vertex {
    pub slot: u32,
    pub index: usize,
    pub offset: u64,
    pub size: u64,
}
#[derive(Debug, Clone, Copy)]
pub(super) enum Kind {
    Vertices {
        first: u32,
        count: u32,
    },
    Indexed {
        index: usize,
        offset: u64,
        size: u64,
        format: GraphicsIndexFormat,
        first: u32,
        count: u32,
        base: i32,
    },
}
#[derive(Debug, Clone)]
pub(super) struct Draw {
    pub vertices: Vec<Vertex>,
    pub kind: Kind,
}
impl Draw {
    pub(super) fn uses_buffer(&self, index: usize) -> bool {
        self.vertices.iter().any(|v| v.index == index)
            || matches!(self.kind,Kind::Indexed{index:i,..} if i==index)
    }
}
fn buffer(
    buffers: &[BufferShape],
    slot: u32,
    kind: ComputeBufferKind,
    offset: u64,
    size: u64,
    align: u64,
) -> Result<usize, E> {
    let index = buffers
        .binary_search_by_key(&slot, |b| b.slot)
        .map_err(|_| E::Invalid("未知VB/IB buffer slot".into()))?;
    let b = &buffers[index];
    if b.kind != kind
        || size == 0
        || !offset.is_multiple_of(align)
        || offset.checked_add(size).is_none_or(|end| end > b.logical)
    {
        return Err(E::Invalid("VB/IB用途、切片字节范围或对齐不合法".into()));
    }
    Ok(index)
}
pub(super) fn validate(
    layouts: &[GraphicsVertexLayout],
    r: &GraphicsDraw,
    buffers: &[BufferShape],
) -> Result<Draw, E> {
    if r.vertex_buffers.len() != layouts.len() {
        return Err(E::Invalid("draw必须给每个真实vertex layout一条绑定".into()));
    }
    let mut vertices = Vec::new();
    vertices
        .try_reserve_exact(layouts.len())
        .map_err(|_| E::Invalid("VB绑定目录分配失败".into()))?;
    for (slot, l) in layouts.iter().enumerate() {
        let mut rows = r.vertex_buffers.iter().filter(|v| v.slot == slot as u32);
        let v = rows
            .next()
            .ok_or_else(|| E::Invalid("缺少vertex slot".into()))?;
        if rows.next().is_some() {
            return Err(E::Invalid("重复vertex slot".into()));
        }
        let index = buffer(
            buffers,
            v.buffer_slot,
            ComputeBufferKind::Vertex,
            v.offset,
            v.size,
            4,
        )?;
        let last_attribute = l
            .attributes
            .iter()
            .map(|a| a.offset + a.format.gpu().size())
            .max()
            .unwrap_or(0);
        let minimum = match r.kind {
            GraphicsDrawKind::Vertices {
                first_vertex,
                vertex_count,
            } if vertex_count > 0 => {
                let end = first_vertex
                    .checked_add(vertex_count)
                    .ok_or_else(|| E::Invalid("vertex范围溢出".into()))?;
                u64::from(end - 1)
                    .checked_mul(l.array_stride)
                    .and_then(|x| x.checked_add(last_attribute))
                    .ok_or_else(|| E::Invalid("vertex fetch字节范围溢出".into()))?
            }
            _ => last_attribute,
        };
        if v.size < minimum {
            return Err(E::Invalid("VB切片不足以覆盖实际vertex属性读取".into()));
        }
        vertices.push(Vertex {
            slot: v.slot,
            index,
            offset: v.offset,
            size: v.size,
        });
    }
    let kind = match r.kind {
        GraphicsDrawKind::Vertices {
            first_vertex,
            vertex_count,
        } => {
            first_vertex
                .checked_add(vertex_count)
                .ok_or_else(|| E::Invalid("vertex范围溢出".into()))?;
            Kind::Vertices {
                first: first_vertex,
                count: vertex_count,
            }
        }
        GraphicsDrawKind::Indexed {
            buffer_slot,
            offset,
            size,
            format,
            first_index,
            index_count,
            base_vertex,
        } => {
            let step = format.gpu().byte_size() as u64;
            let index = buffer(
                buffers,
                buffer_slot,
                ComputeBufferKind::Index,
                offset,
                size,
                step,
            )?;
            let end = first_index
                .checked_add(index_count)
                .ok_or_else(|| E::Invalid("index范围溢出".into()))?;
            if !size.is_multiple_of(step)
                || u64::from(end)
                    .checked_mul(step)
                    .is_none_or(|end| end > size)
            {
                return Err(E::Invalid("IB切片不足以覆盖实际index字节范围".into()));
            }
            // 索引值的vertex fetch沿WebGPU稳健读取，Host不另造CPU索引执行器或改写作者值。
            Kind::Indexed {
                index,
                offset,
                size,
                format,
                first: first_index,
                count: index_count,
                base: base_vertex,
            }
        }
    };
    Ok(Draw { vertices, kind })
}

/// 这里只提交已验证的切片/范围；真正顶点/索引处理由同PSO的GPU stage完成。
pub(super) fn encode(
    pass: &mut wgpu::RenderPass<'_>,
    draws: &[Draw],
    buffers: &[super::super::owner::BufferOwner],
) {
    for draw in draws {
        for v in &draw.vertices {
            pass.set_vertex_buffer(
                v.slot,
                buffers[v.index].buffer.slice(v.offset..v.offset + v.size),
            );
        }
        match draw.kind {
            Kind::Vertices { first, count } => pass.draw(first..first + count, 0..1),
            Kind::Indexed {
                index,
                offset,
                size,
                format,
                first,
                count,
                base,
            } => {
                pass.set_index_buffer(
                    buffers[index].buffer.slice(offset..offset + size),
                    format.gpu(),
                );
                pass.draw_indexed(first..first + count, base, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests;
