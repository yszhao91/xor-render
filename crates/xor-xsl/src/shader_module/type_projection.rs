//! 唯一同位置类型替换；保Naga句柄，碰撞仅分配稳定内部名，不复制整个重映射算法。
pub(super) fn replace(
    module: &mut naga::Module,
    handle: naga::Handle<naga::Type>,
    mut ty: naga::Type,
    prefix: &str,
) -> Result<bool, String> {
    if ty == module.types[handle] {
        return Ok(false);
    }
    if module.types.get(&ty).is_some() {
        ty.name = Some(format!("{prefix}_{}", handle.index()));
        while module.types.get(&ty).is_some() {
            ty.name.as_mut().ok_or("内部类型名称丢失")?.push('_');
        }
    }
    module.types.replace(handle, ty);
    Ok(true)
}
