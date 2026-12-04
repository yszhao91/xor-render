//! 只生成可信Host wrapper；真实IR身份/双向重映射由Core唯一link_host完成。
use super::super::super::directory::error;
use crate::canvas_wgpu::CanvasRenderError;
use xor_xsl::native_wgsl::{NativeWgslProgram, SurfaceHostInterface};
#[cfg(test)]
mod tests;

pub(super) fn wrappers(
    module: &NativeWgslProgram,
    interface: &SurfaceHostInterface,
    available: u16,
) -> Result<String, CanvasRenderError> {
    let mut source = xor_xsl::native_wgsl::abi_source();
    source.push_str(&interface.bridge_source);
    let mut mask = 0u16;
    let mut identities = std::collections::HashSet::new();
    for import in &interface.bindings.textures {
        let bit = 1u16 << import.slot.ordinal();
        if !identities.insert((import.slot.ordinal(), import.operation as u8))
            || available & bit == 0
        {
            return Err(error("Native typed导入重复或使用本GPU族未绑定的原槽"));
        }
        mask |= bit;
        source.push_str(&super::texture_operations::wrapper(
            &interface.exports,
            import,
        ));
    }
    if mask != module.reflection().texture_mask {
        return Err(error("原生可达纹理与可信host接口目录不一致"));
    }
    source.push_str(&super::parameters::wrappers(module, interface)?);
    if source.len() > 1_048_576 {
        return Err(error("Native可信host导入源码超出联合容量"));
    }
    Ok(source)
}
