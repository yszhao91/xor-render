//! 结构体规范布局：源属性约束、每成员偏移与尾部对齐在唯一DAG内计算。
use super::{
    LayoutError, LayoutMetadata,
    logical::{LogicalLayout, Row, child},
    round_up,
};

pub(super) fn layout(
    module: &naga::Module,
    handle: naga::Handle<naga::Type>,
    members: &[naga::StructMember],
    metadata: &LayoutMetadata,
    rows: &[Row],
) -> Row {
    let attributes = metadata.members(module, handle)?;
    let mut offsets = Vec::new();
    offsets
        .try_reserve_exact(members.len())
        .map_err(|_| LayoutError::Budget("逻辑成员offset分配失败".into()))?;
    let (mut cursor, mut alignment, mut boolean, mut runtime) = (0u64, 1u64, false, false);
    for (index, (member, attribute)) in members.iter().zip(attributes).enumerate() {
        let Some(layout) = child(rows, member.ty)? else {
            return Ok(None);
        };
        let align = attribute.align.map(u64::from).unwrap_or(layout.alignment);
        let size = attribute.size.map(u64::from).unwrap_or(layout.minimum_size);
        if !align.is_power_of_two() || align < layout.alignment {
            return Err(LayoutError::Invalid(
                "@align小于规范成员对齐或不是2次幂".into(),
            ));
        }
        if size < layout.minimum_size {
            return Err(LayoutError::Invalid("@size小于规范成员SizeOf".into()));
        }
        if layout.runtime_sized && (attribute.size.is_some() || index + 1 != members.len()) {
            return Err(LayoutError::Invalid(
                "runtime数组仅能是末成员且不能伪造显式SizeOf".into(),
            ));
        }
        cursor = round_up(align, cursor)?;
        offsets.push(cursor);
        cursor = cursor.checked_add(size).ok_or("结构体成员容量溢出")?;
        alignment = alignment.max(align);
        boolean |= layout.contains_bool;
        runtime |= layout.runtime_sized;
    }
    Ok(Some(LogicalLayout {
        alignment,
        minimum_size: round_up(alignment, cursor)?,
        runtime_sized: runtime,
        contains_bool: boolean,
        offsets,
        stride: None,
    }))
}
