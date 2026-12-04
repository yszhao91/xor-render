//! 与原typed配对遍历共用根/递归Owner；只补每个类型的规范布局语义核对。
use super::{LayoutError, LayoutTable};

pub(crate) fn check_type(
    before: &naga::Module,
    left: &LayoutTable,
    a: naga::Handle<naga::Type>,
    right: &LayoutTable,
    b: naga::Handle<naga::Type>,
) -> Result<(), String> {
    use naga::TypeInner as Ty;
    if !matches!(
        before.types[a].inner,
        Ty::Scalar(_)
            | Ty::Atomic(_)
            | Ty::Vector { .. }
            | Ty::Matrix { .. }
            | Ty::Array { .. }
            | Ty::Struct { .. }
    ) {
        return Ok(());
    }
    let a = resolved(left, a).map_err(|e| format!("原规范布局不能核对：{e:?}"))?;
    let b = resolved(right, b).map_err(|e| format!("派生规范布局不能核对：{e:?}"))?;
    if a.offsets != b.offsets {
        return Err(format!(
            "规范结构成员偏移改变：{:?}→{:?}",
            a.offsets, b.offsets
        ));
    }
    if a.alignment != b.alignment {
        return Err(format!("规范类型对齐改变：{}→{}", a.alignment, b.alignment));
    }
    if a.minimum_size != b.minimum_size {
        return Err(format!(
            "规范类型大小改变：{}→{}",
            a.minimum_size, b.minimum_size
        ));
    }
    if a.runtime_sized != b.runtime_sized
        || a.contains_bool != b.contains_bool
        || a.stride != b.stride
    {
        return Err("WGSL导出丢失规范数组步长或SizeOf资格".into());
    }
    // after的IR类别/布局身份仍由调用方原typed遍历核验，不在这里复制它的匹配算法。
    Ok(())
}

fn resolved(
    table: &LayoutTable,
    handle: naga::Handle<naga::Type>,
) -> Result<&super::logical::LogicalLayout, LayoutError> {
    table
        .get(handle)?
        .ok_or_else(|| LayoutError::Unsupported("导出类型的规范布局仍未特化".into()))
}
